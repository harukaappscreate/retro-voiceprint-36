# Software

| | |
|---|---|
| [`voice/`](voice) | `synth.c`, the voice of esp32-xnu, not changed. `check.mjs` compares 200 words with the JavaScript copy in the page |
| [`voicebox/`](voicebox) | what the box does without a kernel: lid, keys, text, bars, light. Knows neither the ESP32 nor a computer, so it can be tested on a computer: `cargo test --release` |
| [`hibernate/`](hibernate) | the ARM processor and the machine of esp32-xnu, with `hibernate.rs` added: save the running machine, wake it up. `changes.diff` shows what is new |

The tables of lamps and keys come from `../data`, which is compared with the finished board.

The test program of `hibernate` (`guest/`) is no kernel. It is a small program for the imitated machine that prints, uses the timer, and speaks with the same `synth.c`.

    cd hibernate && cargo run --release -- guest/guest.bin
