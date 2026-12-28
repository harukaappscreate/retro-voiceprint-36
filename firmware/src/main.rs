//! RETRO VOICEPRINT 36: the firmware without a kernel ("demo"). The box works, and says on its screen that no kernel is in it.
//!
//! Core 0 reads keys, lid, button and knob every 10 ms, and drives screen and lamps.
//! Core 1 makes the voice (software/voice/synth.c, the same file that speaks on the kernel) and plays it.
//! What happens when is in ../software/voicebox, which is tested on a computer.
//!
//! Text on the USB port and on GPIO 43 and 44 (115200 baud) tells what goes on.
//! It types too: letters, Enter, Backspace; `?` sends the screen and the lamps.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

#![no_std]
#![no_main]

#[cfg(not(feature = "bare"))]
mod display;
mod serial;
mod sound;
#[cfg(not(feature = "bare"))]
mod wires;

use core::fmt::Write as _;
use core::sync::atomic::Ordering::Relaxed;
use esp_hal::clock::CpuClock;
use esp_hal::main;
use esp_hal::system::{CpuControl, Stack};
use esp_hal::time::Instant;
use serial::Serial;
use voicebox::{voice, Machine, Mode, Order};

esp_bootloader_esp_idf::esp_app_desc!();

const STEP: u64 = 10_000;
static mut MACHINE: Machine = Machine::new();
static mut CORE1_STACK: Stack<16384> = Stack::new();

fn now() -> u64 {
    Instant::now().duration_since_epoch().as_micros()
}

/// What the wires say.
struct Inputs {
    open: bool,
    birth: bool,
}

#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let mut out = Serial::new(p.USB_DEVICE, p.UART0, p.GPIO43, p.GPIO44);
    let _ = write!(out, "\nRETRO VOICEPRINT 36 {}\n{}\n", env!("CARGO_PKG_VERSION"), voicebox::NOTICE);
    // SAFETY: used once.
    let stack = unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) };
    let mut cpu = CpuControl::new(p.CPU_CTRL);
    // SAFETY: only core 0 uses it, and only through this name.
    let m = unsafe { &mut *core::ptr::addr_of_mut!(MACHINE) };

    #[cfg(not(feature = "bare"))]
    {
        use display::{Lcd, PART_BYTES};
        use esp_hal::dma::DmaTxStreamBuf;
        use esp_hal::gpio::{AnyPin, DriveMode, Level, Output, OutputConfig};
        use esp_hal::i2s::master::{Channels, DataFormat, I2s, I2sTx, I2sTxDmaTransfer, TdmConfig};
        use esp_hal::ledc::{channel, channel::ChannelIFace, timer, timer::TimerIFace, LSGlobalClkSource, Ledc, LowSpeed};
        use esp_hal::spi::master::{Config, Spi};
        use esp_hal::time::Rate;
        use esp_hal::{dma_rx_buffer, dma_tx_buffer, dma_tx_stream_buffer, Blocking};
        use voicebox::screen::Area;
        use voicebox::{Keys, Knob};

        let pin = |pin, level| Output::new(pin, level, OutputConfig::default());
        let amp = pin(AnyPin::from(p.GPIO14), Level::Low); // AMP_EN
        let lamp_en = pin(AnyPin::from(p.GPIO12), Level::Low); // LAMP_EN

        // the light first: dark until there is a picture
        let mut ledc = Ledc::new(p.LEDC);
        ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
        let mut t = ledc.timer::<LowSpeed>(timer::Number::Timer0);
        t.configure(timer::config::Config { duty: timer::config::Duty::Duty10Bit, clock_source: timer::LSClockSource::APBClk, frequency: Rate::from_khz(25) }).unwrap();
        let mut bl = ledc.channel(
            channel::Number::Channel0,
            p.GPIO45, // LCD_BL
        );
        bl.configure(channel::config::Config { timer: &t, duty_pct: 0, drive_mode: DriveMode::PushPull }).unwrap();

        let spi = Spi::new(p.SPI2, Config::default().with_frequency(Rate::from_mhz(40)))
            .unwrap()
            .with_sck(p.GPIO41) // LCD_SCK
            .with_mosi(p.GPIO42) // LCD_MOSI
            .with_cs(p.GPIO3) // LCD_CS
            .with_dma(p.DMA_CH0);
        let dc = pin(AnyPin::from(p.GPIO2), Level::High); // LCD_DC
        let rst = pin(AnyPin::from(p.GPIO1), Level::High); // LCD_RST
        let mut lcd = Lcd::new(spi, dma_rx_buffer!(64).unwrap(), dma_tx_buffer!(PART_BYTES).unwrap(), dc, rst);
        lcd.init();
        lcd.area(&m.screen.dots, Area::ALL);
        lcd.on();
        m.screen.changed = Area::NONE;

        /// The queue to the amplifier.
        struct Amp(Option<I2sTxDmaTransfer<'static, Blocking, DmaTxStreamBuf>>, Output<'static>, bool);
        impl Amp {
            fn begin(&mut self, tx: I2sTx<'static, Blocking>, buf: DmaTxStreamBuf) {
                self.0 = tx.write(buf).ok();
            }
        }
        impl sound::Out for Amp {
            fn free(&mut self) -> usize {
                let Some(t) = self.0.as_mut() else { return 0 };
                if t.is_done() {
                    // It ran dry (always while a voice is made), and the clock of the amplifier has stopped: again.
                    if self.2 {
                        sound::DRY.fetch_add(1, Relaxed);
                    }
                    let (tx, buf) = self.0.take().unwrap().stop();
                    self.begin(tx, buf);
                    return 0;
                }
                t.available_bytes()
            }
            fn push(&mut self, bytes: &[u8]) {
                if let Some(t) = self.0.as_mut() {
                    t.push(bytes);
                }
            }
            fn amplifier(&mut self, on: bool) {
                self.2 = on;
                self.1.set_level(on.into());
            }
        }
        let tdm = TdmConfig::new_tdm_philips()
            .with_sample_rate(Rate::from_hz(sound::RATE))
            .with_data_format(DataFormat::Data16Channel16)
            .with_channels(Channels::STEREO);
        let i2s = I2s::new(p.I2S0, p.DMA_CH1, tdm).unwrap();
        let tx = i2s
            .i2s_tx
            .with_bclk(p.GPIO47) // I2S_BCLK
            .with_ws(p.GPIO48) // I2S_LRCLK
            .with_dout(p.GPIO21) // I2S_DIN
            .build();
        let buf = dma_tx_stream_buffer!(sound::QUEUE, 512);
        let _core1 = cpu
            .start_app_core(stack, move || {
                let mut a = Amp(None, amp, false);
                a.begin(tx, buf);
                sound::play(a)
            })
            .unwrap();

        let mut board = wires::Board::new(p.I2C0, p.GPIO40, p.GPIO39, p.GPIO38, p.GPIO8, p.GPIO10, lamp_en);
        let mut volume = wires::Volume::new(p.ADC1, p.GPIO9);
        let _ = writeln!(out, "{}, {}", if board.keys_here { "keys found" } else { "KEYS NOT FOUND: type here instead" }, if board.lamps_here { "lamps found" } else { "LAMPS NOT FOUND" });
        let (mut keys, mut knob, mut told) = (Keys::new(), Knob::new(), 0);
        run(&mut out, m, |m, hit| {
            keys.read(board.keys()).for_each(hit);
            sound::VOLUME.store(knob.read(volume.read()).to_bits(), Relaxed);
            board.lamps(&m.lamps());
            let a = core::mem::replace(&mut m.screen.changed, Area::NONE);
            lcd.area(&m.screen.dots, a);
            // the eye sees the square of the light
            let duty = (m.light() * m.light() * 1023.0) as u32;
            if duty != told {
                told = duty;
                use esp_hal::ledc::channel::ChannelHW;
                bl.set_duty_hw(duty);
            }
            Inputs { open: board.open(), birth: board.birth() }
        })
    }
    #[cfg(feature = "bare")]
    {
        /// Only takes the time, as the amplifier would.
        struct Nobody(u64, u64);
        impl sound::Out for Nobody {
            fn free(&mut self) -> usize {
                let gone = (now() - self.0) * sound::RATE as u64 / 1_000_000 * 4;
                self.1 = self.1.max(gone);
                sound::QUEUE - (self.1 - gone) as usize
            }
            fn push(&mut self, bytes: &[u8]) {
                self.1 += bytes.len() as u64;
            }
            fn amplifier(&mut self, _: bool) {}
        }
        let _core1 = cpu.start_app_core(stack, || sound::play(Nobody(now(), 0))).unwrap();
        sound::VOLUME.store(0.25f32.to_bits(), Relaxed);
        let mut tour = b"say konnichiwa\n".iter();
        run(&mut out, m, |m, hit| {
            if m.mode() == Mode::Idle {
                tour.next().copied().map(hit);
            }
            Inputs { open: true, birth: false }
        })
    }
}

/// `board`: calls the second argument for each key that went down, sends what changed, and tells what the wires say.
fn run(out: &mut Serial, m: &mut Machine, mut board: impl FnMut(&mut Machine, &mut dyn FnMut(u8)) -> Inputs) -> ! {
    let (mut next, mut last, mut longest, mut steps, mut mode) = (now(), now(), 0, 0u32, Mode::Off);
    loop {
        let begin = now();
        let mut hits = [0u8; 8];
        let mut n = 0;
        let mut hit = |k| {
            if n < hits.len() {
                hits[n] = k;
                n += 1;
            }
        };
        let i = board(m, &mut hit);
        match out.key() {
            Some(b'?') => picture(out, m),
            Some(k) => hit(k),
            None => {}
        }
        hits[..n].iter().for_each(|k| m.key(*k));
        let ms = ((begin - last) / 1000) as u32;
        last += ms as u64 * 1000;
        m.tick(ms, i.open, i.birth, sound::voice_now(), voice::pcm());
        match m.order() {
            Order::None => {}
            o => sound::tell(o, m.saying()),
        }
        if m.mode() != mode {
            mode = m.mode();
            if mode == Mode::Speak {
                let (check, wrong) = voice::check();
                let _ = writeln!(out, "\"{}\": {} samples, check {check:08x}, wrong {wrong}, made in {} ms", core::str::from_utf8(m.saying()).ok().filter(|t| !t.is_empty()).unwrap_or(voicebox::HELLO), voice::pcm().len(), sound::MADE_IN.load(Relaxed) / 1000);
            } else if mode == Mode::Idle {
                let _ = writeln!(out, "ready");
            }
        }
        longest = longest.max((now() - begin) as u32);
        steps += 1;
        if steps % 2000 == 0 {
            let _ = writeln!(out, "in 20 s: a step took at most {longest} us, 4 ms of sound {} us, dry {}", sound::LONGEST.swap(0, Relaxed), sound::DRY.load(Relaxed));
            longest = 0;
        }
        next += STEP;
        if now() > next + 5 * STEP {
            next = now();
        }
        while now() < next {
            out.send();
        }
    }
}

/// The screen for a computer: how many dots, and their colour. Then the 144 lamps.
fn picture(out: &mut Serial, m: &Machine) {
    let d = &m.screen.dots;
    let _ = write!(out, "\nSCREEN ");
    let mut i = 0;
    while i < d.len() {
        let n = d[i..].iter().take_while(|c| **c == d[i]).count();
        let _ = write!(out, "{n:x}.{:x} ", d[i]);
        i += n;
        // the queue is small
        for _ in 0..200 {
            out.send();
        }
    }
    let _ = write!(out, "LAMPS ");
    for v in m.lamps() {
        let _ = write!(out, "{v:02x}");
        for _ in 0..50 {
            out.send();
        }
    }
    let _ = writeln!(out, " END");
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // SAFETY: nothing else runs any more.
    let p = unsafe { esp_hal::peripherals::Peripherals::steal() };
    let mut out = Serial::new(p.USB_DEVICE, p.UART0, p.GPIO43, p.GPIO44);
    loop {
        let _ = writeln!(out, "\n*** PANIC: {info}");
        let t = now();
        while now() - t < 2_000_000 {
            out.send();
        }
    }
}
