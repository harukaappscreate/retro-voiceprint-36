#!/usr/bin/env python3
"""Runs the firmware in Espressif's QEMU: the lid is open, the board says hello, then "say konnichiwa" types itself. The checks of both voices must be the
recorded ones, and the screen and the 144 lamps of the imitated ESP32-S3 the same as those of the same program on this computer.
  BARE=/tmp/bare.bin ./build.sh ; (cd ../software && PICTURES=/tmp/pic cargo test --release) ; tools/run_qemu.py qemu-system-xtensa /tmp/bare.bin /tmp/pic/after
Copyright (c) 2026 haruka_apps. MIT License."""
import os, re, subprocess, sys, tempfile, threading, time
Q, image, want = sys.argv[1:4]; f = tempfile.NamedTemporaryFile(suffix='.bin', delete=False); f.write(open(image, 'rb').read().ljust(16 << 20, b'\xff')); f.close()
p = subprocess.Popen([Q, '-nographic', '-M', 'esp32s3', '-m', '8M', '-drive', f'file={f.name},if=mtd,format=raw', '-monitor', 'none', '-serial', 'stdio'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT); buf = b''
def read():
    global buf
    while b := p.stdout.read1(4096): buf += b
threading.Thread(target=read, daemon=True).start()
def until(pattern, t, start=0):
    e = time.time() + t
    while time.time() < e:
        if m := re.search(pattern, buf[start:]): return m
        time.sleep(.1)
    print(buf.decode('latin1')[-1500:]); p.kill(); sys.exit(f'nothing like {pattern}')
bad = 0
try:
    until(rb'RETRO VOICEPRINT 36 \S+\r', 60); until(rb'DEMO: NO KERNEL IN THIS BOARD YET', 10)
    for text, n, check in ((b'hello, haruka apps. I am Darwin.', 21120, b'5a83f922'), (b'konnichiwa', None, b'ee233cfa')):
        m = until(rb'"' + re.escape(text) + rb'": (\d+) samples, check (\w+), wrong (\d+), made in (\d+) ms', 120); print(m[0].decode()); bad += m[2] != check or m[3] != b'0' or bool(n and int(m[1]) != n)
    until(rb'(?s)konnichiwa.*?ready', 120); print(until(rb'in 20 s.*?\r', 120)[0].decode().strip()); time.sleep(6)
    at = len(buf); p.stdin.write(b'?'); p.stdin.flush(); m = until(rb'(?s)SCREEN (.*?) LAMPS (\w+) END', 300, at); dots = [int(c, 16) for r in m[1].decode().split() for n, c in [r.split('.')] for _ in range(int(n, 16))]
    col = [[0x06, 0x04, 0x02], [0xFF, 0xB0, 0x28], [0x96, 0x60, 0x14], [0xFF, 0xD6, 0x82]]; got = bytes(v for c in dots for v in col[c]); ref = open(want + '.ppm', 'rb').read().split(b'255\n', 1)[1]; assert len(ref) == 320 * 240 * 3
    n = sum(got[i:i + 3] != ref[i:i + 3] for i in range(0, len(ref), 3)) if len(got) == len(ref) else -1; print(len(dots), 'dots of the screen,', n, 'different'); bad += n != 0
    a, b = bytes.fromhex(m[2].decode()), open(want + '.lamps', 'rb').read(); k = max(abs(x - y) for x, y in zip(a, b)); print('144 lamps, largest difference', k, 'of 255'); bad += k > 1 or len(a) != 144
finally: p.kill(); os.unlink(f.name)
print('ALL OK' if not bad else 'WRONG'); sys.exit(bad != 0)
