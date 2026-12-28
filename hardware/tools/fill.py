# Fills the copper areas and runs KiCad's design rule check (from Python, KiCad 7), for both sheets
import pcbnew,re,collections,design as d
for n in (d.NAME,d.NAME+'-case'):
    p=f'../{n}.kicad_pcb'; b=pcbnew.LoadBoard(p); pcbnew.ZONE_FILLER(b).Fill(b.Zones()); b.Save(p); b=pcbnew.LoadBoard(p); r=f'/tmp/drc_{n}.txt'; pcbnew.WriteDRCReport(b,r,pcbnew.EDA_UNITS_MILLIMETRES,True); s=open(r).read()
    print(n,dict(collections.Counter(re.findall(r'^\[(\w+)\]',s,re.M))),re.findall(r'\*\* Found.*',s))
