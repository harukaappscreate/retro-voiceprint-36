# Compares the netlist KiCad reads out of the schematic with design.py
import sys; from sexp import *; import design as d
n=parse(open('../'+d.NAME+'.net').read())[0]
got={}
for net in find(find1(n,'nets'),'net'):
    nm=find1(net,'name')[1]
    for nd in find(net,'node'): got[(find1(nd,'ref')[1],find1(nd,'pin')[1])]=nm.split('/')[-1]
want={(p['ref'],k):v for p in d.PARTS for k,v in p['pins'].items()}
bad=[]; 
for k,v in want.items():
    g=got.get(k)
    if v is None:
        if g and not g.startswith('unconnected'): bad.append((k,'should be open',g))
    elif g!=v: bad.append((k,v,g))
extra=[k for k in got if k not in want and not k[0].startswith('#')]
comp={find1(c,'ref')[1]:(find1(c,'value')[1],find1(c,'footprint')[1]) for c in find(find1(n,'components'),'comp')}
print('parts in the schematic',len(comp),'/ in the design',len(d.PARTS),' pins',len(got),'/',len(want),' different',len(bad),bad[:8],' extra',extra[:5]); 
print('value or footprint different',[p['ref'] for p in d.PARTS if comp.get(p['ref'])!=(p['value'],p['fp'])][:8])
