//! Sparse 16 KiB Copy-on-Write guest RAM backed by Flash XIP (RO) + PSRAM pool (RW).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! Designed for ESP32-S3 N16R8 (16 MB Flash + 8 MB Octal PSRAM, no SD card needed for
//! early XNU boot):
//! - Unmodified reads inside `[phys_base, phys_base + flash_img.len())` come directly
//!   from Flash XIP without allocating PSRAM.
//! - Reads from unallocated pages outside the Flash image return zero without allocation.
//! - Writes targeting strictly immutable Flash RO ranges return `MemFault::ReadOnlyWrite`
//!   instead of silently dropping data.
//! - Writes to writable pages allocate a 16 KiB PSRAM slot on first write (CoW copy from
//!   Flash if overlapping `flash_img`, otherwise zero-filled).

use aarch64_core::MemFault;

use crate::GuestRam;

pub const PAGE_SHIFT: u32 = 14;
pub const PAGE_SIZE: usize = 1 << PAGE_SHIFT; // 16 KiB
const PAGE_MASK: usize = PAGE_SIZE - 1;
/// 64 MiB guest RAM / 16 KiB = 4,096 page table entries (8 KiB in internal DRAM).
pub const MAX_GUEST_PAGES: usize = 4096;
const UNALLOC: u16 = u16::MAX;

pub struct SparseBootRam<'a> {
    ram_base: u64,
    ram_size: u64,
    phys_base: u64,
    flash_img: &'a [u8],
    ro_ranges: &'a [(u64, u64)],
    psram_pool: &'a mut [u8],
    page_slot: [u16; MAX_GUEST_PAGES],
    pub allocated_slots: u16,
    pub max_slots: u16,
    pub cow_copies: u32,
    pub zero_allocs: u32,
}

impl<'a> SparseBootRam<'a> {
    pub fn new(
        ram_base: u64,
        ram_size: u64,
        phys_base: u64,
        flash_img: &'a [u8],
        ro_ranges: &'a [(u64, u64)],
        psram_pool: &'a mut [u8],
    ) -> Self {
        let max_slots = (psram_pool.len() / PAGE_SIZE).min((UNALLOC as usize) - 1) as u16;
        let need_pages = (ram_size as usize).div_ceil(PAGE_SIZE);
        assert!(
            need_pages <= MAX_GUEST_PAGES,
            "guest RAM exceeds MAX_GUEST_PAGES"
        );
        Self {
            ram_base,
            ram_size,
            phys_base,
            flash_img,
            ro_ranges,
            psram_pool,
            page_slot: [UNALLOC; MAX_GUEST_PAGES],
            allocated_slots: 0,
            max_slots,
            cow_copies: 0,
            zero_allocs: 0,
        }
    }

    #[inline]
    pub fn is_ro(&self, pa: u64) -> bool {
        for &(start, end) in self.ro_ranges {
            if pa >= start && pa < end {
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn is_page_allocated(&self, page_idx: usize) -> bool {
        page_idx < MAX_GUEST_PAGES && self.page_slot[page_idx] != UNALLOC
    }

    #[inline]
    pub fn page_count(&self) -> usize {
        (self.ram_size as usize).div_ceil(PAGE_SIZE)
    }

    #[inline]
    pub fn ram_base(&self) -> u64 {
        self.ram_base
    }

    #[inline]
    fn check_bounds(&self, pa: u64, len: usize) -> Result<usize, MemFault> {
        if pa < self.ram_base {
            return Err(MemFault::BusError { pa });
        }
        let rel = pa - self.ram_base;
        let end = rel
            .checked_add(len as u64)
            .ok_or(MemFault::BusError { pa })?;
        if end > self.ram_size {
            return Err(MemFault::BusError { pa });
        }
        Ok(rel as usize)
    }

    #[inline]
    fn ensure_writable_slot(&mut self, page_idx: usize, fault_pa: u64) -> Result<u16, MemFault> {
        let cur = self.page_slot[page_idx];
        if cur != UNALLOC {
            return Ok(cur);
        }
        if self.allocated_slots >= self.max_slots {
            return Err(MemFault::BusError { pa: fault_pa });
        }
        let slot = self.allocated_slots;
        self.allocated_slots += 1;
        let dst_off = (slot as usize) * PAGE_SIZE;
        let dst = &mut self.psram_pool[dst_off..dst_off + PAGE_SIZE];

        let page_pa_start = self.ram_base + (page_idx as u64) * (PAGE_SIZE as u64);
        let page_pa_end = page_pa_start + (PAGE_SIZE as u64);
        let img_start = self.phys_base;
        let img_end = self.phys_base + (self.flash_img.len() as u64);

        if page_pa_start < img_end && page_pa_end > img_start {
            // Overlap with Flash image: zero first, then copy overlapping bytes.
            dst.fill(0);
            let copy_pa_s = page_pa_start.max(img_start);
            let copy_pa_e = page_pa_end.min(img_end);
            let dst_s = (copy_pa_s - page_pa_start) as usize;
            let src_s = (copy_pa_s - img_start) as usize;
            let n = (copy_pa_e - copy_pa_s) as usize;
            dst[dst_s..dst_s + n].copy_from_slice(&self.flash_img[src_s..src_s + n]);
            self.cow_copies += 1;
        } else {
            dst.fill(0);
            self.zero_allocs += 1;
        }

        self.page_slot[page_idx] = slot;
        Ok(slot)
    }

    #[inline]
    fn read_in_page(&self, page_idx: usize, page_off: usize, pa: u64, out: &mut [u8]) {
        let len = out.len();
        let slot = self.page_slot[page_idx];
        if slot != UNALLOC {
            let src_off = (slot as usize) * PAGE_SIZE + page_off;
            out.copy_from_slice(&self.psram_pool[src_off..src_off + len]);
            return;
        }
        let img_end = self.phys_base + (self.flash_img.len() as u64);
        if pa >= self.phys_base && pa + (len as u64) <= img_end {
            let src_off = (pa - self.phys_base) as usize;
            out.copy_from_slice(&self.flash_img[src_off..src_off + len]);
            return;
        }
        // Handle partial boundary overlap with Flash image or pure zero page.
        out.fill(0);
        if pa < img_end && pa + (len as u64) > self.phys_base {
            let copy_s = pa.max(self.phys_base);
            let copy_e = (pa + len as u64).min(img_end);
            let dst_s = (copy_s - pa) as usize;
            let src_s = (copy_s - self.phys_base) as usize;
            let n = (copy_e - copy_s) as usize;
            out[dst_s..dst_s + n].copy_from_slice(&self.flash_img[src_s..src_s + n]);
        }
    }

    #[inline]
    fn read_bytes(&self, pa: u64, out: &mut [u8]) -> Result<(), MemFault> {
        let rel = self.check_bounds(pa, out.len())?;
        let page_off = rel & PAGE_MASK;
        if page_off + out.len() <= PAGE_SIZE {
            self.read_in_page(rel >> PAGE_SHIFT, page_off, pa, out);
            return Ok(());
        }
        for (i, byte) in out.iter_mut().enumerate() {
            let bpa = pa + i as u64;
            let brel = rel + i;
            let mut tmp = [0u8; 1];
            self.read_in_page(brel >> PAGE_SHIFT, brel & PAGE_MASK, bpa, &mut tmp);
            *byte = tmp[0];
        }
        Ok(())
    }

    #[inline]
    fn write_bytes(&mut self, pa: u64, data: &[u8], full_val: u64) -> Result<(), MemFault> {
        let len = data.len();
        let rel = self.check_bounds(pa, len)?;
        // Check RO on EVERY byte before mutating any byte so cross-page writes never tear.
        for i in 0..len {
            let bpa = pa + i as u64;
            if self.is_ro(bpa) {
                return Err(MemFault::ReadOnlyWrite {
                    pa: bpa,
                    size: len as u8,
                    val: full_val,
                });
            }
        }
        let page_off = rel & PAGE_MASK;
        if page_off + len <= PAGE_SIZE {
            let slot = self.ensure_writable_slot(rel >> PAGE_SHIFT, pa)?;
            let dst_off = (slot as usize) * PAGE_SIZE + page_off;
            self.psram_pool[dst_off..dst_off + len].copy_from_slice(data);
            return Ok(());
        }
        for (i, &b) in data.iter().enumerate() {
            let bpa = pa + i as u64;
            let brel = rel + i;
            let slot = self.ensure_writable_slot(brel >> PAGE_SHIFT, bpa)?;
            let dst_off = (slot as usize) * PAGE_SIZE + (brel & PAGE_MASK);
            self.psram_pool[dst_off] = b;
        }
        Ok(())
    }
}

impl<'a> GuestRam for SparseBootRam<'a> {
    #[inline]
    fn read_u8(&mut self, pa: u64) -> Result<u8, MemFault> {
        let mut b = [0u8; 1];
        self.read_bytes(pa, &mut b)?;
        Ok(b[0])
    }

    #[inline]
    fn read_u16(&mut self, pa: u64) -> Result<u16, MemFault> {
        let mut b = [0u8; 2];
        self.read_bytes(pa, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }

    #[inline]
    fn read_u32(&mut self, pa: u64) -> Result<u32, MemFault> {
        let mut b = [0u8; 4];
        self.read_bytes(pa, &mut b)?;
        Ok(u32::from_le_bytes(b))
    }

    #[inline]
    fn read_u64(&mut self, pa: u64) -> Result<u64, MemFault> {
        let mut b = [0u8; 8];
        self.read_bytes(pa, &mut b)?;
        Ok(u64::from_le_bytes(b))
    }

    #[inline]
    fn write_u8(&mut self, pa: u64, val: u8) -> Result<(), MemFault> {
        self.write_bytes(pa, &[val], val as u64)
    }

    #[inline]
    fn write_u16(&mut self, pa: u64, val: u16) -> Result<(), MemFault> {
        self.write_bytes(pa, &val.to_le_bytes(), val as u64)
    }

    #[inline]
    fn write_u32(&mut self, pa: u64, val: u32) -> Result<(), MemFault> {
        self.write_bytes(pa, &val.to_le_bytes(), val as u64)
    }

    #[inline]
    fn write_u64(&mut self, pa: u64, val: u64) -> Result<(), MemFault> {
        self.write_bytes(pa, &val.to_le_bytes(), val)
    }
}
