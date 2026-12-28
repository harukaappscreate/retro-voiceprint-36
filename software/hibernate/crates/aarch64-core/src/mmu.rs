//! ARMv8 Stage-1 EL1/EL0 software TLB and translation table walker (4/16/64 KiB).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! Implements ARMv8-A Stage-1 translation rules from the Architecture Reference
//! Manual: TTBR0/TTBR1 selection, EPD0/EPD1, TBI0/TBI1/TBID0/TBID1, VA bounds,
//! hierarchical APTable/PXNTable/UXNTable, Access Flag (HA), Dirty Bit Modifier
//! (HD/DBM), PAN/EPAN, WXN, ASID/nG, and AT S1E1R/W/RP/WP & S1E0R/W.

use crate::memory::{Bus, MemFault};
use crate::sysreg::SysRegs;

pub const TLB_ENTRIES: usize = 256;
const PA_MASK: u64 = 0x0000_FFFF_FFFF_F000;

pub const PERM_EL1_R: u8 = 1 << 0;
pub const PERM_EL1_W: u8 = 1 << 1;
pub const PERM_EL1_X: u8 = 1 << 2;
pub const PERM_EL0_R: u8 = 1 << 3;
pub const PERM_EL0_W: u8 = 1 << 4;
pub const PERM_EL0_X: u8 = 1 << 5;
pub const PERM_PAN_BLOCKS: u8 = 1 << 6;
pub const PERM_NG: u8 = 1 << 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessType {
    Fetch,
    Read,
    Write,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TlbEntry {
    /// Virtual page number (aligned to `page_shift`), with `u64::MAX` meaning invalid.
    pub vpn: u64,
    /// Physical base address aligned to `page_shift`.
    pub pfn_pa: u64,
    pub asid: u16,
    pub page_shift: u8,
    pub attr_idx: u8,
    pub sh: u8,
    pub perms: u8,
    pub valid: bool,
}

#[derive(Debug, Clone)]
pub struct Tlb {
    entries: [TlbEntry; TLB_ENTRIES],
}

impl Default for Tlb {
    fn default() -> Self {
        Self::new()
    }
}

impl Tlb {
    pub const fn new() -> Self {
        Self {
            entries: [TlbEntry {
                vpn: u64::MAX,
                pfn_pa: 0,
                asid: 0,
                page_shift: 14,
                attr_idx: 0,
                sh: 0,
                perms: 0,
                valid: false,
            }; TLB_ENTRIES],
        }
    }

    #[inline]
    pub fn flush_all(&mut self) {
        for e in &mut self.entries {
            e.valid = false;
        }
    }

    #[inline]
    pub fn lookup(
        &self,
        va: u64,
        asid: u16,
        access: AccessType,
        is_el0: bool,
        pan_active: bool,
    ) -> Option<u64> {
        let idx = ((va >> 14) as usize) & (TLB_ENTRIES - 1);
        let e = &self.entries[idx];
        if !e.valid {
            return None;
        }
        let mask = !((1u64 << e.page_shift) - 1);
        if (va & mask) != e.vpn {
            return None;
        }
        if (e.perms & PERM_NG) != 0 && e.asid != asid {
            return None;
        }
        let ok = match (is_el0, access) {
            (true, AccessType::Fetch) => (e.perms & PERM_EL0_X) != 0,
            (true, AccessType::Read) => (e.perms & PERM_EL0_R) != 0,
            (true, AccessType::Write) => (e.perms & PERM_EL0_W) != 0,
            (false, AccessType::Fetch) => (e.perms & PERM_EL1_X) != 0,
            (false, AccessType::Read) => {
                (e.perms & PERM_EL1_R) != 0 && !(pan_active && (e.perms & PERM_PAN_BLOCKS) != 0)
            }
            (false, AccessType::Write) => {
                (e.perms & PERM_EL1_W) != 0 && !(pan_active && (e.perms & PERM_PAN_BLOCKS) != 0)
            }
        };
        if ok {
            Some(e.pfn_pa | (va & !mask))
        } else {
            None
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn insert(
        &mut self,
        va: u64,
        pa_base: u64,
        page_shift: u8,
        attr_idx: u8,
        sh: u8,
        perms: u8,
        asid: u16,
    ) {
        let idx = ((va >> 14) as usize) & (TLB_ENTRIES - 1);
        let mask = !((1u64 << page_shift) - 1);
        self.entries[idx] = TlbEntry {
            vpn: va & mask,
            pfn_pa: pa_base & mask,
            asid,
            page_shift,
            attr_idx,
            sh,
            perms,
            valid: true,
        };
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WalkResult {
    pub pa: u64,
    pub page_shift: u8,
    pub attr_idx: u8,
    pub sh: u8,
    pub perms: u8,
    pub asid: u16,
}

#[inline]
pub fn current_asid(sys: &SysRegs) -> u16 {
    if ((sys.tcr_el1 >> 22) & 1) != 0 {
        (sys.ttbr1_el1 >> 48) as u16
    } else {
        (sys.ttbr0_el1 >> 48) as u16
    }
}

#[inline]
pub fn effective_va(sys: &SysRegs, va: u64, access: AccessType) -> u64 {
    let use_ttbr1 = ((va >> 55) & 1) != 0;
    let (tbi, tbid) = if use_ttbr1 {
        (((sys.tcr_el1 >> 38) & 1) != 0, ((sys.tcr_el1 >> 52) & 1) != 0)
    } else {
        (((sys.tcr_el1 >> 37) & 1) != 0, ((sys.tcr_el1 >> 51) & 1) != 0)
    };
    if tbi && !(access == AccessType::Fetch && tbid) {
        if use_ttbr1 {
            va | 0xFF00_0000_0000_0000
        } else {
            va & 0x00FF_FFFF_FFFF_FFFF
        }
    } else {
        va
    }
}

/// Perform an ARMv8 Stage-1 EL1/EL0 translation table walk for `va`.
pub fn walk_s1<B: Bus>(
    bus: &mut B,
    sys: &SysRegs,
    va: u64,
    access: AccessType,
    is_el0: bool,
    pan_active: bool,
) -> Result<WalkResult, MemFault> {
    let tcr = sys.tcr_el1;
    let use_ttbr1 = ((va >> 55) & 1) != 0;

    if is_el0 && use_ttbr1 {
        return Err(MemFault::TranslationFault { va, level: 0 });
    }

    let (ttbr, tsz, epd, tbi, tbid, granule_shift) = if use_ttbr1 {
        let t1sz = ((tcr >> 16) & 0x3F) as u32;
        let epd1 = ((tcr >> 23) & 1) != 0;
        let tbi1 = ((tcr >> 38) & 1) != 0;
        let tbid1 = ((tcr >> 52) & 1) != 0;
        let tg1 = ((tcr >> 30) & 0x3) as u32;
        let gs = match tg1 {
            0b10 => 12u32, // 4 KiB
            0b01 => 14u32, // 16 KiB
            0b11 => 16u32, // 64 KiB
            _ => return Err(MemFault::TranslationFault { va, level: 0 }),
        };
        (sys.ttbr1_el1, t1sz, epd1, tbi1, tbid1, gs)
    } else {
        let t0sz = (tcr & 0x3F) as u32;
        let epd0 = ((tcr >> 7) & 1) != 0;
        let tbi0 = ((tcr >> 37) & 1) != 0;
        let tbid0 = ((tcr >> 51) & 1) != 0;
        let tg0 = ((tcr >> 14) & 0x3) as u32;
        let gs = match tg0 {
            0b00 => 12u32, // 4 KiB
            0b10 => 14u32, // 16 KiB
            0b01 => 16u32, // 64 KiB
            _ => return Err(MemFault::TranslationFault { va, level: 0 }),
        };
        (sys.ttbr0_el1, t0sz, epd0, tbi0, tbid0, gs)
    };

    if epd || tsz > 48 {
        return Err(MemFault::TranslationFault { va, level: 0 });
    }

    // Validate canonical upper VA bits up to bit 55 (if TBI active for this access) or bit 63.
    let top_bit = if tbi && !(access == AccessType::Fetch && tbid) { 55u32 } else { 63u32 };
    let va_bits = 64u32.saturating_sub(tsz);
    if va_bits <= top_bit {
        let upper_shift = va_bits;
        let upper_width = top_bit - upper_shift + 1;
        let upper_mask = if upper_width >= 64 { u64::MAX } else { (1u64 << upper_width) - 1 };
        let upper = (va >> upper_shift) & upper_mask;
        let expected = if use_ttbr1 { upper_mask } else { 0 };
        if upper != expected {
            return Err(MemFault::TranslationFault { va, level: 0 });
        }
    }

    let stride = granule_shift - 3; // 9 for 4K, 11 for 16K, 13 for 64K
    let idx_mask = (1u64 << stride) - 1;

    // Determine starting lookup level per ARMv8-A rules.
    let mut level: u32 = match granule_shift {
        12 => {
            if va_bits > 39 {
                0
            } else if va_bits > 30 {
                1
            } else {
                2
            }
        }
        14 => {
            if va_bits > 47 {
                0
            } else if va_bits > 36 {
                1
            } else if va_bits > 25 {
                2
            } else {
                3
            }
        }
        16 => {
            if va_bits > 42 {
                1
            } else if va_bits > 29 {
                2
            } else {
                3
            }
        }
        _ => return Err(MemFault::TranslationFault { va, level: 0 }),
    };

    // Mask out ASID (bits 63:48) and CnP bit 0.
    let mut table_pa = ttbr & 0x0000_FFFF_FFFF_F000 & !((1u64 << granule_shift) - 1);
    if granule_shift == 14 && level == 0 {
        // Level 0 for 16 KiB resolves only 1 bit (bit 47).
        table_pa = ttbr & 0x0000_FFFF_FFFF_FFE0;
    }

    let ha = ((tcr >> 39) & 1) != 0;
    let hd = ((tcr >> 40) & 1) != 0;
    let wxn = ((sys.sctlr_el1 >> 19) & 1) != 0;
    let epan = ((sys.sctlr_el1 >> 57) & 1) != 0;
    let asid = current_asid(sys);

    let mut ap_table: u8 = 0;
    let mut pxn_table = false;
    let mut uxn_table = false;

    loop {
        let shift = granule_shift + stride * (3 - level);
        let index = (va >> shift) & idx_mask;
        let desc_pa = table_pa | (index << 3);
        let mut desc = bus.read_u64(desc_pa)?;

        let dtype = desc & 0x3;
        if dtype == 0 || dtype == 2 {
            return Err(MemFault::TranslationFault {
                va,
                level: level as u8,
            });
        }

        if level < 3 && dtype == 0b11 {
            // Table descriptor
            ap_table |= ((desc >> 61) & 3) as u8;
            pxn_table |= ((desc >> 59) & 1) != 0;
            uxn_table |= ((desc >> 60) & 1) != 0;
            table_pa = desc & PA_MASK & !((1u64 << granule_shift) - 1);
            level += 1;
            continue;
        }

        if level == 3 && dtype != 0b11 {
            return Err(MemFault::TranslationFault {
                va,
                level: level as u8,
            });
        }

        // Leaf page (level 3) or block descriptor (level 1/2).
        let af = ((desc >> 10) & 1) != 0;
        if !af {
            if ha {
                desc |= 1 << 10;
                bus.write_u64(desc_pa, desc)?;
            } else {
                return Err(MemFault::AccessFlagFault {
                    va,
                    level: level as u8,
                });
            }
        }

        let ap = ((desc >> 6) & 3) as u8;
        let ap1 = ((ap & 1) != 0) && ((ap_table & 1) == 0);
        let mut ap2 = ((ap & 2) != 0) || ((ap_table & 2) != 0);
        let dbm = ((desc >> 51) & 1) != 0;
        let pxn = ((desc >> 53) & 1) != 0 || pxn_table;
        let uxn = ((desc >> 54) & 1) != 0 || uxn_table;

        // Hardware dirty-bit update (HD=1, DBM=1, APTable[1]=0) on write to RO descriptor.
        if access == AccessType::Write && ap2 && hd && dbm && ((ap_table & 2) == 0) {
            desc &= !(1 << 7); // clear AP[2]
            bus.write_u64(desc_pa, desc)?;
            ap2 = false;
        }

        let pan_blocks = ap1 || (epan && !uxn);
        let allowed = match (is_el0, access) {
            (true, AccessType::Fetch) => ap1 && !uxn,
            (true, AccessType::Read) => ap1,
            (true, AccessType::Write) => ap1 && !ap2,
            (false, AccessType::Fetch) => !pxn && !(ap1 && !ap2) && !(wxn && !ap2),
            (false, AccessType::Read) => !(pan_active && pan_blocks),
            (false, AccessType::Write) => !ap2 && !(pan_active && pan_blocks),
        };
        if !allowed {
            return Err(MemFault::PermissionFault {
                va,
                level: level as u8,
            });
        }

        // Compute cached permission bits (keep write bit cleared if HD+DBM could still fire).
        let ng = ((desc >> 11) & 1) != 0;
        let mut perms = PERM_EL1_R;
        if !ap2 {
            perms |= PERM_EL1_W;
        }
        if !pxn && !(ap1 && !ap2) && !(wxn && !ap2) {
            perms |= PERM_EL1_X;
        }
        if ap1 {
            perms |= PERM_EL0_R;
            if !ap2 {
                perms |= PERM_EL0_W;
            }
            if !uxn {
                perms |= PERM_EL0_X;
            }
        }
        if pan_blocks {
            perms |= PERM_PAN_BLOCKS;
        }
        if ng {
            perms |= PERM_NG;
        }

        let page_shift = if level == 3 { granule_shift } else { shift };
        let page_mask = (1u64 << page_shift) - 1;
        let pa_base = desc & PA_MASK & !page_mask;
        let attr_idx = ((desc >> 2) & 7) as u8;
        let sh = ((desc >> 8) & 3) as u8;
        return Ok(WalkResult {
            pa: pa_base | (va & page_mask),
            page_shift: page_shift as u8,
            attr_idx,
            sh,
            perms,
            asid,
        });
    }
}

/// Backward-compatible EL1 read walk helper.
pub fn walk_s1e1<B: Bus>(bus: &mut B, sys: &SysRegs, va: u64) -> Result<WalkResult, MemFault> {
    walk_s1(bus, sys, va, AccessType::Read, false, false)
}

/// Execute `AT S1E1R/W/RP/WP` or `AT S1E0R/W` and return the resulting `PAR_EL1` value.
pub fn at_s1<B: Bus>(
    bus: &mut B,
    sys: &SysRegs,
    va: u64,
    access: AccessType,
    is_el0: bool,
    pan_active: bool,
) -> u64 {
    if (sys.sctlr_el1 & 1) == 0 {
        let pa = va & 0x0000_FFFF_FFFF_F000;
        return pa | (0xFFu64 << 56);
    }
    match walk_s1(bus, sys, va, access, is_el0, pan_active) {
        Ok(res) => {
            let attr = ((sys.mair_el1 >> ((res.attr_idx as u32) * 8)) & 0xFF) as u64;
            let pa_field = res.pa & 0x0000_FFFF_FFFF_F000;
            let sh_field = (res.sh as u64) << 7;
            // Match QEMU ARMv8 PAR_EL1 (F=0): bit 11 (RES1/LPAE) and bit 9 (NS=1) set.
            (attr << 56) | pa_field | (1u64 << 11) | (1u64 << 9) | sh_field
        }
        Err(fault) => {
            if let Some(fsc) = fault.fsc() {
                // F=1, bit 11 (RES1/LPAE), FST = fsc
                1 | (1u64 << 11) | ((fsc as u64) << 1)
            } else {
                1 | (1u64 << 11) | (0b00_1100u64 << 1)
            }
        }
    }
}

/// Execute `AT S1E1R, <Xt>` and return the resulting `PAR_EL1` value.
pub fn at_s1e1r<B: Bus>(bus: &mut B, sys: &SysRegs, va: u64) -> u64 {
    at_s1(bus, sys, va, AccessType::Read, false, false)
}
