//! `#![no_std]` LZ4 block codec and 16 KiB page integrity helpers.
//!
//! Copyright (c) 2026 haruka_apps. MIT License.
//!
//! Implements the standard LZ4 block format specification (token byte, literal
//! length/bytes, 16-bit LE match offset, match length with `MINMATCH = 4`,
//! `MFLIMIT = 12`, `LASTLITERALS = 5`) with zero external dependencies and no
//! unsafe code. The match search is similar to LZ4's lz4.c (see NOTICE.md).

pub const HASH_BITS: usize = 11;
pub const HASH_LEN: usize = 1 << HASH_BITS; // 2048 * u16 = 4 KiB
const HASH_EMPTY: u16 = 0xFFFF;
const MINMATCH: usize = 4;
const MFLIMIT: usize = 12;
const LASTLITERALS: usize = 5;

#[inline]
fn hash4(v: u32) -> usize {
    (v.wrapping_mul(2_654_435_761) >> (32 - HASH_BITS)) as usize
}

#[inline]
fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn write_extra_len(dst: &mut [u8], op: &mut usize, mut len: usize) -> bool {
    while len >= 255 {
        if *op >= dst.len() {
            return false;
        }
        dst[*op] = 255;
        *op += 1;
        len -= 255;
    }
    if *op >= dst.len() {
        return false;
    }
    dst[*op] = len as u8;
    *op += 1;
    true
}

/// Compress `src` (length must be `<= 65534` so every offset fits in `u16`) into `dst`
/// using the standard LZ4 block format. Returns `None` if the compressed output would
/// exceed `dst.len()`.
pub fn compress_block(src: &[u8], dst: &mut [u8], hash: &mut [u16; HASH_LEN]) -> Option<usize> {
    let src_len = src.len();
    if src_len >= HASH_EMPTY as usize {
        return None;
    }
    hash.fill(HASH_EMPTY);

    let mut ip: usize = 0;
    let mut anchor: usize = 0;
    let mut op: usize = 0;

    if src_len >= MFLIMIT + 1 {
        let mflimit = src_len - MFLIMIT;
        let matchlimit = src_len - LASTLITERALS;

        while ip <= mflimit {
            // Find a 4-byte match via direct-mapped hash table (skip step grows on misses).
            let mut step: usize = 1;
            let mut find_match_attempts: usize = 1 << 6;
            let mut match_pos: usize = 0;
            let mut found = false;

            loop {
                if ip > mflimit {
                    break;
                }
                let v = read_u32_le(src, ip);
                let h = hash4(v);
                let prev = hash[h];
                hash[h] = ip as u16;
                if prev != HASH_EMPTY {
                    let cand = prev as usize;
                    if cand < ip && ip - cand <= 65535 && read_u32_le(src, cand) == v {
                        match_pos = cand;
                        found = true;
                        break;
                    }
                }
                let next_step = step + (find_match_attempts >> 6);
                find_match_attempts += 1;
                ip = ip.saturating_add(step);
                step = next_step;
            }

            if !found {
                break;
            }

            // Extend match backwards when safe (never past anchor or start of src).
            while ip > anchor && match_pos > 0 && src[ip - 1] == src[match_pos - 1] {
                ip -= 1;
                match_pos -= 1;
            }

            // Emit token + literal length + literals.
            let lit_len = ip - anchor;
            let token_pos = op;
            if op >= dst.len() {
                return None;
            }
            op += 1;

            let token_lit = if lit_len >= 15 {
                if !write_extra_len(dst, &mut op, lit_len - 15) {
                    return None;
                }
                15u8
            } else {
                lit_len as u8
            };

            if op + lit_len + 2 > dst.len() {
                return None;
            }
            dst[op..op + lit_len].copy_from_slice(&src[anchor..ip]);
            op += lit_len;

            // Emit 16-bit little-endian match offset.
            let offset = (ip - match_pos) as u16;
            dst[op] = (offset & 0xFF) as u8;
            dst[op + 1] = (offset >> 8) as u8;
            op += 2;

            // Extend match forwards up to matchlimit (overlapping matches allowed).
            let mut m_ip = ip + MINMATCH;
            let mut m_ref = match_pos + MINMATCH;
            let mut matched_tail = true;
            while m_ip + 8 <= matchlimit {
                let a = u64::from_le_bytes([
                    src[m_ip],
                    src[m_ip + 1],
                    src[m_ip + 2],
                    src[m_ip + 3],
                    src[m_ip + 4],
                    src[m_ip + 5],
                    src[m_ip + 6],
                    src[m_ip + 7],
                ]);
                let b = u64::from_le_bytes([
                    src[m_ref],
                    src[m_ref + 1],
                    src[m_ref + 2],
                    src[m_ref + 3],
                    src[m_ref + 4],
                    src[m_ref + 5],
                    src[m_ref + 6],
                    src[m_ref + 7],
                ]);
                if a != b {
                    let diff = (a ^ b).trailing_zeros() / 8;
                    m_ip += diff as usize;
                    matched_tail = false;
                    break;
                }
                m_ip += 8;
                m_ref += 8;
            }
            if matched_tail {
                while m_ip < matchlimit && src[m_ip] == src[m_ref] {
                    m_ip += 1;
                    m_ref += 1;
                }
            }

            let match_extra = (m_ip - ip) - MINMATCH;
            let token_match = if match_extra >= 15 {
                if !write_extra_len(dst, &mut op, match_extra - 15) {
                    return None;
                }
                15u8
            } else {
                match_extra as u8
            };
            dst[token_pos] = (token_lit << 4) | token_match;

            ip = m_ip;
            anchor = ip;

            // Update hash near the end of the match for better chained compression.
            if ip <= mflimit && ip >= 2 {
                let v = read_u32_le(src, ip - 2);
                hash[hash4(v)] = (ip - 2) as u16;
            }
        }
    }

    // Emit final literals sequence (no match offset after it).
    let last_lit = src_len - anchor;
    if op >= dst.len() {
        return None;
    }
    let token_pos = op;
    op += 1;
    let token_lit = if last_lit >= 15 {
        if !write_extra_len(dst, &mut op, last_lit - 15) {
            return None;
        }
        15u8
    } else {
        last_lit as u8
    };
    dst[token_pos] = token_lit << 4;
    if op + last_lit > dst.len() {
        return None;
    }
    dst[op..op + last_lit].copy_from_slice(&src[anchor..src_len]);
    op += last_lit;

    Some(op)
}

/// Decompress a standard LZ4 block `src` into `dst` with strict bounds checks.
/// Returns the exact number of bytes written to `dst`, or `Err(())` on invalid input.
pub fn decompress_block(src: &[u8], dst: &mut [u8]) -> Result<usize, ()> {
    let mut ip: usize = 0;
    let mut op: usize = 0;
    let src_len = src.len();
    let dst_len = dst.len();

    while ip < src_len {
        let token = src[ip];
        ip += 1;

        // Literal length.
        let mut lit_len = (token >> 4) as usize;
        if lit_len == 15 {
            loop {
                if ip >= src_len {
                    return Err(());
                }
                let s = src[ip];
                ip += 1;
                lit_len = lit_len.checked_add(s as usize).ok_or(())?;
                if s != 255 {
                    break;
                }
            }
        }

        // Bounds check and copy literals.
        let ip_end = ip.checked_add(lit_len).ok_or(())?;
        let op_end = op.checked_add(lit_len).ok_or(())?;
        if ip_end > src_len || op_end > dst_len {
            return Err(());
        }
        dst[op..op_end].copy_from_slice(&src[ip..ip_end]);
        ip = ip_end;
        op = op_end;

        // End of block occurs immediately after the last literal run.
        if ip == src_len {
            break;
        }

        // 16-bit LE match offset.
        if ip + 2 > src_len {
            return Err(());
        }
        let offset = (src[ip] as usize) | ((src[ip + 1] as usize) << 8);
        ip += 2;
        if offset == 0 || offset > op {
            return Err(());
        }

        // Match length.
        let mut match_len = (token & 0x0F) as usize;
        if match_len == 15 {
            loop {
                if ip >= src_len {
                    return Err(());
                }
                let s = src[ip];
                ip += 1;
                match_len = match_len.checked_add(s as usize).ok_or(())?;
                if s != 255 {
                    break;
                }
            }
        }
        match_len = match_len.checked_add(MINMATCH).ok_or(())?;

        let match_end = op.checked_add(match_len).ok_or(())?;
        if match_end > dst_len {
            return Err(());
        }

        let start = op - offset;
        if offset >= match_len {
            // Non-overlapping copy: safe slice copy.
            dst.copy_within(start..start + match_len, op);
            op = match_end;
        } else {
            // Overlapping match (RLE expansion): copy byte-by-byte to repeat pattern.
            let mut r = start;
            while op < match_end {
                dst[op] = dst[r];
                op += 1;
                r += 1;
            }
        }
    }

    Ok(op)
}

/// Fast 64-bit FNV-1a checksum over a byte slice (processes 8 bytes per iteration).
#[inline]
pub fn page_hash64(page: &[u8]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut chunks = page.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
        h ^= w;
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    for &b in chunks.remainder() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h
}

/// Return `true` if every byte in `page` is zero (processes 8 bytes per iteration).
#[inline]
pub fn is_all_zero(page: &[u8]) -> bool {
    let mut chunks = page.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
        if w != 0 {
            return false;
        }
    }
    chunks.remainder().iter().all(|&b| b == 0)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec;

    use super::*;

    const PAGE: usize = 16384;

    fn roundtrip(src: &[u8]) -> Option<usize> {
        let mut hash = [0u16; HASH_LEN];
        let mut comp = vec![0u8; src.len()];
        let n = compress_block(src, &mut comp, &mut hash)?;
        let mut out = vec![0xAAu8; src.len()];
        let d = decompress_block(&comp[..n], &mut out).expect("decompress failed");
        assert_eq!(d, src.len());
        assert_eq!(&out[..], src);
        assert_eq!(page_hash64(&out), page_hash64(src));
        Some(n)
    }

    #[test]
    fn all_zero_page_compresses_tiny() {
        let src = vec![0u8; PAGE];
        assert!(is_all_zero(&src));
        let n = roundtrip(&src).expect("should compress");
        assert!(n <= 80, "expected <= 80 bytes for 16 KiB zero page, got {n}");
    }

    #[test]
    fn periodic_patterns_1_2_3_4_bytes() {
        for period in 1..=4 {
            let mut src = vec![0u8; PAGE];
            for (i, b) in src.iter_mut().enumerate() {
                *b = ((i % period) as u8).wrapping_mul(37).wrapping_add(0x13);
            }
            assert!(!is_all_zero(&src));
            let n = roundtrip(&src).expect("periodic should compress");
            assert!(n < 200, "period={period} compressed to {n} bytes");
        }
    }

    #[test]
    fn sparse_pointers_and_mixed_data() {
        let mut src = vec![0u8; PAGE];
        for i in (0..PAGE).step_by(64) {
            let ptr = 0xFFFF_FE00_0700_0000u64.wrapping_add((i as u64) * 16);
            src[i..i + 8].copy_from_slice(&ptr.to_le_bytes());
        }
        let n = roundtrip(&src).expect("sparse pointers should compress");
        assert!(n < PAGE / 2, "expected < 8 KiB, got {n}");

        // Mixed ASCII + binary + long zero runs + short tail.
        let mut mixed = vec![0u8; PAGE];
        for i in 0..4000 {
            mixed[i] = b'A' + (i % 26) as u8;
        }
        for i in 9000..12000 {
            mixed[i] = ((i * 13) ^ (i >> 3)) as u8;
        }
        mixed[PAGE - 3..PAGE].copy_from_slice(&[1, 2, 3]);
        roundtrip(&mixed).expect("mixed should compress");
    }

    #[test]
    fn incompressible_random_returns_none() {
        let mut src = vec![0u8; PAGE];
        let mut s: u64 = 0x1234_5678_9ABC_DEF0;
        for b in &mut src {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            *b = s as u8;
        }
        let mut hash = [0u16; HASH_LEN];
        let mut comp = vec![0u8; PAGE];
        assert!(compress_block(&src, &mut comp, &mut hash).is_none());
    }

    #[test]
    fn small_and_edge_lengths() {
        for len in [0usize, 1, 4, 5, 11, 12, 13, 16, 255, 256, 300] {
            let src: vec::Vec<u8> = (0..len).map(|i| (i % 7) as u8).collect();
            let mut hash = [0u16; HASH_LEN];
            let mut comp = vec![0u8; len + 32];
            let n = compress_block(&src, &mut comp, &mut hash).unwrap();
            let mut out = vec![0u8; len];
            let d = decompress_block(&comp[..n], &mut out).unwrap();
            assert_eq!(d, len);
            assert_eq!(out, src);
        }
    }

    #[test]
    fn decompress_rejects_corrupt_inputs() {
        let mut out = vec![0u8; 64];
        // Truncated literal run.
        assert!(decompress_block(&[0x50, 1, 2], &mut out).is_err());
        // Zero match offset.
        assert!(decompress_block(&[0x10, 0xAA, 0x00, 0x00], &mut out).is_err());
        // Offset larger than output written so far.
        assert!(decompress_block(&[0x10, 0xAA, 0x05, 0x00], &mut out).is_err());
        // Truncated match offset (1 byte left).
        assert!(decompress_block(&[0x10, 0xAA, 0x01], &mut out).is_err());
        // Output overflow.
        let mut tiny = vec![0u8; 4];
        assert!(decompress_block(&[0x10, 0xAA, 0x01, 0x00], &mut tiny).is_err());
        // Unterminated extended literal length.
        assert!(decompress_block(&[0xF0, 0xFF, 0xFF], &mut out).is_err());
    }
}
