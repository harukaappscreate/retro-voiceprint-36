/* Self-made freestanding integer formant speech synthesizer.
 *
 * Copyright (c) 2026 haruka_apps. MIT License.
 *
 * Original implementation based purely on textbook source-filter acoustics
 * (3-formant cascade resonator + 1 parallel noise bandpass resonator,
 * asymmetric glottal pulse, 8,000 Hz 16-bit mono PCM).
 * Zero floating point, zero external libraries, deterministic PRNG seed.
 */

#include "synth.h"

#ifdef SYNTH_HOST_TEST
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
typedef int8_t   i8;
typedef uint8_t  u8;
typedef int16_t  i16;
typedef uint16_t u16;
typedef int32_t  i32;
typedef uint32_t u32;
typedef int64_t  i64;
typedef uint64_t u64;
typedef unsigned long usize;
typedef long isize;
#else
typedef signed char        i8;
typedef unsigned char      u8;
typedef short              i16;
typedef unsigned short     u16;
typedef int                i32;
typedef unsigned int       u32;
typedef long long          i64;
typedef unsigned long long u64;
typedef unsigned long      usize;
typedef long               isize;
extern isize sys_write(int fd, const void *buf, usize len);
static isize synth_write(int fd, const void *buf, usize len) {
    return sys_write(fd, buf, len);
}
#endif

#define SAMPLE_RATE   8000
#define FRAME_SAMPLES 80     /* 10 ms per control frame */
#define PCM_CAP       24576  /* 48 KiB = 3 x 16 KiB pages (3.072 s max chunk) */
#define Q14_ONE       16384

/* Static PCM output buffer (3 pages in guest RAM). */
static i16 pcm_buf[PCM_CAP];
static u32 pcm_len = 0;

/* Quarter-wave cosine lookup table: round(16384 * cos(i * pi / 128)), i=0..64. */
static const i16 cos_q14_lut[65] = {
    16384, 16379, 16364, 16340, 16305, 16261, 16207, 16143,
    16069, 15986, 15893, 15791, 15679, 15557, 15426, 15286,
    15137, 14978, 14811, 14635, 14449, 14256, 14053, 13842,
    13623, 13395, 13160, 12916, 12665, 12406, 12140, 11866,
    11585, 11297, 11003, 10702, 10394, 10080,  9760,  9434,
     9102,  8765,  8423,  8076,  7723,  7366,  7005,  6639,
     6270,  5897,  5520,  5139,  4756,  4370,  3981,  3590,
     3196,  2801,  2404,  2006,  1606,  1205,   804,   402,
        0
};

/* cos(2 * pi * freq_hz / 8000) in Q14, linear interpolation over [0, 4000] Hz. */
static i32 cos_q14(i32 freq_hz) {
    if (freq_hz <= 0) return Q14_ONE;
    if (freq_hz >= 4000) return -Q14_ONE;
    /* Map 0..4000 Hz -> 0..(128 << 8) */
    i32 pos = (freq_hz * 128 * 256) / 4000;
    i32 idx = pos >> 8;
    i32 frac = pos & 255;
    i32 neg = 0;
    if (idx >= 64) {
        neg = 1;
        idx = 128 - idx;
        if (idx > 0 && frac > 0) {
            idx--;
            frac = 256 - frac;
        }
    }
    i32 c0 = cos_q14_lut[idx];
    i32 c1 = (idx < 64) ? cos_q14_lut[idx + 1] : 0;
    i32 v = c0 + (((c1 - c0) * frac) >> 8);
    return neg ? -v : v;
}

/* exp(-pi * bw_hz / 8000) in Q14 using 3-term Taylor series. */
static i32 radius_q14(i32 bw_hz) {
    if (bw_hz <= 0) return Q14_ONE;
    if (bw_hz > 1600) bw_hz = 1600;
    /* pi * 16384 / 8000 = 6.43398 -> (bw_hz * 6434) / 1000 */
    i32 x = (bw_hz * 6434) / 1000;
    i32 x2 = (x * x) >> 15;           /* x^2 / 2 */
    i32 x3 = (x2 * x) / (3 * Q14_ONE);/* x^3 / 6 */
    i32 r = Q14_ONE - x + x2 - x3;
    if (r < 4000) r = 4000;
    if (r > 16300) r = 16300;
    return r;
}

typedef struct {
    i32 a0;
    i32 a1;
    i32 a2;
    i32 y1;
    i32 y2;
} Res2;

typedef struct {
    i32 r;
    i32 gain;
    i32 a1;
    i32 a2;
    i32 x1;
    i32 x2;
    i32 y1;
    i32 y2;
} BandRes;

static void res_set(Res2 *res, i32 freq_hz, i32 bw_hz) {
    i32 r = radius_q14(bw_hz);
    i32 c = cos_q14(freq_hz);
    i32 a1 = (r * c) >> 13;          /* 2 * r * cos in Q14 */
    i32 a2 = -((r * r) >> 14);       /* -r^2 in Q14 */
    res->a1 = a1;
    res->a2 = a2;
    res->a0 = Q14_ONE - a1 - a2;
}

static void band_set(BandRes *res, i32 freq_hz, i32 bw_hz) {
    i32 r = radius_q14(bw_hz);
    i32 c = cos_q14(freq_hz);
    res->r = r;
    res->gain = Q14_ONE - r;
    res->a1 = (r * c) >> 13;
    res->a2 = -((r * r) >> 14);
}

static void res_clear(Res2 *r) {
    r->y1 = 0;
    r->y2 = 0;
}

static void band_clear(BandRes *r) {
    r->x1 = 0;
    r->x2 = 0;
    r->y1 = 0;
    r->y2 = 0;
}

/* Acoustic target parameters for a frame/segment. */
typedef struct {
    i16 f1, f2, f3;
    i16 b1, b2, b3;
    i16 nf, nb;     /* parallel noise bandpass center/bandwidth (Hz) */
    i16 voiced;     /* 0..1000 */
    i16 noise;      /* 0..1000 */
    i16 asp;        /* 0..1000 aspiration routed into vowel cascade (for /h/) */
    i16 gain;       /* 0..1000 overall output scale */
} Frame;

/* Phoneme IDs (original textbook acoustic targets). */
enum PhId {
    PH_SIL = 0,
    PH_A,
    PH_I,
    PH_U,
    PH_E,
    PH_O,
    PH_AE,   /* English "apps", "am" */
    PH_IH,   /* English "Darwin" second vowel */
    PH_AX,   /* neutral schwa */
    PH_M,
    PH_N,
    PH_NN,   /* Japanese moraic N */
    PH_L,
    PH_R,    /* English rhotic */
    PH_RJ,   /* Japanese alveolar tap */
    PH_W,
    PH_Y,
    PH_H,    /* coarticulated aspiration */
    PH_S,
    PH_SH,
    PH_F,
    PH_Z,
    PH_ZH,
    PH_B_CL, PH_B_BR,
    PH_D_CL, PH_D_BR,
    PH_G_CL, PH_G_BR,
    PH_P_CL, PH_P_BR,
    PH_T_CL, PH_T_BR,
    PH_K_CL, PH_K_BR,
    PH_CH_CL, PH_CH_BR,
    PH_TS_CL, PH_TS_BR,
    PH_J_CL,  PH_J_BR,
    PH_COUNT
};

static const Frame ph_table[PH_COUNT] = {
    /*               f1    f2    f3    b1   b2   b3    nf    nb   vcd   noi  asp  gain */
    [PH_SIL]   = {  500, 1500, 2500,  100, 140, 200, 2500, 500,    0,    0,   0,    0 },
    /* Vowels (8 kHz range, crisp F1/F2/F3 separation) */
    [PH_A]     = {  760, 1240, 2550,   80, 110, 170, 2000, 400, 1000,    0,   0,  900 },
    [PH_I]     = {  300, 2320, 3050,   65, 110, 180, 2600, 400,  980,    0,   0,  920 },
    [PH_U]     = {  350, 1180, 2320,   75, 110, 160, 1800, 400,  980,    0,   0,  920 },
    [PH_E]     = {  500, 1920, 2650,   70, 110, 170, 2200, 400, 1000,    0,   0,  920 },
    [PH_O]     = {  470,  860, 2460,   75, 105, 160, 1500, 400, 1000,    0,   0,  920 },
    [PH_AE]    = {  700, 1760, 2500,   80, 115, 175, 2100, 400, 1000,    0,   0,  900 },
    [PH_IH]    = {  400, 1980, 2620,   70, 110, 175, 2200, 400,  980,    0,   0,  900 },
    [PH_AX]    = {  500, 1480, 2450,   80, 115, 170, 2000, 400,  940,    0,   0,  840 },
    /* Nasals */
    [PH_M]     = {  280, 1050, 2250,   95, 150, 210, 1200, 400,  760,    0,   0,  620 },
    [PH_N]     = {  280, 1680, 2550,   95, 150, 210, 1800, 400,  760,    0,   0,  620 },
    [PH_NN]    = {  290, 1320, 2400,  100, 160, 220, 1500, 400,  740,    0,   0,  620 },
    /* Liquids / Glides */
    [PH_L]     = {  360, 1120, 2680,   75, 130, 190, 1800, 400,  860,    0,   0,  780 },
    [PH_R]     = {  420, 1240, 1640,   80, 120, 160, 1600, 400,  880,    0,   0,  820 },
    [PH_RJ]    = {  340, 1620, 2420,   95, 140, 200, 2000, 400,  620,  120,   0,  650 },
    [PH_W]     = {  320,  680, 2250,   75, 110, 170, 1200, 400,  900,    0,   0,  820 },
    [PH_Y]     = {  290, 2200, 2960,   70, 110, 180, 2500, 400,  900,    0,   0,  820 },
    /* Fricatives */
    [PH_H]     = {  520, 1500, 2500,  110, 140, 200, 2000, 600,    0,    0, 740,  800 },
    [PH_S]     = {  450, 1700, 2600,  100, 150, 220, 3550, 380,    0,  940,   0,  860 },
    [PH_SH]    = {  400, 1900, 2650,  100, 150, 220, 2500, 420,    0,  900,   0,  820 },
    [PH_F]     = {  450, 1300, 2450,  100, 150, 220, 2700, 620,    0,  700,   0,  740 },
    [PH_Z]     = {  320, 1680, 2600,   95, 145, 210, 3450, 420,  520,  720,   0,  780 },
    [PH_ZH]    = {  320, 1900, 2650,   95, 145, 210, 2500, 440,  520,  720,   0,  780 },
    /* Voiced stops (closure voice bar + release burst) */
    [PH_B_CL]  = {  220,  900, 2200,  120, 160, 220, 1000, 500,  260,    0,   0,  340 },
    [PH_B_BR]  = {  320, 1020, 2250,  100, 140, 200,  950, 500,  420,  560,   0,  740 },
    [PH_D_CL]  = {  220, 1650, 2550,  120, 160, 220, 2200, 500,  260,    0,   0,  340 },
    [PH_D_BR]  = {  340, 1780, 2620,  100, 140, 200, 3050, 480,  440,  680,   0,  780 },
    [PH_G_CL]  = {  220, 1350, 2200,  120, 160, 220, 1700, 500,  260,    0,   0,  340 },
    [PH_G_BR]  = {  340, 1450, 2180,  100, 140, 200, 1750, 440,  420,  680,   0,  760 },
    /* Voiceless stops (silence closure + release burst + aspiration) */
    [PH_P_CL]  = {  400, 1000, 2250,  120, 160, 220, 1000, 500,    0,    0,   0,    0 },
    [PH_P_BR]  = {  400, 1020, 2250,  110, 150, 220, 1100, 480,    0,  860, 280,  820 },
    [PH_T_CL]  = {  400, 1700, 2600,  120, 160, 220, 3100, 500,    0,    0,   0,    0 },
    [PH_T_BR]  = {  400, 1750, 2620,  110, 150, 220, 3150, 460,    0,  880, 280,  820 },
    [PH_K_CL]  = {  400, 1450, 2250,  120, 160, 220, 1800, 500,    0,    0,   0,    0 },
    [PH_K_BR]  = {  420, 1500, 2220,  110, 150, 220, 1750, 360,    0,  900, 320,  840 },
    /* Affricates */
    [PH_CH_CL] = {  360, 1900, 2650,  120, 160, 220, 2500, 500,    0,    0,   0,    0 },
    [PH_CH_BR] = {  380, 1950, 2700,  105, 145, 220, 2550, 420,    0,  940, 120,  840 },
    [PH_TS_CL] = {  360, 1700, 2600,  120, 160, 220, 3400, 500,    0,    0,   0,    0 },
    [PH_TS_BR] = {  380, 1760, 2620,  105, 145, 220, 3500, 380,    0,  920,  90,  820 },
    [PH_J_CL]  = {  240, 1900, 2650,  120, 160, 220, 2450, 500,  260,    0,   0,  340 },
    [PH_J_BR]  = {  340, 1960, 2700,  100, 140, 210, 2450, 440,  460,  820,   0,  800 },
};

typedef struct {
    u8 ph;
    u8 frames;  /* duration in 10 ms frames */
    u8 f0_hz;   /* target pitch in Hz (0 = keep previous) */
} Seg;

typedef struct {
    Res2 r1, r2, r3;
    BandRes bn;
    i32 cur_f1, cur_f2, cur_f3;
    i32 cur_b1, cur_b2, cur_b3;
    i32 cur_nf, cur_nb;
    i32 cur_vcd, cur_noi, cur_asp, cur_gain;
    i32 cur_f0;
    i32 phase;          /* Q16 phase in [0, 65536) */
    i32 prev_glottal;
    i32 lp_noise;
    u32 rng;
} SynthState;

static void synth_init(SynthState *st) {
    res_clear(&st->r1);
    res_clear(&st->r2);
    res_clear(&st->r3);
    band_clear(&st->bn);
    st->cur_f1 = 500;
    st->cur_f2 = 1500;
    st->cur_f3 = 2500;
    st->cur_b1 = 100;
    st->cur_b2 = 140;
    st->cur_b3 = 200;
    st->cur_nf = 2000;
    st->cur_nb = 500;
    st->cur_vcd = 0;
    st->cur_noi = 0;
    st->cur_asp = 0;
    st->cur_gain = 0;
    st->cur_f0 = 122;
    st->phase = 0;
    st->prev_glottal = 0;
    st->lp_noise = 0;
    st->rng = 0x13579BDFu;
}

static u32 fnv1a_32(const u8 *data, usize len) {
    u32 h = 0x811C9DC5u;
    for (usize i = 0; i < len; i++) {
        h ^= (u32)data[i];
        h *= 0x01000193u;
    }
    return h;
}

#ifndef SYNTH_HOST_TEST
static usize fmt_hex_u64(char *out, u64 v) {
    static const char hex[] = "0123456789abcdef";
    char tmp[16];
    usize n = 0;
    if (v == 0) {
        out[0] = '0';
        return 1;
    }
    while (v > 0) {
        tmp[n++] = hex[v & 0xF];
        v >>= 4;
    }
    for (usize i = 0; i < n; i++) {
        out[i] = tmp[n - 1 - i];
    }
    return n;
}

static usize fmt_dec_u32(char *out, u32 v) {
    char tmp[12];
    usize n = 0;
    if (v == 0) {
        out[0] = '0';
        return 1;
    }
    while (v > 0) {
        tmp[n++] = (char)('0' + (v % 10));
        v /= 10;
    }
    for (usize i = 0; i < n; i++) {
        out[i] = tmp[n - 1 - i];
    }
    return n;
}
#endif

static void emit_start(int fd, u32 total_samples) {
    if (total_samples == 0) return;
    if (total_samples > PCM_CAP) total_samples = PCM_CAP;
#ifdef SYNTH_HOST_TEST
    (void)fd;
    (void)total_samples;
    return;
#else
    char msg[64];
    usize p = 0;
    msg[p++] = 0x1B;
    msg[p++] = ']';
    msg[p++] = 'S';
    msg[p++] = ',';
    p += fmt_hex_u64(msg + p, (u64)(usize)pcm_buf);
    msg[p++] = ',';
    p += fmt_hex_u64(msg + p, (u64)(usize)&pcm_len);
    msg[p++] = ',';
    p += fmt_dec_u32(msg + p, total_samples);
    msg[p++] = 0x07;
    synth_write(fd, msg, p);
#endif
}

static void emit_chunk(int fd, u32 rem_after) {
    if (pcm_len == 0) return;
#ifdef SYNTH_HOST_TEST
    (void)fd;
    (void)rem_after;
    return;
#else
    u32 fnv = fnv1a_32((const u8 *)pcm_buf, (usize)pcm_len * 2);
    char msg[64];
    usize p = 0;
    msg[p++] = 0x1B;
    msg[p++] = ']';
    msg[p++] = 'A';
    msg[p++] = ',';
    p += fmt_hex_u64(msg + p, (u64)(usize)pcm_buf);
    msg[p++] = ',';
    p += fmt_dec_u32(msg + p, pcm_len);
    msg[p++] = ',';
    p += fmt_hex_u64(msg + p, (u64)fnv);
    msg[p++] = 0x07;
    synth_write(fd, msg, p);
    *(volatile u32 *)&pcm_len = 0;
    if (rem_after > 0) {
        emit_start(fd, rem_after);
    }
#endif
}

static int is_vowel_ph(u8 ph) {
    return ph >= PH_A && ph <= PH_AX;
}

/* Render one segment (smoothly interpolating formants/amplitude across transitions). */
static void render_seg(int fd, SynthState *st, u8 ph, u8 frames, u8 f0_hz, u8 next_ph, u32 *rem_samples) {
    if (ph >= PH_COUNT) ph = PH_SIL;
    Frame tgt = ph_table[ph];

    /* Coarticulate /h/ directly to the following vowel's vocal-tract shape. */
    if (ph == PH_H && is_vowel_ph(next_ph)) {
        const Frame *vf = &ph_table[next_ph];
        tgt.f1 = vf->f1;
        tgt.f2 = vf->f2;
        tgt.f3 = vf->f3;
        tgt.b1 = (i16)(vf->b1 + 50);
        tgt.b2 = (i16)(vf->b2 + 50);
        tgt.b3 = (i16)(vf->b3 + 50);
    }

    i32 t_f0 = (f0_hz > 0) ? (i32)f0_hz : st->cur_f0;
    if (frames == 0) return;

    /* Transition speed: crisp for stops/bursts, smooth 2-3 frames for vowels/glides. */
    i32 is_sharp = (ph >= PH_B_CL) || (ph == PH_SIL) || (ph == PH_S) || (ph == PH_SH) || (ph == PH_F) || (ph == PH_H);
    i32 ramp_frames = is_sharp ? 1 : 2;
    if (ramp_frames > frames) ramp_frames = frames;

    for (i32 f = 0; f < frames; f++) {
        u32 pos = pcm_len;
        if (pos + FRAME_SAMPLES > PCM_CAP) {
            emit_chunk(fd, *rem_samples);
            pos = 0;
        }
        i32 rem = (f < ramp_frames) ? (ramp_frames - f) : 1;
        st->cur_f1   += (tgt.f1 - st->cur_f1) / rem;
        st->cur_f2   += (tgt.f2 - st->cur_f2) / rem;
        st->cur_f3   += (tgt.f3 - st->cur_f3) / rem;
        st->cur_b1   += (tgt.b1 - st->cur_b1) / rem;
        st->cur_b2   += (tgt.b2 - st->cur_b2) / rem;
        st->cur_b3   += (tgt.b3 - st->cur_b3) / rem;
        st->cur_nf   += (tgt.nf - st->cur_nf) / rem;
        st->cur_nb   += (tgt.nb - st->cur_nb) / rem;
        st->cur_vcd  += (tgt.voiced - st->cur_vcd) / rem;
        st->cur_noi  += (tgt.noise - st->cur_noi) / rem;
        st->cur_asp  += (tgt.asp - st->cur_asp) / rem;
        st->cur_gain += (tgt.gain - st->cur_gain) / rem;
        st->cur_f0   += (t_f0 - st->cur_f0) / (frames - f);

        res_set(&st->r1, st->cur_f1, st->cur_b1);
        res_set(&st->r2, st->cur_f2, st->cur_b2);
        res_set(&st->r3, st->cur_f3, st->cur_b3);
        i32 use_noise = (st->cur_noi > 15);
        i32 use_asp = (st->cur_asp > 15);
        i32 use_vcd = (st->cur_vcd > 15);
        if (use_noise) {
            band_set(&st->bn, st->cur_nf, st->cur_nb);
        }

        i32 phase_inc = (st->cur_f0 * 65536) / SAMPLE_RATE;
        i32 vcd = st->cur_vcd;
        i32 noi = st->cur_noi;
        i32 asp = st->cur_asp;
        i32 gain = st->cur_gain;

        /* Keep resonator coefficients in locals for register allocation. */
        i32 r1_a0 = st->r1.a0, r1_a1 = st->r1.a1, r1_a2 = st->r1.a2;
        i32 r1_y1 = st->r1.y1, r1_y2 = st->r1.y2;
        i32 r2_a0 = st->r2.a0, r2_a1 = st->r2.a1, r2_a2 = st->r2.a2;
        i32 r2_y1 = st->r2.y1, r2_y2 = st->r2.y2;
        i32 r3_a0 = st->r3.a0, r3_a1 = st->r3.a1, r3_a2 = st->r3.a2;
        i32 r3_y1 = st->r3.y1, r3_y2 = st->r3.y2;
        i32 bn_r = st->bn.r, bn_g = st->bn.gain, bn_a1 = st->bn.a1, bn_a2 = st->bn.a2;
        i32 bn_x1 = st->bn.x1, bn_x2 = st->bn.x2, bn_y1 = st->bn.y1, bn_y2 = st->bn.y2;
        i32 phase = st->phase;
        i32 prev_g = st->prev_glottal;
        u32 rng = st->rng;

        if (!use_vcd && !use_asp && !use_noise) {
            /* Fast silence flush while gently decaying resonator tails. */
            for (i32 n = 0; n < FRAME_SAMPLES; n++) {
                r1_y1 = (r1_y1 * 15) >> 4;
                r2_y1 = (r2_y1 * 15) >> 4;
                r3_y1 = (r3_y1 * 15) >> 4;
                pcm_buf[pos++] = 0;
            }
            r1_y2 = 0;
            r2_y2 = 0;
            r3_y2 = 0;
            bn_x1 = bn_x2 = bn_y1 = bn_y2 = 0;
            prev_g = 0;
        } else {
            for (i32 n = 0; n < FRAME_SAMPLES; n++) {
                i32 exc = 0;
                if (use_vcd) {
                    phase += phase_inc;
                    if (phase >= 65536) phase -= 65536;
                    /* Smooth asymmetric glottal pulse (open 0..60%, close 60..72%, closed 72..100%). */
                    i32 p = phase >> 6; /* 0..1023 */
                    i32 g;
                    if (p < 580) {
                        i32 t = p;
                        g = (t * (1160 - t)) / 110; /* smooth rise to ~3060 */
                    } else if (p < 720) {
                        i32 d = 720 - p;
                        g = (d * d) / 6;            /* crisp parabolic closure */
                    } else {
                        g = 0;
                    }
                    i32 diff = g - prev_g;
                    prev_g = g;
                    exc = (diff * vcd) >> 8; /* strong clean excitation */
                }
                i32 noise_s = 0;
                if (use_asp || use_noise) {
                    rng ^= rng << 13;
                    rng ^= rng >> 17;
                    rng ^= rng << 5;
                    noise_s = (i32)(i16)(rng >> 16);
                }
                if (use_asp) {
                    exc += (noise_s * asp) >> 13;
                }

                /* Cascade F1 -> F2 -> F3 (64-bit MAC prevents overflow). */
                i32 y1 = (i32)(((i64)r1_a0 * exc + (i64)r1_a1 * r1_y1 + (i64)r1_a2 * r1_y2) >> 14);
                r1_y2 = r1_y1;
                r1_y1 = y1;
                i32 y2 = (i32)(((i64)r2_a0 * y1 + (i64)r2_a1 * r2_y1 + (i64)r2_a2 * r2_y2) >> 14);
                r2_y2 = r2_y1;
                r2_y1 = y2;
                i32 y3 = (i32)(((i64)r3_a0 * y2 + (i64)r3_a1 * r3_y1 + (i64)r3_a2 * r3_y2) >> 14);
                r3_y2 = r3_y1;
                r3_y1 = y3;

                i32 out = y3;
                if (use_noise) {
                    i32 nx = noise_s >> 3;
                    i32 bx = nx - (i32)(((i64)bn_r * bn_x2) >> 14);
                    i32 by = (i32)(((i64)bn_g * bx + (i64)bn_a1 * bn_y1 + (i64)bn_a2 * bn_y2) >> 14);
                    bn_x2 = bn_x1;
                    bn_x1 = nx;
                    bn_y2 = bn_y1;
                    bn_y1 = by;
                    out += (by * noi) >> 8;
                }

                out = (out * gain) >> 9;
                if (out > 26000) out = 26000;
                else if (out < -26000) out = -26000;
                pcm_buf[pos++] = (i16)out;
            }
        }

        *(volatile u32 *)&pcm_len = pos;
        if (*rem_samples >= FRAME_SAMPLES) {
            *rem_samples -= FRAME_SAMPLES;
        } else {
            *rem_samples = 0;
        }
        st->r1.y1 = r1_y1; st->r1.y2 = r1_y2;
        st->r2.y1 = r2_y1; st->r2.y2 = r2_y2;
        st->r3.y1 = r3_y1; st->r3.y2 = r3_y2;
        st->bn.x1 = bn_x1; st->bn.x2 = bn_x2;
        st->bn.y1 = bn_y1; st->bn.y2 = bn_y2;
        st->phase = phase;
        st->prev_glottal = prev_g;
        st->rng = rng;
    }
}

static void render_seq(int fd, const Seg *segs, usize count) {
    SynthState st;
    synth_init(&st);
    *(volatile u32 *)&pcm_len = 0;
    u32 total = 0;
    for (usize i = 0; i < count; i++) {
        total += (u32)segs[i].frames * FRAME_SAMPLES;
    }
    emit_start(fd, total);
    u32 rem = total;
    for (usize i = 0; i < count; i++) {
        u8 next_ph = (i + 1 < count) ? segs[i + 1].ph : PH_SIL;
        render_seg(fd, &st, segs[i].ph, segs[i].frames, segs[i].f0_hz, next_ph, &rem);
    }
    emit_chunk(fd, 0);
}

/* Dedicated phoneme sequence for: "hello, haruka apps. I am Darwin." */
static const Seg seq_hello[] = {
    { PH_SIL,  4, 125 },
    /* hello */
    { PH_H,    8, 130 },
    { PH_E,    9, 136 },
    { PH_L,    6, 132 },
    { PH_O,   13, 126 },
    { PH_U,    5, 118 },
    /* , */
    { PH_SIL, 14, 122 },
    /* haruka */
    { PH_H,    7, 126 },
    { PH_A,    8, 136 },
    { PH_RJ,   3, 130 },
    { PH_U,    8, 124 },
    { PH_K_CL, 5, 122 },
    { PH_K_BR, 3, 122 },
    { PH_A,    9, 118 },
    /* space */
    { PH_SIL,  5, 120 },
    /* apps */
    { PH_AE,  12, 132 },
    { PH_P_CL, 6, 124 },
    { PH_P_BR, 3, 124 },
    { PH_S,   13, 122 },
    /* . */
    { PH_SIL, 20, 120 },
    /* I */
    { PH_A,    9, 134 },
    { PH_I,    9, 138 },
    { PH_SIL,  3, 128 },
    /* am */
    { PH_AE,  10, 128 },
    { PH_M,    8, 122 },
    { PH_SIL,  4, 122 },
    /* Darwin */
    { PH_D_CL, 4, 126 },
    { PH_D_BR, 3, 126 },
    { PH_A,   12, 134 },
    { PH_R,    7, 126 },
    { PH_W,    6, 118 },
    { PH_IH,   8, 114 },
    { PH_N,   12, 106 },
    { PH_SIL,  8, 104 },
};

void synth_speak_hello(int fd) {
    render_seq(fd, seq_hello, sizeof(seq_hello) / sizeof(seq_hello[0]));
}

/* Romaji helpers (no libc). */
static char to_lower_ch(char c) {
    if (c >= 'A' && c <= 'Z') return (char)(c + ('a' - 'A'));
    return c;
}

static int is_vowel_ch(char c) {
    return c == 'a' || c == 'i' || c == 'u' || c == 'e' || c == 'o';
}

static u8 vowel_ph(char c) {
    switch (c) {
    case 'a': return PH_A;
    case 'i': return PH_I;
    case 'u': return PH_U;
    case 'e': return PH_E;
    case 'o': return PH_O;
    default:  return PH_A;
    }
}

static int starts_with(const char *s, const char *p) {
    usize i = 0;
    while (p[i] != '\0') {
        if (to_lower_ch(s[i]) != p[i]) return 0;
        i++;
    }
    return 1;
}

static void push_seg(Seg *out, usize *n, usize cap, u8 ph, u8 frames, u8 f0_hz) {
    if (*n < cap) {
        out[*n].ph = ph;
        out[*n].frames = frames;
        out[*n].f0_hz = f0_hz;
        (*n)++;
    }
}

/* Parse Japanese romaji text into a clean acoustic segment sequence. */
static usize parse_romaji(const char *text, Seg *out, usize cap) {
    usize n = 0;
    usize i = 0;
    u8 base_f0 = 126;

    push_seg(out, &n, cap, PH_SIL, 4, base_f0);
    while (text[i] != '\0' && n + 6 < cap) {
        char c = to_lower_ch(text[i]);
        char c1 = to_lower_ch(text[i + 1]);
        char c2 = (c1 != '\0') ? to_lower_ch(text[i + 2]) : '\0';

        if (c == ' ' || c == '\t') {
            push_seg(out, &n, cap, PH_SIL, 8, 120);
            i++;
            continue;
        }
        if (c == ',' || c == ';') {
            push_seg(out, &n, cap, PH_SIL, 14, 118);
            i++;
            continue;
        }
        if (c == '.' || c == '!' || c == '?') {
            push_seg(out, &n, cap, PH_SIL, 20, 110);
            i++;
            continue;
        }

        /* Pitch contour: gentle rise on early morae, fall on final mora. */
        u8 f0 = (n < 6) ? 132 : (n < 14 ? 128 : 118);

        /* Geminate consonant (sokuon "っ"): kk, tt, pp, ss, tch. */
        if (c == c1 && !is_vowel_ch(c) && c != 'n' && c >= 'a' && c <= 'z') {
            push_seg(out, &n, cap, PH_SIL, 9, f0);
            i++;
            continue;
        }
        if (starts_with(text + i, "tch")) {
            push_seg(out, &n, cap, PH_CH_CL, 10, f0);
            i++;
            continue;
        }

        /* Moraic nasal "nn" or "n" before consonant/end/space. */
        if (c == 'n' && (c1 == 'n' || (!is_vowel_ch(c1) && c1 != 'y'))) {
            push_seg(out, &n, cap, PH_NN, 9, f0);
            i += (c1 == 'n' && !is_vowel_ch(c2) && c2 != 'y') ? 2 : 1;
            continue;
        }
        if (c == 'n' && c1 == 'n' && is_vowel_ch(c2)) {
            /* e.g. "konnichiwa": moraic N + onset n. */
            push_seg(out, &n, cap, PH_NN, 9, f0);
            i++;
            continue;
        }

        /* Digraphs & palatalized syllables (Hepburn + Kunrei). */
        if (starts_with(text + i, "sha") || starts_with(text + i, "shu") ||
            starts_with(text + i, "sho") || starts_with(text + i, "shi")) {
            push_seg(out, &n, cap, PH_SH, 9, f0);
            push_seg(out, &n, cap, vowel_ph(c2), 10, f0);
            i += 3;
            continue;
        }
        if (starts_with(text + i, "cha") || starts_with(text + i, "chu") ||
            starts_with(text + i, "cho") || starts_with(text + i, "chi")) {
            push_seg(out, &n, cap, PH_CH_CL, 5, f0);
            push_seg(out, &n, cap, PH_CH_BR, 7, f0);
            push_seg(out, &n, cap, vowel_ph(c2), 9, f0);
            i += 3;
            continue;
        }
        if (starts_with(text + i, "tsu")) {
            push_seg(out, &n, cap, PH_TS_CL, 5, f0);
            push_seg(out, &n, cap, PH_TS_BR, 7, f0);
            push_seg(out, &n, cap, PH_U, 9, f0);
            i += 3;
            continue;
        }

        /* Palatalized CyV (kya, nya, rya, hya, mya, gya, bya, pya, jya). */
        if (c1 == 'y' && is_vowel_ch(c2)) {
            if (c == 'k') { push_seg(out, &n, cap, PH_K_CL, 5, f0); push_seg(out, &n, cap, PH_K_BR, 2, f0); }
            else if (c == 'g') { push_seg(out, &n, cap, PH_G_CL, 4, f0); push_seg(out, &n, cap, PH_G_BR, 2, f0); }
            else if (c == 'n') { push_seg(out, &n, cap, PH_N, 5, f0); }
            else if (c == 'm') { push_seg(out, &n, cap, PH_M, 5, f0); }
            else if (c == 'h') { push_seg(out, &n, cap, PH_H, 5, f0); }
            else if (c == 'r') { push_seg(out, &n, cap, PH_RJ, 3, f0); }
            else if (c == 'b') { push_seg(out, &n, cap, PH_B_CL, 4, f0); push_seg(out, &n, cap, PH_B_BR, 2, f0); }
            else if (c == 'p') { push_seg(out, &n, cap, PH_P_CL, 5, f0); push_seg(out, &n, cap, PH_P_BR, 2, f0); }
            else if (c == 'j') { push_seg(out, &n, cap, PH_J_CL, 4, f0); push_seg(out, &n, cap, PH_J_BR, 5, f0); }
            push_seg(out, &n, cap, PH_Y, 5, f0);
            push_seg(out, &n, cap, vowel_ph(c2), 10, f0);
            i += 3;
            continue;
        }

        /* Single vowel */
        if (is_vowel_ch(c)) {
            push_seg(out, &n, cap, vowel_ph(c), 11, f0);
            i++;
            continue;
        }

        /* Simple CV / single consonants */
        if (is_vowel_ch(c1)) {
            u8 v = vowel_ph(c1);
            switch (c) {
            case 'k': push_seg(out, &n, cap, PH_K_CL, 5, f0); push_seg(out, &n, cap, PH_K_BR, 2, f0); break;
            case 'g': push_seg(out, &n, cap, PH_G_CL, 4, f0); push_seg(out, &n, cap, PH_G_BR, 2, f0); break;
            case 's': push_seg(out, &n, cap, (c1 == 'i') ? PH_SH : PH_S, 9, f0); break;
            case 'z': push_seg(out, &n, cap, (c1 == 'i') ? PH_ZH : PH_Z, 8, f0); break;
            case 'j': push_seg(out, &n, cap, PH_J_CL, 4, f0); push_seg(out, &n, cap, PH_J_BR, 5, f0); break;
            case 't':
                if (c1 == 'i') { push_seg(out, &n, cap, PH_CH_CL, 5, f0); push_seg(out, &n, cap, PH_CH_BR, 6, f0); }
                else if (c1 == 'u') { push_seg(out, &n, cap, PH_TS_CL, 5, f0); push_seg(out, &n, cap, PH_TS_BR, 6, f0); }
                else { push_seg(out, &n, cap, PH_T_CL, 5, f0); push_seg(out, &n, cap, PH_T_BR, 2, f0); }
                break;
            case 'd': push_seg(out, &n, cap, PH_D_CL, 4, f0); push_seg(out, &n, cap, PH_D_BR, 2, f0); break;
            case 'n': push_seg(out, &n, cap, PH_N, 6, f0); break;
            case 'h': push_seg(out, &n, cap, (c1 == 'u') ? PH_F : PH_H, 7, f0); break;
            case 'f': push_seg(out, &n, cap, PH_F, 8, f0); break;
            case 'b': push_seg(out, &n, cap, PH_B_CL, 4, f0); push_seg(out, &n, cap, PH_B_BR, 2, f0); break;
            case 'p': push_seg(out, &n, cap, PH_P_CL, 5, f0); push_seg(out, &n, cap, PH_P_BR, 2, f0); break;
            case 'm': push_seg(out, &n, cap, PH_M, 6, f0); break;
            case 'y': push_seg(out, &n, cap, PH_Y, 6, f0); break;
            case 'r': push_seg(out, &n, cap, PH_RJ, 3, f0); break;
            case 'w': push_seg(out, &n, cap, PH_W, 5, f0); break;
            case 'l': push_seg(out, &n, cap, PH_L, 5, f0); break;
            default:  break;
            }
            push_seg(out, &n, cap, v, (c2 == '\0') ? 15 : 10, (c2 == '\0') ? 110 : f0);
            i += 2;
            continue;
        }

        /* Skip unknown trailing character. */
        i++;
    }
    push_seg(out, &n, cap, PH_SIL, 8, 108);
    return n;
}

void synth_speak_romaji(int fd, const char *text) {
    Seg segs[160];
    usize n = parse_romaji(text, segs, sizeof(segs) / sizeof(segs[0]));
    /* Taper final voiced pitch slightly down for natural cadence. */
    if (n >= 2) {
        segs[n - 2].f0_hz = 108;
    }
    render_seq(fd, segs, n);
}

#ifdef SYNTH_HOST_TEST
static void write_wav(const char *path, const i16 *samples, u32 nsamp) {
    FILE *fp = fopen(path, "wb");
    if (!fp) {
        perror(path);
        exit(1);
    }
    u32 data_bytes = nsamp * 2;
    u32 riff_size = 36 + data_bytes;
    u8 hdr[44];
    memcpy(hdr + 0, "RIFF", 4);
    hdr[4] = riff_size & 0xFF; hdr[5] = (riff_size >> 8) & 0xFF;
    hdr[6] = (riff_size >> 16) & 0xFF; hdr[7] = (riff_size >> 24) & 0xFF;
    memcpy(hdr + 8, "WAVEfmt ", 8);
    hdr[16] = 16; hdr[17] = 0; hdr[18] = 0; hdr[19] = 0;
    hdr[20] = 1;  hdr[21] = 0; /* PCM */
    hdr[22] = 1;  hdr[23] = 0; /* mono */
    hdr[24] = SAMPLE_RATE & 0xFF; hdr[25] = (SAMPLE_RATE >> 8) & 0xFF;
    hdr[26] = 0; hdr[27] = 0;
    u32 br = SAMPLE_RATE * 2;
    hdr[28] = br & 0xFF; hdr[29] = (br >> 8) & 0xFF;
    hdr[30] = (br >> 16) & 0xFF; hdr[31] = (br >> 24) & 0xFF;
    hdr[32] = 2; hdr[33] = 0;
    hdr[34] = 16; hdr[35] = 0;
    memcpy(hdr + 36, "data", 4);
    hdr[40] = data_bytes & 0xFF; hdr[41] = (data_bytes >> 8) & 0xFF;
    hdr[42] = (data_bytes >> 16) & 0xFF; hdr[43] = (data_bytes >> 24) & 0xFF;
    fwrite(hdr, 1, 44, fp);
    fwrite(samples, 2, nsamp, fp);
    fclose(fp);

    i32 peak = 0;
    for (u32 i = 0; i < nsamp; i++) {
        i32 a = samples[i] < 0 ? -samples[i] : samples[i];
        if (a > peak) peak = a;
    }
    u32 fnv = fnv1a_32((const u8 *)samples, (usize)nsamp * 2);
    printf("wrote %s: samples=%u (%.3fs) peak=%d fnv32=0x%08x\n",
           path, nsamp, (double)nsamp / SAMPLE_RATE, peak, fnv);
}

int main(void) {
    synth_speak_hello(1);
    write_wav("/tmp/host_hello.wav", pcm_buf, pcm_len);
    synth_speak_romaji(1, "konnichiwa");
    write_wav("/tmp/host_konnichiwa.wav", pcm_buf, pcm_len);
    return 0;
}
#endif
