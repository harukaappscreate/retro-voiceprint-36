//! Minimal ARM PL011 UART model at `0x0900_0000` (`#![no_std]`).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

pub const PL011_BASE: u64 = 0x0900_0000;
pub const PL011_SIZE: u64 = 0x1000;
pub const PL011_RX_CAP: usize = 256;

const BANNER_PREFIX: &[u8] = b"Darwin Kernel Version ";
const VM_PAGE_PREFIX: &[u8] = b"vm_page_bootstrap:";
const BSD_COPY_PREFIX: &[u8] = b"Copyright (c) 1982";
const HELLO_PREFIX: &[u8] = b"hello from haruka_apps";
pub(crate) const OSC_BUF_CAP: usize = 64;

/// Audio DMA doorbell emitted over PL011 TX as:
/// `\x1b]A,<va_hex>,<nsamp_dec>,<fnv32_hex>\x07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioDoorbell {
    pub va: u64,
    pub samples: u32,
    pub fnv32: u32,
}

/// Audio-start progress doorbell emitted over PL011 TX before synthesis starts as:
/// `\x1b]S,<buf_va_hex>,<len_va_hex>,<total_samples_dec>\x07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioStart {
    pub buf_va: u64,
    pub len_va: u64,
    pub total_samples: u32,
}

/// Optional sink receiving bytes emitted on PL011 `UARTDR`.
pub trait Pl011Sink {
    fn write_byte(&mut self, b: u8);
}

impl Pl011Sink for () {
    #[inline]
    fn write_byte(&mut self, _b: u8) {}
}

/// Minimal PL011 state with RX FIFO, TX output line capture, and prompt detection.
#[derive(Debug, Clone)]
pub struct Pl011 {
    pub cr: u32,
    pub lcr_h: u32,
    pub ibrd: u32,
    pub fbrd: u32,
    pub imsc: u32,
    pub rx_buf: [u8; PL011_RX_CAP],
    pub rx_head: usize,
    pub rx_tail: usize,
    pub rx_count: usize,
    pub rx_popped: u64,
    pub line_buf: [u8; 256],
    pub line_len: usize,
    pub banner_buf: [u8; 256],
    pub banner_len: usize,
    pub banner_seen: bool,
    pub vm_page_buf: [u8; 256],
    pub vm_page_len: usize,
    pub vm_page_seen: bool,
    pub bsd_copy_buf: [u8; 256],
    pub bsd_copy_len: usize,
    pub bsd_copy_seen: bool,
    pub hello_buf: [u8; 256],
    pub hello_len: usize,
    pub hello_seen: bool,
    pub prompt_count: u32,
    pub tx_bytes: u64,
    pub(crate) osc_state: u8, // 0=idle, 1=saw ESC, 2=inside OSC payload
    pub(crate) osc_buf: [u8; OSC_BUF_CAP],
    pub(crate) osc_len: usize,
    pub(crate) pending_audio: Option<AudioDoorbell>,
    pub(crate) pending_audio_start: Option<AudioStart>,
    pub audio_events: u32,
}

impl Default for Pl011 {
    fn default() -> Self {
        Self::new()
    }
}

impl Pl011 {
    pub const fn new() -> Self {
        Self {
            cr: 0x0300,
            lcr_h: 0,
            ibrd: 0,
            fbrd: 0,
            imsc: 0,
            rx_buf: [0; PL011_RX_CAP],
            rx_head: 0,
            rx_tail: 0,
            rx_count: 0,
            rx_popped: 0,
            line_buf: [0; 256],
            line_len: 0,
            banner_buf: [0; 256],
            banner_len: 0,
            banner_seen: false,
            vm_page_buf: [0; 256],
            vm_page_len: 0,
            vm_page_seen: false,
            bsd_copy_buf: [0; 256],
            bsd_copy_len: 0,
            bsd_copy_seen: false,
            hello_buf: [0; 256],
            hello_len: 0,
            hello_seen: false,
            prompt_count: 0,
            tx_bytes: 0,
            osc_state: 0,
            osc_buf: [0; OSC_BUF_CAP],
            osc_len: 0,
            pending_audio: None,
            pending_audio_start: None,
            audio_events: 0,
        }
    }

    #[inline]
    pub fn take_pending_audio(&mut self) -> Option<AudioDoorbell> {
        self.pending_audio.take()
    }

    #[inline]
    pub fn take_pending_audio_start(&mut self) -> Option<AudioStart> {
        self.pending_audio_start.take()
    }

    fn feed_osc(&mut self, b: u8) -> bool {
        match self.osc_state {
            0 => {
                if b == 0x1B {
                    self.osc_state = 1;
                    true
                } else {
                    false
                }
            }
            1 => {
                if b == b']' {
                    self.osc_state = 2;
                    self.osc_len = 0;
                    true
                } else if b != 0x1B {
                    self.osc_state = 0;
                    false
                } else {
                    true
                }
            }
            _ => {
                if b == 0x07 {
                    let payload = &self.osc_buf[..self.osc_len];
                    if let Some(req) = parse_audio_osc(payload) {
                        self.pending_audio = Some(req);
                        self.audio_events = self.audio_events.wrapping_add(1);
                    } else if let Some(st) = parse_audio_start_osc(payload) {
                        self.pending_audio_start = Some(st);
                    }
                    self.osc_state = 0;
                    self.osc_len = 0;
                } else if b == 0x1B {
                    self.osc_state = 1;
                    self.osc_len = 0;
                } else if self.osc_len < OSC_BUF_CAP {
                    self.osc_buf[self.osc_len] = b;
                    self.osc_len += 1;
                } else {
                    self.osc_state = 0;
                    self.osc_len = 0;
                }
                true
            }
        }
    }

    #[inline]
    pub fn rx_empty(&self) -> bool {
        self.rx_count == 0
    }

    #[inline]
    pub fn rx_full(&self) -> bool {
        self.rx_count >= PL011_RX_CAP
    }

    #[inline]
    pub fn push_rx(&mut self, b: u8) -> bool {
        if self.rx_count >= PL011_RX_CAP {
            return false;
        }
        self.rx_buf[self.rx_tail] = b;
        self.rx_tail = (self.rx_tail + 1) % PL011_RX_CAP;
        self.rx_count += 1;
        true
    }

    pub fn push_rx_bytes(&mut self, bytes: &[u8]) -> usize {
        let mut n = 0usize;
        for &b in bytes {
            if self.push_rx(b) {
                n += 1;
            } else {
                break;
            }
        }
        n
    }

    #[inline]
    pub fn pop_rx(&mut self) -> Option<u8> {
        if self.rx_count == 0 {
            return None;
        }
        let b = self.rx_buf[self.rx_head];
        self.rx_head = (self.rx_head + 1) % PL011_RX_CAP;
        self.rx_count -= 1;
        self.rx_popped = self.rx_popped.wrapping_add(1);
        Some(b)
    }

    pub fn banner_str(&self) -> Option<&str> {
        if self.banner_seen {
            core::str::from_utf8(&self.banner_buf[..self.banner_len]).ok()
        } else {
            None
        }
    }

    pub fn vm_page_str(&self) -> Option<&str> {
        if self.vm_page_seen {
            core::str::from_utf8(&self.vm_page_buf[..self.vm_page_len]).ok()
        } else {
            None
        }
    }

    pub fn bsd_copy_str(&self) -> Option<&str> {
        if self.bsd_copy_seen {
            core::str::from_utf8(&self.bsd_copy_buf[..self.bsd_copy_len]).ok()
        } else {
            None
        }
    }

    pub fn hello_str(&self) -> Option<&str> {
        if self.hello_seen {
            core::str::from_utf8(&self.hello_buf[..self.hello_len]).ok()
        } else {
            None
        }
    }

    pub fn read(&mut self, off: u64) -> u32 {
        match off {
            0x00 => self.pop_rx().unwrap_or(0) as u32, // UARTDR
            0x04 => 0,                                 // UARTRSR
            0x18 => {
                // UARTFR: TXFE (bit 7) | RXFF (bit 6) | RXFE (bit 4)
                0x80 | (if self.rx_full() { 0x40 } else { 0 })
                    | (if self.rx_empty() { 0x10 } else { 0 })
            }
            0x24 => self.ibrd,
            0x28 => self.fbrd,
            0x2C => self.lcr_h,
            0x30 => self.cr,
            0x38 => self.imsc,
            0x3C => if self.rx_empty() { 0 } else { 0x10 }, // UARTRIS (RXRIS bit 4)
            0x40 => (if self.rx_empty() { 0 } else { 0x10 }) & self.imsc, // UARTMIS
            // PrimeCell IDs for PL011
            0xFE0 => 0x11,
            0xFE4 => 0x10,
            0xFE8 => 0x14,
            0xFEC => 0x00,
            0xFF0 => 0x0D,
            0xFF4 => 0xF0,
            0xFF8 => 0x05,
            0xFFC => 0xB1,
            _ => 0,
        }
    }

    pub fn write<S: Pl011Sink>(&mut self, off: u64, val: u32, sink: &mut S) {
        match off {
            0x00 => {
                let b = (val & 0xFF) as u8;
                self.tx_bytes = self.tx_bytes.wrapping_add(1);
                sink.write_byte(b);
                if self.feed_osc(b) {
                    return;
                }
                if b == b'\r' {
                    return;
                }
                if b == b'\n' {
                    if !self.banner_seen && contains_bytes(&self.line_buf[..self.line_len], BANNER_PREFIX) {
                        self.banner_seen = true;
                        self.banner_len = self.line_len;
                        self.banner_buf[..self.line_len].copy_from_slice(&self.line_buf[..self.line_len]);
                    }
                    if !self.vm_page_seen && contains_bytes(&self.line_buf[..self.line_len], VM_PAGE_PREFIX) {
                        self.vm_page_seen = true;
                        self.vm_page_len = self.line_len;
                        self.vm_page_buf[..self.line_len].copy_from_slice(&self.line_buf[..self.line_len]);
                    }
                    if !self.bsd_copy_seen && contains_bytes(&self.line_buf[..self.line_len], BSD_COPY_PREFIX) {
                        self.bsd_copy_seen = true;
                        self.bsd_copy_len = self.line_len;
                        self.bsd_copy_buf[..self.line_len].copy_from_slice(&self.line_buf[..self.line_len]);
                    }
                    if !self.hello_seen && contains_bytes(&self.line_buf[..self.line_len], HELLO_PREFIX) {
                        self.hello_seen = true;
                        self.hello_len = self.line_len;
                        self.hello_buf[..self.line_len].copy_from_slice(&self.line_buf[..self.line_len]);
                    }
                    self.line_len = 0;
                } else if self.line_len < self.line_buf.len() {
                    self.line_buf[self.line_len] = b;
                    self.line_len += 1;
                    // Detect shell prompt "> " emitted without trailing newline.
                    if self.line_len == 2 && &self.line_buf[..2] == b"> " {
                        self.prompt_count = self.prompt_count.wrapping_add(1);
                    }
                }
            }
            0x24 => self.ibrd = val,
            0x28 => self.fbrd = val,
            0x2C => self.lcr_h = val,
            0x30 => self.cr = val,
            0x38 => self.imsc = val,
            _ => {}
        }
    }
}

fn parse_audio_start_osc(payload: &[u8]) -> Option<AudioStart> {
    if payload.len() < 7 || payload[0] != b'S' || payload[1] != b',' {
        return None;
    }
    let mut parts = payload[2..].split(|&c| c == b',');
    let buf_s = core::str::from_utf8(parts.next()?).ok()?;
    let len_s = core::str::from_utf8(parts.next()?).ok()?;
    let tot_s = core::str::from_utf8(parts.next()?).ok()?;
    if parts.next().is_some() {
        return None;
    }
    let buf_va = u64::from_str_radix(buf_s, 16).ok()?;
    let len_va = u64::from_str_radix(len_s, 16).ok()?;
    let total_samples = tot_s.parse::<u32>().ok()?;
    Some(AudioStart { buf_va, len_va, total_samples })
}

fn parse_audio_osc(payload: &[u8]) -> Option<AudioDoorbell> {
    if payload.len() < 7 || payload[0] != b'A' || payload[1] != b',' {
        return None;
    }
    let mut parts = payload[2..].split(|&c| c == b',');
    let va_s = core::str::from_utf8(parts.next()?).ok()?;
    let ns_s = core::str::from_utf8(parts.next()?).ok()?;
    let fnv_s = core::str::from_utf8(parts.next()?).ok()?;
    if parts.next().is_some() {
        return None;
    }
    let va = u64::from_str_radix(va_s, 16).ok()?;
    let samples = ns_s.parse::<u32>().ok()?;
    let fnv32 = u32::from_str_radix(fnv_s, 16).ok()?;
    Some(AudioDoorbell { va, samples, fnv32 })
}

pub fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for &b in bytes {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.len() > haystack.len() {
        return false;
    }
    for i in 0..=(haystack.len() - needle.len()) {
        if &haystack[i..i + needle.len()] == needle {
            return true;
        }
    }
    false
}
