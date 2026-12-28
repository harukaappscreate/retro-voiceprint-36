//! Independently written integer AArch64 AdvSIMD / FP helpers (`#![no_std]`).
//!
//! Covers the integer vector, table lookup, reduction, element move, and
//! vector load/store instructions executed by XNU `VMAPPLE` boot.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.

/// Read a vector register as 16 little-endian bytes.
#[inline]
pub fn get_bytes(v: &[u64; 2]) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0..8].copy_from_slice(&v[0].to_le_bytes());
    out[8..16].copy_from_slice(&v[1].to_le_bytes());
    out
}

/// Write a vector register from 16 little-endian bytes.
#[inline]
pub fn set_bytes(v: &mut [u64; 2], b: [u8; 16]) {
    let lo = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    let hi = u64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]);
    *v = [lo, hi];
}

/// ARMv8 `AdvSIMDExpandImm(op, cmode, imm8)`.
pub fn expand_imm(op: u32, cmode: u32, imm8: u64) -> u64 {
    match cmode >> 1 {
        0 => (imm8) | (imm8 << 32),                                // 32-bit lsl 0
        1 => (imm8 << 8) | (imm8 << 40),                           // 32-bit lsl 8
        2 => (imm8 << 16) | (imm8 << 48),                          // 32-bit lsl 16
        3 => (imm8 << 24) | (imm8 << 56),                          // 32-bit lsl 24
        4 => {
            let h = imm8 | (imm8 << 16);
            h | (h << 32)
        }
        5 => {
            let h = (imm8 << 8) | (imm8 << 24);
            h | (h << 32)
        }
        6 => {
            if (cmode & 1) == 0 {
                let w = (imm8 << 8) | 0xFF;
                w | (w << 32)
            } else {
                let w = (imm8 << 16) | 0xFFFF;
                w | (w << 32)
            }
        }
        7 => {
            if (cmode & 1) == 0 && op == 0 {
                // 8-bit replicated to every byte
                imm8.wrapping_mul(0x0101_0101_0101_0101)
            } else if (cmode & 1) == 0 && op == 1 {
                // 64-bit byte mask
                let mut res = 0u64;
                for i in 0..8 {
                    if ((imm8 >> i) & 1) != 0 {
                        res |= 0xFFu64 << (i * 8);
                    }
                }
                res
            } else {
                // FMOV imm (rare in kernel integer code; return expanded FP bits).
                let sign = (imm8 >> 7) & 1;
                let b6 = (imm8 >> 6) & 1;
                let exp_lo = (imm8 >> 4) & 3;
                let frac = imm8 & 0xF;
                if op == 0 {
                    let exp = (if b6 == 0 { 0x80u64 } else { 0x7Cu64 }) | exp_lo;
                    let f32b = ((sign << 31) | (exp << 23) | (frac << 19)) as u32 as u64;
                    f32b | (f32b << 32)
                } else {
                    let exp = (if b6 == 0 { 0x400u64 } else { 0x3FCu64 }) | exp_lo;
                    (sign << 63) | (exp << 52) | (frac << 48)
                }
            }
        }
        _ => 0,
    }
}

/// Return true if decoded `MOVI`/`ORR`/`MVNI`/`BIC` modified immediate executes here.
pub fn exec_mod_imm(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let op = (insn >> 29) & 1;
    let abc = (insn >> 16) & 7;
    let cmode = (insn >> 12) & 0xF;
    let defgh = (insn >> 5) & 0x1F;
    let rd = (insn & 0x1F) as usize;
    let imm8 = ((abc << 5) | defgh) as u64;
    let val = expand_imm(op, cmode, imm8);
    let hi = if q == 1 { val } else { 0 };

    if op == 0 {
        match cmode {
            0x0 | 0x2 | 0x4 | 0x6 | 0x8 | 0xA | 0xC | 0xD | 0xE | 0xF => {
                // MOVI (or FMOV imm for cmode=0xF)
                v[rd] = [val, hi];
                true
            }
            0x1 | 0x3 | 0x5 | 0x7 | 0x9 | 0xB => {
                // ORR imm
                v[rd][0] |= val;
                v[rd][1] = if q == 1 { v[rd][1] | val } else { 0 };
                true
            }
            _ => false,
        }
    } else {
        match cmode {
            0x0 | 0x2 | 0x4 | 0x6 | 0x8 | 0xA | 0xC | 0xD => {
                // MVNI
                v[rd] = [!val, if q == 1 { !val } else { 0 }];
                true
            }
            0x1 | 0x3 | 0x5 | 0x7 | 0x9 | 0xB => {
                // BIC imm
                v[rd][0] &= !val;
                v[rd][1] = if q == 1 { v[rd][1] & !val } else { 0 };
                true
            }
            0xE => {
                // MOVI .2d / .1d
                v[rd] = [val, hi];
                true
            }
            _ => false,
        }
    }
}

/// Three-same integer vector ops (`AND`/`ORR`/`EOR`/`BIC`/`ORN`/`BSL`/`BIT`/`BIF`,
/// `ADD`/`SUB`, `CMEQ`/`CMHI`/`CMGT`/`CMGE`, `USHL`).
pub fn exec_three_same(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let u = (insn >> 29) & 1;
    let size = (insn >> 22) & 3;
    let rm = ((insn >> 16) & 0x1F) as usize;
    let opcode = (insn >> 11) & 0x1F;
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;
    let nbytes = if q == 1 { 16 } else { 8 };

    match (u, opcode) {
        // Logical bitwise (0b00011): encoding uses `size` to select op!
        (_, 0x03) => {
            let a = v[rn];
            let b = v[rm];
            let mut res = [0u64; 2];
            for i in 0..2 {
                if i == 1 && q == 0 {
                    res[i] = 0;
                    break;
                }
                res[i] = match (u, size) {
                    (0, 0) => a[i] & b[i],                      // AND
                    (0, 1) => a[i] & !b[i],                     // BIC
                    (0, 2) => a[i] | b[i],                      // ORR
                    (0, 3) => a[i] | !b[i],                     // ORN
                    (1, 0) => a[i] ^ b[i],                      // EOR
                    (1, 1) => (a[i] & v[rd][i]) | (b[i] & !v[rd][i]), // BSL
                    (1, 2) => (a[i] & b[i]) | (v[rd][i] & !b[i]),     // BIT
                    (1, 3) => (a[i] & !b[i]) | (v[rd][i] & b[i]),     // BIF
                    _ => unreachable!(),
                };
            }
            v[rd] = res;
            true
        }
        // ADD (U=0, opcode=0x10) / SUB (U=1, opcode=0x10)
        (0, 0x10) | (1, 0x10) => {
            let is_sub = u == 1;
            let a = get_bytes(&v[rn]);
            let b = get_bytes(&v[rm]);
            let mut out = [0u8; 16];
            match size {
                0 => {
                    for i in 0..nbytes {
                        out[i] = if is_sub { a[i].wrapping_sub(b[i]) } else { a[i].wrapping_add(b[i]) };
                    }
                }
                1 => {
                    for i in (0..nbytes).step_by(2) {
                        let x = u16::from_le_bytes([a[i], a[i + 1]]);
                        let y = u16::from_le_bytes([b[i], b[i + 1]]);
                        let r = if is_sub { x.wrapping_sub(y) } else { x.wrapping_add(y) };
                        out[i..i + 2].copy_from_slice(&r.to_le_bytes());
                    }
                }
                2 => {
                    for i in (0..nbytes).step_by(4) {
                        let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                        let y = u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                        let r = if is_sub { x.wrapping_sub(y) } else { x.wrapping_add(y) };
                        out[i..i + 4].copy_from_slice(&r.to_le_bytes());
                    }
                }
                3 => {
                    for i in (0..nbytes).step_by(8) {
                        let x = u64::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4], a[i + 5], a[i + 6], a[i + 7]]);
                        let y = u64::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3], b[i + 4], b[i + 5], b[i + 6], b[i + 7]]);
                        let r = if is_sub { x.wrapping_sub(y) } else { x.wrapping_add(y) };
                        out[i..i + 8].copy_from_slice(&r.to_le_bytes());
                    }
                }
                _ => return false,
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // CMEQ (U=1, opcode=0x11) / CMHI (U=1, opcode=0x06) / CMHS (U=1, opcode=0x07)
        // CMGT (U=0, opcode=0x06) / CMGE (U=0, opcode=0x07)
        (1, 0x11) | (1, 0x06) | (1, 0x07) | (0, 0x06) | (0, 0x07) => {
            let a = get_bytes(&v[rn]);
            let b = get_bytes(&v[rm]);
            let mut out = [0u8; 16];
            let esize = 1usize << size;
            for i in (0..nbytes).step_by(esize) {
                let (ux, uy, sx, sy) = match size {
                    0 => (a[i] as u64, b[i] as u64, a[i] as i8 as i64, b[i] as i8 as i64),
                    1 => {
                        let x = u16::from_le_bytes([a[i], a[i + 1]]);
                        let y = u16::from_le_bytes([b[i], b[i + 1]]);
                        (x as u64, y as u64, x as i16 as i64, y as i16 as i64)
                    }
                    2 => {
                        let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                        let y = u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                        (x as u64, y as u64, x as i32 as i64, y as i32 as i64)
                    }
                    3 => {
                        let x = u64::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4], a[i + 5], a[i + 6], a[i + 7]]);
                        let y = u64::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3], b[i + 4], b[i + 5], b[i + 6], b[i + 7]]);
                        (x, y, x as i64, y as i64)
                    }
                    _ => return false,
                };
                let hit = match (u, opcode) {
                    (1, 0x11) => ux == uy,
                    (1, 0x06) => ux > uy,
                    (1, 0x07) => ux >= uy,
                    (0, 0x06) => sx > sy,
                    (0, 0x07) => sx >= sy,
                    _ => false,
                };
                if hit {
                    for k in 0..esize {
                        out[i + k] = 0xFF;
                    }
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // MLA (U=0, opcode=0x12) / MLS (U=1, opcode=0x12) / MUL (U=0, opcode=0x13)
        (0, 0x12) | (1, 0x12) | (0, 0x13) => {
            let a = get_bytes(&v[rn]);
            let b = get_bytes(&v[rm]);
            let mut out = get_bytes(&v[rd]);
            if q == 0 {
                for byte in &mut out[8..16] { *byte = 0; }
            }
            let esize = 1usize << size;
            for i in (0..nbytes).step_by(esize) {
                match size {
                    0 => {
                        let p = a[i].wrapping_mul(b[i]);
                        out[i] = match (u, opcode) {
                            (0, 0x12) => out[i].wrapping_add(p),
                            (1, 0x12) => out[i].wrapping_sub(p),
                            _ => p,
                        };
                    }
                    1 => {
                        let x = u16::from_le_bytes([a[i], a[i + 1]]);
                        let y = u16::from_le_bytes([b[i], b[i + 1]]);
                        let d = u16::from_le_bytes([out[i], out[i + 1]]);
                        let p = x.wrapping_mul(y);
                        let r = match (u, opcode) {
                            (0, 0x12) => d.wrapping_add(p),
                            (1, 0x12) => d.wrapping_sub(p),
                            _ => p,
                        };
                        out[i..i + 2].copy_from_slice(&r.to_le_bytes());
                    }
                    2 => {
                        let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                        let y = u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                        let d = u32::from_le_bytes([out[i], out[i + 1], out[i + 2], out[i + 3]]);
                        let p = x.wrapping_mul(y);
                        let r = match (u, opcode) {
                            (0, 0x12) => d.wrapping_add(p),
                            (1, 0x12) => d.wrapping_sub(p),
                            _ => p,
                        };
                        out[i..i + 4].copy_from_slice(&r.to_le_bytes());
                    }
                    _ => return false,
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // USHL (U=1, opcode=0x08) / SSHL (U=0, opcode=0x08)
        (1, 0x08) | (0, 0x08) => {
            let is_unsigned = u == 1;
            let a = get_bytes(&v[rn]);
            let b = get_bytes(&v[rm]);
            let mut out = [0u8; 16];
            let esize = 1usize << size;
            let ebits = (esize * 8) as i32;
            for i in (0..nbytes).step_by(esize) {
                let sh = b[i] as i8 as i32;
                match size {
                    0 => {
                        let x = a[i];
                        let r = if sh >= ebits {
                            0
                        } else if sh >= 0 {
                            x << sh
                        } else if -sh >= ebits {
                            if is_unsigned { 0 } else { ((x as i8) >> 7) as u8 }
                        } else if is_unsigned {
                            x >> (-sh)
                        } else {
                            ((x as i8) >> (-sh)) as u8
                        };
                        out[i] = r;
                    }
                    1 => {
                        let x = u16::from_le_bytes([a[i], a[i + 1]]);
                        let r = if sh >= ebits {
                            0
                        } else if sh >= 0 {
                            x << sh
                        } else if -sh >= ebits {
                            if is_unsigned { 0 } else { ((x as i16) >> 15) as u16 }
                        } else if is_unsigned {
                            x >> (-sh)
                        } else {
                            ((x as i16) >> (-sh)) as u16
                        };
                        out[i..i + 2].copy_from_slice(&r.to_le_bytes());
                    }
                    2 => {
                        let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                        let r = if sh >= ebits {
                            0
                        } else if sh >= 0 {
                            x << sh
                        } else if -sh >= ebits {
                            if is_unsigned { 0 } else { ((x as i32) >> 31) as u32 }
                        } else if is_unsigned {
                            x >> (-sh)
                        } else {
                            ((x as i32) >> (-sh)) as u32
                        };
                        out[i..i + 4].copy_from_slice(&r.to_le_bytes());
                    }
                    3 => {
                        let x = u64::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4], a[i + 5], a[i + 6], a[i + 7]]);
                        let r = if sh >= ebits {
                            0
                        } else if sh >= 0 {
                            x << sh
                        } else if -sh >= ebits {
                            if is_unsigned { 0 } else { ((x as i64) >> 63) as u64 }
                        } else if is_unsigned {
                            x >> (-sh)
                        } else {
                            ((x as i64) >> (-sh)) as u64
                        };
                        out[i..i + 8].copy_from_slice(&r.to_le_bytes());
                    }
                    _ => return false,
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        _ => false,
    }
}

/// Shift by immediate (`SHL`, `USHR`, `SSHR`).
pub fn exec_shift_imm(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let u = (insn >> 29) & 1;
    let immh = (insn >> 19) & 0xF;
    let immb = (insn >> 16) & 7;
    let opcode = (insn >> 11) & 0x1F;
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;
    if immh == 0 {
        return false;
    }
    let esize_shift = if (immh & 8) != 0 {
        3
    } else if (immh & 4) != 0 {
        2
    } else if (immh & 2) != 0 {
        1
    } else {
        0
    };
    let esize = 1usize << esize_shift;
    let ebits = (esize * 8) as u32;
    let immhb = (immh << 3) | immb;
    let nbytes = if q == 1 { 16 } else { 8 };

    let a = get_bytes(&v[rn]);
    let mut out = [0u8; 16];

    match (u, opcode) {
        // SHL (U=0, opcode=0x0A)
        (0, 0x0A) => {
            let sh = immhb - ebits;
            for i in (0..nbytes).step_by(esize) {
                match esize_shift {
                    0 => out[i] = a[i].wrapping_shl(sh),
                    1 => {
                        let x = u16::from_le_bytes([a[i], a[i + 1]]);
                        out[i..i + 2].copy_from_slice(&x.wrapping_shl(sh).to_le_bytes());
                    }
                    2 => {
                        let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                        out[i..i + 4].copy_from_slice(&x.wrapping_shl(sh).to_le_bytes());
                    }
                    3 => {
                        let x = u64::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4], a[i + 5], a[i + 6], a[i + 7]]);
                        out[i..i + 8].copy_from_slice(&x.wrapping_shl(sh).to_le_bytes());
                    }
                    _ => return false,
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // SSHR (U=0, opcode=0x00)
        (0, 0x00) => {
            let sh = (ebits * 2) - immhb;
            for i in (0..nbytes).step_by(esize) {
                match esize_shift {
                    0 => out[i] = ((a[i] as i8) >> sh.min(7)) as u8,
                    1 => {
                        let x = u16::from_le_bytes([a[i], a[i + 1]]) as i16;
                        let r = (x >> sh.min(15)) as u16;
                        out[i..i + 2].copy_from_slice(&r.to_le_bytes());
                    }
                    2 => {
                        let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]) as i32;
                        let r = (x >> sh.min(31)) as u32;
                        out[i..i + 4].copy_from_slice(&r.to_le_bytes());
                    }
                    3 => {
                        let x = u64::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4], a[i + 5], a[i + 6], a[i + 7]]) as i64;
                        let r = (x >> sh.min(63)) as u64;
                        out[i..i + 8].copy_from_slice(&r.to_le_bytes());
                    }
                    _ => return false,
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // USHL (U=1, opcode=0x00) is USHR; handle USHLL/SSHLL (opcode=0x14)
        (0, 0x14) | (1, 0x14) => {
            if (immh & 8) != 0 {
                return false;
            }
            let src_bytes = 1usize << esize_shift;
            let dst_bytes = src_bytes * 2;
            let sh = immhb - (src_bytes * 8) as u32;
            let src_base = if q == 1 { 8 } else { 0 };
            let count = 8 / src_bytes;
            let is_unsigned = u == 1;
            for k in 0..count {
                let s = src_base + k * src_bytes;
                let d = k * dst_bytes;
                let val = match src_bytes {
                    1 => if is_unsigned { a[s] as u64 } else { a[s] as i8 as i64 as u64 },
                    2 => {
                        let x = u16::from_le_bytes([a[s], a[s + 1]]);
                        if is_unsigned { x as u64 } else { x as i16 as i64 as u64 }
                    }
                    4 => {
                        let x = u32::from_le_bytes([a[s], a[s + 1], a[s + 2], a[s + 3]]);
                        if is_unsigned { x as u64 } else { x as i32 as i64 as u64 }
                    }
                    _ => return false,
                };
                let shifted = val.wrapping_shl(sh);
                out[d..d + dst_bytes].copy_from_slice(&shifted.to_le_bytes()[..dst_bytes]);
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // USHR (U=1, opcode=0x00)
        (1, 0x00) => {
            let sh = (ebits * 2) - immhb;
            for i in (0..nbytes).step_by(esize) {
                match esize_shift {
                    0 => out[i] = if sh >= 8 { 0 } else { a[i] >> sh },
                    1 => {
                        let x = u16::from_le_bytes([a[i], a[i + 1]]);
                        let r = if sh >= 16 { 0 } else { x >> sh };
                        out[i..i + 2].copy_from_slice(&r.to_le_bytes());
                    }
                    2 => {
                        let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                        let r = if sh >= 32 { 0 } else { x >> sh };
                        out[i..i + 4].copy_from_slice(&r.to_le_bytes());
                    }
                    3 => {
                        let x = u64::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4], a[i + 5], a[i + 6], a[i + 7]]);
                        let r = if sh >= 64 { 0 } else { x >> sh };
                        out[i..i + 8].copy_from_slice(&r.to_le_bytes());
                    }
                    _ => return false,
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // SHRN / SHRN2 (U=0, opcode=0x10)
        (0, 0x10) => {
            if (immh & 8) != 0 {
                return false;
            }
            let dest_bytes = 1usize << esize_shift;
            let src_bytes = dest_bytes * 2;
            let src_bits = (src_bytes * 8) as u32;
            let sh = src_bits - immhb;
            let mut out = if q == 1 { get_bytes(&v[rd]) } else { [0u8; 16] };
            let dst_base = if q == 1 { 8 } else { 0 };
            let count = 8 / dest_bytes;
            for k in 0..count {
                let s = k * src_bytes;
                let d = dst_base + k * dest_bytes;
                let src_val = match src_bytes {
                    2 => u16::from_le_bytes([a[s], a[s + 1]]) as u64,
                    4 => u32::from_le_bytes([a[s], a[s + 1], a[s + 2], a[s + 3]]) as u64,
                    8 => u64::from_le_bytes([
                        a[s], a[s + 1], a[s + 2], a[s + 3], a[s + 4], a[s + 5], a[s + 6], a[s + 7],
                    ]),
                    _ => return false,
                };
                let shifted = if sh >= 64 { 0 } else { src_val >> sh };
                out[d..d + dest_bytes].copy_from_slice(&shifted.to_le_bytes()[..dest_bytes]);
            }
            set_bytes(&mut v[rd], out);
            true
        }
        _ => false,
    }
}

/// Across-lanes reduction (`UMAXV`, `UMINV`, `ADDV`).
pub fn exec_across_lanes(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let u = (insn >> 29) & 1;
    let size = (insn >> 22) & 3;
    let opcode = (insn >> 12) & 0x1F;
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;
    let nbytes = if q == 1 { 16 } else { 8 };
    let a = get_bytes(&v[rn]);

    match (u, opcode, size) {
        // UMINV (U=1, opcode=0x1A)
        (1, 0x1A, 0) => {
            let m = a[..nbytes].iter().copied().min().unwrap_or(0);
            v[rd] = [m as u64, 0];
            true
        }
        (1, 0x1A, 1) => {
            let mut m = u16::MAX;
            for i in (0..nbytes).step_by(2) {
                let x = u16::from_le_bytes([a[i], a[i + 1]]);
                if x < m { m = x; }
            }
            v[rd] = [m as u64, 0];
            true
        }
        (1, 0x1A, 2) => {
            let mut m = u32::MAX;
            for i in (0..nbytes).step_by(4) {
                let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                if x < m { m = x; }
            }
            v[rd] = [m as u64, 0];
            true
        }
        // UMAXV (U=1, opcode=0x0A)
        (1, 0x0A, 0) => {
            let m = a[..nbytes].iter().copied().max().unwrap_or(0);
            v[rd] = [m as u64, 0];
            true
        }
        (1, 0x0A, 1) => {
            let mut m = 0u16;
            for i in (0..nbytes).step_by(2) {
                let x = u16::from_le_bytes([a[i], a[i + 1]]);
                if x > m { m = x; }
            }
            v[rd] = [m as u64, 0];
            true
        }
        (1, 0x0A, 2) => {
            let mut m = 0u32;
            for i in (0..nbytes).step_by(4) {
                let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                if x > m { m = x; }
            }
            v[rd] = [m as u64, 0];
            true
        }
        // ADDV (U=0, opcode=0x1B)
        (0, 0x1B, 0) => {
            let mut s = 0u8;
            for &b in &a[..nbytes] {
                s = s.wrapping_add(b);
            }
            v[rd] = [s as u64, 0];
            true
        }
        (0, 0x1B, 1) => {
            let mut s = 0u16;
            for i in (0..nbytes).step_by(2) {
                s = s.wrapping_add(u16::from_le_bytes([a[i], a[i + 1]]));
            }
            v[rd] = [s as u64, 0];
            true
        }
        (0, 0x1B, 2) => {
            let mut s = 0u32;
            for i in (0..nbytes).step_by(4) {
                s = s.wrapping_add(u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]));
            }
            v[rd] = [s as u64, 0];
            true
        }
        _ => false,
    }
}

/// Two-register miscellaneous (`CNT`, `XTN`/`XTN2`, `FNEG`).
pub fn exec_two_reg_misc(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let u = (insn >> 29) & 1;
    let size = (insn >> 22) & 3;
    let opcode = (insn >> 12) & 0x1F;
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;
    let nbytes = if q == 1 { 16 } else { 8 };
    let a = get_bytes(&v[rn]);

    match (u, opcode) {
        // CNT (U=0, size=0, opcode=0x05)
        (0, 0x05) if size == 0 => {
            let mut out = [0u8; 16];
            for i in 0..nbytes {
                out[i] = a[i].count_ones() as u8;
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // XTN / XTN2 (U=0, opcode=0x12)
        (0, 0x12) if size < 3 => {
            let dst_bytes = 1usize << size;
            let src_bytes = dst_bytes * 2;
            let mut out = if q == 1 { get_bytes(&v[rd]) } else { [0u8; 16] };
            let dst_base = if q == 1 { 8 } else { 0 };
            let count = 8 / dst_bytes;
            for k in 0..count {
                let s = k * src_bytes;
                let d = dst_base + k * dst_bytes;
                out[d..d + dst_bytes].copy_from_slice(&a[s..s + dst_bytes]);
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // CMEQ (zero) (U=0, opcode=0x09)
        (0, 0x09) => {
            let esize = 1usize << size;
            let mut out = [0u8; 16];
            for i in (0..nbytes).step_by(esize) {
                let is_zero = a[i..i + esize].iter().all(|&b| b == 0);
                if is_zero {
                    out[i..i + esize].fill(0xFF);
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // CMLT (zero) (U=0, opcode=0x0A)
        (0, 0x0A) => {
            let esize = 1usize << size;
            let mut out = [0u8; 16];
            for i in (0..nbytes).step_by(esize) {
                let is_neg = (a[i + esize - 1] & 0x80) != 0;
                if is_neg {
                    out[i..i + esize].fill(0xFF);
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        // FNEG (U=1, size[1]=1, opcode=0x0F)
        (1, 0x0F) if (size & 2) != 0 => {
            let mut out = [0u8; 16];
            let esize = if (size & 1) == 0 { 4 } else { 8 };
            for i in (0..nbytes).step_by(esize) {
                if esize == 4 {
                    let x = u32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]);
                    out[i..i + 4].copy_from_slice(&(x ^ 0x8000_0000).to_le_bytes());
                } else {
                    let x = u64::from_le_bytes([
                        a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4], a[i + 5], a[i + 6], a[i + 7],
                    ]);
                    out[i..i + 8].copy_from_slice(&(x ^ 0x8000_0000_0000_0000).to_le_bytes());
                }
            }
            set_bytes(&mut v[rd], out);
            true
        }
        _ => false,
    }
}

/// Three-different vector ops (`SMULL`/`SMULL2`, `UMULL`/`UMULL2`).
pub fn exec_three_diff(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let u = (insn >> 29) & 1;
    let size = (insn >> 22) & 3;
    let rm = ((insn >> 16) & 0x1F) as usize;
    let opcode = (insn >> 12) & 0xF;
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;

    if opcode == 0x01 && size <= 2 {
        // SADDW / SADDW2 (U=0) and UADDW / UADDW2 (U=1)
        let src_bytes = 1usize << size;
        let dst_bytes = src_bytes * 2;
        let src_base = if q == 1 { 8 } else { 0 };
        let count = 8 / src_bytes;
        let a = get_bytes(&v[rn]);
        let b = get_bytes(&v[rm]);
        let mut out = [0u8; 16];
        let is_unsigned = u == 1;
        for k in 0..count {
            let s = src_base + k * src_bytes;
            let d = k * dst_bytes;
            let sum: u64 = match dst_bytes {
                2 => {
                    let x = u16::from_le_bytes([a[d], a[d + 1]]);
                    let y = if is_unsigned { b[s] as u16 } else { b[s] as i8 as i16 as u16 };
                    x.wrapping_add(y) as u64
                }
                4 => {
                    let x = u32::from_le_bytes([a[d], a[d + 1], a[d + 2], a[d + 3]]);
                    let y_raw = u16::from_le_bytes([b[s], b[s + 1]]);
                    let y = if is_unsigned { y_raw as u32 } else { y_raw as i16 as i32 as u32 };
                    x.wrapping_add(y) as u64
                }
                8 => {
                    let x = u64::from_le_bytes([
                        a[d], a[d + 1], a[d + 2], a[d + 3], a[d + 4], a[d + 5], a[d + 6], a[d + 7],
                    ]);
                    let y_raw = u32::from_le_bytes([b[s], b[s + 1], b[s + 2], b[s + 3]]);
                    let y = if is_unsigned { y_raw as u64 } else { y_raw as i32 as i64 as u64 };
                    x.wrapping_add(y)
                }
                _ => return false,
            };
            out[d..d + dst_bytes].copy_from_slice(&sum.to_le_bytes()[..dst_bytes]);
        }
        set_bytes(&mut v[rd], out);
        return true;
    }

    if opcode != 0x0C || size > 2 {
        return false;
    }
    let src_bytes = 1usize << size;
    let dst_bytes = src_bytes * 2;
    let src_base = if q == 1 { 8 } else { 0 };
    let count = 8 / src_bytes;
    let a = get_bytes(&v[rn]);
    let b = get_bytes(&v[rm]);
    let mut out = [0u8; 16];
    let is_unsigned = u == 1;

    for k in 0..count {
        let s = src_base + k * src_bytes;
        let d = k * dst_bytes;
        let prod: u64 = match src_bytes {
            1 => {
                if is_unsigned {
                    (a[s] as u16).wrapping_mul(b[s] as u16) as u64
                } else {
                    (a[s] as i8 as i16).wrapping_mul(b[s] as i8 as i16) as u16 as u64
                }
            }
            2 => {
                let x = u16::from_le_bytes([a[s], a[s + 1]]);
                let y = u16::from_le_bytes([b[s], b[s + 1]]);
                if is_unsigned {
                    (x as u32).wrapping_mul(y as u32) as u64
                } else {
                    (x as i16 as i32).wrapping_mul(y as i16 as i32) as u32 as u64
                }
            }
            4 => {
                let x = u32::from_le_bytes([a[s], a[s + 1], a[s + 2], a[s + 3]]);
                let y = u32::from_le_bytes([b[s], b[s + 1], b[s + 2], b[s + 3]]);
                if is_unsigned {
                    (x as u64).wrapping_mul(y as u64)
                } else {
                    (x as i32 as i64).wrapping_mul(y as i32 as i64) as u64
                }
            }
            _ => return false,
        };
        out[d..d + dst_bytes].copy_from_slice(&prod.to_le_bytes()[..dst_bytes]);
    }
    set_bytes(&mut v[rd], out);
    true
}

/// `TBL` / `TBX` table lookup (1..=4 table registers).
pub fn exec_tbl(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let rm = ((insn >> 16) & 0x1F) as usize;
    let len = ((insn >> 13) & 3) as usize + 1;
    let op = (insn >> 12) & 1; // 0 = TBL, 1 = TBX
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;
    let nbytes = if q == 1 { 16 } else { 8 };

    let mut table = [0u8; 64];
    for t in 0..len {
        let tb = get_bytes(&v[(rn + t) & 31]);
        table[t * 16..(t + 1) * 16].copy_from_slice(&tb);
    }
    let table_len = len * 16;
    let idx = get_bytes(&v[rm]);
    let mut out = if op == 1 { get_bytes(&v[rd]) } else { [0u8; 16] };
    for i in 0..nbytes {
        let k = idx[i] as usize;
        if k < table_len {
            out[i] = table[k];
        } else if op == 0 {
            out[i] = 0;
        }
    }
    if q == 0 {
        for b in &mut out[8..16] {
            *b = 0;
        }
    }
    set_bytes(&mut v[rd], out);
    true
}

/// Permute instructions (`UZP1`, `UZP2`, `TRN1`, `TRN2`, `ZIP1`, `ZIP2`).
pub fn exec_permute(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let size = (insn >> 22) & 3;
    let rm = ((insn >> 16) & 0x1F) as usize;
    let opcode = (insn >> 12) & 7;
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;
    if size == 3 && q == 0 {
        return false;
    }
    let esize = 1usize << size;
    let datasize = if q == 1 { 16 } else { 8 };
    let elems = datasize / esize;
    let pairs = elems / 2;
    let a = get_bytes(&v[rn]);
    let b = get_bytes(&v[rm]);
    let mut out = [0u8; 16];

    let copy_elem = |dst: &mut [u8; 16], dst_e: usize, src: &[u8; 16], src_e: usize| {
        let d = dst_e * esize;
        let s = src_e * esize;
        dst[d..d + esize].copy_from_slice(&src[s..s + esize]);
    };

    match opcode {
        // UZP1
        1 => {
            for i in 0..elems {
                let src_e = 2 * i;
                if src_e < elems {
                    copy_elem(&mut out, i, &a, src_e);
                } else {
                    copy_elem(&mut out, i, &b, src_e - elems);
                }
            }
        }
        // UZP2
        5 => {
            for i in 0..elems {
                let src_e = 2 * i + 1;
                if src_e < elems {
                    copy_elem(&mut out, i, &a, src_e);
                } else {
                    copy_elem(&mut out, i, &b, src_e - elems);
                }
            }
        }
        // TRN1
        2 => {
            for p in 0..pairs {
                copy_elem(&mut out, 2 * p, &a, 2 * p);
                copy_elem(&mut out, 2 * p + 1, &b, 2 * p);
            }
        }
        // TRN2
        6 => {
            for p in 0..pairs {
                copy_elem(&mut out, 2 * p, &a, 2 * p + 1);
                copy_elem(&mut out, 2 * p + 1, &b, 2 * p + 1);
            }
        }
        // ZIP1
        3 => {
            for p in 0..pairs {
                copy_elem(&mut out, 2 * p, &a, p);
                copy_elem(&mut out, 2 * p + 1, &b, p);
            }
        }
        // ZIP2
        7 => {
            for p in 0..pairs {
                copy_elem(&mut out, 2 * p, &a, pairs + p);
                copy_elem(&mut out, 2 * p + 1, &b, pairs + p);
            }
        }
        _ => return false,
    }
    set_bytes(&mut v[rd], out);
    true
}

/// `EXT` extract vector from pair of vectors.
pub fn exec_ext(v: &mut [[u64; 2]; 32], insn: u32) -> bool {
    let q = (insn >> 30) & 1;
    let rm = ((insn >> 16) & 0x1F) as usize;
    let imm4 = ((insn >> 11) & 0xF) as usize;
    let rn = ((insn >> 5) & 0x1F) as usize;
    let rd = (insn & 0x1F) as usize;
    if q == 0 && (imm4 & 8) != 0 {
        return false;
    }
    let nbytes = if q == 1 { 16 } else { 8 };
    let a = get_bytes(&v[rn]);
    let b = get_bytes(&v[rm]);
    let mut concat = [0u8; 32];
    concat[..nbytes].copy_from_slice(&a[..nbytes]);
    concat[nbytes..2 * nbytes].copy_from_slice(&b[..nbytes]);
    let mut out = [0u8; 16];
    out[..nbytes].copy_from_slice(&concat[imm4..imm4 + nbytes]);
    set_bytes(&mut v[rd], out);
    true
}
