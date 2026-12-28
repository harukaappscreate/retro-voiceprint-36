# Firmware of RETRO VOICEPRINT 36, without a kernel

For the ESP32-S3-WROOM-1 N16R8. Rust with esp-hal, no operating system.

**The board has not been manufactured, so this firmware has never run on it.** What the box does when the lid opens, when you type, when you hold BIRTH: it does it here. Only there is no kernel behind it, and the first line of the screen always says so.

| | |
|---|---|
| Voice, text, bars, keys (`../software/voicebox`) | 4 tests pass. The greeting and 20 words have the recorded check numbers |
| The pins in `src/`, against KiCad's netlist (`tools/check_pins.py`) | 17 of 17. The four wires of the birth memory are not used yet |
| Espressif's QEMU (`tools/run_qemu.py`) | It starts, says hello, "say konnichiwa" types itself. All 76,800 dots of the screen and all 144 lamps are the same as on the computer |
| Real keys, display, lamps, amplifier, lid, knob | **not tested**. Written from the data sheets |

This is an unofficial project, not affiliated with Espressif. No warranty.

## Put it on the board

`dist/retro-voiceprint-36.bin` goes to address `0x0`:

    esptool --chip esp32s3 write-flash 0x0 retro-voiceprint-36.bin

If the computer does not see the board, hold BOOT to GND (two gold dots in the upper right of FRONT) while you plug in USB.

## What it tells

On the USB port and on the pads TX and RX (115200 baud): whether key readers and lamp driver answered, the check number of each voice, and every 20 seconds how long a step took at most. It types too: letters, Enter, Backspace. `?` sends the screen and the lamps.

## How it works

- **Core 0** reads keys, lid, button and knob every 10 ms, and sends to screen and lamps what has changed.
- **Core 1** makes the voice with `../software/voice/synth.c`, the same file that speaks on the kernel. That program writes a short message to its console when the samples are ready, and here a small function takes the place of the console. Then it plays them, 32,000 samples a second, smoothed from 8,000.
- **If the picture stands on its head:** the byte behind `0x36` in `src/display.rs` is `0xA0` then.
- **If the knob turns the wrong way round:** use `4095 - volume.read()` in `src/main.rs`.

## Build

Needs Rust with the `esp` toolchain ([espup](https://github.com/esp-rs/espup)) and `espflash`.

    ./build.sh               # tests, then dist/retro-voiceprint-36.bin
    BARE=out.bin ./build.sh  # also one for qemu-system-xtensa -M esp32s3

## License

MIT (c) 2026 haruka_apps. The image in `dist/` contains software by others: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and `licenses/`.
