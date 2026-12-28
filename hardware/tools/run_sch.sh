set -e
cd "$(dirname "$0")"; N=$(python3 -c "import design;print(design.NAME)"); python3 check.py | head -3; python3 make_sch.py; cd ..
kicad-cli sch export pdf $N.kicad_sch -o $N-schematic.pdf >/dev/null 2>&1; kicad-cli sch export netlist $N.kicad_sch -o $N.net >/dev/null 2>&1; sed -i "s|$PWD/||g" $N.net; cd tools; python3 netcmp.py
