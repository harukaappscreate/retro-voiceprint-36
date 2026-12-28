"""the machine for the browser: every plate that scene.py draws, as outline + place, and the prints as small WebP files.
python3 export_geo.py  ->  ../web/src/geo.json, tex.json, session.json, font.json"""
import json, os, re, base64, io
import numpy as np
from PIL import Image
import scene as S, screen
from geom import *
OUT_=os.path.join(S.HERE,'..','web','src'); rec=[]
def fake(name,poly,M,front=None,back=None,bounds=None,bbounds=None,t=T,z0=-T,edge=None):
    rec.append((name,poly,np.array(M),(front or S.MASKM()).name,(back or S.MASKM()).name,(edge or S.EDGE()).name,bounds,bbounds,t,z0))
S.plate=fake
S.build(0,None,None); A=rec[:]; rec.clear(); S.build(60,None,None); B=rec[:]
P_={}; polys=[]; items=[]
r=lambda v,n=2:[round(float(x),n) for x in v]
for a,b in zip(A,B):
    n,poly,M,f,bk,e,bd,bb,t,z0=a; assert n==b[0]
    if n in('screen','hx','hp','hv'): continue
    if n in('dome',): continue
    q=[r(np.array(poly.exterior.coords)[:-1].ravel())]+[r(np.array(h.coords)[:-1].ravel()) for h in poly.interiors]; k=json.dumps(q)
    if k not in P_: P_[k]=len(polys); polys.append(q)
    items.append([n,P_[k],r(M[:3,:4].ravel(),4),f,bk,e,r(bd) if bd else 0,r(bb) if bb else 0,round(t,3),round(z0,3),0 if np.allclose(M,b[2]) else 1])
L=lean_matrix()
names=sorted({x for i in items for x in i[3:6]}); mats={}
for n in names:
    m=[v for v in S._m.values() if v.name==n][0]; b=m.node_tree.nodes['Principled BSDF']
    if n in ('front','bezel','voice','lidin','lidout','back','top','sideR','sideL','grip','slope','caps'): mats[n]='tex'
    else: mats[n]=r(b.inputs['Base Color'].default_value[:3],4)+[round(b.inputs['Metallic'].default_value,2),round(b.inputs['Roughness'].default_value,2)]
geo=dict(polys=polys,items=items,mats=mats,lean=r(L[:3].ravel(),6),piv=PIV,open=round(OPEN,2),bars=BARS,barx=[bar_x(i) for i in range(36)],barh=[bar_h(i) for i in range(36)],barw=BAR_W,barp=BAR_P,barz=BAR_ZC,fy=FY,T=T,lcd=[LCD['ax'],LCD['az']],lid=[T,LID['top']],keys=[[k['ch'],k['u'],k['v'],k['w'],k['h']] for k in keys()],spk=SPK)
json.dump(geo,open(f'{OUT_}/geo.json','w'),separators=(',',':'))
tex={}
W_=dict(front=2000,lidout=1200,lidin=1200,back=1500,sideR=700,sideL=700,top=900,grip=700,caps=1100,bezel=600,voice=700,slope=300)
def b64(im,q): o=io.BytesIO(); im.save(o,'WEBP',quality=q,method=6); return 'data:image/webp;base64,'+base64.b64encode(o.getvalue()).decode()
for n,w in W_.items():
    if n not in mats: print('unused',n); continue
    c=Image.open(f'{S.TEX}/{n}_c.png').convert('RGB'); m=Image.open(f'{S.TEX}/{n}_m.png').convert('RGB'); s=min(1,w/c.width); z=(round(c.width*s),round(c.height*s)); z2=(z[0]*3//4,z[1]*3//4)
    R,G,_=m.split(); m=Image.merge('RGB',(Image.new('L',m.size,255),G,R)); tex[n]=[b64(c.resize(z,Image.LANCZOS),86),b64(m.resize(z2,Image.LANCZOS),70)]; print(n,z,sum(map(len,tex[n]))//1024,'KiB')
json.dump(tex,open(f'{OUT_}/tex.json','w')); json.dump([''.join('%02x'%v for v in g) for g in screen.G],open(f'{OUT_}/font.json','w'))
# the recorded birth: [millions of instructions, speed, line]
log=open(os.environ.get('SESSION',os.path.join(S.HERE,'..','data','session.log')),encoding='latin-1').read().replace('\r','').split('\n')
i0=[i for i,l in enumerate(log) if l.startswith('Booting XNU')][0]; i1=[i for i,l in enumerate(log) if l.startswith('hello from')][0]; rows=[]; last=0.; pend=[]
def flush(to,ips):
    global last,pend
    for k,l in enumerate(pend): rows.append([round(last+(to-last)*(k+1)/(len(pend)+1),2),ips,l])
    pend=[]; rows.append([to,ips,None]); last=to
for l in log[i0+1:i1]:
    m=re.match(r'CHK (\d+)M OK .* (\d+) ips',l)
    if m: flush(float(m[1]),int(m[2]))
    elif l.strip(): pend.append(l.replace('\t',' '))
flush(127.06,176861)
json.dump(rows,open(f'{OUT_}/session.json','w'),separators=(',',':')); print(len(rows),'rows of the recording,',len(items),'plates,',len(polys),'outlines',os.path.getsize(f'{OUT_}/geo.json')//1024,'KiB geo',os.path.getsize(f'{OUT_}/tex.json')//1024,'KiB tex')
