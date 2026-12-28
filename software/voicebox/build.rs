//! Compiles the voice (../voice/synth.c, the same file that runs on the kernel) and makes the tables of lamps and keys from the tables of the board.
use std::{env, fs, path::PathBuf};

fn main() {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let c = here.join("../voice/synth.c");
    let mut b = cc::Build::new();
    b.file(&c).opt_level(2).warnings(false).flag("-ffreestanding");
    if env::var("TARGET").unwrap().starts_with("xtensa") {
        b.compiler("xtensa-esp32s3-elf-gcc").flag("-mlongcalls");
    }
    b.compile("synth");
    println!("cargo:rerun-if-changed={}", c.display());

    // the board has the last word: ../../data comes from the circuit
    let data = here.join("../../data");
    let read = |f: &str| {
        println!("cargo:rerun-if-changed={}", data.join(f).display());
        fs::read_to_string(data.join(f)).unwrap()
    };
    let mut out = String::from("/// Bar (0 to 35), place from below, place in the 144 brightness registers of the driver (0 = 0x24).\npub const LAMPS: [(u8, u8, u8); 144] = [\n");
    let mut bars = [0u8; 36];
    for l in read("lamps.csv").lines().skip(1) {
        let f: Vec<&str> = l.split(',').collect();
        let (bar, up, reg) = (f[1].parse::<u8>().unwrap() - 1, f[2].parse::<u8>().unwrap() - 1, u8::from_str_radix(&f[5][2..], 16).unwrap() - 0x24);
        out += &format!("    ({bar}, {up}, {reg}),\n");
        bars[bar as usize] += 1;
    }
    out += &format!("];\n/// How many lamps each bar has: the shape of the voice.\npub const BARS: [u8; 36] = {bars:?};\n");
    let mut keys = [0u8; 32];
    for l in read("keys.csv").lines().skip(1) {
        // the key itself can be a comma, in quotes
        let (name, rest) = match l.strip_prefix('"') {
            Some(r) => r.split_once("\",").unwrap(),
            None => l.split_once(',').unwrap(),
        };
        let f: Vec<&str> = rest.split(',').collect();
        let at = (f[0] == "0x21") as usize * 16 + f[1].parse::<usize>().unwrap() * 8 + f[2].parse::<usize>().unwrap();
        keys[at] = match name {
            "HELLO" => 1,
            "SPACE" => b' ',
            "BACKSPACE" => 8,
            "ENTER" => b'\n',
            k => k.as_bytes()[0].to_ascii_lowercase(),
        };
    }
    out += &format!("/// What the 32 inputs of the two key readers mean. 1 = HELLO.\npub const INPUTS: [u8; 32] = {keys:?};\n");
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("board.rs"), out).unwrap();
}
