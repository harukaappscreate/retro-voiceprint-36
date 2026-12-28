#!/bin/bash
# Makes everything in hardware/ again from plan/, data/ and the tools here.  KiCad 7 with its Python module, shapely, ezdxf, fonttools.  About one minute.
# The routing is kept in routes/; run_route.sh looks for a new one (g++, some minutes). After a new routing look at the result of fill.py: a copper area may have been cut off.
set -e; cd "$(dirname "$0")"; export PYTHONWARNINGS=ignore
(cd ../../plan; python3 wiring.py ../data; python3 bom.py); python3 lamps_draw.py | cut -c1-60; python3 make_lib.py; python3 place.py; python3 fixed.py; bash run_sch.sh; python3 make_pcb.py; python3 fill.py; python3 stackup.py; python3 placed.py; python3 check_boards.py; python3 fab.py > /dev/null; echo "factory files written"
