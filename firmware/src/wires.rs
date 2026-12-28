//! The key readers and the lamp driver on one I2C bus, the lid, the BIRTH button and the volume. The names behind the pins are the nets of the
//! schematic (tools/check_pins.py compares them).
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

use esp_hal::analog::adc::{Adc, AdcConfig, AdcPin, Attenuation};
use esp_hal::gpio::{Input, InputConfig, Output, Pull};
use esp_hal::i2c::master::{Config, I2c, SoftwareTimeout};
use esp_hal::peripherals as p;
use esp_hal::time::{Duration, Rate};
use esp_hal::Blocking;

/// The two TCA9555. Their 32 inputs are the 32 `INPUTS` of voicebox, in order.
const READERS: [u8; 2] = [0x20, 0x21];
/// The IS31FL3731, its AD pin on GND.
const LAMPS: u8 = 0x74;

pub struct Board {
    i2c: I2c<'static, Blocking>,
    int: Input<'static>,
    lid: Input<'static>,
    birth: Input<'static>,
    pub keys_here: bool,
    pub lamps_here: bool,
    pressed: u32,
    shown: [u8; 144],
}
impl Board {
    #[allow(clippy::too_many_arguments)]
    pub fn new(i2c: p::I2C0<'static>, sda: p::GPIO40<'static> /* I2C_SDA */, scl: p::GPIO39<'static> /* I2C_SCL */, int: p::GPIO38<'static> /* KEY_INT_N */, lid: p::GPIO8<'static> /* LID */, birth: p::GPIO10<'static> /* BIRTH_N */, mut lamp_en: Output<'static>) -> Self {
        let c = Config::default().with_frequency(Rate::from_khz(400)).with_software_timeout(SoftwareTimeout::Transaction(Duration::from_millis(10)));
        let mut i2c = I2c::new(i2c, c).unwrap().with_sda(sda).with_scl(scl);
        // All pins are inputs when the power comes on. Said once more, in case only the ESP32-S3 has started again.
        let keys_here = READERS.iter().all(|a| i2c.write(*a, &[6, 0xFF, 0xFF]).is_ok());
        // The driver wakes up asleep. First everything is set to dark, then it may shine.
        lamp_en.set_high();
        let t = esp_hal::time::Instant::now();
        while t.elapsed() < Duration::from_micros(200) {}
        let mut all = [0u8; 145];
        all[0] = 0x24;
        let mut on = [0xFFu8; 19];
        on[0] = 0x00;
        let lamps_here = [
            &[0xFD, 0x0B][..], // the page of the settings
            &[0x0A, 0x00],     // asleep
            &[0x00, 0x00],     // one picture that stands still
            &[0x01, 0x00],     // picture 0
            &[0x06, 0x00],     // not to the beat of a sound
            &[0xFD, 0x00],     // the page of picture 0
            &all,              // 144 times dark
            &on,               // every lamp may shine
            &[0xFD, 0x0B],
            &[0x0A, 0x01], // awake
            &[0xFD, 0x00],
        ]
        .iter()
        .all(|m| i2c.write(LAMPS, m).is_ok());
        if !lamps_here {
            lamp_en.set_low();
        }
        core::mem::forget(lamp_en); // the pin keeps its level
        let up = InputConfig::default().with_pull(Pull::Up);
        Board { i2c, int: Input::new(int, up), lid: Input::new(lid, InputConfig::default()), birth: Input::new(birth, up), keys_here, lamps_here, pressed: 0, shown: [0; 144] }
    }
    /// Bit n = input n is low. The chips pull a wire when something changes; while a key is down, they are asked every time.
    pub fn keys(&mut self) -> u32 {
        if self.keys_here && (self.int.is_low() || self.pressed != 0) {
            let mut v = [0xFF; 4];
            let (a, b) = v.split_at_mut(2);
            if self.i2c.write_read(READERS[0], &[0], a).is_ok() && self.i2c.write_read(READERS[1], &[0], b).is_ok() {
                self.pressed = !u32::from_le_bytes(v);
            }
        }
        self.pressed
    }
    /// The magnet in the lid pulls the line low.
    pub fn open(&self) -> bool {
        self.lid.is_high()
    }
    pub fn birth(&self) -> bool {
        self.birth.is_low()
    }
    pub fn lamps(&mut self, v: &[u8; 144]) {
        if self.lamps_here && self.shown != *v {
            let mut m = [0u8; 145];
            m[0] = 0x24;
            m[1..].copy_from_slice(v);
            if self.i2c.write(LAMPS, &m).is_ok() {
                self.shown = *v;
            }
        }
    }
}

pub struct Volume {
    adc: Adc<'static, p::ADC1<'static>, Blocking>,
    pin: AdcPin<p::GPIO9<'static>, p::ADC1<'static>>,
}
impl Volume {
    pub fn new(adc: p::ADC1<'static>, pin: p::GPIO9<'static> /* VOL */) -> Self {
        let mut set = AdcConfig::new();
        let pin = set.enable_pin(pin, Attenuation::_11dB);
        Volume { adc: Adc::new(adc, set), pin }
    }
    /// 0 to 4095. The ADC is full at about 3.1 V, a little before the end of the knob.
    pub fn read(&mut self) -> u16 {
        for _ in 0..10_000 {
            if let Ok(v) = self.adc.read_oneshot(&mut self.pin) {
                return v;
            }
        }
        0
    }
}
