# The kernel in the box

**You need a Mac with Apple silicon and Xcode.** This repository contains no XNU source and no XNU binary, and the finished image with a kernel in it must not be shared. You build it for yourself.

This is not macOS, and not a product of Apple.

## Today: on a development board

The kernel runs with [esp32-xnu](https://github.com/harukaappscreate/esp32-xnu) on an ESP32-S3-WROOM-1 N16R8, the same module that sits in this box. Its README has all steps: get the source from Apple, apply 27 patches, build, pack, try it on the computer, write it.

You can write that firmware to the module of this box, too. Then the kernel runs and answers over USB. Screen, keys, bars and loudspeaker stay dark and silent, because that firmware does not know them.

## What has to be written

| Place in esp32-xnu 0.7.0 | Now | For this box |
|---|---|---|
| `display.rs` | ILI9341 | ST7789VI, 320 x 240. Done for the firmware without a kernel: [`firmware/src/display.rs`](../firmware/src/display.rs) |
| `xnu_main.rs`, `verify_and_stream_audio` | sends the samples to the Mac as text | keep the check, then play them: [`firmware/src/sound.rs`](../firmware/src/sound.rs) |
| `xnu_main.rs`, phase 1 | types four commands and compares | **birth**: when the voice of `hello` is ready, play it and save the machine |
| `xnu_main.rs`, phase 2 | reads letters from USB | reads the keys as well: [`firmware/src/wires.rs`](../firmware/src/wires.rs) |
| `MACHINE_IDLE_PC` | an address in the source | must come from the table that `--emit-s3-config` makes, because it moves with every build |
| new | | the driver of the birth memory (W25Q128 on SPI3) below [`hibernate.rs`](../software/hibernate/crates/vmapple-machine/src/hibernate.rs) |

The store needs only two functions:

```rust
pub trait SnapStore {
    fn read(&mut self, off: u32, dst: &mut [u8]) -> Result<(), ()>;
    fn write(&mut self, off: u32, src: &[u8]) -> Result<(), ()>;
}
```

- Erase everything first, 64 KiB at a time. Then write the pages, then the state of the machine, and the mark at the very end. If the power goes away in between, there is no mark, and the next start is a birth again.
- After waking, the birth memory is only read. Changed pages stay in the 8 MiB, compressed, as before.
- The mark contains the number of the kernel. A new kernel is born anew.

## Before a real board: try it on the computer

Saving and waking has been tried with a small test program at 40 places ([`software/hibernate`](../software/hibernate)). **With XNU it has never been tried.** Do that first, on the Mac: save when the voice is ready, wake, go on, and compare with a run that was never stopped. If they differ, do not go on to the board.

The clock and the random numbers of the machine are the same at every start. Do not use it for anything that has to be secret.
