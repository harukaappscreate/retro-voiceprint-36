#!/bin/zsh
# ERC and DRC with KiCad 10 (macOS), for both sheets. The reports go to checks/
KICAD=/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli
cd "$(dirname "$0")" || exit 1
N=retro-voiceprint-36
mkdir -p checks
$KICAD version
echo "== ERC"; $KICAD sch erc --format report --units mm --severity-all -o checks/ERC.rpt $N.kicad_sch 2>&1 | grep -v Fontconfig
echo "== DRC, sheet A"; $KICAD pcb drc --format report --units mm --severity-all --refill-zones -o checks/DRC_sheet_A.rpt $N.kicad_pcb
echo "== DRC, sheet B"; $KICAD pcb drc --format report --units mm --severity-all --refill-zones -o checks/DRC_sheet_B.rpt $N-case.kicad_pcb
echo "== done"
