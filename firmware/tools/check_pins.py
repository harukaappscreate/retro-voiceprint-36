#!/usr/bin/env python3
"""Compares the pins in src/wires.rs and src/main.rs with the netlist that KiCad made from the schematic. (The 32 keys and the 144 lamps come from data/, which hardware/tools/check_boards.py compares with the board.)
Copyright (c) 2026 haruka_apps. MIT License."""
import os, re
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
text = open(f'{root}/../hardware/retro-voiceprint-36.net', encoding='utf-8').read(); net = {}
for n in re.split(r'\(net \(code', text)[1:]:
    name = re.search(r'\(name "([^"]*)"', n)[1].split('/')[-1]
    for m in re.finditer(r'\(node \(ref "U1"\) \(pin "\d+"\) \(pinfunction "IO(\d+)', n): net[m[1]] = name
read = lambda f: open(f'{root}/{f}', encoding='utf-8').read()
src = {m[1]: m[2] for m in re.finditer(r"GPIO(\d+)<'static>[,;]?\s*(?:// |/\* )(\w+)", read('src/wires.rs'))}
src |= {m[1]: m[2] for m in re.finditer(r"p\.GPIO(\d+)(?:[);]+|\), Level::\w+\);|,) // (\w+)", read('src/main.rs'))}
bad = [(g, n, net.get(g)) for g, n in src.items() if net.get(g) != n]
for f, want in (('Board::new', (40, 39, 38, 8, 10)), ('Volume::new', (9,))):     # in main.rs they are named once more
    got = [int(g) for g in re.findall(r'p\.GPIO(\d+)', read('src/main.rs').split(f)[1][:200])][:len(want)]
    if got != list(want): bad.append((f, got, want))
missing = {g: n for g, n in net.items() if g not in src and not n.startswith('unconnected') and n not in ('BOOT_N', 'USB_DP', 'USB_DM', 'UART_TX', 'UART_RX')}
print(len(src), 'pins compared, wrong:', bad, 'not used:', missing); assert not bad and set(missing.values()) <= {'MEM_CS_N', 'MEM_CLK', 'MEM_DI', 'MEM_DO'}, missing
