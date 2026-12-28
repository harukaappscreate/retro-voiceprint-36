#!/bin/bash
# Repeats the checks. What is not installed is skipped.  QEMU=path/to/qemu-system-xtensa runs the firmware in the emulator too.   bash check.sh
cd "$(dirname "$0")" || exit 1; D=$PWD; T=$(mktemp -d); BAD=0; export PYTHONWARNINGS=ignore PYTHONDONTWRITEBYTECODE=1
run(){ n=$1; want=$2; shift 2; if ( "$@" ) > "$T/log" 2>&1 && grep -q -- "$want" "$T/log"; then echo "OK    $n: $(grep -- "$want" "$T/log" | tail -1 | cut -c1-170)"; else echo "NG    $n"; tail -5 "$T/log"; BAD=1; fi; }
has(){ python3 -c "import $1" 2>/dev/null; }
tables(){ cd plan && python3 wiring.py "$T" && for f in connections.csv pins.csv keys.csv; do cmp "$T/$f" "$D/data/$f" || exit 1; done; echo "tables made again: identical"; }
nokernel(){ python3 - <<'P'
import os,sys
bad=[]; n=0
for r,ds,f in os.walk('.'):
    ds[:]=[x for x in ds if x not in('.git','target','node_modules','out','tex')]
    for x in f:
        p=os.path.join(r,x); n+=1; b=open(p,'rb').read()
        if b[:4] in(b'\xcf\xfa\xed\xfe',b'\xca\xfe\xba\xbe',b'\xbe\xba\xfe\xca') or b'\xcf\xfa\xed\xfe' in b and b'__TEXT_EXEC' in b or (b'\0' in b[:4096] and (b'root:xnu' in b or b'com.apple.kernel' in b)): bad.append(p)
print(n,'files looked at, kernel binaries found:',len(bad),bad); sys.exit(bool(bad))
P
}
links(){ python3 - <<'P'
import re,os,sys,glob
miss=[]
for f in ['README.md']+glob.glob('*/README.md')+glob.glob('docs/*.md'):
    for p in re.findall(r'\]\(([^)#:]+)(?:#[^)]*)?\)',open(f,encoding='utf-8').read()):
        if not os.path.exists(os.path.join(os.path.dirname(f),p)): miss.append((f,p))
print('links in the guides that lead nowhere:',miss); sys.exit(bool(miss))
P
}
if has shapely; then
  run tables identical tables
  if has trimesh && has manifold3d; then run collisions "NO HITS" bash -c "cd plan && python3 collide.py"; else echo "SKIP  collisions (trimesh, manifold3d)"; fi
  if has pcbnew && has ezdxf; then run boards "ALL OK" bash -c "cd hardware/tools && python3 check_boards.py"; else echo "SKIP  boards (KiCad 7 with Python, ezdxf)"; fi
else echo "SKIP  shapes (shapely)"; fi
run pins "wrong: \[\]" python3 firmware/tools/check_pins.py
if command -v node > /dev/null && command -v cc > /dev/null; then run voice " 0 differ" node software/voice/check.mjs; else echo "SKIP  voice (node, C compiler)"; fi
if command -v cargo > /dev/null; then
  run box "4 passed" bash -c "cd software && CARGO_TARGET_DIR=$T/a PICTURES=$T/pic cargo test --release"
  run hibernate "ALL ALIKE" bash -c "cd software/hibernate && CARGO_TARGET_DIR=$T/b cargo run --release -- guest/guest.bin 4"
  if [ -n "$QEMU" ]; then (cd firmware && CARGO_TARGET_DIR=$T/c BARE=$T/bare.bin ./build.sh > "$T/build" 2>&1); run emulator "ALL OK" python3 firmware/tools/run_qemu.py "$QEMU" "$T/bare.bin" "$T/pic/after"; fi
else echo "SKIP  software (Rust)"; fi
run no_kernel_inside "found: 0" nokernel
run links "nowhere: \[\]" links
rm -rf "$T"; [ $BAD = 0 ] && echo "ALL OK" || { echo "SOMETHING IS WRONG"; exit 1; }
