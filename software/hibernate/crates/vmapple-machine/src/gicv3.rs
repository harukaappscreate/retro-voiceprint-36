//! Minimal ARM GICv3 distributor + redistributor model (`#![no_std]`).
//!
//! Matches QEMU `virt,gic-version=3` reset/transition values for XNU `VMAPPLE`.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

pub const GICD_BASE: u64 = 0x0800_0000;
pub const GICD_SIZE: u64 = 0x0001_0000;
pub const GICR_BASE: u64 = 0x080A_0000;
pub const GICR_SIZE: u64 = 0x00F6_0000;

#[derive(Debug, Clone)]
pub struct GicV3 {
    pub gicd_ctlr: u32,
    pub gicr_waker: u32,
    pub gicr_igroupr0: u32,
    pub gicr_isenabler0: u32,
}

impl Default for GicV3 {
    fn default() -> Self {
        Self::new()
    }
}

impl GicV3 {
    pub const fn new() -> Self {
        Self {
            gicd_ctlr: 0x50,     // ARE_S | ARE_NS (matches QEMU virt gic-version=3)
            gicr_waker: 0x6,     // ChildrenAsleep | ProcessorSleep
            gicr_igroupr0: 0,
            gicr_isenabler0: 0,
        }
    }

    pub fn read_dist_u32(&self, off: u64) -> u32 {
        match off {
            0x0000 => self.gicd_ctlr,
            0x0004 => 0x0000_0003, // GICD_TYPER minimal
            0x0008 => 0x0400_043B, // GICD_IIDR (ARM)
            _ => 0,
        }
    }

    pub fn write_dist_u32(&mut self, off: u64, val: u32) {
        if off == 0x0000 {
            // Preserve RO ARE bits (0x50) and latch enable bits.
            self.gicd_ctlr = (self.gicd_ctlr & 0x50) | (val & 0x3);
        }
    }

    pub fn read_redist_u32(&self, off: u64) -> u32 {
        match off {
            0x00008 => 0x0100_0011, // GICR_TYPER low: Last=1, Physical_LPIs=1
            0x0000C => 0x0000_0000, // GICR_TYPER high: affinity 0
            0x00014 => self.gicr_waker,
            0x10080 => self.gicr_igroupr0,
            0x10100 => self.gicr_isenabler0,
            0x10180 => self.gicr_isenabler0,
            _ => 0,
        }
    }

    pub fn read_redist_u64(&self, off: u64) -> u64 {
        match off {
            0x00008 => 0x0000_0000_0100_0011,
            _ => {
                let lo = self.read_redist_u32(off) as u64;
                let hi = self.read_redist_u32(off.wrapping_add(4)) as u64;
                lo | (hi << 32)
            }
        }
    }

    pub fn write_redist_u32(&mut self, off: u64, val: u32) {
        match off {
            0x00014 => {
                // Clearing ProcessorSleep (bit 1) wakes the redistributor -> clear ChildrenAsleep (bit 2).
                if (val & 0x2) == 0 {
                    self.gicr_waker = 0;
                } else {
                    self.gicr_waker = 0x6;
                }
            }
            0x10080 => self.gicr_igroupr0 = val,
            0x10100 => self.gicr_isenabler0 |= val,
            0x10180 => self.gicr_isenabler0 &= !val,
            _ => {}
        }
    }
}
