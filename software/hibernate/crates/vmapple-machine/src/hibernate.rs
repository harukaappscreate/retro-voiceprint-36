//! Hibernation of the whole emulated machine (`#![no_std]`, no allocation).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! The board boots the kernel once, for real.  At the instant its own name has been computed
//! as sound, everything the guest can observe is written to a second NOR flash:
//! CPU registers, system registers, SIMD registers, the virtual clock, UART, GIC and every
//! guest page that differs from both "all zero" and the kernel image in flash.
//! Waking attaches that image and continues at the very next instruction; pages are fetched
//! only when they are touched.
//!
//! Slot layout (offsets from the start of the slot):
//!   0x00000  header, 256 bytes, written LAST (its magic is the commit mark)
//!   0x00100  machine state, STATE_LEN bytes
//!   0x01000  page map, 4096 x u16
//!   0x04000  page entries, 16 bytes each (hash u64, offset u32, guest page u16, length u16)
//!   0x10000  page data, LZ4 blocks (length 16384 = stored as is)

use aarch64_core::{Cpu, VirtualTimer};

use crate::compressed_ram::{CompressedSparseRam, SnapStats, SnapStore, FNV64_INIT};
use crate::pl011::{AudioDoorbell, AudioStart, Pl011, Pl011Sink};
use crate::VmAppleBus;

pub const MAGIC: u64 = u64::from_le_bytes(*b"HIBERN01");
pub const STATE_OFF: u32 = 0x100;
pub const STATE_LEN: usize = 0x0E00;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HibError {
    Empty,
    OtherKernel,
    Damaged,
    Store,
    TooBig,
}

/// Values the caller keeps next to the machine (main loop of the firmware / PC tool).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Extra {
    pub insns: u64,
    pub last_el0_ttbr0: u64,
    /// Which kernel image this belongs to: FNV-1a 64 of the flash image, computed by the PC tool.
    pub image_id: u64,
}

struct Out<'b> {
    b: &'b mut [u8],
    n: usize,
}
struct In<'b> {
    b: &'b [u8],
    n: usize,
}

/// One list of fields, used for both directions, so that saving and loading cannot drift apart.
trait Io {
    fn u64(&mut self, v: &mut u64);
    fn u32(&mut self, v: &mut u32) {
        let mut x = *v as u64;
        self.u64(&mut x);
        *v = x as u32;
    }
    fn u8(&mut self, v: &mut u8) {
        let mut x = *v as u64;
        self.u64(&mut x);
        *v = x as u8;
    }
    fn bool(&mut self, v: &mut bool) {
        let mut x = *v as u64;
        self.u64(&mut x);
        *v = x != 0;
    }
    fn usize(&mut self, v: &mut usize) {
        let mut x = *v as u64;
        self.u64(&mut x);
        *v = x as usize;
    }
    fn bytes(&mut self, v: &mut [u8]);
}
impl Io for Out<'_> {
    fn u64(&mut self, v: &mut u64) {
        self.b[self.n..self.n + 8].copy_from_slice(&v.to_le_bytes());
        self.n += 8;
    }
    fn bytes(&mut self, v: &mut [u8]) {
        self.b[self.n..self.n + v.len()].copy_from_slice(v);
        self.n += v.len();
    }
}
impl Io for In<'_> {
    fn u64(&mut self, v: &mut u64) {
        *v = u64::from_le_bytes(self.b[self.n..self.n + 8].try_into().unwrap());
        self.n += 8;
    }
    fn bytes(&mut self, v: &mut [u8]) {
        let k = v.len();
        v.copy_from_slice(&self.b[self.n..self.n + k]);
        self.n += k;
    }
}

macro_rules! each {
    ($io:ident, $m:ident, $base:expr, $($f:ident),+ $(,)?) => { $( $io.$m(&mut $base.$f); )+ };
}

fn cpu_io(io: &mut impl Io, c: &mut Cpu) {
    for r in c.x.iter_mut() {
        io.u64(r);
    }
    each!(io, u64, c, sp, pc, sp_el0, sp_el1, insns, last_mem_va);
    io.u32(&mut c.nzcv);
    each!(io, u8, c, el, sp_sel);
    let mut has = c.exclusive_addr.is_some();
    let mut adr = c.exclusive_addr.unwrap_or(0);
    io.bool(&mut has);
    io.u64(&mut adr);
    c.exclusive_addr = if has { Some(adr) } else { None };
    each!(io, bool, c, last_mem_is_write, last_mem_is_cm);
    for q in c.v.iter_mut() {
        io.u64(&mut q[0]);
        io.u64(&mut q[1]);
    }
    each!(
        io, u64, c.sys, sctlr_el1, tcr_el1, ttbr0_el1, ttbr1_el1, mair_el1, vbar_el1, cpacr_el1,
        contextidr_el1, tpidr_el0, tpidrro_el0, tpidr_el1, daif, pan, uao, dit, ssbs, allint,
        elr_el1, spsr_el1, esr_el1, far_el1, fpcr, fpsr, midr_el1, mpidr_el1, id_aa64pfr0_el1,
        id_aa64pfr1_el1, id_aa64pfr2_el1, id_aa64zfr0_el1, id_aa64dfr0_el1, id_aa64isar0_el1,
        id_aa64isar1_el1, id_aa64isar2_el1, id_aa64mmfr0_el1, id_aa64mmfr1_el1, id_aa64mmfr2_el1,
        clidr_el1, csselr_el1, ccsidr_l1d, ccsidr_l1i, ccsidr_l2, dczid_el0, ctr_el0, mdscr_el1,
        oslar_el1, cntfrq_el0, cntkctl_el1, cntv_ctl_el0, cntv_tval_el0, cntv_cval_el0,
        cntp_ctl_el0, cntp_tval_el0, cntp_cval_el0, icc_sre_el1, icc_ctlr_el1, icc_pmr_el1,
        icc_bpr0_el1, icc_bpr1_el1, icc_igrpen0_el1, icc_igrpen1_el1, par_el1,
    );
    io.bool(&mut c.sys.gic_ppi27_active);
    // The TLB is deliberately not stored: waking starts with an empty one, which is always legal.
}

fn uart_io(io: &mut impl Io, u: &mut Pl011) {
    each!(io, u32, u, cr, lcr_h, ibrd, fbrd, imsc, prompt_count, audio_events);
    each!(io, usize, u, rx_head, rx_tail, rx_count, line_len, banner_len, vm_page_len, bsd_copy_len, hello_len, osc_len);
    each!(io, u64, u, rx_popped, tx_bytes);
    each!(io, bool, u, banner_seen, vm_page_seen, bsd_copy_seen, hello_seen);
    io.u8(&mut u.osc_state);
    io.bytes(&mut u.rx_buf);
    io.bytes(&mut u.line_buf);
    io.bytes(&mut u.banner_buf);
    io.bytes(&mut u.vm_page_buf);
    io.bytes(&mut u.bsd_copy_buf);
    io.bytes(&mut u.hello_buf);
    io.bytes(&mut u.osc_buf);
    let mut a = u.pending_audio.unwrap_or(AudioDoorbell { va: 0, samples: 0, fnv32: 0 });
    let mut has = u.pending_audio.is_some();
    io.bool(&mut has);
    io.u64(&mut a.va);
    io.u32(&mut a.samples);
    io.u32(&mut a.fnv32);
    u.pending_audio = if has { Some(a) } else { None };
    let mut s = u.pending_audio_start.unwrap_or(AudioStart { buf_va: 0, len_va: 0, total_samples: 0 });
    let mut has = u.pending_audio_start.is_some();
    io.bool(&mut has);
    io.u64(&mut s.buf_va);
    io.u64(&mut s.len_va);
    io.u32(&mut s.total_samples);
    u.pending_audio_start = if has { Some(s) } else { None };
}

fn machine_io<S: Pl011Sink>(
    io: &mut impl Io,
    cpu: &mut Cpu,
    bus: &mut VmAppleBus<CompressedSparseRam<'_>, S>,
    timer: &mut VirtualTimer,
    ex: &mut Extra,
) {
    cpu_io(io, cpu);
    uart_io(io, &mut bus.uart);
    each!(io, u32, bus.gic, gicd_ctlr, gicr_waker, gicr_igroupr0, gicr_isenabler0);
    each!(io, u64, bus, io_reads, io_writes);
    each!(io, u64, timer, scale_num, scale_den, offset);
    each!(io, u64, ex, insns, last_el0_ttbr0);
}

fn fnv64(b: &[u8]) -> u64 {
    let mut h = FNV64_INIT;
    for &x in b {
        h = (h ^ x as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

/// Save the machine between two instructions.  The machine itself is left as it was.
/// `out` must be erased beforehand (at most `0x1_0000 + 8 MiB`).
pub fn save<S: Pl011Sink>(
    cpu: &mut Cpu,
    bus: &mut VmAppleBus<CompressedSparseRam<'_>, S>,
    timer: &mut VirtualTimer,
    ex: Extra,
    out: &mut dyn SnapStore,
) -> Result<SnapStats, HibError> {
    let st = bus.ram.export_pages(out).map_err(|_| HibError::TooBig)?;
    let mut buf = [0u8; STATE_LEN];
    let mut ex2 = ex;
    let mut o = Out { b: &mut buf, n: 0 };
    machine_io(&mut o, cpu, bus, timer, &mut ex2);
    let state_hash = fnv64(&buf);
    out.write(STATE_OFF, &buf).map_err(|_| HibError::Store)?;

    let mut h = [0u8; 80];
    let words = [
        MAGIC,
        ex.image_id,
        state_hash,
        st.map_hash,
        st.ent_hash,
        ((st.data_end as u64) << 32) | st.entries as u64,
        ((st.flash_pages as u64) << 32) | st.zero_pages as u64,
        ex.insns,
        cpu.reg_checksum(),
    ];
    for (i, w) in words.iter().enumerate() {
        h[i * 8..i * 8 + 8].copy_from_slice(&w.to_le_bytes());
    }
    let sum = fnv64(&h[..72]);
    h[72..80].copy_from_slice(&sum.to_le_bytes());
    // Everything after the magic first, the magic last: a power cut leaves "Empty".
    out.write(8, &h[8..]).map_err(|_| HibError::Store)?;
    out.write(0, &h[..8]).map_err(|_| HibError::Store)?;
    Ok(st)
}

/// Continue a saved machine.  `cpu`, `bus` and `timer` must be freshly created.
pub fn wake<'a, S: Pl011Sink>(
    cpu: &mut Cpu,
    bus: &mut VmAppleBus<CompressedSparseRam<'a>, S>,
    timer: &mut VirtualTimer,
    image_id: u64,
    store: &'a mut dyn SnapStore,
) -> Result<(Extra, SnapStats), HibError> {
    let mut h = [0u8; 80];
    store.read(0, &mut h).map_err(|_| HibError::Store)?;
    let w = |i: usize| u64::from_le_bytes(h[i * 8..i * 8 + 8].try_into().unwrap());
    if w(0) != MAGIC {
        return Err(HibError::Empty);
    }
    if fnv64(&h[..72]) != w(9) {
        return Err(HibError::Damaged);
    }
    if w(1) != image_id {
        return Err(HibError::OtherKernel);
    }
    let st = SnapStats {
        entries: w(5) as u32,
        data_end: (w(5) >> 32) as u32,
        map_hash: w(3),
        ent_hash: w(4),
        zero_pages: w(6) as u32,
        flash_pages: (w(6) >> 32) as u32,
    };
    let mut buf = [0u8; STATE_LEN];
    store.read(STATE_OFF, &mut buf).map_err(|_| HibError::Store)?;
    if fnv64(&buf) != w(2) {
        return Err(HibError::Damaged);
    }
    let mut ex = Extra::default();
    let mut i = In { b: &buf, n: 0 };
    machine_io(&mut i, cpu, bus, timer, &mut ex);
    ex.image_id = image_id;
    if ex.insns != w(7) || cpu.reg_checksum() != w(8) {
        return Err(HibError::Damaged);
    }
    cpu.tlb.flush_all();
    bus.ram.attach_snap(store, &st).map_err(|_| HibError::Damaged)?;
    Ok((ex, st))
}
