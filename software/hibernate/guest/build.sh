#!/bin/sh
# Builds the test guest (no XNU inside) with clang and lld.
set -e; cd "$(dirname "$0")"; O=$(mktemp -d); OC=$(command -v llvm-objcopy || ls /usr/lib/llvm-*/bin/llvm-objcopy | tail -1)
T="--target=aarch64-none-elf -ffreestanding -fno-stack-protector -fno-builtin -fno-vectorize -fno-slp-vectorize -mno-outline-atomics -mgeneral-regs-only -O2"
clang $T -c start.S -o $O/s.o; clang $T -c main.c -o $O/m.o; clang $T -c synth.c -o $O/y.o
ld.lld -T link.ld $O/s.o $O/m.o $O/y.o -o $O/guest.elf; $OC -O binary $O/guest.elf "${1:-guest.bin}"
