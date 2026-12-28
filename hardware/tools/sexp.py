import re
TOK=re.compile(r'\s*(?:(\()|(\))|("(?:[^"\\]|\\.)*")|([^\s()"]+))')
class Sym(str):
    pass
def parse(s):
    stack=[[]]; pos=0; n=len(s)
    while pos<n:
        m=TOK.match(s,pos)
        if not m: 
            if s[pos:].strip()=='' : break
            raise ValueError(s[pos:pos+50])
        pos=m.end()
        if m.group(1): stack.append([])
        elif m.group(2):
            x=stack.pop(); stack[-1].append(x)
        elif m.group(3) is not None:
            stack[-1].append(m.group(3)[1:-1].replace('\\"','"').replace('\\\\','\\'))
        elif m.group(4) is not None:
            stack[-1].append(Sym(m.group(4)))
    return stack[0]
def q(s): return '"'+str(s).replace('\\','\\\\').replace('"','\\"')+'"'
def dump(x, ind=0):
    if isinstance(x,list):
        if not x: return '()'
        if all(not isinstance(e,list) for e in x): return '('+' '.join(dump(e) for e in x)+')'
        out='('
        first=True
        for e in x:
            if isinstance(e,list): out+='\n'+'  '*(ind+1)+dump(e,ind+1)
            else: out+=('' if first else ' ')+dump(e)
            first=False
        return out+')'
    if isinstance(x,Sym): return str(x)
    if isinstance(x,bool): return 'yes' if x else 'no'
    if isinstance(x,(int,float)):
        if isinstance(x,float):
            s=('%.4f'%x).rstrip('0').rstrip('.'); return s if s not in ('-0','') else '0'
        return str(x)
    return q(x)
def find(x,name):
    return [e for e in x if isinstance(e,list) and e and e[0]==name]
def find1(x,name):
    r=find(x,name); return r[0] if r else None
