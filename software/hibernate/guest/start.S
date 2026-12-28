// Bare-metal test guest: MMU on (16 KiB granule, 32 MiB blocks), periodic virtual timer FIQ.
// Copyright (c) 2026 haruka_apps. MIT License.
    .section .text.start,"ax"
    .globl _start
_start:
    adrp    x9, stack_top
    add     x9, x9, :lo12:stack_top
    mov     sp, x9
    // L2 table: 32 MiB blocks. [4]=devices 0x08000000, [32],[33]=RAM 0x40000000..0x44000000
    adrp    x0, l2_table
    add     x0, x0, :lo12:l2_table
    mov     x1, #0x0405                 // AF, attr 1 (device), block
    movk    x1, #0x0800, lsl #16
    str     x1, [x0, #(4*8)]
    mov     x1, #0x0701                 // AF, inner shareable, attr 0, block
    movk    x1, #0x4000, lsl #16
    str     x1, [x0, #(32*8)]
    mov     x1, #0x0701
    movk    x1, #0x4200, lsl #16
    str     x1, [x0, #(33*8)]
    mov     x1, #0x00FF
    msr     mair_el1, x1
    mov     x1, #28                     // T0SZ=28 -> starts at level 2
    movk    x1, #0x0080, lsl #16        // EPD1
    orr     x1, x1, #(2 << 14)          // TG0 = 16 KiB
    msr     tcr_el1, x1
    msr     ttbr0_el1, x0
    isb
    mrs     x1, sctlr_el1
    orr     x1, x1, #1
    msr     sctlr_el1, x1
    isb
    adrp    x1, vectors
    add     x1, x1, :lo12:vectors
    msr     vbar_el1, x1
    bl      guest_main
1:  b       1b

    .globl enable_fiq
enable_fiq:
    msr     daifclr, #1
    ret

    .balign 2048
vectors:
    .rept 4
    b       .
    .balign 128
    .endr
    // current EL, SPx: sync, irq, fiq, serror
    b       .
    .balign 128
    b       .
    .balign 128
    b       fiq_entry
    .balign 128
    b       .
    .balign 128
    .rept 8
    b       .
    .balign 128
    .endr
fiq_entry:
    sub     sp, sp, #176
    stp     x0, x1, [sp]
    stp     x2, x3, [sp, #16]
    stp     x4, x5, [sp, #32]
    stp     x6, x7, [sp, #48]
    stp     x8, x9, [sp, #64]
    stp     x10, x11, [sp, #80]
    stp     x12, x13, [sp, #96]
    stp     x14, x15, [sp, #112]
    stp     x16, x17, [sp, #128]
    stp     x18, x30, [sp, #144]
    bl      on_fiq
    ldp     x0, x1, [sp]
    ldp     x2, x3, [sp, #16]
    ldp     x4, x5, [sp, #32]
    ldp     x6, x7, [sp, #48]
    ldp     x8, x9, [sp, #64]
    ldp     x10, x11, [sp, #80]
    ldp     x12, x13, [sp, #96]
    ldp     x14, x15, [sp, #112]
    ldp     x16, x17, [sp, #128]
    ldp     x18, x30, [sp, #144]
    add     sp, sp, #176
    eret

    .bss
    .balign 16384
l2_table:
    .skip 16384
stack_bottom:
    .skip 65536
stack_top:
