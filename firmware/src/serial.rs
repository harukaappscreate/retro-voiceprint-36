//! Text to and from the computer, on two ways at once: the USB of the
//! ESP32-S3 itself (the USB-C socket of the board), and the serial port on
//! GPIO 43 and 44, 115200 baud (two test points; many ESP32-S3 boards have a
//! second USB socket there). The text waits in a queue for each and leaves
//! little by little, so that nothing else has to wait for the computer.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

use core::fmt;
use esp_hal::peripherals::{GPIO43, GPIO44, UART0, USB_DEVICE};
use esp_hal::uart::{Config, Uart};
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_hal::Blocking;

/// If nobody listens, text is dropped behind this many bytes.
const MOST: usize = 4096;

/// What waits for one of the two.
struct Queue {
    bytes: [u8; MOST],
    first: usize,
    len: usize,
}
impl Queue {
    const fn new() -> Self {
        Queue { bytes: [0; MOST], first: 0, len: 0 }
    }
    fn push(&mut self, b: u8) {
        if self.len < MOST {
            self.bytes[(self.first + self.len) % MOST] = b;
            self.len += 1;
        }
    }
    fn front(&self) -> Option<u8> {
        (self.len > 0).then(|| self.bytes[self.first])
    }
    fn pop(&mut self) {
        (self.first, self.len) = ((self.first + 1) % MOST, self.len - 1);
    }
}

pub struct Serial {
    usb: UsbSerialJtag<'static, Blocking>,
    uart: Uart<'static, Blocking>,
    to_usb: Queue,
    to_uart: Queue,
}

impl Serial {
    pub fn new(usb: USB_DEVICE<'static>, uart: UART0<'static>, tx: GPIO43<'static>, rx: GPIO44<'static>) -> Self {
        Serial {
            usb: UsbSerialJtag::new(usb),
            uart: Uart::new(uart, Config::default()).unwrap().with_tx(tx).with_rx(rx),
            to_usb: Queue::new(),
            to_uart: Queue::new(),
        }
    }

    pub fn key(&mut self) -> Option<u8> {
        if let Ok(k) = self.usb.read_byte() {
            return Some(k);
        }
        let mut k = [0];
        (self.uart.read_ready() && self.uart.read(&mut k) == Ok(1)).then_some(k[0])
    }

    /// Sends what fits. Call it often.
    pub fn send(&mut self) {
        let before = self.to_usb.len;
        while let Some(b) = self.to_usb.front() {
            if self.usb.write_byte_nb(b).is_err() {
                break;
            }
            self.to_usb.pop();
        }
        if self.to_usb.len != before {
            let _ = self.usb.flush_tx_nb();
        }
        while let Some(b) = self.to_uart.front() {
            if !self.uart.write_ready() || self.uart.write(&[b]) != Ok(1) {
                break;
            }
            self.to_uart.pop();
        }
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for q in [&mut self.to_usb, &mut self.to_uart] {
            for b in s.bytes() {
                if b == b'\n' {
                    q.push(b'\r');
                }
                q.push(b);
            }
        }
        Ok(())
    }
}
