//! Physical memory bus trait and fault types for `aarch64-core`.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

/// Fault raised by memory translation or physical bus access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemFault {
    AddressSizeFault { va: u64, level: u8 },
    TranslationFault { va: u64, level: u8 },
    AccessFlagFault { va: u64, level: u8 },
    PermissionFault { va: u64, level: u8 },
    BusError { pa: u64 },
    ReadOnlyWrite { pa: u64, size: u8, val: u64 },
    DecompressCorrupt { pa: u64, expected: u64, got: u64 },
}

impl MemFault {
    /// Return the ARMv8-A DFSC/IFSC/FST code for architectural Stage-1 MMU faults,
    /// or `None` for host/fatal errors (`BusError`, `ReadOnlyWrite`, `DecompressCorrupt`).
    #[inline]
    pub fn fsc(&self) -> Option<u8> {
        match *self {
            MemFault::AddressSizeFault { level, .. } => Some(0x00 | (level & 3)),
            MemFault::TranslationFault { level, .. } => Some(0x04 | (level & 3)),
            MemFault::AccessFlagFault { level, .. } => Some(0x08 | (level & 3)),
            MemFault::PermissionFault { level, .. } => Some(0x0C | (level & 3)),
            MemFault::BusError { .. }
            | MemFault::ReadOnlyWrite { .. }
            | MemFault::DecompressCorrupt { .. } => None,
        }
    }

    #[inline]
    pub fn fault_va(&self) -> Option<u64> {
        match *self {
            MemFault::AddressSizeFault { va, .. }
            | MemFault::TranslationFault { va, .. }
            | MemFault::AccessFlagFault { va, .. }
            | MemFault::PermissionFault { va, .. } => Some(va),
            MemFault::BusError { .. }
            | MemFault::ReadOnlyWrite { .. }
            | MemFault::DecompressCorrupt { .. } => None,
        }
    }
}

/// Physical address space implemented by the host machine (`VmAppleBus`, etc.).
pub trait Bus {
    fn read_u8(&mut self, pa: u64) -> Result<u8, MemFault>;
    fn read_u16(&mut self, pa: u64) -> Result<u16, MemFault>;
    fn read_u32(&mut self, pa: u64) -> Result<u32, MemFault>;
    fn read_u64(&mut self, pa: u64) -> Result<u64, MemFault>;

    fn write_u8(&mut self, pa: u64, val: u8) -> Result<(), MemFault>;
    fn write_u16(&mut self, pa: u64, val: u16) -> Result<(), MemFault>;
    fn write_u32(&mut self, pa: u64, val: u32) -> Result<(), MemFault>;
    fn write_u64(&mut self, pa: u64, val: u64) -> Result<(), MemFault>;

    #[inline]
    fn read_u128(&mut self, pa: u64) -> Result<u128, MemFault> {
        let lo = self.read_u64(pa)? as u128;
        let hi = self.read_u64(pa.wrapping_add(8))? as u128;
        Ok(lo | (hi << 64))
    }

    #[inline]
    fn write_u128(&mut self, pa: u64, val: u128) -> Result<(), MemFault> {
        self.write_u64(pa, val as u64)?;
        self.write_u64(pa.wrapping_add(8), (val >> 64) as u64)
    }

    #[inline]
    fn fetch_u32(&mut self, pa: u64) -> Result<u32, MemFault> {
        self.read_u32(pa)
    }
}
