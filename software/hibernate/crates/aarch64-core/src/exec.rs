//! Independently written AArch64 EL1 instruction decoder and executor (`#![no_std]`).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

use crate::memory::{Bus, MemFault};
use crate::mmu::{at_s1, current_asid, effective_va, walk_s1, AccessType, Tlb};
use crate::simd;
use crate::sysreg::{sys_id_from_insn, SysRegs, TimerSource};

/// Step outcome returned by [`Cpu::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepError {
    Memory(MemFault),
    Undefined { pc: u64, insn: u32 },
    UnsupportedSys { pc: u64, insn: u32 },
}

/// Optional HVC callback (default returns `x0 = 0`, matching our VMAPPLE EL2 shim).
pub trait HvcHandler {
    fn handle_hvc(&mut self, imm16: u16, x: &mut [u64; 31]) {
        let _ = imm16;
        x[0] = 0;
    }
}

/// Default HVC handler matching `tools/qemu_boot_stub.S` (`x0 = 0`).
pub struct ZeroHvcHandler;
impl HvcHandler for ZeroHvcHandler {}

/// AArch64 CPU state (hot fields placed first for 32-bit Xtensa load/store offsets).
#[repr(C)]
pub struct Cpu {
    pub x: [u64; 31],
    pub sp: u64,
    pub pc: u64,
    pub nzcv: u32, // bits [31:28] = N, Z, C, V
    pub el: u8,    // CurrentEL: 0 or 1
    pub sp_sel: u8,
    pub sp_el0: u64,
    pub sp_el1: u64,
    pub insns: u64,
    pub exclusive_addr: Option<u64>,
    pub last_mem_va: u64,
    pub last_mem_is_write: bool,
    pub last_mem_is_cm: bool,
    pub v: [[u64; 2]; 32],
    pub sys: SysRegs,
    pub tlb: Tlb,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            x: [0; 31],
            sp: 0,
            pc: 0,
            nzcv: 0,
            el: 1,
            sp_sel: 1,
            sp_el0: 0,
            sp_el1: 0,
            insns: 0,
            exclusive_addr: None,
            last_mem_va: 0,
            last_mem_is_write: false,
            last_mem_is_cm: false,
            v: [[0; 2]; 32],
            sys: SysRegs::default(),
            tlb: Tlb::new(),
        }
    }

    #[inline]
    pub fn pstate(&self) -> u32 {
        (self.nzcv & 0xF000_0000)
            | (self.sys.dit as u32 & (1 << 24))
            | (self.sys.uao as u32 & (1 << 23))
            | (self.sys.pan as u32 & (1 << 22))
            | (self.sys.allint as u32 & (1 << 13))
            | (self.sys.ssbs as u32 & (1 << 12))
            | (self.sys.daif as u32 & 0x3C0)
            | ((self.el as u32 & 3) << 2)
            | (if self.el == 0 { 0 } else { self.sp_sel as u32 & 1 })
    }

    #[inline]
    pub fn set_pstate(&mut self, pstate: u32) {
        self.nzcv = pstate & 0xF000_0000;
        self.sys.dit = (pstate & (1 << 24)) as u64;
        self.sys.uao = (pstate & (1 << 23)) as u64;
        self.sys.pan = (pstate & (1 << 22)) as u64;
        self.sys.allint = (pstate & (1 << 13)) as u64;
        self.sys.ssbs = (pstate & (1 << 12)) as u64;
        self.sys.daif = (pstate & 0x3C0) as u64;
        self.el = ((pstate >> 2) & 3) as u8;
        self.sp_sel = if self.el == 0 { 0 } else { (pstate & 1) as u8 };
    }

    /// Enter an EL1 exception vector (shared by FIQ, IRQ, SVC, and sync aborts).
    #[inline]
    pub fn enter_el1_exception(&mut self, vector_offset: u64, elr: u64, esr: Option<u64>, far: Option<u64>) {
        self.sys.elr_el1 = elr;
        self.sys.spsr_el1 = self.pstate() as u64;
        if let Some(e) = esr {
            self.sys.esr_el1 = e;
        }
        if let Some(f) = far {
            self.sys.far_el1 = f;
        }
        self.nzcv = 0; // Matches QEMU AArch64 TakeException (original flags preserved in SPSR_EL1)
        self.sys.uao = 0;
        self.sys.dit = 0;
        self.sys.daif = 0x3C0;
        if (self.sys.sctlr_el1 & (1 << 23)) == 0 {
            self.sys.pan = 1 << 22;
        }
        if ((self.sys.id_aa64pfr1_el1 >> 36) & 0xF) != 0 {
            self.sys.allint = if (self.sys.sctlr_el1 & (1 << 62)) == 0 {
                1 << 13 // FEAT_NMI: ALLINT = ~SCTLR_EL1.SPINTMASK (bit 62) on EL1 entry
            } else {
                0
            };
        }
        self.sys.ssbs = ((self.sys.sctlr_el1 >> 44) & 1) << 12; // DSSBS -> PSTATE.SSBS
        self.el = 1;
        self.set_sp_sel(1);
        self.exclusive_addr = None;
        self.pc = self.sys.vbar_el1.wrapping_add(vector_offset);
    }

    #[inline]
    pub fn take_fiq(&mut self) {
        let offset = if self.el == 0 {
            0x500
        } else if self.sp_sel == 0 {
            0x100
        } else {
            0x300
        };
        self.enter_el1_exception(offset, self.pc, None, None);
    }

    #[inline]
    pub fn maybe_take_fiq(&mut self, fiq_line: bool) -> bool {
        if fiq_line && (self.el == 0 || (self.sys.daif & (1 << 6)) == 0) {
            self.take_fiq();
            true
        } else {
            false
        }
    }

    /// Trap an illegal/privileged instruction executed at EL0 as EC=0x00, IL=1.
    #[inline]
    fn take_el0_undef(&mut self, pc: u64, next_pc: &mut u64) {
        self.enter_el1_exception(0x400, pc, Some(1u64 << 25), None);
        *next_pc = self.pc;
    }

    #[inline]
    fn el0_sysreg_allowed(id: u32, is_write: bool, sctlr_el1: u64) -> bool {
        // op0=3 (0b11), op1=3 (0b011) -> top 5 bits = 0b11_011 = 0xD800..0xE000.
        if (id & 0xF800) != 0xD800 {
            return false;
        }
        match id {
            // R/W at EL0: NZCV, DIT, SSBS, FPCR, FPSR, TPIDR_EL0
            0xDA10 | 0xDA15 | 0xDA16 | 0xDA20 | 0xDA21 | 0xDE82 => true,
            // Read-only at EL0: CTR_EL0 (gated by SCTLR_EL1.UCT bit 15),
            // DCZID_EL0, TPIDRRO_EL0, CNTFRQ_EL0, CNTPCT_EL0, CNTVCT_EL0, CNTVCTSS_EL0
            0xD801 => !is_write && (sctlr_el1 & (1 << 15)) != 0,
            0xD807 | 0xDE83 | 0xDF00 | 0xDF01 | 0xDF02 | 0xDF06 => !is_write,
            _ => false,
        }
    }

    /// Take a synchronous Instruction or Data Abort to EL1.
    #[inline]
    pub fn take_sync_abort(
        &mut self,
        is_iabt: bool,
        is_write: bool,
        is_cm: bool,
        fault_va: u64,
        fsc: u8,
    ) {
        let from_el0 = self.el == 0;
        let vec_off = if from_el0 {
            0x400
        } else if self.sp_sel == 0 {
            0x000
        } else {
            0x200
        };
        let ec: u64 = if is_iabt {
            if from_el0 { 0x20 } else { 0x21 }
        } else if from_el0 {
            0x24
        } else {
            0x25
        };
        let mut iss = fsc as u64;
        if !is_iabt {
            if is_cm {
                iss |= 1 << 8;
            }
            if is_write {
                iss |= 1 << 6;
            }
        }
        let esr = (ec << 26) | (1 << 25) | iss;
        self.enter_el1_exception(vec_off, self.pc, Some(esr), Some(fault_va));
    }

    #[inline]
    pub fn set_sp_sel(&mut self, sel: u8) {
        let new_sel = sel & 1;
        if self.sp_sel != new_sel {
            if self.sp_sel == 0 {
                self.sp_el0 = self.sp;
                self.sp = self.sp_el1;
            } else {
                self.sp_el1 = self.sp;
                self.sp = self.sp_el0;
            }
            self.sp_sel = new_sel;
        }
    }

    #[inline]
    fn get_x(&self, r: u32) -> u64 {
        if r == 31 { 0 } else { self.x[r as usize] }
    }

    #[inline]
    fn set_x(&mut self, r: u32, val: u64) {
        if r != 31 {
            self.x[r as usize] = val;
        }
    }

    #[inline]
    fn get_x_or_sp(&self, r: u32) -> u64 {
        if r == 31 { self.sp } else { self.x[r as usize] }
    }

    #[inline]
    fn set_x_or_sp(&mut self, r: u32, val: u64) {
        if r == 31 {
            self.sp = val;
        } else {
            self.x[r as usize] = val;
        }
    }

    #[inline]
    fn set_w(&mut self, r: u32, val: u32) {
        if r != 31 {
            self.x[r as usize] = val as u64;
        }
    }

    #[inline]
    fn get_reg(&self, r: u32, is64: bool) -> u64 {
        let v = self.get_x(r);
        if is64 { v } else { v as u32 as u64 }
    }

    #[inline]
    fn set_reg(&mut self, r: u32, val: u64, is64: bool) {
        if r != 31 {
            self.x[r as usize] = if is64 { val } else { val as u32 as u64 };
        }
    }

    #[inline]
    pub fn translate<B: Bus>(&mut self, bus: &mut B, va: u64) -> Result<u64, MemFault> {
        self.translate_ex(bus, va, AccessType::Read, self.el == 0)
    }

    #[inline]
    pub fn translate_ex<B: Bus>(
        &mut self,
        bus: &mut B,
        va: u64,
        access: AccessType,
        is_el0: bool,
    ) -> Result<u64, MemFault> {
        if (self.sys.sctlr_el1 & 1) == 0 {
            return Ok(va);
        }
        let pan_active = self.el == 1 && !is_el0 && self.sys.pan != 0;
        let asid = current_asid(&self.sys);
        let eff_va = effective_va(&self.sys, va, access);
        if let Some(pa) = self.tlb.lookup(eff_va, asid, access, is_el0, pan_active) {
            return Ok(pa);
        }
        let res = walk_s1(bus, &self.sys, va, access, is_el0, pan_active)?;
        self.tlb.insert(eff_va, res.pa, res.page_shift, res.attr_idx, res.sh, res.perms, res.asid);
        Ok(res.pa)
    }

    /// Deterministic 64-bit FNV-1a checksum over all architectural registers:
    /// PC, SP, PSTATE, X0..X30, and V0..V31 (128-bit each).
    pub fn reg_checksum(&self) -> u64 {
        const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
        let mut h = FNV_OFFSET;
        let mut mix = |v: u64| {
            for b in v.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(FNV_PRIME);
            }
        };
        mix(self.pc);
        mix(self.sp);
        mix(self.pstate() as u64);
        for &r in &self.x {
            mix(r);
        }
        for &[lo, hi] in &self.v {
            mix(lo);
            mix(hi);
        }
        h
    }

    #[inline]
    fn read_mem_ex<B: Bus>(
        &mut self,
        bus: &mut B,
        va: u64,
        size: u32,
        unpriv: bool,
    ) -> Result<u64, MemFault> {
        let is_el0 = self.el == 0 || unpriv;
        self.last_mem_va = va;
        self.last_mem_is_write = false;
        self.last_mem_is_cm = false;
        let end_va = va.wrapping_add(size.saturating_sub(1) as u64);
        if ((va ^ end_va) & !0xFFF) == 0 {
            let pa = self.translate_ex(bus, va, AccessType::Read, is_el0)?;
            return match size {
                1 => Ok(bus.read_u8(pa)? as u64),
                2 => Ok(bus.read_u16(pa)? as u64),
                4 => Ok(bus.read_u32(pa)? as u64),
                8 => bus.read_u64(pa),
                _ => Err(MemFault::BusError { pa }),
            };
        }
        // Cross-page load: translate both pages before reading so faults report exact VA.
        let mut pas = [0u64; 8];
        for i in 0..size as usize {
            let bva = va.wrapping_add(i as u64);
            self.last_mem_va = bva;
            pas[i] = self.translate_ex(bus, bva, AccessType::Read, is_el0)?;
        }
        let mut buf = [0u8; 8];
        for i in 0..size as usize {
            buf[i] = bus.read_u8(pas[i])?;
        }
        Ok(u64::from_le_bytes(buf))
    }

    #[inline]
    fn read_mem<B: Bus>(&mut self, bus: &mut B, va: u64, size: u32) -> Result<u64, MemFault> {
        self.read_mem_ex(bus, va, size, false)
    }

    #[inline]
    fn write_mem_ex<B: Bus>(
        &mut self,
        bus: &mut B,
        va: u64,
        size: u32,
        val: u64,
        unpriv: bool,
    ) -> Result<(), MemFault> {
        let is_el0 = self.el == 0 || unpriv;
        self.last_mem_va = va;
        self.last_mem_is_write = true;
        self.last_mem_is_cm = false;
        let end_va = va.wrapping_add(size.saturating_sub(1) as u64);
        if ((va ^ end_va) & !0xFFF) == 0 {
            let pa = self.translate_ex(bus, va, AccessType::Write, is_el0)?;
            return match size {
                1 => bus.write_u8(pa, val as u8),
                2 => bus.write_u16(pa, val as u16),
                4 => bus.write_u32(pa, val as u32),
                8 => bus.write_u64(pa, val),
                _ => Err(MemFault::BusError { pa }),
            };
        }
        // Cross-page store: translate EVERY byte before mutating memory so aborts never tear.
        let mut pas = [0u64; 8];
        for i in 0..size as usize {
            let bva = va.wrapping_add(i as u64);
            self.last_mem_va = bva;
            pas[i] = self.translate_ex(bus, bva, AccessType::Write, is_el0)?;
        }
        let bytes = val.to_le_bytes();
        for i in 0..size as usize {
            bus.write_u8(pas[i], bytes[i])?;
        }
        Ok(())
    }

    #[inline]
    fn write_mem<B: Bus>(&mut self, bus: &mut B, va: u64, size: u32, val: u64) -> Result<(), MemFault> {
        self.write_mem_ex(bus, va, size, val, false)
    }

    #[inline]
    fn precheck_write_range<B: Bus>(&mut self, bus: &mut B, va: u64, size: u32) -> Result<(), MemFault> {
        if size == 0 {
            return Ok(());
        }
        self.last_mem_is_write = true;
        self.last_mem_is_cm = false;
        let is_el0 = self.el == 0;
        let end_va = va.wrapping_add((size - 1) as u64);
        self.last_mem_va = va;
        let _ = self.translate_ex(bus, va, AccessType::Write, is_el0)?;
        if ((va ^ end_va) & !0xFFF) != 0 {
            let mut cur = (va & !0xFFF).wrapping_add(0x1000);
            loop {
                let target = if cur <= end_va { cur } else { end_va };
                self.last_mem_va = target;
                let _ = self.translate_ex(bus, target, AccessType::Write, is_el0)?;
                if target == end_va {
                    break;
                }
                cur = cur.wrapping_add(0x1000);
            }
        }
        Ok(())
    }

    #[inline]
    fn read_v<B: Bus>(&mut self, bus: &mut B, va: u64, size: u32) -> Result<[u64; 2], MemFault> {
        match size {
            1 => Ok([self.read_mem(bus, va, 1)?, 0]),
            2 => Ok([self.read_mem(bus, va, 2)?, 0]),
            4 => Ok([self.read_mem(bus, va, 4)?, 0]),
            8 => Ok([self.read_mem(bus, va, 8)?, 0]),
            16 => {
                let lo = self.read_mem(bus, va, 8)?;
                let hi = self.read_mem(bus, va.wrapping_add(8), 8)?;
                Ok([lo, hi])
            }
            _ => Err(MemFault::BusError { pa: va }),
        }
    }

    #[inline]
    fn write_v<B: Bus>(&mut self, bus: &mut B, va: u64, size: u32, val: [u64; 2]) -> Result<(), MemFault> {
        match size {
            1 => self.write_mem(bus, va, 1, val[0]),
            2 => self.write_mem(bus, va, 2, val[0]),
            4 => self.write_mem(bus, va, 4, val[0]),
            8 => self.write_mem(bus, va, 8, val[0]),
            16 => {
                self.precheck_write_range(bus, va, 16)?;
                self.write_mem(bus, va, 8, val[0])?;
                self.write_mem(bus, va.wrapping_add(8), 8, val[1])
            }
            _ => Err(MemFault::BusError { pa: va }),
        }
    }

    /// Execute one AArch64 instruction at `self.pc`.
    pub fn step<B: Bus, T: TimerSource, H: HvcHandler>(
        &mut self,
        bus: &mut B,
        timer: &mut T,
        hvc: &mut H,
    ) -> Result<u32, StepError> {
        let pc = self.pc;
        let pa = match self.translate_ex(bus, pc, AccessType::Fetch, self.el == 0) {
            Ok(p) => p,
            Err(fault) => {
                if let Some(fsc) = fault.fsc() {
                    self.take_sync_abort(true, false, false, fault.fault_va().unwrap_or(pc), fsc);
                    self.insns = self.insns.wrapping_add(1);
                    return Ok(0);
                }
                return Err(StepError::Memory(fault));
            }
        };
        let insn = bus.fetch_u32(pa).map_err(StepError::Memory)?;
        self.step_with_opcode(insn, bus, timer, hvc)?;
        Ok(insn)
    }

    /// Execute a fetched opcode at `self.pc` (also used by lockstep verifier).
    pub fn step_with_opcode<B: Bus, T: TimerSource, H: HvcHandler>(
        &mut self,
        insn: u32,
        bus: &mut B,
        timer: &mut T,
        hvc: &mut H,
    ) -> Result<(), StepError> {
        let pc = self.pc;
        let mut next_pc = pc.wrapping_add(4);

        // Top-level ARMv8 A64 decode using op0 = bits[28:25].
        let op0 = (insn >> 25) & 0xF;
        let res = match op0 {
            // Data Processing -- Immediate (100x)
            0b1000 | 0b1001 => self.exec_dp_imm(insn, pc),
            // Branches, Exception Generating and System instructions (101x)
            0b1010 | 0b1011 => self.exec_branch_sys(insn, pc, &mut next_pc, bus, timer, hvc),
            // Loads and Stores (x1x0)
            0b0100 | 0b0110 | 0b1100 | 0b1110 => self.exec_ldst(insn, pc, bus),
            // Data Processing -- Register (x101)
            0b0101 | 0b1101 => self.exec_dp_reg(insn),
            // Data Processing -- Scalar FP and AdvSIMD (x111)
            0b0111 | 0b1111 => self.exec_simd_fp(insn),
            _ => Err(StepError::Undefined { pc, insn }),
        };

        if let Err(err) = res {
            if let StepError::Memory(fault) = err {
                if let Some(fsc) = fault.fsc() {
                    let fva = fault.fault_va().unwrap_or(self.last_mem_va);
                    self.take_sync_abort(false, self.last_mem_is_write, self.last_mem_is_cm, fva, fsc);
                    self.insns = self.insns.wrapping_add(1);
                    return Ok(());
                }
            }
            return Err(err);
        }
        self.pc = next_pc;
        self.insns = self.insns.wrapping_add(1);
        Ok(())
    }

    // ---- Data Processing Immediate ----
    fn exec_dp_imm(&mut self, insn: u32, pc: u64) -> Result<(), StepError> {
        let op0 = (insn >> 23) & 7;
        let rd = insn & 0x1F;
        let rn = (insn >> 5) & 0x1F;
        let sf = (insn >> 31) & 1 != 0;

        match op0 {
            // PC-rel addressing (ADR / ADRP)
            0b000 | 0b001 => {
                let is_adrp = (insn >> 31) & 1 != 0;
                let immlo = ((insn >> 29) & 3) as u64;
                let immhi = ((insn >> 5) & 0x7FFFF) as u64;
                let raw = (immhi << 2) | immlo;
                let imm = sign_extend(raw, 21);
                let res = if is_adrp {
                    (pc & !0xFFF).wrapping_add(imm << 12)
                } else {
                    pc.wrapping_add(imm)
                };
                self.set_x(rd, res);
                Ok(())
            }
            // Add/subtract (immediate)
            0b010 | 0b011 => {
                let sub = (insn >> 30) & 1 != 0;
                let set_flags = (insn >> 29) & 1 != 0;
                let sh = (insn >> 22) & 1;
                let imm12 = ((insn >> 10) & 0xFFF) as u64;
                let imm = if sh == 1 { imm12 << 12 } else { imm12 };
                let a = if rn == 31 { self.sp } else { self.x[rn as usize] };
                let (res, flags) = if sub {
                    add_with_carry(a, !imm, true, sf)
                } else {
                    add_with_carry(a, imm, false, sf)
                };
                if set_flags {
                    self.nzcv = flags;
                    self.set_reg(rd, res, sf);
                } else {
                    let masked = if sf { res } else { res as u32 as u64 };
                    self.set_x_or_sp(rd, masked);
                }
                Ok(())
            }
            // Logical (immediate)
            0b100 => {
                let opc = (insn >> 29) & 3;
                let n = (insn >> 22) & 1;
                let immr = (insn >> 16) & 0x3F;
                let imms = (insn >> 10) & 0x3F;
                let reg_size = if sf { 64 } else { 32 };
                let (imm, _) = decode_bit_masks(n, imms, immr, true, reg_size)
                    .ok_or(StepError::Undefined { pc, insn })?;
                let a = self.get_reg(rn, sf);
                let res = match opc {
                    0b00 => a & imm, // AND
                    0b01 => a | imm, // ORR
                    0b10 => a ^ imm, // EOR
                    0b11 => a & imm, // ANDS
                    _ => unreachable!(),
                };
                let masked = if sf { res } else { res as u32 as u64 };
                if opc == 0b11 {
                    self.nzcv = logic_flags(masked, sf);
                    self.set_reg(rd, masked, sf);
                } else {
                    self.set_x_or_sp(rd, masked);
                }
                Ok(())
            }
            // Move wide (immediate)
            0b101 => {
                let opc = (insn >> 29) & 3;
                let hw = ((insn >> 21) & 3) * 16;
                let imm16 = ((insn >> 5) & 0xFFFF) as u64;
                if !sf && hw >= 32 {
                    return Err(StepError::Undefined { pc, insn });
                }
                let res = match opc {
                    0b00 => !(imm16 << hw), // MOVN
                    0b10 => imm16 << hw,    // MOVZ
                    0b11 => {
                        let old = self.get_reg(rd, sf);
                        (old & !(0xFFFFu64 << hw)) | (imm16 << hw) // MOVK
                    }
                    _ => return Err(StepError::Undefined { pc, insn }),
                };
                self.set_reg(rd, res, sf);
                Ok(())
            }
            // Bitfield (SBFM / BFM / UBFM)
            0b110 => {
                let opc = (insn >> 29) & 3;
                let n = (insn >> 22) & 1;
                let immr = (insn >> 16) & 0x3F;
                let imms = (insn >> 10) & 0x3F;
                let reg_size = if sf { 64 } else { 32 };
                let (wmask, tmask) = decode_bit_masks(n, imms, immr, false, reg_size)
                    .ok_or(StepError::Undefined { pc, insn })?;
                let src = self.get_reg(rn, sf);
                let dst = if opc == 0b01 { self.get_reg(rd, sf) } else { 0 };
                let bot = (dst & !wmask) | (ror(src, immr, reg_size) & wmask);
                let res = match opc {
                    0b00 => {
                        // SBFM
                        let sign_bit = (src >> imms) & 1;
                        let top = if sign_bit != 0 { !0u64 } else { 0 };
                        (bot & tmask) | (top & !tmask)
                    }
                    0b01 => (dst & !tmask) | (bot & tmask), // BFM
                    0b10 => bot & tmask, // UBFM
                    _ => return Err(StepError::Undefined { pc, insn }),
                };
                self.set_reg(rd, res, sf);
                Ok(())
            }
            // Extract (EXTR)
            0b111 => {
                let rm = (insn >> 16) & 0x1F;
                let imms = (insn >> 10) & 0x3F;
                let reg_size = if sf { 64 } else { 32 };
                if imms >= reg_size {
                    return Err(StepError::Undefined { pc, insn });
                }
                let hi = self.get_reg(rn, sf);
                let lo = self.get_reg(rm, sf);
                let res = if imms == 0 {
                    lo
                } else if sf {
                    (lo >> imms) | (hi << (64 - imms))
                } else {
                    (((lo as u32) >> imms) | ((hi as u32) << (32 - imms))) as u64
                };
                self.set_reg(rd, res, sf);
                Ok(())
            }
            _ => Err(StepError::Undefined { pc, insn }),
        }
    }

    // ---- Branches, Exceptions, System ----
    fn exec_branch_sys<B: Bus, T: TimerSource, H: HvcHandler>(
        &mut self,
        insn: u32,
        pc: u64,
        next_pc: &mut u64,
        bus: &mut B,
        timer: &mut T,
        hvc: &mut H,
    ) -> Result<(), StepError> {
        // Conditional branch (B.cond)
        if (insn & 0xFF00_0010) == 0x5400_0000 {
            let cond = insn & 0xF;
            if cond_holds(self.nzcv, cond) {
                let imm19 = ((insn >> 5) & 0x7FFFF) as u64;
                *next_pc = pc.wrapping_add(sign_extend(imm19, 19) << 2);
            }
            return Ok(());
        }
        // Unconditional branch imm (B / BL)
        if (insn & 0x7C00_0000) == 0x1400_0000 {
            let is_bl = (insn >> 31) & 1 != 0;
            let imm26 = (insn & 0x03FF_FFFF) as u64;
            if is_bl {
                self.x[30] = pc.wrapping_add(4);
            }
            *next_pc = pc.wrapping_add(sign_extend(imm26, 26) << 2);
            return Ok(());
        }
        // Compare and branch (CBZ / CBNZ)
        if (insn & 0x7E00_0000) == 0x3400_0000 {
            let sf = (insn >> 31) & 1 != 0;
            let nz = (insn >> 24) & 1 != 0;
            let rt = insn & 0x1F;
            let val = self.get_reg(rt, sf);
            if (val != 0) == nz {
                let imm19 = ((insn >> 5) & 0x7FFFF) as u64;
                *next_pc = pc.wrapping_add(sign_extend(imm19, 19) << 2);
            }
            return Ok(());
        }
        // Test and branch (TBZ / TBNZ)
        if (insn & 0x7E00_0000) == 0x3600_0000 {
            let b5 = (insn >> 31) & 1;
            let nz = (insn >> 24) & 1 != 0;
            let b40 = (insn >> 19) & 0x1F;
            let bit = (b5 << 5) | b40;
            let rt = insn & 0x1F;
            let val = self.get_x(rt);
            if (((val >> bit) & 1) != 0) == nz {
                let imm14 = ((insn >> 5) & 0x3FFF) as u64;
                *next_pc = pc.wrapping_add(sign_extend(imm14, 14) << 2);
            }
            return Ok(());
        }
        // ERET / ERETAA / ERETAB (must precede BR/BLR/RET check)
        if insn == 0xD69F_03E0 || (insn & 0xFFFF_FBFF) == 0xD69F_0BFF {
            if self.el == 0 {
                self.take_el0_undef(pc, next_pc);
                return Ok(());
            }
            let target = self.sys.elr_el1;
            let spsr = self.sys.spsr_el1 as u32;
            let target_el = ((spsr >> 2) & 3) as u8;
            self.nzcv = spsr & 0xF000_0000;
            self.sys.dit = (spsr & (1 << 24)) as u64;
            self.sys.uao = (spsr & (1 << 23)) as u64;
            self.sys.pan = (spsr & (1 << 22)) as u64;
            self.sys.allint = (spsr & (1 << 13)) as u64;
            self.sys.ssbs = (spsr & (1 << 12)) as u64;
            self.sys.daif = (spsr & 0x3C0) as u64;
            self.set_sp_sel(if target_el == 0 { 0 } else { (spsr & 1) as u8 });
            self.el = target_el;
            self.exclusive_addr = None;
            *next_pc = target;
            return Ok(());
        }
        // Unconditional branch register (BR / BLR / RET)
        if (insn & 0xFE1F_FC1F) == 0xD61F_0000 {
            let opc = (insn >> 21) & 3;
            let rn = (insn >> 5) & 0x1F;
            let target = self.get_x(rn);
            if opc == 1 {
                self.x[30] = pc.wrapping_add(4);
            }
            *next_pc = target;
            return Ok(());
        }
        // SVC #imm16
        if (insn & 0xFFE0_001F) == 0xD400_0001 {
            let imm16 = ((insn >> 5) & 0xFFFF) as u64;
            let esr = (0x15u64 << 26) | (1u64 << 25) | imm16;
            let vec_off = if self.el == 0 {
                0x400
            } else if self.sp_sel == 0 {
                0x000
            } else {
                0x200
            };
            self.enter_el1_exception(vec_off, pc.wrapping_add(4), Some(esr), None);
            *next_pc = self.pc;
            return Ok(());
        }
        // HVC #imm16
        if (insn & 0xFFE0_001F) == 0xD400_0002 {
            let imm16 = ((insn >> 5) & 0xFFFF) as u16;
            hvc.handle_hvc(imm16, &mut self.x);
            return Ok(());
        }
        // WFI: advance virtual timer if armed & unmasked and not yet asserted
        if insn == 0xD503_207F {
            if (self.sys.cntv_ctl_el0 & 3) == 1 && !self.sys.vtimer_istatus(timer.peek_cntvct(self.insns)) {
                timer.advance_to(self.sys.cntv_cval_el0, self.insns);
            }
            return Ok(());
        }
        // HINTs (NOP, BTI, YIELD, WFE, WFI, SEV, SEVL, PAC* hints)
        if (insn & 0xFFFF_F01F) == 0xD503_201F {
            return Ok(());
        }
        // Barriers (CLREX, DSB, DMB, ISB)
        if (insn & 0xFFFF_F01F) == 0xD503_301F {
            let op2 = (insn >> 5) & 7;
            if op2 == 2 {
                self.exclusive_addr = None; // CLREX
            }
            return Ok(());
        }
        // MSR (immediate): SPSel, DAIFSet, DAIFClr, PAN, UAO, etc.
        if (insn & 0xFFF8_F01F) == 0xD500_401F {
            let op1 = (insn >> 16) & 7;
            let crm = (insn >> 8) & 0xF;
            let op2 = (insn >> 5) & 7;
            if self.el == 0 && !matches!((op1, op2), (3, 1) | (3, 4) | (3, 5)) {
                self.take_el0_undef(pc, next_pc);
                return Ok(());
            }
            match (op1, op2) {
                (0, 5) => self.set_sp_sel((crm & 1) as u8),               // SPSel
                (0, 4) => self.sys.pan = if (crm & 1) != 0 { 1 << 22 } else { 0 }, // PAN
                (3, 6) => self.sys.daif |= ((crm & 0xF) as u64) << 6,     // DAIFSet
                (3, 7) => self.sys.daif &= !(((crm & 0xF) as u64) << 6),  // DAIFClr
                _ => {}
            }
            return Ok(());
        }
        // SYS (TLBI, IC, DC, AT)
        if (insn & 0xFFF8_0000) == 0xD508_0000 {
            let rt = insn & 0x1F;
            let op1 = (insn >> 16) & 7;
            let crn = (insn >> 12) & 0xF;
            let crm = (insn >> 8) & 0xF;
            let op2 = (insn >> 5) & 7;
            if self.el == 0 {
                let allowed = if op1 == 3 && crn == 7 {
                    if (crm, op2) == (4, 1) {
                        (self.sys.sctlr_el1 & (1 << 14)) != 0 // DC ZVA gated by DZE
                    } else {
                        (self.sys.sctlr_el1 & (1 << 26)) != 0 // Cache maint gated by UCI
                    }
                } else {
                    false
                };
                if !allowed {
                    self.take_el0_undef(pc, next_pc);
                    return Ok(());
                }
            }
            let val = self.get_x(rt);
            match (op1, crn, crm, op2) {
                // DC ZVA (op1=3, CRn=7, CRm=4, op2=1)
                (3, 7, 4, 1) => {
                    let base = val & !63u64;
                    if let Err(mut fault) = self.precheck_write_range(bus, base, 64) {
                        // Report original unaligned address in FAR_EL1 per ARMv8-A.
                        fault = match fault {
                            MemFault::AddressSizeFault { level, .. } => MemFault::AddressSizeFault { va: val, level },
                            MemFault::TranslationFault { level, .. } => MemFault::TranslationFault { va: val, level },
                            MemFault::AccessFlagFault { level, .. } => MemFault::AccessFlagFault { va: val, level },
                            MemFault::PermissionFault { level, .. } => MemFault::PermissionFault { va: val, level },
                            other => other,
                        };
                        self.last_mem_va = val;
                        return Err(StepError::Memory(fault));
                    }
                    for i in 0..8 {
                        self.write_mem(bus, base.wrapping_add(i * 8), 8, 0)
                            .map_err(StepError::Memory)?;
                    }
                }
                // AT S1E1R / S1E1W / S1E0R / S1E0W (op1=0, CRn=7, CRm=8, op2=0..=3)
                (0, 7, 8, 0) => {
                    self.sys.par_el1 = at_s1(bus, &self.sys, val, AccessType::Read, false, false);
                }
                (0, 7, 8, 1) => {
                    self.sys.par_el1 = at_s1(bus, &self.sys, val, AccessType::Write, false, false);
                }
                (0, 7, 8, 2) => {
                    self.sys.par_el1 = at_s1(bus, &self.sys, val, AccessType::Read, true, false);
                }
                (0, 7, 8, 3) => {
                    self.sys.par_el1 = at_s1(bus, &self.sys, val, AccessType::Write, true, false);
                }
                // AT S1E1RP / S1E1WP (op1=0, CRn=7, CRm=9, op2=0..=1)
                (0, 7, 9, 0) => {
                    let pan_active = self.el == 1 && self.sys.pan != 0;
                    self.sys.par_el1 = at_s1(bus, &self.sys, val, AccessType::Read, false, pan_active);
                }
                (0, 7, 9, 1) => {
                    let pan_active = self.el == 1 && self.sys.pan != 0;
                    self.sys.par_el1 = at_s1(bus, &self.sys, val, AccessType::Write, false, pan_active);
                }
                // TLBI * (op1=0/4, CRn=8)
                (_, 8, _, _) => {
                    self.tlb.flush_all();
                }
                // IC / DC cache maintenance -> no-op in interpreter
                (_, 7, _, _) => {}
                _ => return Err(StepError::UnsupportedSys { pc, insn }),
            }
            return Ok(());
        }
        // MRS Xt, <sysreg>
        if (insn & 0xFFF0_0000) == 0xD530_0000 {
            let rt = insn & 0x1F;
            let id = sys_id_from_insn(insn);
            if self.el == 0 && !Self::el0_sysreg_allowed(id, false, self.sys.sctlr_el1) {
                self.take_el0_undef(pc, next_pc);
                return Ok(());
            }
            let val = match id {
                // SP_EL0 (S3_0_C4_C1_0)
                0xC208 => if self.sp_sel == 0 { self.sp } else { self.sp_el0 },
                // SPSel (S3_0_C4_C2_0)
                0xC210 => self.sp_sel as u64,
                // CurrentEL (S3_0_C4_C2_2)
                0xC212 => (self.el as u64) << 2,
                // NZCV (S3_3_C4_C2_0)
                0xDA10 => self.nzcv as u64,
                _ => self.sys.read(id, self.insns, timer),
            };
            self.set_x(rt, val);
            return Ok(());
        }
        // MSR <sysreg>, Xt
        if (insn & 0xFFF0_0000) == 0xD510_0000 {
            let rt = insn & 0x1F;
            let id = sys_id_from_insn(insn);
            if self.el == 0 && !Self::el0_sysreg_allowed(id, true, self.sys.sctlr_el1) {
                self.take_el0_undef(pc, next_pc);
                return Ok(());
            }
            let val = self.get_x(rt);
            match id {
                0xC208 => {
                    if self.sp_sel == 0 {
                        self.sp = val;
                    } else {
                        self.sp_el0 = val;
                    }
                }
                0xC210 => self.set_sp_sel((val & 1) as u8),
                0xDA10 => self.nzcv = (val as u32) & 0xF000_0000,
                _ => {
                    if self.sys.write(id, val, self.insns, timer) {
                        self.tlb.flush_all();
                    }
                }
            }
            return Ok(());
        }
        Err(StepError::Undefined { pc, insn })
    }

    // ---- Loads and Stores ----
    fn exec_ldst<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        // AdvSIMD multiple structure load/store (LD1..LD4 / ST1..ST4)
        if (insn & 0xBFBF_0000) == 0x0C00_0000 || (insn & 0xBFA0_0000) == 0x0C80_0000 {
            return self.exec_simd_ldst_multi(insn, pc, bus);
        }
        // AdvSIMD single structure load and replicate (LD1R..LD4R)
        if (insn & 0xBFDF_E000) == 0x0D40_C000 || (insn & 0xBFC0_E000) == 0x0DC0_C000 {
            return self.exec_simd_ldst_single_rep(insn, pc, bus);
        }
        // AdvSIMD single structure load/store (LD1..LD4 / ST1..ST4 element)
        if (insn & 0xBF9F_0000) == 0x0D00_0000 || (insn & 0xBF80_0000) == 0x0D80_0000 {
            let op_hi = (insn >> 14) & 3;
            if op_hi != 3 {
                return self.exec_simd_ldst_single_elem(insn, pc, bus);
            }
        }
        // Load register (literal): GP & SIMD
        if (insn & 0x3B00_0000) == 0x1800_0000 {
            let is_vec = (insn >> 26) & 1 != 0;
            let opc = (insn >> 30) & 3;
            let imm19 = ((insn >> 5) & 0x7FFFF) as u64;
            let addr = pc.wrapping_add(sign_extend(imm19, 19) << 2);
            let rt = insn & 0x1F;
            if is_vec {
                let size = match opc {
                    0 => 4,
                    1 => 8,
                    2 => 16,
                    _ => return Err(StepError::Undefined { pc, insn }),
                };
                let val = self.read_v(bus, addr, size).map_err(StepError::Memory)?;
                self.v[rt as usize] = val;
            } else {
                match opc {
                    0 => {
                        let val = self.read_mem(bus, addr, 4).map_err(StepError::Memory)?;
                        self.set_w(rt, val as u32);
                    }
                    1 => {
                        let val = self.read_mem(bus, addr, 8).map_err(StepError::Memory)?;
                        self.set_x(rt, val);
                    }
                    2 => {
                        let val = self.read_mem(bus, addr, 4).map_err(StepError::Memory)?;
                        self.set_x(rt, val as u32 as i32 as i64 as u64);
                    }
                    _ => return Err(StepError::Undefined { pc, insn }),
                }
            }
            return Ok(());
        }
        // Compare and swap pair (CASP / CASPA / CASPL / CASPAL): bit 31=0, o2(bit 23)=0, o1(bit 21)=1
        if (insn & 0xBFA0_7C00) == 0x0820_7C00 {
            return self.exec_casp(insn, pc, bus);
        }
        // Exclusive / Ordered / CAS (0x0800_0000 mask 0x3F00_0000)
        if (insn & 0x3F00_0000) == 0x0800_0000 {
            return self.exec_exclusive_or_cas(insn, pc, bus);
        }
        // LDAPR (0x38BFC000 mask 0x3FFF_FC00)
        if (insn & 0x3FFF_FC00) == 0x38BF_C000 {
            let size = (insn >> 30) & 3;
            let bytes = 1u32 << size;
            let rn = (insn >> 5) & 0x1F;
            let rt = insn & 0x1F;
            let addr = self.get_x_or_sp(rn);
            let val = self.read_mem(bus, addr, bytes).map_err(StepError::Memory)?;
            self.set_reg(rt, val, size == 3);
            return Ok(());
        }
        // Atomic memory operations (LSE: LDADD, LDCLR, LDEOR, LDSET, SWP, etc.)
        if (insn & 0x3F20_0C00) == 0x3820_0000 {
            return self.exec_lse_atomic(insn, pc, bus);
        }
        // Load/store pair (LDP/STP/LDPSW/LDNP/STNP) — GP and SIMD
        if (insn & 0x3A00_0000) == 0x2800_0000 {
            return self.exec_ldst_pair(insn, pc, bus);
        }
        // Load/store register (unsigned imm, unscaled, pre/post, reg offset) — GP and SIMD
        if (insn & 0x3B00_0000) == 0x3900_0000 || (insn & 0x3B00_0000) == 0x3800_0000 {
            return self.exec_ldst_single(insn, pc, bus);
        }
        Err(StepError::Undefined { pc, insn })
    }

    fn exec_ldst_pair<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let opc = (insn >> 30) & 3;
        let is_vec = (insn >> 26) & 1 != 0;
        let mode = (insn >> 23) & 3; // 0=NT, 1=post, 2=signed, 3=pre
        let is_load = (insn >> 22) & 1 != 0;
        let imm7 = ((insn >> 15) & 0x7F) as u64;
        let rt2 = (insn >> 10) & 0x1F;
        let rn = (insn >> 5) & 0x1F;
        let rt = insn & 0x1F;

        let scale = if is_vec {
            match opc {
                0 => 4u32,
                1 => 8,
                2 => 16,
                _ => return Err(StepError::Undefined { pc, insn }),
            }
        } else {
            match opc {
                0 => 4,
                1 => 4, // LDPSW
                2 => 8,
                _ => return Err(StepError::Undefined { pc, insn }),
            }
        };
        let off = sign_extend(imm7, 7).wrapping_mul(scale as u64);
        let base = self.get_x_or_sp(rn);
        let addr = if mode == 1 { base } else { base.wrapping_add(off) };

        if is_vec {
            if is_load {
                let v1 = self.read_v(bus, addr, scale).map_err(StepError::Memory)?;
                let v2 = self.read_v(bus, addr.wrapping_add(scale as u64), scale).map_err(StepError::Memory)?;
                self.v[rt as usize] = v1;
                self.v[rt2 as usize] = v2;
            } else {
                self.precheck_write_range(bus, addr, scale * 2).map_err(StepError::Memory)?;
                self.write_v(bus, addr, scale, self.v[rt as usize]).map_err(StepError::Memory)?;
                self.write_v(bus, addr.wrapping_add(scale as u64), scale, self.v[rt2 as usize]).map_err(StepError::Memory)?;
            }
        } else if is_load {
            let v1 = self.read_mem(bus, addr, scale).map_err(StepError::Memory)?;
            let v2 = self.read_mem(bus, addr.wrapping_add(scale as u64), scale).map_err(StepError::Memory)?;
            if opc == 1 {
                self.set_x(rt, v1 as u32 as i32 as i64 as u64);
                self.set_x(rt2, v2 as u32 as i32 as i64 as u64);
            } else {
                self.set_reg(rt, v1, scale == 8);
                self.set_reg(rt2, v2, scale == 8);
            }
        } else {
            self.precheck_write_range(bus, addr, scale * 2).map_err(StepError::Memory)?;
            self.write_mem(bus, addr, scale, self.get_x(rt)).map_err(StepError::Memory)?;
            self.write_mem(bus, addr.wrapping_add(scale as u64), scale, self.get_x(rt2)).map_err(StepError::Memory)?;
        }

        if mode == 1 || mode == 3 {
            self.set_x_or_sp(rn, base.wrapping_add(off));
        }
        Ok(())
    }

    fn exec_ldst_single<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let size = (insn >> 30) & 3;
        let is_vec = (insn >> 26) & 1 != 0;
        let is_unsigned_imm = (insn >> 24) & 1 != 0;
        let opc = (insn >> 22) & 3;
        let rn = (insn >> 5) & 0x1F;
        let rt = insn & 0x1F;

        let base = self.get_x_or_sp(rn);
        let (addr, writeback_addr, unpriv) = if is_unsigned_imm {
            let scale_shift = if is_vec && (opc & 2) != 0 { 4 } else { size };
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            (base.wrapping_add(imm12 << scale_shift), None, false)
        } else if (insn >> 21) & 1 != 0 {
            // Register offset
            let rm = (insn >> 16) & 0x1F;
            let option = (insn >> 13) & 7;
            let s = (insn >> 12) & 1;
            let scale_shift = if is_vec && (opc & 2) != 0 { 4 } else { size };
            let shift = if s == 1 { scale_shift } else { 0 };
            let idx = extend_reg(self.get_x(rm), option, shift);
            (base.wrapping_add(idx), None, false)
        } else {
            let imm9 = ((insn >> 12) & 0x1FF) as u64;
            let off = sign_extend(imm9, 9);
            let wb = (insn >> 10) & 3;
            match wb {
                0b00 => (base.wrapping_add(off), None, false),                // unscaled
                0b10 => (base.wrapping_add(off), None, !is_vec && self.sys.uao == 0), // unpriv (LDTR/STTR)
                0b01 => (base, Some(base.wrapping_add(off)), false),          // post-index
                0b11 => {
                    let a = base.wrapping_add(off);
                    (a, Some(a), false)                                       // pre-index
                }
                _ => unreachable!(),
            }
        };

        if is_vec {
            let bytes = if (opc & 2) != 0 {
                if size != 0 {
                    return Err(StepError::Undefined { pc, insn });
                }
                16u32
            } else {
                1u32 << size
            };
            let is_load = (opc & 1) != 0;
            if is_load {
                let val = self.read_v(bus, addr, bytes).map_err(StepError::Memory)?;
                self.v[rt as usize] = val;
            } else {
                self.write_v(bus, addr, bytes, self.v[rt as usize]).map_err(StepError::Memory)?;
            }
        } else {
            let bytes = 1u32 << size;
            if opc == 0 {
                // STR / STTR
                self.write_mem_ex(bus, addr, bytes, self.get_x(rt), unpriv).map_err(StepError::Memory)?;
            } else if opc == 1 {
                // LDR / LDTR (zero-extended)
                let val = self.read_mem_ex(bus, addr, bytes, unpriv).map_err(StepError::Memory)?;
                self.set_reg(rt, val, size == 3);
            } else {
                // LDRS / LDTRS (sign-extended: opc==2 -> 64-bit, opc==3 -> 32-bit)
                let raw = self.read_mem_ex(bus, addr, bytes, unpriv).map_err(StepError::Memory)?;
                let sext = match size {
                    0 => raw as u8 as i8 as i64 as u64,
                    1 => raw as u16 as i16 as i64 as u64,
                    2 => raw as u32 as i32 as i64 as u64,
                    _ => return Err(StepError::Undefined { pc, insn }),
                };
                self.set_reg(rt, sext, opc == 2);
            }
        }

        if let Some(wb) = writeback_addr {
            self.set_x_or_sp(rn, wb);
        }
        Ok(())
    }

    fn exec_exclusive_or_cas<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let size = (insn >> 30) & 3;
        let bytes = 1u32 << size;
        let o2 = (insn >> 23) & 1;
        let l = (insn >> 22) & 1;
        let o1 = (insn >> 21) & 1;
        let rs = (insn >> 16) & 0x1F;
        let o0 = (insn >> 15) & 1;
        let rn = (insn >> 5) & 0x1F;
        let rt = insn & 0x1F;
        let addr = self.get_x_or_sp(rn);

        // CAS / CASA / CASL / CASAL (size_101_L_1_Rs_o0_11111_Rn_Rt)
        if o2 == 1 && o1 == 1 && ((insn >> 10) & 0x1F) == 0x1F {
            let expected = self.get_reg(rs, size == 3);
            let desired = self.get_reg(rt, size == 3);
            let old = self.read_mem(bus, addr, bytes).map_err(StepError::Memory)?;
            let cmp_old = if size == 3 { old } else { old as u32 as u64 };
            if cmp_old == expected {
                self.write_mem(bus, addr, bytes, desired).map_err(StepError::Memory)?;
            }
            self.set_reg(rs, cmp_old, size == 3);
            return Ok(());
        }
        // LDXR / LDAXR / LDAR
        if o2 == 0 && l == 1 && o1 == 0 {
            let val = self.read_mem(bus, addr, bytes).map_err(StepError::Memory)?;
            self.exclusive_addr = Some(addr);
            self.set_reg(rt, val, size == 3);
            return Ok(());
        }
        if o2 == 1 && l == 1 && o1 == 0 && o0 == 1 {
            // LDAR
            let val = self.read_mem(bus, addr, bytes).map_err(StepError::Memory)?;
            self.set_reg(rt, val, size == 3);
            return Ok(());
        }
        // STXR / STLXR
        if o2 == 0 && l == 0 && o1 == 0 {
            let ok = self.exclusive_addr == Some(addr);
            self.exclusive_addr = None;
            if ok {
                self.write_mem(bus, addr, bytes, self.get_x(rt)).map_err(StepError::Memory)?;
                self.set_w(rs, 0);
            } else {
                self.set_w(rs, 1);
            }
            return Ok(());
        }
        // STLR
        if o2 == 1 && l == 0 && o1 == 0 && o0 == 1 {
            self.write_mem(bus, addr, bytes, self.get_x(rt)).map_err(StepError::Memory)?;
            return Ok(());
        }
        Err(StepError::Undefined { pc, insn })
    }

    fn exec_lse_atomic<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let size = (insn >> 30) & 3;
        let bytes = 1u32 << size;
        let rs = (insn >> 16) & 0x1F;
        let opc = (insn >> 12) & 0xF;
        let rn = (insn >> 5) & 0x1F;
        let rt = insn & 0x1F;
        let addr = self.get_x_or_sp(rn);

        let old = self.read_mem(bus, addr, bytes).map_err(StepError::Memory)?;
        let arg = self.get_x(rs);
        let new = match opc {
            0x0 => old.wrapping_add(arg),                                   // LDADD
            0x1 => old & !arg,                                              // LDCLR
            0x2 => old ^ arg,                                               // LDEOR
            0x3 => old | arg,                                               // LDSET
            0x4 => {
                // LDSMAX
                if size == 3 {
                    (old as i64).max(arg as i64) as u64
                } else {
                    (old as u32 as i32).max(arg as u32 as i32) as u32 as u64
                }
            }
            0x5 => {
                // LDSMIN
                if size == 3 {
                    (old as i64).min(arg as i64) as u64
                } else {
                    (old as u32 as i32).min(arg as u32 as i32) as u32 as u64
                }
            }
            0x6 => {
                // LDUMAX
                if size == 3 { old.max(arg) } else { (old as u32).max(arg as u32) as u64 }
            }
            0x7 => {
                // LDUMIN
                if size == 3 { old.min(arg) } else { (old as u32).min(arg as u32) as u64 }
            }
            0x8 => arg,                                                     // SWP
            _ => return Err(StepError::Undefined { pc, insn }),
        };
        self.write_mem(bus, addr, bytes, new).map_err(StepError::Memory)?;
        self.set_reg(rt, old, size == 3);
        Ok(())
    }

    fn exec_simd_ldst_multi<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let q = (insn >> 30) & 1;
        let is_post = (insn >> 23) & 1 != 0;
        let l = (insn >> 22) & 1;
        let rm = (insn >> 16) & 0x1F;
        let opcode = (insn >> 12) & 0xF;
        let size = (insn >> 10) & 3;
        let rn = (insn >> 5) & 0x1F;
        let rt = (insn & 0x1F) as usize;

        let (rpt, selem) = match opcode {
            0b0000 => (1usize, 4usize), // LD4 / ST4
            0b0010 => (4, 1),           // LD1 / ST1 (4 regs)
            0b0100 => (1, 3),           // LD3 / ST3
            0b0110 => (3, 1),           // LD1 / ST1 (3 regs)
            0b0111 => (1, 1),           // LD1 / ST1 (1 reg)
            0b1000 => (1, 2),           // LD2 / ST2
            0b1010 => (2, 1),           // LD1 / ST1 (2 regs)
            _ => return Err(StepError::Undefined { pc, insn }),
        };
        let esize = 1usize << size;
        if size == 3 && q == 0 && selem != 1 {
            return Err(StepError::Undefined { pc, insn });
        }
        let datasize = if q == 1 { 16usize } else { 8usize };
        let elems = datasize / esize;
        let base = self.get_x_or_sp(rn);
        let mut addr = base;

        if l == 1 {
            for r in 0..rpt {
                let mut regs = [[0u8; 16]; 4];
                for e in 0..elems {
                    for s in 0..selem {
                        let val = self.read_mem(bus, addr, esize as u32).map_err(StepError::Memory)?;
                        let off = e * esize;
                        regs[s][off..off + esize].copy_from_slice(&val.to_le_bytes()[..esize]);
                        addr = addr.wrapping_add(esize as u64);
                    }
                }
                for s in 0..selem {
                    simd::set_bytes(&mut self.v[(rt + r + s) & 31], regs[s]);
                }
            }
        } else {
            for r in 0..rpt {
                let mut regs = [[0u8; 16]; 4];
                for s in 0..selem {
                    regs[s] = simd::get_bytes(&self.v[(rt + r + s) & 31]);
                }
                for e in 0..elems {
                    for s in 0..selem {
                        let off = e * esize;
                        let val = match esize {
                            1 => regs[s][off] as u64,
                            2 => u16::from_le_bytes([regs[s][off], regs[s][off + 1]]) as u64,
                            4 => u32::from_le_bytes([
                                regs[s][off],
                                regs[s][off + 1],
                                regs[s][off + 2],
                                regs[s][off + 3],
                            ]) as u64,
                            8 => u64::from_le_bytes([
                                regs[s][off],
                                regs[s][off + 1],
                                regs[s][off + 2],
                                regs[s][off + 3],
                                regs[s][off + 4],
                                regs[s][off + 5],
                                regs[s][off + 6],
                                regs[s][off + 7],
                            ]),
                            _ => return Err(StepError::Undefined { pc, insn }),
                        };
                        self.write_mem(bus, addr, esize as u32, val).map_err(StepError::Memory)?;
                        addr = addr.wrapping_add(esize as u64);
                    }
                }
            }
        }
        if is_post {
            let delta = if rm == 31 {
                (rpt * selem * datasize) as u64
            } else {
                self.get_x(rm)
            };
            self.set_x_or_sp(rn, base.wrapping_add(delta));
        }
        Ok(())
    }

    fn exec_casp<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let is64 = (insn >> 30) & 1 != 0;
        let bytes = if is64 { 8u32 } else { 4u32 };
        let rs = (insn >> 16) & 0x1F;
        let rn = (insn >> 5) & 0x1F;
        let rt = insn & 0x1F;
        if (rs & 1) != 0 || (rt & 1) != 0 {
            return Err(StepError::Undefined { pc, insn });
        }
        let addr = self.get_x_or_sp(rn);
        let exp0 = self.get_reg(rs, is64);
        let exp1 = self.get_reg(rs + 1, is64);
        let des0 = self.get_reg(rt, is64);
        let des1 = self.get_reg(rt + 1, is64);
        let old0 = self.read_mem(bus, addr, bytes).map_err(StepError::Memory)?;
        let old1 = self.read_mem(bus, addr.wrapping_add(bytes as u64), bytes).map_err(StepError::Memory)?;
        let cmp0 = if is64 { old0 } else { old0 as u32 as u64 };
        let cmp1 = if is64 { old1 } else { old1 as u32 as u64 };
        if cmp0 == exp0 && cmp1 == exp1 {
            self.write_mem(bus, addr, bytes, des0).map_err(StepError::Memory)?;
            self.write_mem(bus, addr.wrapping_add(bytes as u64), bytes, des1).map_err(StepError::Memory)?;
        }
        self.set_reg(rs, cmp0, is64);
        self.set_reg(rs + 1, cmp1, is64);
        Ok(())
    }

    fn exec_simd_ldst_single_elem<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let q = (insn >> 30) & 1;
        let is_post = (insn >> 23) & 1 != 0;
        let l = (insn >> 22) & 1;
        let r_bit = (insn >> 21) & 1;
        let rm = (insn >> 16) & 0x1F;
        let opcode = (insn >> 13) & 7;
        let s_bit = (insn >> 12) & 1;
        let size = (insn >> 10) & 3;
        let rn = (insn >> 5) & 0x1F;
        let rt = (insn & 0x1F) as usize;

        let selem = (((opcode & 1) << 1) | r_bit) as usize + 1;
        let scale = opcode >> 1;
        let (esize, index) = match scale {
            0 => (1usize, ((q << 3) | (s_bit << 2) | size) as usize),
            1 => {
                if (size & 1) != 0 {
                    return Err(StepError::Undefined { pc, insn });
                }
                (2usize, ((q << 2) | (s_bit << 1) | (size >> 1)) as usize)
            }
            2 => {
                if size == 0 {
                    (4usize, ((q << 1) | s_bit) as usize)
                } else if size == 1 && s_bit == 0 {
                    (8usize, q as usize)
                } else {
                    return Err(StepError::Undefined { pc, insn });
                }
            }
            _ => return Err(StepError::Undefined { pc, insn }),
        };

        let base = self.get_x_or_sp(rn);
        let mut addr = base;
        let off = index * esize;
        if l == 1 {
            for s in 0..selem {
                let val = self.read_mem(bus, addr, esize as u32).map_err(StepError::Memory)?;
                let mut reg = simd::get_bytes(&self.v[(rt + s) & 31]);
                reg[off..off + esize].copy_from_slice(&val.to_le_bytes()[..esize]);
                simd::set_bytes(&mut self.v[(rt + s) & 31], reg);
                addr = addr.wrapping_add(esize as u64);
            }
        } else {
            for s in 0..selem {
                let reg = simd::get_bytes(&self.v[(rt + s) & 31]);
                let val = match esize {
                    1 => reg[off] as u64,
                    2 => u16::from_le_bytes([reg[off], reg[off + 1]]) as u64,
                    4 => u32::from_le_bytes([reg[off], reg[off + 1], reg[off + 2], reg[off + 3]]) as u64,
                    8 => u64::from_le_bytes([
                        reg[off], reg[off + 1], reg[off + 2], reg[off + 3],
                        reg[off + 4], reg[off + 5], reg[off + 6], reg[off + 7],
                    ]),
                    _ => return Err(StepError::Undefined { pc, insn }),
                };
                self.write_mem(bus, addr, esize as u32, val).map_err(StepError::Memory)?;
                addr = addr.wrapping_add(esize as u64);
            }
        }
        if is_post {
            let delta = if rm == 31 { (selem * esize) as u64 } else { self.get_x(rm) };
            self.set_x_or_sp(rn, base.wrapping_add(delta));
        }
        Ok(())
    }

    fn exec_simd_ldst_single_rep<B: Bus>(&mut self, insn: u32, pc: u64, bus: &mut B) -> Result<(), StepError> {
        let q = (insn >> 30) & 1;
        let is_post = (insn >> 23) & 1 != 0;
        let r_bit = (insn >> 21) & 1;
        let rm = (insn >> 16) & 0x1F;
        let s_bit = (insn >> 12) & 1;
        let size = (insn >> 10) & 3;
        let rn = (insn >> 5) & 0x1F;
        let rt = (insn & 0x1F) as usize;
        let _ = pc;

        let selem = ((s_bit << 1) | r_bit) as usize + 1;
        let esize = 1usize << size;
        let datasize = if q == 1 { 16usize } else { 8usize };
        let elems = datasize / esize;
        let base = self.get_x_or_sp(rn);
        let mut addr = base;

        for s in 0..selem {
            let val = self.read_mem(bus, addr, esize as u32).map_err(StepError::Memory)?;
            let vb = val.to_le_bytes();
            let mut out = [0u8; 16];
            for e in 0..elems {
                let off = e * esize;
                out[off..off + esize].copy_from_slice(&vb[..esize]);
            }
            simd::set_bytes(&mut self.v[(rt + s) & 31], out);
            addr = addr.wrapping_add(esize as u64);
        }
        if is_post {
            let delta = if rm == 31 { (selem * esize) as u64 } else { self.get_x(rm) };
            self.set_x_or_sp(rn, base.wrapping_add(delta));
        }
        Ok(())
    }

    // ---- Data Processing Register ----
    fn exec_dp_reg(&mut self, insn: u32) -> Result<(), StepError> {
        let sf = (insn >> 31) & 1 != 0;
        let op1 = (insn >> 28) & 1;
        let op2 = (insn >> 21) & 0xF;
        let rd = insn & 0x1F;
        let rn = (insn >> 5) & 0x1F;
        let rm = (insn >> 16) & 0x1F;

        // Add/subtract (with carry): ADC / ADCS / SBC / SBCS
        if (insn & 0x1FE0_FC00) == 0x1A00_0000 {
            let sub = (insn >> 30) & 1 != 0;
            let set_flags = (insn >> 29) & 1 != 0;
            let a = self.get_reg(rn, sf);
            let b = self.get_reg(rm, sf);
            let carry_in = ((self.nzcv >> 29) & 1) as u64;
            let op2_val = if sub { !b } else { b };
            let (res, flags) = if sf {
                let u_sum = (a as u128) + (op2_val as u128) + (carry_in as u128);
                let s_sum = (a as i64 as i128) + (op2_val as i64 as i128) + (carry_in as i128);
                let r = u_sum as u64;
                let n = ((r >> 63) & 1) as u32;
                let z = (r == 0) as u32;
                let c = ((u_sum >> 64) != 0) as u32;
                let v = ((s_sum as i64 as i128) != s_sum) as u32;
                (r, (n << 31) | (z << 30) | (c << 29) | (v << 28))
            } else {
                let a32 = a as u32;
                let b32 = op2_val as u32;
                let u_sum = (a32 as u64) + (b32 as u64) + carry_in;
                let s_sum = (a32 as i32 as i64) + (b32 as i32 as i64) + (carry_in as i64);
                let r = u_sum as u32;
                let n = (r >> 31) & 1;
                let z = (r == 0) as u32;
                let c = ((u_sum >> 32) != 0) as u32;
                let v = ((s_sum as i32 as i64) != s_sum) as u32;
                (r as u64, (n << 31) | (z << 30) | (c << 29) | (v << 28))
            };
            self.set_reg(rd, res, sf);
            if set_flags {
                self.nzcv = flags;
            }
            return Ok(());
        }

        // Data-processing (3 source): MADD/MSUB/SMADDL/UMADDL/SMULH/UMULH
        if op1 == 1 && (insn & 0x1F00_0000) == 0x1B00_0000 {
            let op31 = (insn >> 21) & 7;
            let o0 = (insn >> 15) & 1;
            let ra = (insn >> 10) & 0x1F;
            let a = self.get_reg(rn, sf);
            let b = self.get_reg(rm, sf);
            let c = self.get_reg(ra, sf);
            let res = match op31 {
                0 => {
                    if o0 == 0 {
                        c.wrapping_add(a.wrapping_mul(b)) // MADD
                    } else {
                        c.wrapping_sub(a.wrapping_mul(b)) // MSUB
                    }
                }
                1 => {
                    // SMADDL / SMSUBL
                    let p = (a as u32 as i32 as i64).wrapping_mul(b as u32 as i32 as i64) as u64;
                    if o0 == 0 { c.wrapping_add(p) } else { c.wrapping_sub(p) }
                }
                2 => {
                    // SMULH
                    (((a as i64 as i128) * (b as i64 as i128)) >> 64) as u64
                }
                5 => {
                    // UMADDL / UMSUBL
                    let p = (a as u32 as u64).wrapping_mul(b as u32 as u64);
                    if o0 == 0 { c.wrapping_add(p) } else { c.wrapping_sub(p) }
                }
                6 => {
                    // UMULH
                    (((a as u128) * (b as u128)) >> 64) as u64
                }
                _ => return Err(StepError::Undefined { pc: self.pc, insn }),
            };
            self.set_reg(rd, res, sf);
            return Ok(());
        }

        // Data-processing (2 source) and (1 source): op1 == 1, op2 == 0b0110
        if op1 == 1 && (insn & 0x1FE0_0000) == 0x1AC0_0000 && ((insn >> 29) & 1) == 0 {
            let is_1src = (insn >> 30) & 1 != 0;
            let opcode = (insn >> 10) & 0x3F;
            if is_1src {
                // 1-source
                let src = self.get_reg(rn, sf);
                let res = match opcode {
                    0 => rbit(src, sf),
                    1 => rev16(src, sf),
                    2 => if sf { rev32(src) } else { (src as u32).swap_bytes() as u64 },
                    3 => if sf { src.swap_bytes() } else { return Err(StepError::Undefined { pc: self.pc, insn }) },
                    4 => if sf { src.leading_zeros() as u64 } else { (src as u32).leading_zeros() as u64 },
                    5 => {
                        if sf {
                            let s = src as i64;
                            ((s ^ (s >> 63)).leading_zeros().saturating_sub(1)) as u64
                        } else {
                            let s = src as u32 as i32;
                            ((s ^ (s >> 31)).leading_zeros().saturating_sub(1)) as u64
                        }
                    }
                    _ => return Err(StepError::Undefined { pc: self.pc, insn }),
                };
                self.set_reg(rd, res, sf);
                return Ok(());
            } else {
                // 2-source (UDIV/SDIV/LSLV/LSRV/ASRV/RORV/PACGA)
                let a = self.get_reg(rn, sf);
                let b = self.get_reg(rm, sf);
                let reg_bits = if sf { 64 } else { 32 };
                let res = match opcode {
                    2 => {
                        // UDIV
                        if sf {
                            if b == 0 { 0 } else { a / b }
                        } else {
                            let b32 = b as u32;
                            if b32 == 0 { 0 } else { ((a as u32) / b32) as u64 }
                        }
                    }
                    3 => {
                        // SDIV
                        if sf {
                            let (ai, bi) = (a as i64, b as i64);
                            if bi == 0 { 0 } else if ai == i64::MIN && bi == -1 { ai as u64 } else { (ai / bi) as u64 }
                        } else {
                            let (ai, bi) = (a as u32 as i32, b as u32 as i32);
                            if bi == 0 { 0 } else if ai == i32::MIN && bi == -1 { ai as u32 as u64 } else { (ai / bi) as u32 as u64 }
                        }
                    }
                    8 => {
                        let sh = (b as u32) & (reg_bits - 1);
                        if sf { a << sh } else { ((a as u32) << sh) as u64 }
                    }
                    9 => {
                        let sh = (b as u32) & (reg_bits - 1);
                        if sf { a >> sh } else { ((a as u32) >> sh) as u64 }
                    }
                    10 => {
                        let sh = (b as u32) & (reg_bits - 1);
                        if sf { ((a as i64) >> sh) as u64 } else { ((a as u32 as i32) >> sh) as u32 as u64 }
                    }
                    11 => {
                        let sh = (b as u32) & (reg_bits - 1);
                        if sf { a.rotate_right(sh) } else { (a as u32).rotate_right(sh) as u64 }
                    }
                    12 if sf => {
                        // PACGA: deterministic non-zero upper-32-bit hash (Plan A)
                        let h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                            ^ b.rotate_left(17).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                        let top = (h >> 32) | 1;
                        top << 32
                    }
                    _ => return Err(StepError::Undefined { pc: self.pc, insn }),
                };
                self.set_reg(rd, res, sf);
                return Ok(());
            }
        }

        // Conditional select (CSEL / CSINC / CSINV / CSNEG)
        if op1 == 1 && (insn & 0x1FE0_0000) == 0x1A80_0000 {
            let op = (insn >> 30) & 1;
            let op2c = (insn >> 10) & 3;
            let cond = (insn >> 12) & 0xF;
            let a = self.get_reg(rn, sf);
            let res = if cond_holds(self.nzcv, cond) {
                a
            } else {
                let b = self.get_reg(rm, sf);
                match (op, op2c) {
                    (0, 0) => b,                   // CSEL
                    (0, 1) => b.wrapping_add(1),   // CSINC
                    (1, 0) => !b,                  // CSINV
                    (1, 1) => (!b).wrapping_add(1), // CSNEG
                    _ => return Err(StepError::Undefined { pc: self.pc, insn }),
                }
            };
            self.set_reg(rd, res, sf);
            return Ok(());
        }

        // Conditional compare (CCMN / CCMP — register & immediate)
        if op1 == 1 && (insn & 0x1FE0_0400) == 0x1A40_0000 {
            let is_sub = (insn >> 30) & 1 != 0;
            let is_imm = (insn >> 11) & 1 != 0;
            let cond = (insn >> 12) & 0xF;
            let nzcv_imm = (insn & 0xF) << 28;
            if cond_holds(self.nzcv, cond) {
                let a = self.get_reg(rn, sf);
                let b = if is_imm { rm as u64 } else { self.get_reg(rm, sf) };
                let (_, flags) = if is_sub {
                    add_with_carry(a, !b, true, sf)
                } else {
                    add_with_carry(a, b, false, sf)
                };
                self.nzcv = flags;
            } else {
                self.nzcv = nzcv_imm;
            }
            return Ok(());
        }

        // Logical (shifted register): op1 == 0, op2 < 8
        if op1 == 0 && op2 < 8 {
            let opc = (insn >> 29) & 3;
            let shift_type = (insn >> 22) & 3;
            let n = (insn >> 21) & 1 != 0;
            let imm6 = (insn >> 10) & 0x3F;
            let a = self.get_reg(rn, sf);
            let mut b = shift_reg(self.get_reg(rm, sf), shift_type, imm6, sf);
            if n { b = !b; }
            let res = match opc {
                0b00 | 0b11 => a & b, // AND / BIC / ANDS / BICS
                0b01 => a | b,        // ORR / ORN
                0b10 => a ^ b,        // EOR / EON
                _ => unreachable!(),
            };
            let masked = if sf { res } else { res as u32 as u64 };
            if opc == 0b11 {
                self.nzcv = logic_flags(masked, sf);
            }
            self.set_reg(rd, masked, sf);
            return Ok(());
        }

        // Add/subtract (shifted register): op1 == 0, op2 >= 8, bit 21 == 0
        if op1 == 0 && (op2 & 0b1001) == 0b1000 {
            let sub = (insn >> 30) & 1 != 0;
            let set_flags = (insn >> 29) & 1 != 0;
            let shift_type = (insn >> 22) & 3;
            let imm6 = (insn >> 10) & 0x3F;
            let a = self.get_reg(rn, sf);
            let b = shift_reg(self.get_reg(rm, sf), shift_type, imm6, sf);
            let (res, flags) = if sub {
                add_with_carry(a, !b, true, sf)
            } else {
                add_with_carry(a, b, false, sf)
            };
            if set_flags {
                self.nzcv = flags;
            }
            self.set_reg(rd, res, sf);
            return Ok(());
        }

        // Add/subtract (extended register): op1 == 0, op2 >= 8, bit 21 == 1
        if op1 == 0 && (op2 & 0b1001) == 0b1001 {
            let sub = (insn >> 30) & 1 != 0;
            let set_flags = (insn >> 29) & 1 != 0;
            let option = (insn >> 13) & 7;
            let imm3 = (insn >> 10) & 7;
            let a = if rn == 31 {
                if sf { self.sp } else { self.sp as u32 as u64 }
            } else {
                self.get_reg(rn, sf)
            };
            let b = extend_reg(self.get_x(rm), option, imm3);
            let (res, flags) = if sub {
                add_with_carry(a, !b, true, sf)
            } else {
                add_with_carry(a, b, false, sf)
            };
            if set_flags {
                self.nzcv = flags;
                self.set_reg(rd, res, sf);
            } else {
                self.set_x_or_sp(rd, if sf { res } else { res as u32 as u64 });
            }
            return Ok(());
        }

        Err(StepError::Undefined { pc: self.pc, insn })
    }

    // ---- AdvSIMD & Scalar FP ----
    fn exec_simd_fp(&mut self, insn: u32) -> Result<(), StepError> {
        let pc = self.pc;
        // FMOV GP <-> FP (single/double/top-half)
        if (insn & 0xFFFF_FC00) == 0x1E26_0000 {
            // FMOV Wd, Sn
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rd = insn & 0x1F;
            self.set_w(rd, self.v[rn][0] as u32);
            return Ok(());
        }
        if (insn & 0xFFFF_FC00) == 0x1E27_0000 {
            // FMOV Sd, Wn
            let rn = (insn >> 5) & 0x1F;
            let rd = (insn & 0x1F) as usize;
            self.v[rd] = [self.get_x(rn) as u32 as u64, 0];
            return Ok(());
        }
        if (insn & 0xFFFF_FC00) == 0x9E66_0000 {
            // FMOV Xd, Dn
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rd = insn & 0x1F;
            self.set_x(rd, self.v[rn][0]);
            return Ok(());
        }
        if (insn & 0xFFFF_FC00) == 0x9E67_0000 {
            // FMOV Dd, Xn
            let rn = (insn >> 5) & 0x1F;
            let rd = (insn & 0x1F) as usize;
            self.v[rd] = [self.get_x(rn), 0];
            return Ok(());
        }
        // Scalar FP FMOV register-to-register (S/D)
        if (insn & 0xFFBF_FC00) == 0x1E20_4000 {
            let is_d = (insn >> 22) & 1 != 0;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rd = (insn & 0x1F) as usize;
            self.v[rd] = [if is_d { self.v[rn][0] } else { self.v[rn][0] as u32 as u64 }, 0];
            return Ok(());
        }
        // DUP (general): 0Q00_1110_000_imm5_00001_1_Rn_Rd
        if (insn & 0xBFE0_FC00) == 0x0E00_0C00 {
            let q = (insn >> 30) & 1;
            let imm5 = (insn >> 16) & 0x1F;
            let rn = (insn >> 5) & 0x1F;
            let rd = (insn & 0x1F) as usize;
            let nbytes = if q == 1 { 16 } else { 8 };
            let src = self.get_x(rn);
            let mut out = [0u8; 16];
            if (imm5 & 1) != 0 {
                let b = src as u8;
                for x in &mut out[..nbytes] { *x = b; }
            } else if (imm5 & 2) != 0 {
                let h = (src as u16).to_le_bytes();
                for c in out[..nbytes].chunks_exact_mut(2) { c.copy_from_slice(&h); }
            } else if (imm5 & 4) != 0 {
                let w = (src as u32).to_le_bytes();
                for c in out[..nbytes].chunks_exact_mut(4) { c.copy_from_slice(&w); }
            } else if (imm5 & 8) != 0 && q == 1 {
                let d = src.to_le_bytes();
                for c in out[..16].chunks_exact_mut(8) { c.copy_from_slice(&d); }
            } else {
                return Err(StepError::Undefined { pc, insn });
            }
            simd::set_bytes(&mut self.v[rd], out);
            return Ok(());
        }
        // INS (general): 0100_1110_000_imm5_00011_1_Rn_Rd
        if (insn & 0xFFE0_FC00) == 0x4E00_1C00 {
            let imm5 = (insn >> 16) & 0x1F;
            let rn = (insn >> 5) & 0x1F;
            let rd = (insn & 0x1F) as usize;
            let src = self.get_x(rn);
            let mut out = simd::get_bytes(&self.v[rd]);
            if (imm5 & 1) != 0 {
                let idx = (imm5 >> 1) as usize;
                out[idx] = src as u8;
            } else if (imm5 & 2) != 0 {
                let idx = ((imm5 >> 2) * 2) as usize;
                out[idx..idx + 2].copy_from_slice(&(src as u16).to_le_bytes());
            } else if (imm5 & 4) != 0 {
                let idx = ((imm5 >> 3) * 4) as usize;
                out[idx..idx + 4].copy_from_slice(&(src as u32).to_le_bytes());
            } else if (imm5 & 8) != 0 {
                let idx = ((imm5 >> 4) * 8) as usize;
                out[idx..idx + 8].copy_from_slice(&src.to_le_bytes());
            } else {
                return Err(StepError::Undefined { pc, insn });
            }
            simd::set_bytes(&mut self.v[rd], out);
            return Ok(());
        }
        // UMOV (general): 0Q00_1110_000_imm5_00111_1_Rn_Rd
        if (insn & 0xBFE0_FC00) == 0x0E00_3C00 {
            let q = (insn >> 30) & 1;
            let imm5 = (insn >> 16) & 0x1F;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rd = insn & 0x1F;
            let bytes = simd::get_bytes(&self.v[rn]);
            if (imm5 & 1) != 0 {
                let idx = (imm5 >> 1) as usize;
                self.set_w(rd, bytes[idx] as u32);
            } else if (imm5 & 2) != 0 {
                let idx = ((imm5 >> 2) * 2) as usize;
                self.set_w(rd, u16::from_le_bytes([bytes[idx], bytes[idx + 1]]) as u32);
            } else if (imm5 & 4) != 0 {
                let idx = ((imm5 >> 3) * 4) as usize;
                self.set_w(
                    rd,
                    u32::from_le_bytes([bytes[idx], bytes[idx + 1], bytes[idx + 2], bytes[idx + 3]]),
                );
            } else if (imm5 & 8) != 0 && q == 1 {
                let idx = ((imm5 >> 4) * 8) as usize;
                self.set_x(
                    rd,
                    u64::from_le_bytes([
                        bytes[idx],
                        bytes[idx + 1],
                        bytes[idx + 2],
                        bytes[idx + 3],
                        bytes[idx + 4],
                        bytes[idx + 5],
                        bytes[idx + 6],
                        bytes[idx + 7],
                    ]),
                );
            } else {
                return Err(StepError::Undefined { pc, insn });
            }
            return Ok(());
        }
        // INS (element): 0110_1110_000_imm5_0_imm4_1_Rn_Rd
        if (insn & 0xFFE0_8400) == 0x6E00_0400 {
            let imm5 = (insn >> 16) & 0x1F;
            let imm4 = (insn >> 11) & 0xF;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rd = (insn & 0x1F) as usize;
            let (esize, dst_idx, src_idx) = if (imm5 & 1) != 0 {
                (1usize, (imm5 >> 1) as usize, imm4 as usize)
            } else if (imm5 & 2) != 0 {
                (2, (imm5 >> 2) as usize, (imm4 >> 1) as usize)
            } else if (imm5 & 4) != 0 {
                (4, (imm5 >> 3) as usize, (imm4 >> 2) as usize)
            } else if (imm5 & 8) != 0 {
                (8, (imm5 >> 4) as usize, (imm4 >> 3) as usize)
            } else {
                return Err(StepError::Undefined { pc, insn });
            };
            let src = simd::get_bytes(&self.v[rn]);
            let mut dst = simd::get_bytes(&self.v[rd]);
            let d = dst_idx * esize;
            let s = src_idx * esize;
            dst[d..d + esize].copy_from_slice(&src[s..s + esize]);
            simd::set_bytes(&mut self.v[rd], dst);
            return Ok(());
        }
        // EXT
        if (insn & 0xBFE0_8400) == 0x2E00_0000 {
            if simd::exec_ext(&mut self.v, insn) {
                return Ok(());
            }
        }
        // Permute (UZP1/UZP2/TRN1/TRN2/ZIP1/ZIP2)
        if (insn & 0xBF20_8C00) == 0x0E00_0800 {
            if simd::exec_permute(&mut self.v, insn) {
                return Ok(());
            }
        }
        // Modified immediate (MOVI / ORR / MVNI / BIC)
        if (insn & 0x9FF8_0400) == 0x0F00_0400 {
            if simd::exec_mod_imm(&mut self.v, insn) {
                return Ok(());
            }
        }
        // Shift by immediate (SHL / USHR)
        if (insn & 0x9F80_0400) == 0x0F00_0400 && ((insn >> 19) & 0xF) != 0 {
            if simd::exec_shift_imm(&mut self.v, insn) {
                return Ok(());
            }
        }
        // TBL / TBX
        if (insn & 0xBFE0_8C00) == 0x0E00_0000 {
            if simd::exec_tbl(&mut self.v, insn) {
                return Ok(());
            }
        }
        // Across lanes (UMINV / UMAXV / ADDV)
        if (insn & 0x9F3E_0C00) == 0x0E30_0800 {
            if simd::exec_across_lanes(&mut self.v, insn) {
                return Ok(());
            }
        }
        // Two-reg misc (CNT / XTN / XTN2 / FNEG)
        if (insn & 0x9F3E_0C00) == 0x0E20_0800 {
            if simd::exec_two_reg_misc(&mut self.v, insn) {
                return Ok(());
            }
        }
        // Three different (SMULL / SMULL2 / UMULL / UMULL2)
        if (insn & 0x9F20_0C00) == 0x0E20_0000 {
            if simd::exec_three_diff(&mut self.v, insn) {
                return Ok(());
            }
        }
        // Three same (AND/ORR/EOR/BIC/ORN/BSL/BIT/BIF/ADD/SUB/MLA/MLS/MUL/CMEQ/CMHI/CMHS/CMGT/CMGE/USHL)
        if (insn & 0x9F20_0400) == 0x0E20_0400 {
            if simd::exec_three_same(&mut self.v, insn) {
                return Ok(());
            }
        }
        Err(StepError::Undefined { pc, insn })
    }
}

// ---- Bit / flag helpers ----

#[inline]
pub fn sign_extend(val: u64, bits: u32) -> u64 {
    let shift = 64 - bits;
    (((val << shift) as i64) >> shift) as u64
}

#[inline]
pub fn add_with_carry(x: u64, y: u64, carry_in: bool, is64: bool) -> (u64, u32) {
    let cin = carry_in as u64;
    if is64 {
        let usum = (x as u128) + (y as u128) + (cin as u128);
        let ssum = (x as i64 as i128) + (y as i64 as i128) + (cin as i128);
        let res = usum as u64;
        let n = (res >> 63) as u32;
        let z = (res == 0) as u32;
        let c = (usum > u64::MAX as u128) as u32;
        let v = (ssum != (res as i64 as i128)) as u32;
        (res, (n << 31) | (z << 30) | (c << 29) | (v << 28))
    } else {
        let x32 = x as u32;
        let y32 = y as u32;
        let usum = (x32 as u64) + (y32 as u64) + cin;
        let ssum = (x32 as i32 as i64) + (y32 as i32 as i64) + (cin as i64);
        let res = usum as u32;
        let n = res >> 31;
        let z = (res == 0) as u32;
        let c = (usum > u32::MAX as u64) as u32;
        let v = (ssum != (res as i32 as i64)) as u32;
        (res as u64, (n << 31) | (z << 30) | (c << 29) | (v << 28))
    }
}

#[inline]
fn logic_flags(res: u64, is64: bool) -> u32 {
    let n = if is64 { (res >> 63) as u32 } else { ((res as u32) >> 31) as u32 };
    let z = if is64 { res == 0 } else { (res as u32) == 0 } as u32;
    (n << 31) | (z << 30)
}

#[inline]
pub fn cond_holds(nzcv: u32, cond: u32) -> bool {
    let n = (nzcv >> 31) & 1 != 0;
    let z = (nzcv >> 30) & 1 != 0;
    let c = (nzcv >> 29) & 1 != 0;
    let v = (nzcv >> 28) & 1 != 0;
    let base = match cond >> 1 {
        0b000 => z,
        0b001 => c,
        0b010 => n,
        0b011 => v,
        0b100 => c && !z,
        0b101 => n == v,
        0b110 => (n == v) && !z,
        0b111 => true,
        _ => unreachable!(),
    };
    if (cond & 1) == 1 && cond != 0b1111 { !base } else { base }
}

#[inline]
fn shift_reg(val: u64, shift_type: u32, amount: u32, is64: bool) -> u64 {
    if is64 {
        let a = amount & 63;
        match shift_type {
            0 => val << a,
            1 => val >> a,
            2 => ((val as i64) >> a) as u64,
            3 => val.rotate_right(a),
            _ => unreachable!(),
        }
    } else {
        let v = val as u32;
        let a = amount & 31;
        let r = match shift_type {
            0 => v << a,
            1 => v >> a,
            2 => ((v as i32) >> a) as u32,
            3 => v.rotate_right(a),
            _ => unreachable!(),
        };
        r as u64
    }
}

#[inline]
fn extend_reg(val: u64, option: u32, shift: u32) -> u64 {
    let ext = match option {
        0 => val as u8 as u64,                 // UXTB
        1 => val as u16 as u64,                // UXTH
        2 => val as u32 as u64,                // UXTW
        3 => val,                              // UXTX
        4 => val as u8 as i8 as i64 as u64,    // SXTB
        5 => val as u16 as i16 as i64 as u64,  // SXTH
        6 => val as u32 as i32 as i64 as u64,  // SXTW
        7 => val,                              // SXTX
        _ => unreachable!(),
    };
    ext << shift
}

#[inline]
fn ror(val: u64, shift: u32, reg_size: u32) -> u64 {
    if reg_size == 64 {
        val.rotate_right(shift & 63)
    } else {
        (val as u32).rotate_right(shift & 31) as u64
    }
}

/// ARMv8 `DecodeBitMasks(immN, imms, immr, immediate, M)`.
pub fn decode_bit_masks(immn: u32, imms: u32, immr: u32, immediate: bool, reg_size: u32) -> Option<(u64, u64)> {
    let comb = (immn << 6) | (!imms & 0x3F);
    if comb == 0 {
        return None;
    }
    let len = 31 - comb.leading_zeros();
    if len < 1 {
        return None;
    }
    let esize = 1u32 << len;
    if esize > reg_size {
        return None;
    }
    let levels = esize - 1;
    let s = imms & levels;
    let r = immr & levels;
    if immediate && s == levels {
        return None;
    }
    let diff = s.wrapping_sub(r) & levels;
    let welem = if s + 1 >= 64 { u64::MAX } else { (1u64 << (s + 1)) - 1 };
    let telem = if diff + 1 >= 64 { u64::MAX } else { (1u64 << (diff + 1)) - 1 };
    let wrot = if r == 0 {
        welem
    } else if esize == 64 {
        welem.rotate_right(r)
    } else {
        let mask = (1u64 << esize) - 1;
        ((welem >> r) | (welem << (esize - r))) & mask
    };

    let mut wmask = 0u64;
    let mut tmask = 0u64;
    let mut pos = 0u32;
    while pos < reg_size {
        wmask |= wrot << pos;
        tmask |= telem << pos;
        pos += esize;
    }
    if reg_size == 32 {
        wmask &= 0xFFFF_FFFF;
        tmask &= 0xFFFF_FFFF;
    }
    Some((wmask, tmask))
}

#[inline]
fn rbit(val: u64, is64: bool) -> u64 {
    if is64 {
        val.reverse_bits()
    } else {
        (val as u32).reverse_bits() as u64
    }
}

#[inline]
fn rev16(val: u64, is64: bool) -> u64 {
    let mut res = 0u64;
    let n = if is64 { 4 } else { 2 };
    for i in 0..n {
        let h = ((val >> (i * 16)) as u16).swap_bytes() as u64;
        res |= h << (i * 16);
    }
    res
}

#[inline]
fn rev32(val: u64) -> u64 {
    let lo = (val as u32).swap_bytes() as u64;
    let hi = ((val >> 32) as u32).swap_bytes() as u64;
    lo | (hi << 32)
}
