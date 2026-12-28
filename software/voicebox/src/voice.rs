//! The voice. `synth.c` is the program that speaks on the kernel too, not changed: it writes a short message to its console when samples are ready
//! (`ESC ] S , address , address of the length , samples BEL` at the start, `ESC ] A , address , samples , check BEL` when a part is done).
//! Here `sys_write` is not a kernel but this file. It copies the samples and compares the check.
//!
//! Only one core may use it at a time.

use core::ffi::{c_char, c_int, c_long, c_ulong};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::Relaxed};

/// Samples in a second.
pub const RATE: u32 = 8000;
/// The longest thing it says at once: eight seconds.
pub const MOST: usize = RATE as usize * 8;

extern "C" {
    fn synth_speak_hello(fd: c_int);
    fn synth_speak_romaji(fd: c_int, text: *const c_char);
}

static mut PCM: [i16; MOST] = [0; MOST];
static LEN: AtomicU32 = AtomicU32::new(0);
static ALL: AtomicU32 = AtomicU32::new(0);
static LIVE: AtomicPtr<u32> = AtomicPtr::new(core::ptr::null_mut());
/// FNV-1a 32 of the last part, as the voice says, and how many parts were not what it says.
static CHECK: AtomicU32 = AtomicU32::new(0);
static WRONG: AtomicU32 = AtomicU32::new(0);

pub fn fnv(pcm: &[i16]) -> u32 {
    pcm.iter().flat_map(|s| s.to_le_bytes()).fold(0x811C_9DC5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// Where the voice believes to have its console.
#[no_mangle]
extern "C" fn sys_write(_fd: c_int, buf: *const u8, len: c_ulong) -> c_long {
    // SAFETY: called by synth.c with its own buffer.
    let m = unsafe { core::slice::from_raw_parts(buf, len as usize) };
    let mut f = m[2..m.len() - 1].split(|b| *b == b',');
    let kind = f.next().unwrap_or(b"");
    let mut num = |radix: u64| f.next().unwrap_or(b"").iter().fold(0u64, |n, c| n * radix + (*c as char).to_digit(16).unwrap_or(0) as u64);
    match kind {
        b"S" => {
            num(16);
            LIVE.store(num(16) as usize as *mut u32, Relaxed);
        }
        b"A" => {
            let (at, n, check) = (num(16) as usize as *const i16, num(10) as usize, num(16) as u32);
            // SAFETY: synth.c names its own buffer and how much of it is filled.
            let part = unsafe { core::slice::from_raw_parts(at, n) };
            LIVE.store(core::ptr::null_mut(), Relaxed);
            if fnv(part) != check {
                WRONG.fetch_add(1, Relaxed);
            }
            CHECK.store(check, Relaxed);
            let have = LEN.load(Relaxed) as usize;
            let n = n.min(MOST - have);
            // SAFETY: nobody reads behind LEN.
            unsafe { core::ptr::copy_nonoverlapping(part.as_ptr(), (core::ptr::addr_of_mut!(PCM) as *mut i16).add(have), n) };
            LEN.store((have + n) as u32, Relaxed);
        }
        _ => {}
    }
    len as c_long
}

/// Makes the samples. An empty text is the greeting.
pub fn make(text: &[u8]) -> &'static [i16] {
    LEN.store(0, Relaxed);
    ALL.store(if text.is_empty() { 21_120 } else { guess(text) }, Relaxed);
    let mut z = [0u8; 128];
    let n = text.len().min(127);
    z[..n].copy_from_slice(&text[..n]);
    // SAFETY: both only call sys_write above.
    unsafe {
        if text.is_empty() {
            synth_speak_hello(1)
        } else {
            synth_speak_romaji(1, z.as_ptr() as *const c_char)
        }
    }
    pcm()
}
/// About how long it will be, for the bars that light up while it is made.
fn guess(text: &[u8]) -> u32 {
    text.iter().map(|c| if b"aiueo".contains(c) { 880 } else if *c == b' ' { 640 } else { 400 }).sum::<u32>() + 960
}
pub fn pcm() -> &'static [i16] {
    // SAFETY: the samples before LEN are ready.
    unsafe { core::slice::from_raw_parts(core::ptr::addr_of!(PCM) as *const i16, LEN.load(Relaxed) as usize) }
}
/// How much is made, 0 to 1. The other core may ask.
pub fn progress() -> f32 {
    let live = LIVE.load(Relaxed);
    // SAFETY: the address of the length inside synth.c, which stays where it is.
    let live = if live.is_null() { 0 } else { unsafe { live.read_volatile() } };
    ((LEN.load(Relaxed) + live) as f32 / ALL.load(Relaxed).max(1) as f32).min(1.0)
}
/// The check of the last part, and how many were wrong since the start.
pub fn check() -> (u32, u32) {
    (CHECK.load(Relaxed), WRONG.load(Relaxed))
}

/// One height for each bar: how many of its lamps are lit, from the middle outwards.
pub fn levels(pcm: &[i16], bars: &[u8; 36]) -> [u8; 36] {
    let mut loud = [0f32; 36];
    for (i, l) in loud.iter_mut().enumerate() {
        let part = &pcm[pcm.len() * i / 36..pcm.len() * (i + 1) / 36];
        *l = sqrt(part.iter().map(|v| *v as f32 * *v as f32).sum::<f32>() / part.len().max(1) as f32);
    }
    let most = loud.iter().fold(1f32, |a, b| a.max(*b));
    core::array::from_fn(|i| ((bars[i] as f32 * pow07(loud[i] / most) + 0.5) as u8).clamp(1, bars[i]))
}
pub fn sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..3 {
        y = 0.5 * (y + x / y);
    }
    y
}
/// x to the 0.7, for 0 to 1: a curve through square roots, right to 1 %.
fn pow07(x: f32) -> f32 {
    let (h, q) = (sqrt(x), sqrt(sqrt(x)));
    let s = sqrt(sqrt(q.max(1e-9)));
    h * q / s * sqrt(sqrt(s)) // 0.5 + 0.25 - 0.0625 + 0.0156
}
