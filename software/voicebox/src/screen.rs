//! The amber screen: 320 x 240 dots in four colours, 17 lines of 38 letters, and the wave of the voice below. Only what changed is drawn again.

use crate::font::FONT;

pub const W: usize = 320;
pub const H: usize = 240;
pub const LINES: usize = 17;
pub const LETTERS: usize = 38;
/// Dark, amber, dim, bright: as RGB, and as the display wants it.
pub const COLORS: [[u8; 3]; 4] = [[0x06, 0x04, 0x02], [0xFF, 0xB0, 0x28], [0x96, 0x60, 0x14], [0xFF, 0xD6, 0x82]];
pub const COLORS_565: [[u8; 2]; 4] = {
    let (mut o, mut i) = ([[0; 2]; 4], 0);
    while i < 4 {
        let c = COLORS[i];
        let v = (c[0] as u16 >> 3) << 11 | (c[1] as u16 >> 2) << 5 | c[2] as u16 >> 3;
        o[i] = v.to_be_bytes();
        i += 1;
    }
    o
};
const AMBER: u8 = 1;
const DIM: u8 = 2;
const BRIGHT: u8 = 3;
const MIDDLE: usize = 209;

/// What must be sent: `x0..x1`, `y0..y1`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Area {
    pub x0: u16,
    pub y0: u16,
    pub x1: u16,
    pub y1: u16,
}
impl Area {
    pub const NONE: Area = Area { x0: W as u16, y0: H as u16, x1: 0, y1: 0 };
    pub const ALL: Area = Area { x0: 0, y0: 0, x1: W as u16, y1: H as u16 };
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1
    }
    fn add(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        *self = Area { x0: self.x0.min(x0 as u16), y0: self.y0.min(y0 as u16), x1: self.x1.max(x1 as u16), y1: self.y1.max(y1 as u16) };
    }
}

pub type Line = [u8; LETTERS];
/// How the wave looks: made up to `made`, heard up to `heard` (both 0 to 1).
#[derive(Clone, Copy)]
pub struct Wave<'a> {
    pub pcm: &'a [i16],
    pub made: f32,
    pub heard: f32,
}

pub struct Screen {
    pub dots: [u8; W * H],
    pub changed: Area,
    shown: [(Line, u8); LINES],
    wave: [(u8, u8, u8); 304],
}
impl Screen {
    pub const fn new() -> Self {
        Screen { dots: [0; W * H], changed: Area::ALL, shown: [([0; LETTERS], 0); LINES], wave: [(0, 0, 0); 304] }
    }
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, c: u8) {
        for r in y..y + h {
            self.dots[r * W + x..r * W + x + w].fill(c);
        }
        self.changed.add(x, y, x + w, y + h);
    }
    /// The two lines round the wave.
    pub fn begin(&mut self) {
        self.fill(8, 184, 304, 1, DIM);
        self.fill(8, 234, 304, 1, DIM);
    }
    pub fn line(&mut self, row: usize, text: &Line, bright: bool) {
        let c = if bright { BRIGHT } else { AMBER };
        if self.shown[row] == (*text, c) {
            return;
        }
        for i in 0..LETTERS {
            if self.shown[row].1 == c && self.shown[row].0[i] == text[i] {
                continue;
            }
            let g = FONT[(text[i].clamp(32, 126) - 32) as usize];
            let (x, y) = (8 + i * 8, 8 + row * 10);
            for (r, bits) in g.iter().enumerate() {
                for b in 0..8 {
                    self.dots[(y + r) * W + x + b] = if bits & (128 >> b) != 0 { c } else { 0 };
                }
            }
            self.changed.add(x, y, x + 8, y + 8);
        }
        self.shown[row] = (*text, c);
    }
    pub fn wave(&mut self, w: Option<Wave>) {
        for x in 0..304 {
            let f = x as f32 / 304.0;
            let want = match w {
                Some(w) if f <= w.made && !w.pcm.is_empty() => {
                    let n = w.pcm.len();
                    let p = &w.pcm[n * x / 304..(n * (x + 1) / 304).max(n * x / 304 + 1).min(n)];
                    let (lo, hi) = p.iter().step_by(3).fold((0i32, 0i32), |(a, b), v| (a.min(*v as i32), b.max(*v as i32)));
                    (((hi * 22 + 13000) / 26000) as u8, ((-lo * 22 + 13000) / 26000) as u8, if f <= w.heard { BRIGHT } else { AMBER })
                }
                _ => (0, 0, DIM),
            };
            if self.wave[x] != want {
                self.wave[x] = want;
                let (u, d, c) = want;
                self.fill(8 + x, MIDDLE - 22, 1, 46, 0);
                self.fill(8 + x, MIDDLE - u.min(22) as usize, 1, u.min(22) as usize + d.min(23) as usize + 1, c);
            }
        }
    }
}
