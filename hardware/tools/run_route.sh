#!/bin/bash
# The router for everything that fixed.py does not draw, one board at a time.  bash run_route.sh [front voice lid back]     Result: routes/<board>.txt and .json     SEEDS="1 2 3" for more tries
set -e; cd "$(dirname "$0")"; X=${TMPDIR:-/tmp}/route_vp; [ $X -nt route.cpp ] || g++ -O3 -march=native -o $X route.cpp; mkdir -p routes
for b in ${@:-back voice lid front}; do
  python3 route_prep.py $b; G=$(python3 -c "import json;print(json.load(open('/tmp/route_$b.json'))['gnd'])"); B=999999
  for s in ${SEEDS:-1 2}; do R=$($X /tmp/route_$b.in /tmp/gr_$b$s.txt ${IT:-40} $s $G 2>&1 | tee /tmp/gr_$b$s.log | grep -E "NOT|conflict net|end" | tr '\n' ' '); echo "$b $s $R"
    if [[ "$R" == *"end conflict 0"* && "$R" != *NOT* ]]; then L=$(echo "$R" | sed 's/.*len \([0-9]*\).*/\1/'); if [ $L -lt $B ]; then B=$L; cp /tmp/gr_$b$s.txt routes/$b.txt; cp /tmp/route_$b.json routes/$b.json; fi; fi; done
  echo "$b best $B"
done
