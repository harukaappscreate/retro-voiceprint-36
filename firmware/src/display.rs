//! The screen: ST7789VI, 320 x 240, SPI at 40 MHz (NHD-2.8-240320AF-CSXP-F),
//! lying on its side, its film to the right.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

use esp_hal::dma::DmaTxBuf;
use esp_hal::gpio::Output;
use esp_hal::spi::master::SpiDma;
use esp_hal::time::{Duration, Instant};
use esp_hal::Blocking;
use voicebox::screen::{Area, COLORS_565, H, W};

/// Bytes sent at once: eight rows, 1 ms.
pub const PART_BYTES: usize = W * 8 * 2;

pub struct Lcd {
    spi: SpiDma<'static, Blocking>,
    dc: Output<'static>,
    rst: Output<'static>,
    out: [u8; PART_BYTES],
}

fn pause(ms: u64) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {}
}

impl Lcd {
    pub fn new(spi: SpiDma<'static, Blocking>, rx: esp_hal::dma::DmaRxBuf, tx: DmaTxBuf, dc: Output<'static>, rst: Output<'static>) -> Self {
        Lcd { spi: spi.with_buffers(rx, tx), dc, rst, out: [0; PART_BYTES] }
    }
    fn cmd(&mut self, c: u8, data: &[u8]) {
        self.dc.set_low();
        let _ = self.spi.write(&[c]);
        self.dc.set_high();
        if !data.is_empty() {
            let _ = self.spi.write(data);
        }
    }

    pub fn init(&mut self) {
        self.rst.set_high();
        pause(5);
        self.rst.set_low();
        pause(20);
        self.rst.set_high();
        pause(150);
        self.cmd(0x11, &[]); // sleep out
        pause(120);
        self.cmd(0x36, &[0x60]); // on its side, the film to the right; RGB
        self.cmd(0x3A, &[0x55]); // 16 bits for a dot
        // The numbers of the panel's maker for its own test program.
        self.cmd(0xB2, &[0x0C, 0x0C, 0x00, 0x33, 0x33]);
        self.cmd(0xB7, &[0x35]);
        self.cmd(0xBB, &[0x2B]);
        self.cmd(0xC0, &[0x2C]);
        self.cmd(0xC2, &[0x01, 0xFF]);
        self.cmd(0xC3, &[0x11]);
        self.cmd(0xC4, &[0x20]);
        self.cmd(0xC6, &[0x0F]); // 60 Hz
        self.cmd(0xD0, &[0xA4, 0xA1]);
        self.cmd(0xE0, &[0xD0, 0x00, 0x05, 0x0E, 0x15, 0x0D, 0x37, 0x43, 0x47, 0x09, 0x15, 0x12, 0x16, 0x19]);
        self.cmd(0xE1, &[0xD0, 0x00, 0x05, 0x0D, 0x0C, 0x06, 0x2D, 0x44, 0x40, 0x0E, 0x1C, 0x18, 0x16, 0x19]);
        self.cmd(0x21, &[]); // the other way round, as this kind of panel (IPS) wants it
    }
    pub fn on(&mut self) {
        self.cmd(0x29, &[]);
    }

    /// Sends what has changed.
    pub fn area(&mut self, dots: &[u8; W * H], a: Area) {
        if a.is_empty() {
            return;
        }
        let ends = |a: u16, b: u16| [(a >> 8) as u8, a as u8, ((b - 1) >> 8) as u8, (b - 1) as u8];
        self.cmd(0x2A, &ends(a.x0, a.x1));
        self.cmd(0x2B, &ends(a.y0, a.y1));
        self.cmd(0x2C, &[]);
        let (x0, x1) = (a.x0 as usize, a.x1 as usize);
        let mut n = 0;
        for r in a.y0 as usize..a.y1 as usize {
            for c in &dots[r * W + x0..r * W + x1] {
                self.out[n..n + 2].copy_from_slice(&COLORS_565[*c as usize & 3]);
                n += 2;
            }
            if n + 2 * (x1 - x0) > PART_BYTES || r + 1 == a.y1 as usize {
                let _ = self.spi.write(&self.out[..n]);
                n = 0;
            }
        }
    }
}
