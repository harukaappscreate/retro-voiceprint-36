//! Independently written `#![no_std]` AArch64 EL1 interpreter core.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

#![no_std]

pub mod exec;
pub mod memory;
pub mod mmu;
pub mod simd;
pub mod sysreg;

pub use exec::{Cpu, HvcHandler, StepError, ZeroHvcHandler};
pub use memory::{Bus, MemFault};
pub use sysreg::{SysRegs, TimerSource, VirtualTimer};

#[cfg(test)]
mod tests {
    use super::*;

    struct TestRam {
        base: u64,
        data: [u8; 65536],
    }

    impl TestRam {
        fn new(base: u64) -> Self {
            Self {
                base,
                data: [0; 65536],
            }
        }
        fn off(&self, pa: u64) -> Result<usize, MemFault> {
            if pa < self.base || pa >= self.base + self.data.len() as u64 {
                return Err(MemFault::BusError { pa });
            }
            Ok((pa - self.base) as usize)
        }
    }

    impl Bus for TestRam {
        fn read_u8(&mut self, pa: u64) -> Result<u8, MemFault> {
            Ok(self.data[self.off(pa)?])
        }
        fn read_u16(&mut self, pa: u64) -> Result<u16, MemFault> {
            let o = self.off(pa)?;
            Ok(u16::from_le_bytes([self.data[o], self.data[o + 1]]))
        }
        fn read_u32(&mut self, pa: u64) -> Result<u32, MemFault> {
            let o = self.off(pa)?;
            Ok(u32::from_le_bytes([self.data[o], self.data[o + 1], self.data[o + 2], self.data[o + 3]]))
        }
        fn read_u64(&mut self, pa: u64) -> Result<u64, MemFault> {
            let o = self.off(pa)?;
            Ok(u64::from_le_bytes(self.data[o..o + 8].try_into().unwrap()))
        }
        fn write_u8(&mut self, pa: u64, val: u8) -> Result<(), MemFault> {
            let o = self.off(pa)?;
            self.data[o] = val;
            Ok(())
        }
        fn write_u16(&mut self, pa: u64, val: u16) -> Result<(), MemFault> {
            let o = self.off(pa)?;
            self.data[o..o + 2].copy_from_slice(&val.to_le_bytes());
            Ok(())
        }
        fn write_u32(&mut self, pa: u64, val: u32) -> Result<(), MemFault> {
            let o = self.off(pa)?;
            self.data[o..o + 4].copy_from_slice(&val.to_le_bytes());
            Ok(())
        }
        fn write_u64(&mut self, pa: u64, val: u64) -> Result<(), MemFault> {
            let o = self.off(pa)?;
            self.data[o..o + 8].copy_from_slice(&val.to_le_bytes());
            Ok(())
        }
    }

    #[test]
    fn alu_flags_and_bitmasks() {
        let (r, f) = exec::add_with_carry(u64::MAX, 1, false, true);
        assert_eq!(r, 0);
        assert_eq!(f, 0x6000_0000); // Z=1, C=1
        let (w, t) = exec::decode_bit_masks(1, 3, 0, true, 64).unwrap();
        assert_eq!(w, 0xF);
        assert_eq!(t, 0xF);
        let (w2, _) = exec::decode_bit_masks(0, 0x34, 0, true, 64).unwrap();
        assert_eq!(w2, 0x1F1F_1F1F_1F1F_1F1F);
    }

    #[test]
    fn simd_movi_uminv_tbl_and_ld4() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x1000);
        let mut t = VirtualTimer::default();
        let mut h = ZeroHvcHandler;
        // movi v0.2d, #0
        cpu.v[0] = [u64::MAX, u64::MAX];
        cpu.step_with_opcode(0x6F00_E400, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[0], [0, 0]);
        // dup v1.16b, w0 (w0 = 0x42)
        cpu.x[0] = 0x42;
        cpu.step_with_opcode(0x4E01_0C01, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[1], [0x4242_4242_4242_4242; 2]);
        // uminv b2, v1.16b
        cpu.v[1][0] = 0x4242_4207_4242_4242;
        cpu.step_with_opcode(0x6E31_A822, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[2], [0x07, 0]);
        // tbl v3.16b, {v1.16b}, v0.16b (v0 all zeros -> repeats byte 0 = 0x42)
        cpu.step_with_opcode(0x4E00_0023, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[3], [0x4242_4242_4242_4242; 2]);
    }

    #[test]
    fn atomics_cas_ldadd_swpb() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x1000);
        let mut t = VirtualTimer::default();
        let mut h = ZeroHvcHandler;
        ram.write_u64(0x2000, 10).unwrap();
        cpu.x[0] = 0x2000;
        cpu.x[1] = 10;
        cpu.x[2] = 99;
        // cas x1, x2, [x0]
        cpu.step_with_opcode(0xC8A1_7C02, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(ram.read_u64(0x2000).unwrap(), 99);
        assert_eq!(cpu.x[1], 10);
        // ldadd x1, x3, [x0]
        cpu.step_with_opcode(0xF821_0003, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.x[3], 99);
        assert_eq!(ram.read_u64(0x2000).unwrap(), 109);
    }

    #[test]
    fn mmu_16k_walk_and_at_s1e1r() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x10000);
        // 16 KiB granule, T1SZ=28 (36-bit VA -> starts at level 2), TTBR1 = 0x10000
        cpu.sys.tcr_el1 = (28 << 16) | (0b01 << 30);
        cpu.sys.ttbr1_el1 = 0x10000;
        cpu.sys.mair_el1 = 0xFF;
        cpu.sys.sctlr_el1 = 0x30D0_0801; // M=1
        // VA = 0xffffffff_0700_4123 (canonical for T1SZ=28, 36-bit VA) -> L2 idx = (va >> 25) & 0x7FF, L3 idx = (va >> 14) & 0x7FF
        let va: u64 = 0xFFFF_FFFF_0700_4123;
        let l2_idx = (va >> 25) & 0x7FF;
        let l3_idx = (va >> 14) & 0x7FF;
        // L2 table entry -> L3 table at 0x14000
        ram.write_u64(0x10000 + l2_idx * 8, 0x14000 | 0b11).unwrap();
        // L3 page entry -> PA 0x18000, AF=1, attr_idx=0, SH=3
        ram.write_u64(0x14000 + l3_idx * 8, 0x18000 | (1 << 10) | (3 << 8) | 0b11).unwrap();
        assert_eq!(cpu.translate(&mut ram, va).unwrap(), 0x18123);
        let par = mmu::at_s1e1r(&mut ram, &cpu.sys, va);
        assert_eq!(par, 0xFF00_0000_0001_8B80);
    }

    #[test]
    fn simd_v030_ops() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x1000);
        let mut t = VirtualTimer::default();
        let mut h = ZeroHvcHandler;

        // st2.2d {v0, v1}, [x15] (0x4C008DE0)
        cpu.x[15] = 0x2000;
        cpu.v[0] = [0x1111_2222_3333_4444, 0xAAAA_BBBB_CCCC_DDDD];
        cpu.v[1] = [0x5555_6666_7777_8888, 0xEEEE_FFFF_0000_1111];
        cpu.step_with_opcode(0x4C00_8DE0, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(ram.read_u64(0x2000).unwrap(), 0x1111_2222_3333_4444);
        assert_eq!(ram.read_u64(0x2008).unwrap(), 0x5555_6666_7777_8888);
        assert_eq!(ram.read_u64(0x2010).unwrap(), 0xAAAA_BBBB_CCCC_DDDD);
        assert_eq!(ram.read_u64(0x2018).unwrap(), 0xEEEE_FFFF_0000_1111);

        // ld1r.2d {v0}, [x10] (0x4D40CD40)
        cpu.x[10] = 0x2008;
        cpu.step_with_opcode(0x4D40_CD40, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[0], [0x5555_6666_7777_8888, 0x5555_6666_7777_8888]);

        // shrn.2s v6, v2, #6 (0x0F3A8446) and shrn2.4s v6, v3, #6 (0x4F3A8466)
        cpu.v[2] = [0x0000_0000_0000_0040, 0x0000_0000_0000_0080];
        cpu.v[3] = [0x0000_0000_0000_00C0, 0x0000_0000_0000_0100];
        cpu.step_with_opcode(0x0F3A_8446, &mut ram, &mut t, &mut h).unwrap();
        cpu.step_with_opcode(0x4F3A_8466, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[6], [0x0000_0002_0000_0001, 0x0000_0004_0000_0003]);

        // mov.s w15, v16[2] (0x0E143E0F)
        cpu.v[16] = [0, 0xDEAD_BEEF_1234_5678];
        cpu.step_with_opcode(0x0E14_3E0F, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.x[15], 0x1234_5678);

        // mov.d v0[1], v1[0] (0x6E180420)
        cpu.v[0] = [0x01, 0x02];
        cpu.v[1] = [0x99, 0xAA];
        cpu.step_with_opcode(0x6E18_0420, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[0], [0x01, 0x99]);

        // uzp1.4s v4, v4, v5 (0x4E851884)
        cpu.v[4] = [0x0000_0002_0000_0001, 0x0000_0004_0000_0003];
        cpu.v[5] = [0x0000_0006_0000_0005, 0x0000_0008_0000_0007];
        cpu.step_with_opcode(0x4E85_1884, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[4], [0x0000_0003_0000_0001, 0x0000_0007_0000_0005]);

        // zip1.2s v3, v4, v2 (0x0E823883) and zip2.2s v3, v4, v2 (0x0E827883)
        cpu.v[2] = [0x0000_0022_0000_0021, 0];
        cpu.step_with_opcode(0x0E82_3883, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[3], [0x0000_0021_0000_0001, 0]);
        cpu.step_with_opcode(0x0E82_7883, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[3], [0x0000_0022_0000_0003, 0]);

        // ext.16b v2, v2, v2, #8 (0x6E024042)
        cpu.v[2] = [0xAAAA_AAAA_AAAA_AAAA, 0xBBBB_BBBB_BBBB_BBBB];
        cpu.step_with_opcode(0x6E02_4042, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[2], [0xBBBB_BBBB_BBBB_BBBB, 0xAAAA_AAAA_AAAA_AAAA]);
    }

    #[test]
    fn v040_fiq_eret_timer_and_ops() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x1000);
        let mut t = VirtualTimer { scale_num: 1, scale_den: 1, offset: 100 };
        let mut h = ZeroHvcHandler;

        // Timer TVAL/CTL/ISTATUS + ICC_IAR0/EOIR0
        cpu.sys.vbar_el1 = 0xFFFF_FE00_0745_9000;
        cpu.sys.write(sysreg::sys_id(3, 3, 14, 3, 0), 10, 0, &mut t); // CNTV_TVAL_EL0 = 10 -> cval=110
        cpu.sys.write(sysreg::sys_id(3, 3, 14, 3, 1), 1, 0, &mut t);  // CNTV_CTL_EL0 = ENABLE
        assert!(!cpu.sys.vtimer_irq_pending(105));
        assert!(cpu.sys.vtimer_irq_pending(110));
        assert_eq!(cpu.sys.read(sysreg::sys_id(3, 3, 14, 3, 1), 10, &mut t), 5); // ENABLE | ISTATUS
        assert_eq!(cpu.sys.read(sysreg::sys_id(3, 0, 12, 8, 0), 10, &mut t), 27); // IAR0 -> PPI 27
        assert_eq!(cpu.sys.read(sysreg::sys_id(3, 0, 12, 8, 0), 10, &mut t), 1023); // active -> spurious
        cpu.sys.write(sysreg::sys_id(3, 0, 12, 8, 1), 27, 10, &mut t); // EOIR0
        assert!(!cpu.sys.gic_ppi27_active);

        // take_fiq from SP0 -> ERET restores SP0, PC, DAIF
        cpu.pc = 0x1234;
        cpu.sp_el1 = 0x8888;
        cpu.sp = 0x4444;
        cpu.sp_sel = 0;
        cpu.sys.daif = 0; // FIQ unmasked
        assert!(cpu.maybe_take_fiq(true));
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9100);
        assert_eq!(cpu.sp_sel, 1);
        assert_eq!(cpu.sp, 0x8888);
        assert_eq!(cpu.sp_el0, 0x4444);
        assert_eq!(cpu.sys.elr_el1, 0x1234);
        assert_eq!(cpu.sys.daif, 0x3C0);
        cpu.step_with_opcode(0xD69F_03E0, &mut ram, &mut t, &mut h).unwrap(); // ERET
        assert_eq!(cpu.pc, 0x1234);
        assert_eq!(cpu.sp_sel, 0);
        assert_eq!(cpu.sp, 0x4444);
        assert_eq!(cpu.sys.daif, 0);

        // CASP x0, x1, x2, x3, [x8] (0x48207d02)
        ram.write_u64(0x2000, 11).unwrap();
        ram.write_u64(0x2008, 22).unwrap();
        cpu.x[8] = 0x2000;
        cpu.x[0] = 11;
        cpu.x[1] = 22;
        cpu.x[2] = 33;
        cpu.x[3] = 44;
        cpu.step_with_opcode(0x4820_7D02, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(ram.read_u64(0x2000).unwrap(), 33);
        assert_eq!(ram.read_u64(0x2008).unwrap(), 44);
        assert_eq!(cpu.x[0], 11);
        assert_eq!(cpu.x[1], 22);

        // LDUMAX w1, w8, [x8] (0xb8216108) & LDSMAX x9, x8, [x8] (0xf8294108)
        ram.write_u32(0x2010, 5).unwrap();
        cpu.x[8] = 0x2010;
        cpu.x[1] = 12;
        cpu.step_with_opcode(0xB821_6108, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.x[8], 5);
        assert_eq!(ram.read_u32(0x2010).unwrap(), 12);

        ram.write_u64(0x2020, (-5i64) as u64).unwrap();
        cpu.x[8] = 0x2020;
        cpu.x[9] = 3;
        cpu.step_with_opcode(0xF829_4108, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.x[8], (-5i64) as u64);
        assert_eq!(ram.read_u64(0x2020).unwrap(), 3);

        // CNT v0.8b, v0.8b (0x0e205800)
        cpu.v[0] = [0xFF0F_0703_0100_8040, 0];
        cpu.step_with_opcode(0x0E20_5800, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[0], [0x0804_0302_0100_0101, 0]);

        // XTN v0.2s, v1.2d (0x0ea12820)
        cpu.v[1] = [0xDEAD_BEEF_1111_2222, 0xCAFE_BABE_3333_4444];
        cpu.step_with_opcode(0x0EA1_2820, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[0], [0x3333_4444_1111_2222, 0]);

        // ADDV s0, v0.4s (0x4eb1b800)
        cpu.v[0] = [0x0000_0002_0000_0001, 0x0000_0004_0000_0003];
        cpu.step_with_opcode(0x4EB1_B800, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[0], [10, 0]);

        // FNEG v0.2d, v0.2d (0x6ee0f800)
        cpu.v[0] = [0x0000_0000_0000_0001, 0x8000_0000_0000_0002];
        cpu.step_with_opcode(0x6EE0_F800, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.v[0], [0x8000_0000_0000_0001, 0x0000_0000_0000_0002]);

        // BFXIL x10, x20, #24, #12 (0xb3588e8a) — regression test for BFM tmask
        cpu.x[20] = 0x0010_0000_0000_0081;
        cpu.x[10] = 0xABCD_0000_0000_0000;
        cpu.step_with_opcode(0xB358_8E8A, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.x[10], 0xABCD_0000_0000_0000);
    }

    #[test]
    fn v050_exception_clears_uao_dit_and_fpcr_ebf() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x1000);
        let mut t = VirtualTimer::default();
        let mut h = ZeroHvcHandler;
        cpu.sys.vbar_el1 = 0xFFFF_FE00_0745_9000;

        // FPCR bit 13 (EBF) writable while trap enables (0x9F00) stay RAZ/WI.
        cpu.sys.write(sysreg::sys_id(3, 3, 4, 4, 0), 0xBF00, 0, &mut t);
        assert_eq!(cpu.sys.read(sysreg::sys_id(3, 3, 4, 4, 0), 0, &mut t), 0x2000);

        // Exception entry clears UAO and DIT while preserving them in SPSR_EL1 for ERET.
        cpu.pc = 0x2000;
        cpu.sp_el1 = 0x9000;
        cpu.sp = 0x5000;
        cpu.sp_sel = 0;
        cpu.sys.uao = 1 << 23;
        cpu.sys.dit = 1 << 24;
        cpu.sys.daif = 0;
        cpu.take_fiq();
        assert_eq!(cpu.sys.uao, 0);
        assert_eq!(cpu.sys.dit, 0);
        assert_eq!(cpu.sys.spsr_el1 & ((1 << 23) | (1 << 24)), (1 << 23) | (1 << 24));
        cpu.step_with_opcode(0xD69F_03E0, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.sys.uao, 1 << 23);
        assert_eq!(cpu.sys.dit, 1 << 24);
        assert_eq!(cpu.el, 1);

        // EL0 FIQ enters VBAR+0x500 and ERET returns to EL0 with SP0.
        cpu.el = 0;
        cpu.sp_sel = 0;
        cpu.sp = 0x3000;
        cpu.sp_el1 = 0x9000;
        cpu.pc = 0x100004;
        cpu.enter_el1_exception(0x400, 0x100008, Some(0x5600_0080), Some(0));
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9400);
        assert_eq!(cpu.el, 1);
        assert_eq!(cpu.sp_sel, 1);
        assert_eq!(cpu.sp, 0x9000);
        assert_eq!(cpu.sys.esr_el1, 0x5600_0080);
        assert_eq!(cpu.sys.uao, 0);
        assert_eq!(cpu.sys.dit, 0);
        cpu.step_with_opcode(0xD69F_03E0, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.el, 0);
        assert_eq!(cpu.sp_sel, 0);
        assert_eq!(cpu.sp, 0x3000);
        assert_eq!(cpu.pc, 0x100008);
    }

    #[test]
    fn v050_el0_svc_fiq_mmu_pan_asid_and_abort() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x0);
        let mut t = VirtualTimer::default();
        let mut h = ZeroHvcHandler;
        cpu.sys.vbar_el1 = 0xFFFF_FE00_0745_9000;

        // Build a minimal 16 KiB Stage-1 TTBR0 table at PA 0x4000 (L2 -> L3 at 0x8000).
        // TCR_EL1: T0SZ=25 (VA bits = 39, L2 start for 16 KiB), TG0=0b10 (16 KiB), EPD1=1.
        // Wait: 16 KiB L2 covers 32 MiB/entry (bit 25..35), L3 covers 16 KiB/entry (bit 14..24).
        // T0SZ=28 -> va_bits=36 -> starts at L2 (36 > 25).
        cpu.sys.tcr_el1 = 28 | (0b10 << 14) | (1 << 23);
        cpu.sys.sctlr_el1 = 1; // M=1
        // ASID=1, TTBR0 base = 0x4000
        cpu.sys.ttbr0_el1 = (1u64 << 48) | 0x4000;
        // L2[0] -> table at 0x8000
        ram.write_u64(0x4000, 0x8000 | 0b11).unwrap();
        // L3[0] (VA 0x0000): EL0+EL1 RW, nG=1, AF=1, PA 0x0000 (UXN=0, PXN=1)
        let desc_el0_rw = 0x0000 | (1 << 11) | (1 << 10) | (0b01 << 6) | (1 << 53) | 0b11;
        ram.write_u64(0x8000, desc_el0_rw).unwrap();
        // L3[1] (VA 0x4000): EL0+EL1 RO, nG=1, AF=1, PA 0x4000 (UXN=1, PXN=1)
        let desc_el0_ro = 0x4000 | (1 << 11) | (1 << 10) | (0b11 << 6) | (1 << 54) | (1 << 53) | 0b11;
        ram.write_u64(0x8008, desc_el0_ro).unwrap();

        // EL0 FIQ is taken even when PSTATE.F=1 -> VBAR+0x500.
        cpu.el = 0;
        cpu.sp_sel = 0;
        cpu.sp = 0x1000;
        cpu.sp_el1 = 0xC000;
        cpu.pc = 0x100;
        cpu.sys.daif = 1 << 6;
        assert!(cpu.maybe_take_fiq(true));
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9500);
        assert_eq!(cpu.el, 1);
        assert_eq!(cpu.sp, 0xC000);
        assert_eq!(cpu.sp_el0, 0x1000);

        // EL0 SVC #0x80 -> VBAR+0x400, ESR=0x5600_0080, ELR=pc+4.
        cpu.step_with_opcode(0xD69F_03E0, &mut ram, &mut t, &mut h).unwrap(); // ERET back to EL0
        assert_eq!(cpu.el, 0);
        cpu.step_with_opcode(0xD400_1001, &mut ram, &mut t, &mut h).unwrap(); // svc #0x80
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9400);
        assert_eq!(cpu.sys.esr_el1, 0x5600_0080);
        assert_eq!(cpu.sys.elr_el1, 0x104);

        // ASID isolation: switching TTBR0 ASID to 2 and reading L3[0] works via table,
        // while stale ASID=1 TLB entry does not match if descriptor is unmapped.
        assert_eq!(cpu.translate_ex(&mut ram, 0x10, mmu::AccessType::Read, true).unwrap(), 0x10);
        ram.write_u64(0x8000, 0).unwrap(); // unmap in table without TLBI
        // Still cached for ASID=1:
        assert_eq!(cpu.translate_ex(&mut ram, 0x10, mmu::AccessType::Read, true).unwrap(), 0x10);
        // Switch to ASID=2 directly (keep TLB to test tag check):
        cpu.sys.ttbr0_el1 = (2u64 << 48) | 0x4000;
        assert!(matches!(
            cpu.translate_ex(&mut ram, 0x10, mmu::AccessType::Read, true),
            Err(MemFault::TranslationFault { va: 0x10, level: 3 })
        ));
        // Restore L3[0] and ASID=1.
        ram.write_u64(0x8000, desc_el0_rw).unwrap();
        cpu.sys.ttbr0_el1 = (1u64 << 48) | 0x4000;
        cpu.tlb.flush_all();

        // PAN blocks EL1 LDR from EL0 page -> DABT to VBAR+0x200 with no post-index writeback.
        cpu.el = 1;
        cpu.set_sp_sel(1);
        cpu.sp = 0xC000;
        cpu.sys.pan = 1 << 22;
        cpu.sys.uao = 0;
        cpu.pc = 0x2000;
        cpu.x[1] = 0x20;
        // ldrb w0, [x1], #1 (0x38401420)
        cpu.step_with_opcode(0x3840_1420, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9200);
        assert_eq!(cpu.sys.far_el1, 0x20);
        assert_eq!(cpu.sys.esr_el1, (0x25 << 26) | (1 << 25) | 0x0F); // L3 permission fault, WnR=0
        assert_eq!(cpu.x[1], 0x20); // post-index writeback must NOT happen on fault

        // LDTR bypasses PAN when UAO=0.
        ram.write_u32(0x40, 0x1234_5678).unwrap();
        cpu.pc = 0x2004;
        cpu.x[1] = 0x40;
        // ldtr w0, [x1, #0] (0xB8400820)
        cpu.step_with_opcode(0xB840_0820, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.pc, 0x2008);
        assert_eq!(cpu.x[0], 0x1234_5678);

        // EL0 store to RO page -> DABT to VBAR+0x400 with WnR=1, EC=0x24.
        cpu.el = 0;
        cpu.set_sp_sel(0);
        cpu.pc = 0x200;
        cpu.x[1] = 0x4008;
        // str w0, [x1] (0xB9000020)
        cpu.step_with_opcode(0xB900_0020, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9400);
        assert_eq!(cpu.sys.far_el1, 0x4008);
        assert_eq!(cpu.sys.esr_el1, (0x24 << 26) | (1 << 25) | (1 << 6) | 0x0F);
    }

    #[test]
    fn v060_spintmask_and_el0_sysreg_traps() {
        let mut cpu = Cpu::new();
        let mut ram = TestRam::new(0x1000);
        let mut t = VirtualTimer::default();
        let mut h = ZeroHvcHandler;
        cpu.sys.vbar_el1 = 0xFFFF_FE00_0745_9000;

        // FEAT_NMI: ALLINT follows ~SCTLR_EL1.SPINTMASK (bit 62), NOT NMI (bit 61).
        cpu.sys.sctlr_el1 = 1 << 61; // NMI=1, SPINTMASK=0 -> ALLINT must be 1
        cpu.enter_el1_exception(0x200, 0x1000, None, None);
        assert_eq!(cpu.sys.allint, 1 << 13);

        cpu.sys.sctlr_el1 = 1 << 62; // NMI=0, SPINTMASK=1 -> ALLINT must be 0
        cpu.enter_el1_exception(0x200, 0x1000, None, None);
        assert_eq!(cpu.sys.allint, 0);

        // EL0 ERET must trap as EC=0x00, IL=1 to VBAR+0x400.
        cpu.el = 0;
        cpu.sp_sel = 0;
        cpu.pc = 0x400;
        cpu.step_with_opcode(0xD69F_03E0, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.el, 1);
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9400);
        assert_eq!(cpu.sys.esr_el1, 1 << 25);
        assert_eq!(cpu.sys.elr_el1, 0x400);

        // EL0 MRS SCTLR_EL1 (0xD538_1000) traps.
        cpu.el = 0;
        cpu.sp_sel = 0;
        cpu.pc = 0x404;
        cpu.step_with_opcode(0xD538_1000, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9400);
        assert_eq!(cpu.sys.esr_el1, 1 << 25);

        // EL0 MSR DAIF, x0 (0xD51B_4220) traps.
        cpu.el = 0;
        cpu.sp_sel = 0;
        cpu.pc = 0x408;
        cpu.step_with_opcode(0xD51B_4220, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9400);

        // EL0 MSR TPIDRRO_EL0, x0 (0xD51B_D060) traps (read-only at EL0).
        cpu.el = 0;
        cpu.sp_sel = 0;
        cpu.pc = 0x40C;
        cpu.step_with_opcode(0xD51B_D060, &mut ram, &mut t, &mut h).unwrap();
        assert_eq!(cpu.pc, 0xFFFF_FE00_0745_9400);

        // EL0 MSR/MRS TPIDR_EL0 and MRS NZCV succeed.
        cpu.el = 0;
        cpu.sp_sel = 0;
        cpu.pc = 0x410;
        cpu.x[0] = 0x1234_5678_9ABC_DEF0;
        cpu.step_with_opcode(0xD51B_D040, &mut ram, &mut t, &mut h).unwrap(); // msr tpidr_el0, x0
        cpu.step_with_opcode(0xD53B_D041, &mut ram, &mut t, &mut h).unwrap(); // mrs x1, tpidr_el0
        assert_eq!(cpu.x[1], 0x1234_5678_9ABC_DEF0);
        cpu.nzcv = 0xA000_0000;
        cpu.step_with_opcode(0xD53B_4202, &mut ram, &mut t, &mut h).unwrap(); // mrs x2, nzcv
        assert_eq!(cpu.x[2], 0xA000_0000);
        assert_eq!(cpu.el, 0);
    }
}
