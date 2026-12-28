import sys,glob
from sexp import *
LIBDIR='/usr/share/kicad/symbols/'
_cache={}
def lib(name):
    if name not in _cache: _cache[name]=parse(open(LIBDIR+name+'.kicad_sym').read())[0]
    return _cache[name]
def get_symbol(libname, sym):
    L=lib(libname)
    for s in find(L,'symbol'):
        if s[1]==sym: return s
    raise KeyError(sym)
def resolve(libname,sym):
    s=get_symbol(libname,sym)
    ext=find1(s,'extends')
    if ext:
        base=resolve(libname,ext[1])
        import copy
        b=copy.deepcopy(base); b[1]=sym
        # override properties
        props={p[1]:p for p in find(s,'property')}
        for i,e in enumerate(b):
            if isinstance(e,list) and e and e[0]=='property' and e[1] in props: b[i]=props[e[1]]
        # rename subunits
        for e in b:
            if isinstance(e,list) and e and e[0]=='symbol': e[1]=e[1].replace(ext[1],sym,1)
        return b
    return s
def pins(s):
    out=[]
    def walk(x):
        for e in x:
            if isinstance(e,list) and e:
                if e[0]=='pin':
                    at=find1(e,'at'); ln=find1(e,'length'); nm=find1(e,'name'); nu=find1(e,'number')
                    out.append(dict(type=str(e[1]),x=float(at[1]),y=float(at[2]),rot=float(at[3]) if len(at)>3 else 0,len=float(ln[1]),name=nm[1],num=nu[1]))
                elif e[0]=='symbol': walk(e)
    walk(s); return out
if __name__=='__main__':
    for spec in sys.argv[1:]:
        l,s=spec.split(':'); sy=resolve(l,s)
        props={p[1]:p[2] for p in find(sy,'property')}
        print('==',spec,'FP=',props.get('Footprint'),'| filt=',props.get('ki_fp_filters'))
        for p in sorted(pins(sy),key=lambda p:(len(p['num']),p['num'])): print('  ',p['num'],p['name'],p['type'],p['x'],p['y'],p['rot'])
