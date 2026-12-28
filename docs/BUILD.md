# How to build one

Nobody has done this yet. The order below comes from the drawings.

## Order

- Two sheets, [`hardware/manufacturing`](../hardware/manufacturing), with [the notes for the factory](../hardware/manufacturing/ORDER_NOTES.txt). Sheet A comes with its parts soldered.
- By hand: everything marked `hand` in [`data/bom.csv`](../data/bom.csv).

| Where | What |
|---|---|
| Hinge, left and right | M3 x 12 with a low round head, 3 mm spacer and washers for the gap of 3.9 mm, a lock nut |
| FRONT and VOICE, 4 places | M3 x 10, 2.5 mm spacer, nut |
| Upper corners, where the closed lid rests | hexagonal M3 post, 7 mm. In front a **steel** M3 x 4, behind an M3 x 6 |
| Magnets | three, neodymium, 5 x 2 mm |
| Also | two-part glue, 0.2 mm double-sided tape, a knob for a 6 mm shaft, black tape |

## Steps

1. Break the 4 boards out of sheet A and the 44 pieces out of sheet B. File the edges. **Leave the 32 keys together.**
2. Solder the 14 pins into VOICE. Put it behind FRONT, 2.5 mm spacers between them, four screws. Then solder the pins in FRONT.
3. Push the film of the display into the connector on VOICE. Tape the display behind FRONT, picture and window aligned.
4. Solder the two wires of the loudspeaker: `+` is the square pad. Glue it behind the 61 holes.
5. Join BACK and FRONT with 8 wires of about 90 mm, in the order that is printed. Twist D+ and D- a little.
6. Solder the middle handle into the top. Then put the tabs of FRONT, BACK, top, bottom and the two slanted boards into the right side.
7. Add the left side. Check the right angles, fix each board with one drop of solder, then solder all tabs from outside.
8. Solder the two ears upright into the lid. Glue the three magnets on the white circles. Put glue on the 34 switches, lay the block of keys on them, and cut the bridges when it is hard.
9. Hang the lid on two M3 screws. Not too tight, it has to turn.
10. Plug in the flat cable between lid and FRONT, **not twisted**. It must be the kind with its contacts on the **same side** at both ends.
11. Glue on the frame of the screen and the two outer handles.
12. Connect USB-C and write the firmware ([firmware/README.md](../firmware/README.md)).

## Good to know

- The two corner magnets hold the lid. The third one works the lid sensor, do not leave it out.
- The key switches are soldered in one direction only: contacts 1 and 3 are joined inside, and so are 2 and 4.
- If the bars are too dark, change R23 on VOICE from 47k to 33k. Never below 18k.
- If light leaks between two bars, put strips of black foam tape between the lamps.
