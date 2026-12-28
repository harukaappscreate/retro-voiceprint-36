/* Test guest: fills memory like a booting kernel, then answers "hello" with haruka_apps' own
 * voice code (init/synth.c, unchanged).  Copyright (c) 2026 haruka_apps. MIT License. */
#include "synth.h"
typedef unsigned char u8; typedef unsigned int u32; typedef unsigned long long u64; typedef unsigned long usize; typedef long isize;
#define R32(a) (*(volatile u32 *)(usize)(a))
#define R8(a) (*(volatile u8 *)(usize)(a))
extern void enable_fiq(void);
static volatile u64 ticks;
static void wr_tval(u64 v) { __asm__ volatile("msr cntv_tval_el0, %0" :: "r"(v)); }
void on_fiq(void) {
    u64 id; __asm__ volatile("mrs %0, S3_0_C12_C8_0" : "=r"(id));
    ticks++;
    wr_tval(37013);
    __asm__ volatile("msr S3_0_C12_C8_1, %0" :: "r"(id));
}
isize sys_write(int fd, const void *b, usize n) { (void)fd; for (usize i = 0; i < n; i++) R8(0x09000000) = ((const u8 *)b)[i]; return (isize)n; }
static void put(const char *s) { usize n = 0; while (s[n]) n++; sys_write(1, s, n); }
static void put_hex(u64 v) { char c[17]; for (int i = 15; i >= 0; i--) { c[i] = "0123456789abcdef"[v & 15]; v >>= 4; } c[16] = 0; put(c); }
static u64 rng = 0x9E3779B97F4A7C15ull;
static u64 rnd(void) { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; return rng; }
#define HEAP 0x42000000ull
#define PAGES 820
#define PG 16384ull
/* Pages of four kinds, about the mix seen in the real log: zero again, sparse, structured, noisy. */
static void fill(void) {
    for (u32 p = 0; p < PAGES; p++) {
        u64 *q = (u64 *)(usize)(HEAP + p * PG);
        u32 kind = p % 7;
        if (kind == 0) { q[5] = 1; q[5] = 0; }
        else if (kind < 4) { for (u32 i = 0; i < 40; i++) q[rnd() % 2048] = rnd() & 0xFFFF; }
        else if (kind < 6) { for (u32 i = 0; i < 2048; i += 4) { q[i] = HEAP + i * 64; q[i + 1] = p; } }
        else { for (u32 i = 0; i < 2048; i += 1) q[i] = rnd(); }
    }
}
static u64 sum_all(u32 step) { u64 h = 0xCBF29CE484222325ull; for (u32 p = 0; p < PAGES; p++) { u64 *q = (u64 *)(usize)(HEAP + p * PG); for (u32 i = p % step; i < 2048; i += step) h = (h ^ q[i]) * 0x100000001B3ull; } return h; }
static int eq(const char *a, const char *b) { while (*a && *a == *b) { a++; b++; } return *a == *b; }
void guest_main(void) {
    R32(0x08000000) = 1;                 /* GICD_CTLR: group 0 */
    R32(0x080A0014) = 0;                 /* wake redistributor */
    R32(0x080A0000 + 0x10080) = ~(1u << 27);
    R32(0x080A0000 + 0x10100) = 1u << 27;
    __asm__ volatile("msr S3_0_C4_C6_0, %0" :: "r"(0xFFull));
    __asm__ volatile("msr S3_0_C12_C12_6, %0" :: "r"(1ull));
    wr_tval(20000);
    __asm__ volatile("msr cntv_ctl_el0, %0" :: "r"(1ull));
    enable_fiq();
    put("hello from haruka_apps\n");
    fill();
    put("filled "); put_hex(sum_all(16)); put("\n");
    char line[64];
    for (;;) {
        put("> ");
        usize n = 0;
        for (;;) { while (R32(0x09000018) & 0x10) { } u8 c = (u8)R32(0x09000000); if (c == '\n') break; if (n < 63) line[n++] = (char)c; }
        line[n] = 0;
        if (eq(line, "hello")) { put("hello, haruka_apps.\n"); synth_speak_hello(1); put("\n"); }
        else if (eq(line, "say")) { synth_speak_romaji(1, "konnichiwa"); put("\n"); }
        else if (eq(line, "sum")) { put("sum "); put_hex(sum_all(8)); put(" ticks "); put_hex(ticks); put("\n"); }
        else if (eq(line, "stir")) { for (u32 i = 0; i < 4000; i++) { u64 *q = (u64 *)(usize)(HEAP + (rnd() % PAGES) * PG); q[rnd() % 2048] ^= rnd(); } put("stirred\n"); }
        else put("?\n");
    }
}
