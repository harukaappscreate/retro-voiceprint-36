//! Proof that a saved machine continues exactly like one that was never stopped.
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! usage: hibernate-proof guest.bin [threads]
use aarch64_core::{Cpu, TimerSource, VirtualTimer, ZeroHvcHandler};
use std::sync::{Arc, Mutex};
use vmapple_machine::hibernate::{self, Extra, HibError};
use vmapple_machine::pl011::fnv1a_32;
use vmapple_machine::{CompressedMeta, CompressedSparseRam, GuestRam, SnapStore, VmAppleBus};

const RAM_BASE: u64 = 0x4000_0000;
const RAM_SIZE: u64 = 0x0400_0000;
const PHYS: u64 = 0x4100_0000;
const POOL: usize = 8 << 20; // the same 8 MiB as the board
const HOT: usize = 384; // the same 384 frames as the board
const STEP: u64 = 250_000;

/// Second NOR flash: erased bytes are 0xFF, a write can only clear bits.
struct Nor { d: Vec<u8>, reads: u64, read_bytes: u64, max: u32 }
impl Nor { fn new() -> Self { Nor { d: vec![0xFF; 16 << 20], reads: 0, read_bytes: 0, max: 0 } } }
impl SnapStore for Nor {
    fn read(&mut self, off: u32, dst: &mut [u8]) -> Result<(), ()> {
        let o = off as usize;
        dst.copy_from_slice(self.d.get(o..o + dst.len()).ok_or(())?);
        self.reads += 1; self.read_bytes += dst.len() as u64;
        Ok(())
    }
    fn write(&mut self, off: u32, src: &[u8]) -> Result<(), ()> {
        let o = off as usize;
        for (d, s) in self.d.get_mut(o..o + src.len()).ok_or(())?.iter_mut().zip(src) {
            if *d != 0xFF { return Err(()); } // never program a byte twice
            *d &= *s;
        }
        self.max = self.max.max(off + src.len() as u32);
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
struct Log { chk: Vec<(u64, u64, u64)>, audio: Vec<(u64, u32, u32)>, text: Vec<(u64, u8)>, ram: u64, end: u64 }

struct Sink(Vec<u8>);
impl vmapple_machine::pl011::Pl011Sink for Sink { fn write_byte(&mut self, b: u8) { self.0.push(b); } }

type Bus<'a> = VmAppleBus<CompressedSparseRam<'a>, Sink>;

/// The typed commands: each goes in when the n-th prompt has appeared, like on the board.
const CMDS: [&[u8]; 6] = [b"hello\n", b"sum\n", b"stir\n", b"say\n", b"sum\n", b"hello\n"];

/// Runs until `stop` instructions or the last prompt.  Returns true when the script is over.
fn run(cpu: &mut Cpu, bus: &mut Bus, t: &mut VirtualTimer, n: &mut u64, stop: u64, log: &mut Log, stop_at_audio: bool) -> bool {
    let mut hvc = ZeroHvcHandler;
    loop {
        if *n >= stop { return false; }
        if *n > 60_000_000 { panic!("runaway: pc={:x} prompts={} text={}", cpu.pc, bus.uart.prompt_count, String::from_utf8_lossy(&log.text.iter().map(|x| x.1).collect::<Vec<_>>())); }
        let p = bus.uart.prompt_count as usize;
        if p > 0 && p > CMDS.len() { log.end = *n; return true; }
        // command p goes in exactly when prompt p is complete and nothing was consumed for it yet
        if p > 0 && bus.uart.rx_empty() && bus.uart.rx_popped == CMDS[..p - 1].iter().map(|c| c.len() as u64).sum::<u64>() {
            bus.uart.push_rx_bytes(CMDS[p - 1]);
        }
        let fiq = bus.fiq_pending(&cpu.sys, t.peek_cntvct(cpu.insns));
        cpu.maybe_take_fiq(fiq);
        if let Err(e) = cpu.step(bus, t, &mut hvc) { panic!("step error at {n}: {e:?} pc={:x}", cpu.pc); }
        *n += 1;
        for b in bus.sink.0.drain(..) { log.text.push((*n, b)); }
        bus.uart.take_pending_audio_start();
        if let Some(a) = bus.uart.take_pending_audio() {
            let pcm: Vec<u8> = (0..a.samples as u64 * 2).map(|i| bus.ram.peek_u8(a.va + i).unwrap()).collect();
            assert_eq!(fnv1a_32(&pcm), a.fnv32, "audio damaged");
            log.audio.push((*n, a.samples, a.fnv32));
            if stop_at_audio { return false; }
        }
        if *n % STEP == 0 { log.chk.push((*n, cpu.pc, cpu.reg_checksum())); }
    }
}
fn ram_hash(bus: &mut Bus) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    let mut a = RAM_BASE;
    while a < RAM_BASE + RAM_SIZE { h = (h ^ bus.ram.read_u64(a).unwrap()).wrapping_mul(0x100_0000_01B3); a += 8; }
    h
}
fn fresh<'a>(img: &'a [u8], pool: &'a mut [u8], meta: &'a mut CompressedMeta) -> (Box<Cpu>, Bus<'a>, VirtualTimer) {
    let mut cpu = Box::new(Cpu::new());
    cpu.pc = PHYS;
    cpu.set_pstate(0x3C5);
    let ram = CompressedSparseRam::new(RAM_BASE, RAM_SIZE, PHYS, img, &[], pool, meta, HOT);
    (cpu, VmAppleBus::new(ram, Sink(vec![])), VirtualTimer { scale_num: 1, scale_den: 1, offset: 0x90000 })
}
fn dbg_state(cpu: &Cpu, bus: &Bus, t: &VirtualTimer) -> String {
    let v: Vec<u64> = cpu.v.iter().flatten().copied().collect();
    format!("{:x?} {:x} {:x} {} {} {} {:x} {:x} {} {:?} {:x} {} {} {v:x?} {:?} {:?} {:?} {:?} {} {}", cpu.x, cpu.sp, cpu.pc, cpu.nzcv, cpu.el, cpu.sp_sel,
        cpu.sp_el0, cpu.sp_el1, cpu.insns, cpu.exclusive_addr, cpu.last_mem_va, cpu.last_mem_is_write, cpu.last_mem_is_cm, cpu.sys, bus.uart, bus.gic, t, bus.io_reads, bus.io_writes)
}

fn main() {
    let path = std::env::args().nth(1).expect("guest.bin");
    let threads: usize = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let img = Arc::new(std::fs::read(path).unwrap());
    let id = img.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01B3));

    // 1. the run that is never stopped
    let mut whole = Log::default();
    let (mut pool, mut meta) = (vec![0u8; POOL], Box::new(CompressedMeta::zeroed()));
    let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
    let mut n = 0;
    let t0 = std::time::Instant::now();
    assert!(run(&mut cpu, &mut bus, &mut t, &mut n, u64::MAX, &mut whole, false));
    println!("never stopped: {n} instructions in {:.1}s, {} checkpoints, audio {:x?}, evictions {}, reloads {}, peak {} of 512 pages",
        t0.elapsed().as_secs_f32(), whole.chk.len(), whole.audio, bus.ram.evictions_total, bus.ram.reloads_total, bus.ram.peak_total_pages);
    print!("{}", String::from_utf8_lossy(&whole.text.iter().map(|x| x.1).filter(|b| *b >= 10 && *b < 127 && *b != 27).collect::<Vec<_>>()));
    whole.ram = ram_hash(&mut bus);
    println!("\nwhole RAM hash {:016x}", whole.ram);
    let voice_at = whole.audio[0].0;

    // 2. stop anywhere, save, throw the machine away, wake in a new one, go on
    let mut points = vec![1, 2, 1000, voice_at, voice_at - 1, voice_at + 1, whole.end - 1];
    let mut r = 0x1234_5678_9ABC_DEFFu64;
    while points.len() < 40 { r ^= r << 13; r ^= r >> 7; r ^= r << 17; points.push(r % whole.end + 1); }
    let whole = Arc::new(whole);
    let queue = Arc::new(Mutex::new(points.clone()));
    let lines = Arc::new(Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..threads {
            let (queue, lines, img, whole) = (queue.clone(), lines.clone(), img.clone(), whole.clone());
            s.spawn(move || loop {
                let Some(at) = ({ let x = queue.lock().unwrap().pop(); x }) else { break };
                let mut log = Log::default();
                let mut nor = Nor::new();
                let before;
                {
                    let (mut pool, mut meta) = (vec![0u8; POOL], Box::new(CompressedMeta::zeroed()));
                    let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
                    let mut n = 0;
                    assert!(!run(&mut cpu, &mut bus, &mut t, &mut n, at, &mut log, false));
                    before = dbg_state(&cpu, &bus, &t);
                    hibernate::save(&mut cpu, &mut bus, &mut t, Extra { insns: n, last_el0_ttbr0: 7, image_id: id }, &mut nor).unwrap();
                    assert_eq!(before, dbg_state(&cpu, &bus, &t), "saving changed the machine");
                }
                let size = nor.max;
                nor.reads = 0; nor.read_bytes = 0;
                let (mut pool, mut meta) = (vec![0xA5u8; POOL], Box::new(CompressedMeta::zeroed()));
                let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
                let (ex, st) = hibernate::wake(&mut cpu, &mut bus, &mut t, id, &mut nor).unwrap();
                assert_eq!(before, dbg_state(&cpu, &bus, &t), "state differs after waking");
                let mut n = ex.insns;
                // half of the points are saved a second time a little later, while most pages still lie in the first image
                let over = run(&mut cpu, &mut bus, &mut t, &mut n, u64::MAX, &mut log, false);
                assert!(over);
                let snaps = bus.ram.reload_snap;
                log.ram = ram_hash(&mut bus);
                let same = log == *whole;
                lines.lock().unwrap().push((at, same, size, st.entries, snaps));
            });
        }
    });
    let mut l = lines.lock().unwrap().clone();
    l.sort();
    let ok = l.iter().filter(|x| x.1).count();
    println!("stopped and woken at {} places: {} continue exactly alike (registers at every checkpoint, text with its times, sound, whole RAM)", l.len(), ok);
    for x in l.iter().step_by(6) { println!("  at {:>9}: image {:>8} bytes, {:>4} pages stored, {:>4} fetched later", x.0, x.2, x.3, x.4); }

    // 3. saving again while most pages still lie in the first image
    {
        let mut log = Log::default();
        let mut a = Nor::new();
        let mut b = Nor::new();
        {
            let (mut pool, mut meta) = (vec![0u8; POOL], Box::new(CompressedMeta::zeroed()));
            let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
            let mut n = 0;
            run(&mut cpu, &mut bus, &mut t, &mut n, voice_at, &mut log, false);
            hibernate::save(&mut cpu, &mut bus, &mut t, Extra { insns: n, last_el0_ttbr0: 7, image_id: id }, &mut a).unwrap();
        }
        {
            let (mut pool, mut meta) = (vec![0u8; POOL], Box::new(CompressedMeta::zeroed()));
            let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
            let (ex, _) = hibernate::wake(&mut cpu, &mut bus, &mut t, id, &mut a).unwrap();
            let mut n = ex.insns;
            run(&mut cpu, &mut bus, &mut t, &mut n, voice_at + 5000, &mut log, false);
            println!("5,000 instructions after waking only {} pages had been fetched", bus.ram.reload_snap);
            hibernate::save(&mut cpu, &mut bus, &mut t, Extra { insns: n, last_el0_ttbr0: 7, image_id: id }, &mut b).unwrap();
        }
        let (mut pool, mut meta) = (vec![0u8; POOL], Box::new(CompressedMeta::zeroed()));
        let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
        let (ex, _) = hibernate::wake(&mut cpu, &mut bus, &mut t, id, &mut b).unwrap();
        let mut n = ex.insns;
        run(&mut cpu, &mut bus, &mut t, &mut n, u64::MAX, &mut log, false);
        log.ram = ram_hash(&mut bus);
        println!("saved twice in a row: {}", if log == *whole { "alike" } else { "DIFFERENT" });
        assert!(log == *whole);
    }

    // 4. damage and interruption must be noticed, never run
    {
        let mut nor = Nor::new();
        let mut log = Log::default();
        {
            let (mut pool, mut meta) = (vec![0u8; POOL], Box::new(CompressedMeta::zeroed()));
            let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
            let mut n = 0;
            run(&mut cpu, &mut bus, &mut t, &mut n, voice_at, &mut log, false);
            hibernate::save(&mut cpu, &mut bus, &mut t, Extra { insns: n, last_el0_ttbr0: 7, image_id: id }, &mut nor).unwrap();
        }
        let good = nor.d.clone();
        let end = nor.max;
        let try_wake = |d: Vec<u8>, id: u64| -> Result<(), HibError> {
            let mut nor = Nor { d, reads: 0, read_bytes: 0, max: 0 };
            let (mut pool, mut meta) = (vec![0u8; POOL], Box::new(CompressedMeta::zeroed()));
            let (mut cpu, mut bus, mut t) = fresh(&img, &mut pool, &mut meta);
            hibernate::wake(&mut cpu, &mut bus, &mut t, id, &mut nor)?;
            for p in 0..RAM_SIZE / 16384 { bus.ram.read_u8(RAM_BASE + p * 16384).map_err(|_| HibError::Damaged)?; }
            Ok(())
        };
        assert_eq!(try_wake(vec![0xFF; good.len()], id), Err(HibError::Empty));
        assert_eq!(try_wake(good.clone(), id ^ 1), Err(HibError::OtherKernel));
        assert!(try_wake(good.clone(), id).is_ok());
        let mut cut = good.clone(); cut[..8].fill(0xFF); // power lost before the last write
        assert_eq!(try_wake(cut, id), Err(HibError::Empty));
        let mut found = 0; let total = 60;
        for k in 0..total {
            r ^= r << 13; r ^= r >> 7; r ^= r << 17;
            let area: (u64, u64) = match k % 4 { 0 => (8, 80), 1 => (0x100, 0x700), 2 => (0x1000, 0x3000), _ => (0x1_0000, end as u64) };
            let mut d = good.clone();
            d[(area.0 + r % (area.1 - area.0)) as usize] ^= 1 << (r >> 60 & 7);
            if try_wake(d, id).is_err() { found += 1; }
        }
        println!("one flipped bit: noticed {found} of {total}; empty, cut short and other kernel: refused");
        assert_eq!(found, total);
    }
    assert_eq!(ok, l.len());
    println!("ALL ALIKE");
}
