#!/bin/bash
# Builds the firmware: ./build.sh  ->  dist/retro-voiceprint-36.bin
#
# Needs Rust with the `esp` toolchain (espup install, then
# `source ~/export-esp.sh`) and espflash. More in README.md.
#
# Copyright (c) 2026 haruka_apps. MIT License.
set -e
cd "$(dirname "$0")"
ROOT=$(cd .. && pwd)
SYSROOT=$(rustc +esp --print sysroot)
command -v xtensa-esp32s3-elf-gcc > /dev/null || export PATH="$SYSROOT/xtensa-esp-elf/bin:$PATH"
echo "== tests"
(cd ../software && cargo test --release)
echo "== firmware"
# Folder names of this computer do not go into the program.
REMAP="--remap-path-prefix=$ROOT=retro-voiceprint-36 --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$SYSROOT=rust"
image() { # OUT FEATURES...
    out=$1; shift
    RUSTFLAGS="-C link-arg=-nostartfiles $REMAP" cargo +esp build --release --target xtensa-esp32s3-none-elf -Zbuild-std=core "$@"
    espflash save-image --chip esp32s3 --flash-size 16mb --flash-mode dio --flash-freq 40mhz --merge --skip-padding \
        --bootloader bootloader/bootloader.bin ${CARGO_TARGET_DIR:-target}/xtensa-esp32s3-none-elf/release/retro-voiceprint-36 "$out"
}
mkdir -p dist
image dist/retro-voiceprint-36.bin
# The same without the board, for the emulator: a sentence types itself, the screen as text
[ -z "$BARE" ] || image "$BARE" --features bare
(cd dist && sha256sum *.bin > SHA256SUMS.txt)
