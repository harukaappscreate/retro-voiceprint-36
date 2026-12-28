# RETRO VOICEPRINT 36 (rev 0.1)

**Open the lid. It tells you its name.**

[![A purple and gold suitcase. The lid opens and becomes a keyboard, the screen lights up, and 36 bars glow one after the other while it speaks](images/open.gif)](https://harukaappscreate.github.io/retro-voiceprint-36/)

A small suitcase computer, built from 48 pieces of circuit board. The lid is the keyboard. The 36 glowing bars are not decoration: they are the shape of its own voice, recorded from a real chip and cut into the copper.

### ▶ [Open it in the browser](https://harukaappscreate.github.io/retro-voiceprint-36/)

*The page is a replay: no kernel runs in it. All pictures are 3D drawings, not photos. What you see on the boards comes from the files for the factory.*

> **To put the kernel in, you need a Mac with Apple silicon and Xcode.** This repository contains no XNU source and no XNU binary. You build it on your own Mac and write it to your own board: [docs/XNU.md](docs/XNU.md).
> Without a Mac, the box still works: it speaks, types and glows, and its first line always says `DEMO: NO KERNEL IN THIS BOARD YET`.
> This is not macOS. It is an unofficial project by one person, not affiliated with Apple, Espressif or fabPlane.

An entry for **Retro Board Jam 2026** (fabPlane) by haruka_apps. **Nothing of it has been manufactured or tested on real hardware yet.** Use at your own risk. No warranty.

## What is inside

![Two sheets: the four boards with parts, and the 44 pieces of the case](images/boards.jpg)

| Board | What it does |
|---|---|
| **FRONT** | ESP32-S3, birth memory, amplifier, lid sensor, 36 windows, holes for the loudspeaker |
| **VOICE**, 2.54 mm behind it | 144 amber lamps, their driver, the connector of the display |
| **KEYS**, the lid | 32 keys on 34 switches. The gold on its outside is the voice again |
| **BACK** | USB-C, 3.3 V, volume, and the red BIRTH button |
| 44 pieces without parts | walls, handle, frame of the screen, 32 key tops, ears of the hinge |

![Four boards, joined by 14 pins, a flat cable and 8 wires](images/wiring.png)

- **The bars are light behind bare board.** At the 36 windows there is no copper, no paint and no print, on both sides. Light shines through the glass fibre itself.
- **144 lamps on 18 lines.** Each lamp sits between two of the 18 lines, and each pair is used once in each direction. A small program chose which lamp gets which pair, so that all wires fit on two layers.
- **Gentle to the eye.** A resistor limits each lamp to 1.4 mA, a 14th of its rating, whatever a program does. Three resistors do the same for the screen. Nothing blinks, every change is slow.
- **The sound starts softly**, and the amplifier stays off until there is something to say.
- 2 layers, 1.6 mm, purple, white print, ENIG. 229 parts of 26 kinds, all on one side. [Parts list](data/bom.csv).

![The back: volume, USB-C, the BIRTH button, and two squares, 48 MiB and 8 MiB](images/back.jpg)

## The voice

The voice is a program: [`synth.c`](software/voice/synth.c), 876 lines of C, whole numbers only. It makes the sound from scratch, 8,000 samples a second. The greeting is 21,120 samples long. Cut into 36 parts, the loudness of each part is the length of one bar.

Type `say` and a word in Japanese, written with Latin letters: `say konnichiwa`. The bars then take the shape of that word.

## The kernel, and what is true today

The idea behind the box: an ESP32-S3, a chip for a few dollars, imitates a 64-bit ARM processor in software, and runs Apple's open-source kernel XNU on it. The kernel is told that it has 48 MiB of memory. There are 8. Pages that rest are compressed. On top of it runs one program, a shell that speaks. This is my project [esp32-xnu](https://github.com/harukaappscreate/esp32-xnu), and it runs since December 2026 on an ordinary development board.

| | State on 28 December 2026 |
|---|---|
| Kernel, shell and voice on a development board with the same chip | runs, [recorded on 25 December](data/session.log) |
| The boards, the case, the files for the factory | finished, not built |
| Firmware of this box **without** a kernel | finished, tested in an emulator of the chip. [Ready to write](firmware/dist) |
| Saving the running machine, and waking it up again | works with a small test program on a computer, [see below](#born-once-then-only-awake). Not tried with the kernel |
| Firmware of this box **with** the kernel | **not written yet.** [What has to change](docs/XNU.md#what-has-to-be-written) |

So today the box would greet you, but the kernel would not be home yet.

### Born once, then only awake

The first start takes about 12 and a half minutes: 129 million instructions of an ARM processor that does not exist. That is too long for a greeting. So the box shall be born only once.

![The first time everything runs and is saved, every other time it only wakes](images/birth.png)

When the voice is ready, the state of the whole machine goes into a second memory of 16 MB. From then on it only wakes up. Hold the red BIRTH button for three seconds, and it is born again from zero.

| Checked on a computer, with a small test program instead of the kernel | |
|---|---|
| Stopped and saved at 40 places, continued in a new machine | 40 of 40 go on exactly alike: registers, text, sound, all of the memory |
| The voice of the woken machine | the same number as on the real chip, `5a83f922` |
| One flipped bit in what was saved | noticed 60 times out of 60 |
| 5,000 instructions after waking | only 6 pages had been fetched |

About 2 seconds from power to voice, and 8.1 MB to save, are calculated, not measured.

## Build one

![Closed and open, from the side](images/section.png)

[docs/BUILD.md](docs/BUILD.md) tells it step by step. In short: order the two sheets with the files in [`hardware/manufacturing`](hardware/manufacturing), break out the pieces, screw VOICE behind FRONT, plug the tabs into the sides and solder them, glue on the keys in one go. Then write [`firmware/dist/retro-voiceprint-36.bin`](firmware/dist) over USB.

![Closed, the lid shows the voice in gold](images/closed.jpg)

## What was checked, and what was not

| Checked with | Result |
|---|---|
| Circuit | KiCad 10.0.9: 0 errors, 0 warnings, nothing unconnected, on both sheets ([reports](hardware/checks)). 336 connections of [the table](data/connections.csv) and all 716 pins compared with the finished board: no difference |
| Shape | 48 boards and all parts put together, the lid at 8 angles: nothing collides. Outline of the board files: at most 0.01 mm from the drawing |
| Windows | No copper, no paint, no print in any of the 36, on both sides |
| Voice | 200 words: every sample the same in C and in the browser. The greeting is equal to the recording of the real chip |
| Firmware without a kernel | Espressif's QEMU: all 76,800 dots of the screen are the same as on a computer, all 144 lamps too. At most 92 mA for all lamps together |
| Page | computer and phone size, in a browser |

**Not checked:** everything that needs the real thing. How bright the bars are: I assumed that the board lets 15 % of the light through, and found no measurement. How the voice sounds from a loudspeaker of 28 mm. How often the flat cable can bend. How strong the soldered case is. Whether a factory takes the two sheets as they are, and the price: purple, gold and 44 pieces on a sheet cost extra. Display, keys, amplifier and lamps are written from data sheets.

The legs of the USB socket are 0.95 mm long and end inside the 1.6 mm board, so they need enough solder in their slots.

## What existed before, and what is new

| Mine, but older than this jam | New for this jam (28 December 2026) |
|---|---|
| The ARM processor in software, the compressed memory, the patches for XNU, the shell, the voice ([esp32-xnu](https://github.com/harukaappscreate/esp32-xnu), 25 December) | four boards, their wiring, 48 pieces and how they fit together |
| Circuits for display, keys and power, from my entry [RETRO SIGNATURE 30](https://github.com/harukaappscreate/retro-signature-30) | loudspeaker, 36 bars, birth memory, lid sensor |
| | saving and waking (`hibernate.rs`), the firmware without a kernel, the page, the pictures |

Others who did something like it: XNU in QEMU by Zhuowei Zhang (worthdoingbadly.com); XNU on a Raspberry Pi by nsg650; Linux on an ESP32 and ESP32-S3 by several people; suitcase computers with a Raspberry Pi inside, in the shape of the early eighties. I found no other machine that says its own name through a board of its own.

## In this repository

| | |
|---|---|
| [`hardware`](hardware) | two KiCad projects, [schematic as PDF](hardware/retro-voiceprint-36-schematic.pdf), factory files, the Python tools that made them |
| [`plan`](plan), [`data`](data) | the shape as a program, and all tables: parts, connections, lamps, keys |
| [`firmware`](firmware) | the firmware without a kernel, in Rust |
| [`software`](software) | the voice, the behaviour of the box, saving and waking |
| [`web`](web), [`docs`](docs) | the page, and the two guides |

`bash check.sh` repeats the checks.

## License, and how it was made

MIT, see [LICENSE](LICENSE); other people's work is listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

The voice says "Darwin". That is the name of the system the kernel belongs to, not the name of this work.

The idea, the choices and the name are by haruka_apps. The boards, the programs, the pictures and this text were made together with AI (Claude by Anthropic).
