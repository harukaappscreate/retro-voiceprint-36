//! Core 1: makes the voice, and gives it to the amplifier MAX98357A on I2S.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

use core::cell::RefCell;
use core::sync::atomic::{AtomicU32, AtomicU8, Ordering::*};
use critical_section::Mutex;
use voicebox::{voice, Order, Smooth, Voice};

/// Samples in a second at the amplifier: four times the voice.
pub const RATE: u32 = voice::RATE * 4;
/// Bytes in the queue to the amplifier: 32 ms.
pub const QUEUE: usize = 4096;
/// Samples made at once: 4 ms.
const CHUNK: usize = 128;
/// The amplifier starts and stops in silence of this length: 60 ms.
const REST: usize = RATE as usize * 60 / 1000;

struct Post {
    order: Order,
    text: [u8; 100],
    n: usize,
}
static POST: Mutex<RefCell<Post>> = Mutex::new(RefCell::new(Post { order: Order::None, text: [0; 100], n: 0 }));
/// f32 as bits.
pub static VOLUME: AtomicU32 = AtomicU32::new(0);
/// 0 quiet, 1 making, 2 ready, 3 plays.
static WHAT: AtomicU8 = AtomicU8::new(0);
static AT: AtomicU32 = AtomicU32::new(0);
/// For the report: how often the queue ran dry while it played, the longest time for 4 ms of sound, and how long the voice took to make, in microseconds.
pub static DRY: AtomicU32 = AtomicU32::new(0);
pub static LONGEST: AtomicU32 = AtomicU32::new(0);
pub static MADE_IN: AtomicU32 = AtomicU32::new(0);

pub fn tell(order: Order, text: &[u8]) {
    critical_section::with(|cs| {
        let mut p = POST.borrow(cs).borrow_mut();
        p.order = order;
        p.n = text.len().min(100);
        let n = p.n;
        p.text[..n].copy_from_slice(&text[..n]);
    });
    match order {
        Order::Make => WHAT.store(1, Release),
        Order::Play => {
            AT.store(0, Relaxed);
            WHAT.store(3, Release)
        }
        _ => {}
    }
}
pub fn voice_now() -> Voice {
    match WHAT.load(Acquire) {
        1 => Voice::Making(voice::progress()),
        2 => Voice::Ready,
        3 => Voice::At(f32::from_bits(AT.load(Relaxed))),
        _ => Voice::Quiet,
    }
}

/// Where the samples go: the amplifier, or nowhere.
pub trait Out {
    /// Free bytes in the queue.
    fn free(&mut self) -> usize;
    fn push(&mut self, bytes: &[u8]);
    fn amplifier(&mut self, on: bool);
}

pub fn play(mut out: impl Out) -> ! {
    let smooth = Smooth::new();
    let mut bytes = [0u8; CHUNK * 4];
    // where it is: `None` = nothing to play, else the number of the sample at 32 kHz, `REST` samples of silence first
    let mut at: Option<usize> = None;
    let (mut loud, mut fade) = (0f32, 1f32);
    let mut stop = false;
    loop {
        let (order, text, n) = critical_section::with(|cs| {
            let mut p = POST.borrow(cs).borrow_mut();
            let o = core::mem::replace(&mut p.order, Order::None);
            (o, p.text, p.n)
        });
        match order {
            Order::Make => {
                (at, stop) = (None, false);
                out.amplifier(false);
                let t = esp_hal::time::Instant::now();
                voice::make(&text[..n]);
                MADE_IN.store(t.elapsed().as_micros() as u32, Relaxed);
                WHAT.store(2, Release);
            }
            Order::Play => (at, stop, fade) = (Some(0), false, 1.0),
            Order::Stop => {
                stop = true;
                if at.is_none() {
                    WHAT.store(0, Release);
                }
            }
            Order::None => {}
        }
        let free = out.free();
        if free < CHUNK * 4 {
            continue;
        }
        let t = esp_hal::time::Instant::now();
        let pcm = voice::pcm();
        let all = pcm.len() * 4;
        let want = f32::from_bits(VOLUME.load(Relaxed));
        for b in bytes.chunks_exact_mut(4) {
            let mut v = 0.0;
            if let Some(i) = at.as_mut() {
                if *i >= REST && *i < REST + all {
                    v = smooth.at(pcm, *i - REST);
                }
                *i += 1;
            }
            // the knob does not make steps that can be heard, and a stop is a short fade
            loud += (want - loud) * 0.002;
            if stop {
                fade = (fade - 1.0 / 320.0).max(0.0);
            }
            let v = ((v * loud * fade * 32767.0) as i16).to_le_bytes();
            b.copy_from_slice(&[v[0], v[1], v[0], v[1]]); // both sides the same, the amplifier takes the left one
        }
        if let Some(i) = at {
            if i <= CHUNK {
                out.amplifier(true); // silence is on its way already
            }
            // what is made now is heard after all that waits
            let heard = i.saturating_sub(REST + (QUEUE - free.min(QUEUE)) / 4);
            AT.store((heard as f32 / all.max(1) as f32).min(1.0).to_bits(), Relaxed);
            if i > all + 2 * REST || (stop && fade == 0.0) {
                at = None;
                out.amplifier(false);
                WHAT.store(0, Release);
            }
        }
        LONGEST.fetch_max(t.elapsed().as_micros() as u32, Relaxed);
        out.push(&bytes);
    }
}
