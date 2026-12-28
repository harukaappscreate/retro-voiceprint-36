//! The machine on a computer. PICTURES=folder writes what the screen shows. Copyright (c) 2026 haruka_apps. MIT License.
use std::sync::{Mutex, MutexGuard};
use voicebox::{screen::*, *};

static ONE: Mutex<()> = Mutex::new(()); // the voice has one store
fn alone() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The machine with both cores: time goes in steps of 10 ms, a voice needs 60 ms to be made.
struct Desk {
    m: Box<Machine>,
    voice: Voice,
    at: f32,
    open: bool,
    birth: bool,
    ms: u32,
    lamps: [u8; 144],
    most_ma: f32,
    jump: f32,
    turns: [u8; 144],
    way: [i8; 144],
    start: [u8; 144],
    since: u32,
    fast: u8,
}
impl Desk {
    fn new() -> Self {
        Desk { m: Box::new(Machine::new()), voice: Voice::Quiet, at: 0.0, open: false, birth: false, ms: 0, lamps: [0; 144], most_ma: 0.0, jump: 0.0, turns: [0; 144], way: [0; 144], start: [0; 144], since: 0, fast: 0 }
    }
    fn step(&mut self) {
        match self.m.order() {
            Order::Make => {
                voice::make(self.m.saying());
                (self.voice, self.at) = (Voice::Making(0.0), 0.0);
            }
            Order::Play => (self.voice, self.at) = (Voice::At(0.0), 0.0),
            Order::Stop => self.voice = Voice::Quiet,
            Order::None => {}
        }
        self.at += 0.01;
        self.voice = match self.voice {
            Voice::Making(_) if self.at > 0.06 => Voice::Ready,
            Voice::Making(_) => Voice::Making(self.at / 0.06),
            Voice::At(_) => {
                let f = self.at * voice::RATE as f32 / voice::pcm().len() as f32;
                if f > 1.0 { Voice::Quiet } else { Voice::At(f) }
            }
            v => v,
        };
        self.m.tick(10, self.open, self.birth, self.voice, voice::pcm());
        self.ms += 10;
        let l = self.m.lamps();
        self.most_ma = self.most_ma.max(l.iter().map(|v| *v as f32).sum::<f32>() / 255.0 * LAMP_MA);
        for i in 0..144 {
            let d = l[i] as i32 - self.lamps[i] as i32;
            self.jump = self.jump.max(d.abs() as f32 / 255.0);
            // a flash is a change by more than half, and back. Count the turns that are so large
            if d != 0 && d.signum() as i8 != self.way[i] {
                if (self.lamps[i] as i32 - self.start[i] as i32).abs() > 64 {
                    self.turns[i] += 1;
                }
                (self.way[i], self.start[i]) = (d.signum() as i8, self.lamps[i]);
            }
        }
        if self.ms - self.since >= 1000 {
            self.fast = self.fast.max(*self.turns.iter().max().unwrap());
            (self.turns, self.since) = ([0; 144], self.ms);
        }
        self.lamps = l;
    }
    fn run(&mut self, s: f32) {
        (0..(s * 100.0) as u32).for_each(|_| self.step());
    }
    fn until(&mut self, mode: Mode, s: f32) {
        for _ in 0..(s * 100.0) as u32 {
            if self.m.mode() == mode {
                return;
            }
            self.step();
        }
        panic!("not {mode:?} but {:?}", self.m.mode());
    }
    fn text(&mut self, t: &str) {
        for k in t.bytes() {
            self.m.key(k);
            self.run(0.05);
        }
    }
    fn picture(&self, name: &str) {
        if let Ok(p) = std::env::var("PICTURES") {
            let mut o = format!("P6 {W} {H} 255\n").into_bytes();
            o.extend(self.m.screen.dots.iter().flat_map(|d| COLORS[*d as usize]));
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(format!("{p}/{name}.ppm"), o).unwrap();
            std::fs::write(format!("{p}/{name}.lamps"), self.lamps).unwrap();
        }
    }
    /// The letters that stand in a line of the screen, read back from the dots.
    fn read(&self, row: usize) -> String {
        let t: String = (0..LETTERS)
            .map(|i| {
                let g: [u8; 8] = std::array::from_fn(|r| (0..8).fold(0, |a, b| a << 1 | (self.m.screen.dots[(8 + row * 10 + r) * W + 8 + i * 8 + b] != 0) as u8));
                font::FONT.iter().position(|f| *f == g).map_or('?', |k| (32 + k as u8) as char)
            })
            .collect();
        t.trim_end().to_string()
    }
    fn all(&self) -> Vec<String> {
        (0..LINES).map(|r| self.read(r)).collect()
    }
}

#[test]
fn the_voice_is_the_recorded_one() {
    let _a = alone();
    let p = voice::make(b"");
    assert_eq!((p.len(), voice::fnv(p)), (21_120, 0x5a83_f922), "the greeting, as the real chip said it on 25 December 2026");
    let j = include_str!("../../../data/test_vectors.json");
    let field = |s: &str, k: &str| s.split(&format!("\"{k}\": ")).nth(1).unwrap().split([',', '\n']).next().unwrap().trim_matches('"').to_string();
    let mut n = 0;
    for s in j.split("\"text\"").skip(1) {
        let s = format!("\"text\"{s}");
        let p = voice::make(field(&s, "text").as_bytes());
        assert_eq!((p.len().to_string(), format!("{:08x}", voice::fnv(p))), (field(&s, "samples"), field(&s, "fnv32")), "{}", field(&s, "text"));
        n += 1;
    }
    assert_eq!((n, voice::check().1), (20, 0));
    // longer than its buffer: several parts, all right
    let p = voice::make(b"watashi wa chiisai pasokon desu. namae wa mada arimasen. yoroshiku onegai shimasu");
    assert!(p.len() > 24_576 && voice::check().1 == 0, "{}", p.len());
}

#[test]
fn one_evening() {
    let _a = alone();
    let mut d = Desk::new();
    d.run(1.0);
    assert!(d.m.mode() == Mode::Off && d.lamps == [0; 144] && d.m.light() == 0.0, "closed: dark");
    d.open = true;
    d.until(Mode::Make, 0.6);
    d.until(Mode::Speak, 1.2);
    d.run(1.3);
    d.picture("speak");
    assert_eq!(d.all()[..4], [NOTICE, "hello from haruka_apps", "> hello", HELLO]);
    d.until(Mode::Idle, 3.0);
    assert!(d.ms < 1000 + 400 + 1000 + 2800, "from the lid to the last word in {} ms", d.ms - 1000);
    d.run(1.0);
    d.text("say konnichiwa");
    d.picture("type");
    assert_eq!(d.read(4), "> say konnichiwa_");
    d.text("\n");
    d.until(Mode::Speak, 1.2);
    assert_eq!(voice::fnv(voice::pcm()), 0xee23_3cfa, "konnichiwa, as recorded");
    d.run(0.6);
    d.picture("konnichiwa");
    d.until(Mode::Idle, 3.0);
    d.run(2.0);
    d.picture("after"); // the firmware in the emulator must show the same (firmware/tools/run_qemu.py)
    d.text("uname\n");
    assert_eq!(d.read(7), "NO KERNEL");
    d.text("mem\nhelp\nsay\nnonsense\n");
    d.text("abcdefghijklmnopqrstuvwxyz abcdefghijklmnopqrstuvwxyz");
    d.picture("long");
    let t = d.all();
    assert!(t.contains(&"usage: say <romaji>".into()) && t.contains(&"unknown: nonsense".into()) && t[0] == NOTICE, "{t:#?}");
    d.text("\n");
    // BIRTH for three seconds
    d.birth = true;
    d.run(2.9);
    assert_eq!(d.m.mode(), Mode::Idle);
    d.until(Mode::Speak, 1.5);
    d.birth = false;
    assert!(d.all().iter().any(|l| l.starts_with("BIRTH NEEDS THE KERNEL")));
    d.until(Mode::Idle, 3.0);
    // three minutes later it is dim, a key makes it bright again
    d.run(183.0);
    assert!((d.m.light() - 0.15).abs() < 0.01);
    d.text("a");
    d.run(0.4);
    assert!(d.m.light() > 0.99);
    // the lid, in the middle of a word
    d.text("\nhello\n");
    d.until(Mode::Speak, 1.2);
    d.run(1.0);
    d.open = false;
    d.run(1.1);
    assert!(d.m.light() == 0.0 && d.lamps == [0; 144], "dark one second after the lid is closed");
    // gentle to the eye, all the time
    println!("lamps: {:.1} mA at most, largest change in 10 ms {:.2}, large turns in a second {}", d.most_ma, d.jump, d.fast);
    assert!(d.most_ma <= ALL_MA + 0.5 && d.jump < 0.12 && d.fast <= 2);
}

#[test]
fn lamps_and_keys() {
    let mut seen = [false; 144];
    for (bar, up, reg) in LAMPS {
        assert!(up < BARS[bar as usize] && !std::mem::replace(&mut seen[reg as usize], true));
    }
    let mut k = Keys::new();
    let q = INPUTS.iter().position(|c| *c == b'q').unwrap();
    assert_eq!(k.read(1 << q).count(), 0, "one reading alone may be a bounce");
    assert_eq!(k.read(1 << q).collect::<Vec<_>>(), [b'q']);
    assert_eq!(k.read(1 << q | 1 << 5).count(), 0);
    assert_eq!(k.read(1 << q | 1 << 5).count(), 1);
    let mut all = INPUTS.to_vec();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 32);
}

#[test]
fn smooth_sound() {
    let s = Smooth::new();
    // a tone of 1 kHz stays a tone of 1 kHz
    let p: Vec<i16> = (0..800).map(|i| ((i as f32 / 8.0 * std::f32::consts::TAU).sin() * 20000.0) as i16).collect();
    let worst = (400..2800).map(|n| (s.at(&p, n) - (n as f32 / 32.0 * std::f32::consts::TAU).sin() * 20000.0 / 32768.0).abs()).fold(0f32, f32::max);
    assert!(worst < 0.01, "{worst}");
    assert!(s.at(&p, 0) == 0.0 && s.at(&p, 3199) == 0.0, "starts and ends softly");
    let mut k = Knob::new();
    let mut v = 0.0;
    for _ in 0..800 {
        v = k.read(4095);
    }
    assert!(v > 0.99);
}
