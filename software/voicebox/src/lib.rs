//! RETRO VOICEPRINT 36 without a kernel: what happens when the lid opens, when a key goes down, and what the 36 bars and the screen show.
//! The firmware (../../firmware) gives it the time and the keys and carries the results to the parts. Copyright (c) 2026 haruka_apps. MIT License.
#![no_std]

pub mod font;
pub mod screen;
pub mod voice;
mod board {
    include!(concat!(env!("OUT_DIR"), "/board.rs"));
}
pub use board::{BARS, INPUTS, LAMPS};
use screen::{Line, Screen, Wave, LETTERS, LINES};

/// Always in the first line: nobody shall believe that a kernel runs here.
pub const NOTICE: &str = "DEMO: NO KERNEL IN THIS BOARD YET";
pub const HELLO: &str = "hello, haruka apps. I am Darwin.";
/// Full current of one lamp in mA (the resistor R23 sets it), and what all 144 together may take.
pub const LAMP_MA: f32 = 1.4;
pub const ALL_MA: f32 = 100.0;
const TYPED: usize = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// The lid is closed.
    Off,
    /// The voice is being made.
    Make,
    Speak,
    Idle,
}
/// What the other core shall do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order {
    None,
    /// Make the voice of `Machine::saying()`.
    Make,
    /// Play what was made.
    Play,
    Stop,
}
/// What the other core tells.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Voice {
    Quiet,
    /// It makes the samples, so much of them is ready (0 to 1).
    Making(f32),
    /// All samples are there.
    Ready,
    /// It plays, and is so far (0 to 1).
    At(f32),
}

pub struct Machine {
    pub screen: Screen,
    mode: Mode,
    lines: [(Line, bool); LINES - 1],
    have: usize,
    typed: [u8; TYPED],
    n: usize,
    say: [u8; TYPED],
    say_n: usize,
    glow: [f32; 36],
    lit: [f32; 36],
    level: [u8; 36],
    made: f32,
    heard: f32,
    wait: f32,
    idle: f32,
    held: f32,
    light: f32,
    order: Order,
    ready: bool,
    began: bool,
}

fn put(to: &mut [u8], s: &[u8]) -> usize {
    let n = s.len().min(to.len());
    to[..n].copy_from_slice(&s[..n]);
    n
}

impl Machine {
    pub const fn new() -> Self {
        Machine {
            screen: Screen::new(),
            mode: Mode::Off,
            lines: [([b' '; LETTERS], false); LINES - 1],
            have: 0,
            typed: [0; TYPED],
            n: 0,
            say: [0; TYPED],
            say_n: 0,
            glow: [0.0; 36],
            lit: [1.0; 36],
            level: [1; 36],
            made: 0.0,
            heard: -1.0,
            wait: 0.0,
            idle: 0.0,
            held: 0.0,
            light: 0.0,
            order: Order::None,
            ready: false,
            began: false,
        }
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// What the voice shall say; empty = the greeting.
    pub fn saying(&self) -> &[u8] {
        &self.say[..self.say_n]
    }
    pub fn order(&mut self) -> Order {
        core::mem::replace(&mut self.order, Order::None)
    }
    fn print(&mut self, s: &[u8], bright: bool) {
        let mut rest = s;
        loop {
            let (a, b) = rest.split_at(rest.len().min(LETTERS));
            let mut l = [b' '; LETTERS];
            put(&mut l, a);
            if self.have == self.lines.len() {
                self.lines.copy_within(1.., 0);
                self.have -= 1;
            }
            self.lines[self.have] = (l, bright);
            self.have += 1;
            rest = b;
            if rest.is_empty() {
                break;
            }
        }
    }
    fn speak(&mut self, text: &[u8]) {
        self.say_n = put(&mut self.say, text);
        self.mode = Mode::Make;
        (self.made, self.heard, self.wait) = (0.0, -1.0, 0.0);
        self.level = BARS;
        self.ready = false;
        self.order = Order::Make;
    }
    fn wake(&mut self) {
        self.have = 0;
        self.n = 0;
        self.print(b"hello from haruka_apps", false);
        self.print(b"> hello", true);
        self.print(HELLO.as_bytes(), false);
        self.speak(b"");
    }

    /// A key: a small letter, a sign, 8 = back, 10 = enter, 1 = HELLO. While it speaks, keys do nothing.
    pub fn key(&mut self, k: u8) {
        self.idle = 0.0;
        if self.mode != Mode::Idle {
            return;
        }
        match k {
            1 => {
                self.n = put(&mut self.typed, b"hello");
                self.enter();
            }
            b'\n' | b'\r' => self.enter(),
            8 | 127 => self.n = self.n.saturating_sub(1),
            b' '..=126 if self.n < TYPED - 1 => {
                self.typed[self.n] = k.to_ascii_lowercase();
                self.n += 1;
            }
            _ => {}
        }
    }
    fn enter(&mut self) {
        let (mut l, n) = ([0; TYPED + 2], self.n);
        put(&mut l, b"> ");
        l[2..2 + n].copy_from_slice(&self.typed[..n]);
        self.n = 0;
        self.print(&l[..2 + n], true);
        match l[2..2 + n].trim_ascii() {
            b"" => {}
            b"hello" => {
                self.print(HELLO.as_bytes(), false);
                self.speak(b"");
            }
            b"help" => self.print(b"commands: hello, help, uname, mem, say <romaji>", false),
            b"uname" | b"mem" => self.print(b"NO KERNEL", false),
            b"say" => self.print(b"usage: say <romaji>", false),
            t => match t.strip_prefix(b"say ") {
                Some(w) => {
                    let mut a = [0; TYPED + 8];
                    let k = put(&mut a, b"saying: ");
                    let m = put(&mut a[k..], w.trim_ascii());
                    self.print(&a[..k + m], false);
                    self.speak(&a[k..k + m]);
                }
                None => {
                    let mut a = [0; TYPED + 9];
                    let k = put(&mut a, b"unknown: ");
                    let m = put(&mut a[k..], t);
                    self.print(&a[..k + m], false);
                }
            },
        }
    }

    /// Goes on by `ms`. `voice` is what the other core does, `pcm` what it has made.
    pub fn tick(&mut self, ms: u32, open: bool, birth: bool, voice: Voice, pcm: &[i16]) {
        let dt = ms as f32 / 1000.0;
        if !self.began {
            self.began = true;
            self.screen.begin();
        }
        // the lid
        match (open, self.mode) {
            (false, Mode::Off) => self.wait = 0.0,
            (false, _) => {
                self.mode = Mode::Off;
                self.order = Order::Stop;
                self.wait = 0.0;
            }
            (true, Mode::Off) => {
                self.wait += dt;
                if self.wait > 0.4 {
                    self.idle = 0.0;
                    self.wake();
                }
            }
            _ => {}
        }
        // BIRTH, held for three seconds: there is nothing to be born from yet
        self.held = if birth && self.mode == Mode::Idle { self.held + dt } else { 0.0 };
        if birth {
            self.idle = 0.0;
        }
        if self.held > 3.0 {
            self.held = -1e9;
            self.print(b"BIRTH NEEDS THE KERNEL. SEE docs/XNU.md", true);
            self.speak(b"");
        }
        // the voice
        match (self.mode, voice) {
            (Mode::Make, v) => {
                // the chip is fast here; the eye gets one second to see how the bars fill
                let f = match v {
                    Voice::Making(f) => f,
                    Voice::Ready => 1.0,
                    _ => 0.0,
                };
                self.made = f.min(self.made + dt / 0.9).max(self.made);
                if v == Voice::Ready {
                    if !self.ready && self.say_n > 0 {
                        self.level = voice::levels(pcm, &BARS);
                    }
                    self.ready = true;
                    if self.made >= 1.0 {
                        self.mode = Mode::Speak;
                        self.wait = 0.0;
                        self.order = Order::Play;
                    }
                }
            }
            // the order needs a moment to arrive
            (Mode::Speak, Voice::Ready) if self.wait < 0.5 => self.wait += dt,
            (Mode::Speak, Voice::At(f)) => self.heard = f,
            (Mode::Speak, _) => {
                self.mode = Mode::Idle;
                self.heard = -1.0;
                self.idle = 0.0;
            }
            _ => {}
        }
        // the bars: every change is slow and soft, nothing blinks
        let k = 1.0 - decay(dt * 9.0);
        for i in 0..36 {
            let (on, g) = match self.mode {
                Mode::Off => (false, 0.0),
                Mode::Make => (self.made * 36.0 > i as f32, 0.42),
                Mode::Speak => {
                    let d = self.heard * 36.0 - (i as f32 + 0.5);
                    (true, if d < -1.2 { 0.16 } else if d < 0.0 { 0.16 + 0.84 * (1.0 + d / 1.2) } else { 0.42 + 0.58 * decay(d / 2.2) })
                }
                Mode::Idle => (true, 0.30),
            };
            self.glow[i] += (if on { g } else { 0.0 } - self.glow[i]) * k;
            self.lit[i] += (self.level[i] as f32 - self.lit[i]) * k;
        }
        // the light of the screen: off in one second, dim after three minutes
        self.idle += dt;
        let want = if self.mode == Mode::Off { 0.0 } else if self.idle > 180.0 { 0.15 } else { 1.0 };
        let step = dt * if want > self.light { 3.3 } else if want > 0.0 { 0.43 } else { 1.0 };
        self.light += (want - self.light).clamp(-step, step);
        self.draw(pcm);
    }
    fn draw(&mut self, pcm: &[i16]) {
        let mut l = [b' '; LETTERS];
        put(&mut l, NOTICE.as_bytes());
        self.screen.line(0, &l, true);
        // the lines, and in idle the one that is typed (it can be longer than the screen is wide)
        let (mut t, mut m) = ([b' '; TYPED + 3], 0);
        if self.mode == Mode::Idle {
            put(&mut t, b"> ");
            t[2..2 + self.n].copy_from_slice(&self.typed[..self.n]);
            t[2 + self.n] = b'_';
            m = self.n + 3;
        }
        let extra = m.div_ceil(LETTERS);
        let first = (self.have + extra).saturating_sub(LINES - 1);
        for r in 0..LINES - 1 {
            let i = first + r;
            let (line, bright) = if i < self.have {
                self.lines[i]
            } else {
                let mut l = [b' '; LETTERS];
                if i - self.have < extra {
                    let from = (i - self.have) * LETTERS;
                    put(&mut l, &t[from..(from + LETTERS).min(m)]);
                }
                (l, true)
            };
            self.screen.line(r + 1, &line, bright);
        }
        let w = Wave { pcm, made: if self.mode == Mode::Make { self.made } else { 1.0 }, heard: self.heard };
        self.screen.wave((self.mode != Mode::Off && !(self.mode == Mode::Make && self.made < 0.01)).then_some(w));
    }
    /// The light behind the screen, 0 to 1.
    pub fn light(&self) -> f32 {
        self.light
    }
    /// The brightness of the 144 lamps, in the order of the driver's registers. Together never more than `ALL_MA`.
    pub fn lamps(&self) -> [u8; 144] {
        let mut o = [0; 144];
        let mut sum = 0f32;
        let mut v = [0f32; 144];
        for (x, (bar, up, _)) in v.iter_mut().zip(LAMPS) {
            let (b, n) = (bar as usize, BARS[bar as usize] as f32);
            let from_middle = (up as f32 - (n - 1.0) / 2.0).abs();
            *x = self.glow[b].clamp(0.0, 1.0) * (self.lit[b] / 2.0 - from_middle + 0.5).clamp(0.0, 1.0);
            sum += *x;
        }
        let cut = (ALL_MA / LAMP_MA / sum.max(1e-6)).min(1.0);
        for (x, (_, _, reg)) in v.iter().zip(LAMPS) {
            o[reg as usize] = (x * cut * 255.0 + 0.5) as u8;
        }
        o
    }
}

/// e to the -x, for x from 0 up: good to 1 %.
fn decay(x: f32) -> f32 {
    let y = 1.0 / (1.0 + x / 16.0 + x * x / 512.0);
    let y4 = y * y * y * y;
    y4 * y4 * y4 * y4
}

/// The 32 keys: a key counts when it has been down two times in a row.
pub struct Keys {
    last: u32,
    down: u32,
}
impl Keys {
    pub const fn new() -> Self {
        Keys { last: 0, down: 0 }
    }
    /// `now`: bit n = input n of `INPUTS` is pressed. Gives the keys that went down.
    pub fn read(&mut self, now: u32) -> impl Iterator<Item = u8> {
        let sure = now & self.last;
        let new = sure & !self.down;
        self.down = sure | (self.down & (now | self.last));
        self.last = now;
        (0..32).filter(move |i| new >> i & 1 != 0).map(|i| INPUTS[i])
    }
}
/// The knob: the middle of 16 readings (0 to 4095) follows slowly. Gives how loud, 0 to 1, soft at the lower end.
pub struct Knob {
    sum: u32,
    n: u32,
    now: f32,
    want: f32,
}
impl Knob {
    pub const fn new() -> Self {
        Knob { sum: 0, n: 0, now: 0.0, want: 0.0 }
    }
    pub fn read(&mut self, v: u16) -> f32 {
        self.sum += v as u32;
        self.n += 1;
        if self.n == 16 {
            self.want = (self.sum as f32 / 16.0 / 4000.0).min(1.0);
            (self.sum, self.n) = (0, 0);
        }
        self.now += (self.want - self.now) * 0.1;
        self.now * self.now
    }
}
/// 8 kHz to 32 kHz with a short filter, so that the step noise of the slow samples goes away; the first and last 10 ms are soft.
pub struct Smooth {
    h: [f32; 4 * TAPS],
}
const TAPS: usize = 16;
impl Smooth {
    pub fn new() -> Self {
        // sin(x)/x under a round window
        let mut h = [0f32; 4 * TAPS];
        let mid = (4 * TAPS) as f32 / 2.0;
        for (i, v) in h.iter_mut().enumerate() {
            let x = (i as f32 - mid) / 4.0;
            let w = 0.5 + 0.5 * cos((i as f32 - mid) / mid);
            *v = w * if x == 0.0 { 1.0 } else { sin(x) / (core::f32::consts::PI * x) };
        }
        Smooth { h }
    }
    /// Sample number `n` at 32 kHz.
    pub fn at(&self, pcm: &[i16], n: usize) -> f32 {
        let whole = (n / 4) as isize;
        let mut s = 0.0;
        for k in 0..TAPS {
            let i = whole + k as isize - TAPS as isize / 2 + 1;
            if i >= 0 && (i as usize) < pcm.len() {
                // distance from sample i to this moment, in quarters
                let d = n as isize - 4 * i + 2 * TAPS as isize;
                if (0..4 * TAPS as isize).contains(&d) {
                    s += pcm[i as usize] as f32 * self.h[d as usize];
                }
            }
        }
        let end = pcm.len() * 4;
        let soft = (n.min(end.saturating_sub(n + 1)) as f32 / 320.0).min(1.0);
        s / 32768.0 * soft
    }
}
/// sin(pi x) and cos(pi x)
fn sin(x: f32) -> f32 {
    let r = x - 2.0 * floor(x / 2.0 + 0.5); // -1 to 1
    let r = if r > 0.5 { 1.0 - r } else if r < -0.5 { -1.0 - r } else { r };
    let a = r * core::f32::consts::PI;
    let b = a * a;
    a * (1.0 - b / 6.0 * (1.0 - b / 20.0 * (1.0 - b / 42.0 * (1.0 - b / 72.0))))
}
fn cos(x: f32) -> f32 {
    sin(x + 0.5)
}
fn floor(x: f32) -> f32 {
    let i = x as i32 as f32;
    if i > x { i - 1.0 } else { i }
}
