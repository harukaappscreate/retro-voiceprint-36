# Third-party notices

This file lists software by others that is in the images in `dist/` or included here as source. Full license texts are in
`licenses/` or next to the source.

## 1. The boot program

- `bootloader/bootloader.bin` (also at the start of `dist/retro-voiceprint-36.bin`) is the second-stage bootloader of
  ESP-IDF v5.5.2 (https://github.com/espressif/esp-idf), unmodified, built with the settings in
  [bootloader/README.md](bootloader/README.md).
- Copyright (c) 2015-2025 Espressif Systems (Shanghai) CO LTD. License: Apache-2.0, `licenses/esp-idf/LICENSE`.
  ESP-IDF's own list: `licenses/esp-idf/COPYRIGHT.rst`

## 2. Rust crates

- The crates in the images, with versions, licenses and repositories:
  [licenses/rust-crates/README.md](licenses/rust-crates/README.md) (made by `tools/make_licenses.py` from `cargo tree`), with
  the license files next to it. Where a package has none, the text comes from its repository
  (`licenses/from-repositories/`). The package of `sdio` has no license file. Its `Cargo.toml` says MIT OR Apache-2.0.
- One crate is included as a changed copy: `patches/xtensa-lx-rt` (xtensa-lx-rt 0.23.0, MIT OR Apache-2.0). `Reset` is one block
  of assembler there, so that its order stays.
- `build.rs` started from the template of esp-generate (https://github.com/esp-rs/esp-generate, MIT OR Apache-2.0).

## 3. The Rust library and libgcc

- Rust's core and compiler-builtins: MIT OR Apache-2.0, with the notices in `licenses/rust-std/COPYRIGHT-library.html`;
  texts in `licenses/rust-std/licenses/`.
- libgcc, as far as it is linked: GPL-3.0 with the GCC Runtime Library Exception 3.1,
  `licenses/rust-std/licenses/GCC-exception-3.1.txt`
