# Checks the connections in design.py against the symbols and the footprints
import sys; from collections import defaultdict
import libinfo, design as d, pcbnew
from sexp import *
_nl=parse(open('../lib/VoiceParts.kicad_sym').read())[0]
def sym(l,n):
    if l=='VoiceParts': return next(s for s in find(_nl,'symbol') if s[1]==n)
    return libinfo.resolve(l,n)
def fpt(name):
    l,n=name.split(':'); p='../lib/VoiceParts.pretty' if l=='VoiceParts' else f'/usr/share/kicad/footprints/{l}.pretty'
    return pcbnew.FootprintLoad(p,n)
err=[];warn=[]
nets=defaultdict(list); fc={}
for p in d.PARTS:
    try: ps=libinfo.pins(sym(p['lib'],p['sym']))
    except Exception as e: err.append((p['ref'],'no such symbol',p['lib'],p['sym'])); continue
    nums={q['num'] for q in ps}
    for k in p['pins']:
        if k not in nums: err.append((p['ref'],'pin not in the symbol',k))
    for q in ps:
        if q['num'] not in p['pins'] and q['type']!='no_connect': err.append((p['ref'],p['sym'],'pin without a connection',q['num'],q['name']))
    if p['fp'] not in fc: fc[p['fp']]=fpt(p['fp'])
    f=fc[p['fp']]
    if f is None: err.append((p['ref'],'no such footprint',p['fp'])); continue
    pads={q.GetNumber() for q in f.Pads() if q.GetNumber()}
    for k,n in p['pins'].items():
        if k not in pads: err.append((p['ref'],p['fp'],'pin not in the footprint',k,n))
        if n: nets[n].append((p['ref'],k))
    for k in pads-set(p['pins']): warn.append((p['ref'],'unused pad',k))
for n,v in sorted(nets.items()):
    if len({r for r,_ in v})<2: err.append(('NET',n,'nothing at the other end',v))
refs=[p['ref'] for p in d.PARTS]; assert len(refs)==len(set(refs))


print('parts',len(d.PARTS),'nets',len(nets),'pins',sum(map(len,nets.values()))); 
from collections import Counter
print('errors',len(err)); [print('  ',e) for e in err]; print('notes',Counter((w[1],w[2]) for w in warn)); print([w for w in warn][:12])
