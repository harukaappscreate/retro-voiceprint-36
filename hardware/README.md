# The boards

Two KiCad projects (made with KiCad 7, checked with KiCad 10):

| | |
|---|---|
| `retro-voiceprint-36` | sheet A: the four boards with parts, 170.4 x 388 mm, with schematic |
| `retro-voiceprint-36-case` | sheet B: the 44 pieces of the case, 229.6 x 308.4 mm, no parts, no wires |

- [`manufacturing/`](manufacturing): Gerber and drill files, positions, parts, [what to write in the order](manufacturing/ORDER_NOTES.txt)
- [`checks/`](checks): the reports of KiCad 10.0.9
- [`tools/`](tools): the Python programs that make all of this from [`../plan`](../plan) and [`../data`](../data). `bash tools/make_all.sh`, about one minute. The wires are kept in `tools/routes/`.
- `run_kicad10.sh`: ERC and DRC again (macOS)

In one KiCad file every wire needs its own name, also when it goes on to another board. So the names on VOICE, KEYS and BACK end in `_V`, `_K` and `_B`: `3V3` on FRONT is `3V3_V` on VOICE.

**The flat cable crosses over on purpose.** Both connectors touch it from below, and its contacts are on the same side at both ends. So way 1 of J1 is way 6 of J3.
