# Writes the job for the router (route.cpp), one board at a time: what is in the way, all pads, and which pads belong together. GND is made of the copper areas on both sides.
# python3 route_prep.py front|voice|lid|back   ->  /tmp/route_<board>.in, .json        The router works in a window: the box round the board, y down.
import json, math, sys
import place as q, design as d, fixed as fx
from collections import defaultdict
from shapely.geometry import box, Point, LineString
bd=sys.argv[1]; G=q.BOARD[bd]; X0,Y0,X1,Y1=G.bounds; BW,BH=X1-X0,Y1-Y0; L=lambda x,y:(x-X0,y-Y0); B=lambda x,y:L(*q.S(bd,x,y)); SFX=d.SUF[bd]
PLANE={'GND'+SFX}; POWER={'5V','3V3','VBUS'}; MID={'SPK_P','SPK_N','BL_A','BL_K'}
CL=lambda n:3 if n[:len(n)-len(SFX)] in POWER or n in POWER else 2 if (n[:len(n)-len(SFX)] if SFX else n) in MID else 1
PA=[p for p in d.PARTS if p['board']==bd]
names=sorted({n for p in PA for n in p['pins'].values() if n})+['~']; nid={n:i for i,n in enumerate(names)}
K=[]
def obj(kind,a,b,c,e,r,mask,tr,vi,clr,net=-1): K.append((kind,a,b,c,e,r,mask,int(tr),int(vi),clr,net))
def rect(x0,y0,x1,y1,mask=3,clr=.0): obj(0,x0,y0,x1,y1,0,mask,1,1,clr)
def line(p,w,mask=3,clr=.2):
    for a,b in zip(p,p[1:]): obj(2,*a,*b,w/2,mask,1,1,clr)
# ---- outside of the board and inside its cut openings: boxes; the edge itself: 0.4 mm free
g=G if bd!='front' else G.union(__import__('shapely.ops',fromlist=['x']).unary_union([w.buffer(.01) for w in q.WIN]+[Point(q.S(bd,*h)).buffer(.8) for h in q.SPKH]))
g=g.union(__import__('shapely.ops',fromlist=['x']).unary_union([Point(q.S(bd,*h)).buffer(1.7) for h in q.BOLT.get(bd,[])]+[Point(0,0).buffer(.001)])).buffer(0)
def quad(x0,y0,x1,y1):
    b=box(x0+X0,y0+Y0,x1+X0,y1+Y0)
    if not g.intersects(b): rect(x0,y0,x1,y1); return
    if g.contains(b) or max(x1-x0,y1-y0)<.6: return
    xm,ym=(x0+x1)/2,(y0+y1)/2; [quad(*c) for c in((x0,y0,xm,ym),(xm,y0,x1,ym),(x0,ym,xm,y1),(xm,ym,x1,y1))]
quad(0,0,BW,BH)
for r in [z for a in (g.geoms if hasattr(g,'geoms') else [g]) if a.area>1 for z in [a.exterior,*a.interiors]]: line([L(*c) for c in r.simplify(.01).coords],0,3,.4)
for h in q.BOLT.get(bd,[]): obj(1,*B(*h),0,0,3.1 if bd=='front' else 2.5,3,1,1,.2)
if bd=='lid':
    for s_ in(-1,1): line([B(s_*71.5,90.65),B(s_*71.5,92.95)],3.6,3,.3)                  # the slots of the ears
if bd=='front':
    for b in d.GEO['bars']:                                             # windows: 0.25 mm on the back, the gold rim on the front
        h=(b['length']-b['width'])/2; line([B(b['x'],b['z_middle']-h),B(b['x'],b['z_middle']+h)],b['width'],2,.25); line([B(b['x'],b['z_middle']-h),B(b['x'],b['z_middle']+h)],b['width']+1.1,1,.2)
    for h in q.SPKH: obj(1,*B(*h),0,0,1.05,3,1,1,.2)
    c=d.GEO['speaker']; ring=[(c['x']+14.7*math.cos(t*math.pi/24),c['z']+14.7*math.sin(t*math.pi/24)) for t in range(49)]; line([B(*p) for p in ring],1.4,1,.2)      # the gold rings
import art
def noholes(z):                                                         # no hole inside a gold area either
    def f(x0,y0,x1,y1):
        b=box(x0,y0,x1,y1)
        if not z.intersects(b): return
        if z.contains(b) or max(x1-x0,y1-y0)<.5:
            if z.intersects(b): obj(0,x0-X0,y0-Y0,x1-X0,y1-Y0,0,3,0,1,0.)
            return
        xm,ym=(x0+x1)/2,(y0+y1)/2; [f(*c) for c in((x0,y0,xm,ym),(xm,y0,x1,ym),(x0,ym,xm,y1),(xm,ym,x1,y1))]
    f(*z.bounds)
for gold,m in((art.GOLD,1),(art.GOLDB,2)):                               # gold print lies on the GND copper: no wire of that side may cross it
    for g_ in gold.get(bd,[]):
        for z in getattr(g_,'geoms',[g_]):
            if z.geom_type=='Polygon' and z.area>.001:
                for r in[z.exterior,*z.interiors]: line([B(*c) for c in r.simplify(.02).coords],0,m,.2)
                if not z.buffer(-.4).is_empty: noholes(q.sheet(bd,z))
for s_ in ('F','B'):
    for g_ in art.A[bd][s_]['iso']: x0,y0,x1,y1=q.sheet(bd,g_).bounds; rect(x0-X0,y0-Y0,x1-X0,y1-Y0,1 if s_=='F' else 2,.3)
pads=[]; bynet=defaultdict(list); grp=defaultdict(list); units=[]
def shape(a):
    (x,y),w,h,r=L(a['x'],a['y']),a['w'],a['h'],a['a']%180; md=min(w,h)
    if abs(r-90)<.01: w,h=h,w
    if a['shape']==0 or (a['shape']==2 and abs(w-h)<1e-6): return (1,x,y,0,0,w/2)
    if a['shape']==2: k=md/2; return (2,x-(w/2-k),y-(h/2-k),x+(w/2-k),y+(h/2-k),k)
    return (0,x-w/2,y-h/2,x+w/2,y+h/2,0)
def pad(n,mask,sh,cx,cy,md,smd,cl): pads.append((nid[n],mask,*sh,cx,cy,md,smd,cl)); return len(pads)-1
for z,n,l,x0,y0,x1,y1,w in fx.SEG:
    if z==bd: a,b=B(x0,y0),B(x1,y1); grp[n].append(pad(n,1<<l,(2,*a,*b,w/2),(a[0]+b[0])/2,(a[1]+b[1])/2,w,0,1))
for z,n,x,y in fx.VIA:
    if z==bd: a=B(x,y); grp[n].append(pad(n,3,(1,*a,0,0,.25),*a,.5,0,1)); obj(1,*a,0,0,.1,3,0,1,.25)
for p in PA:
    for a in p['pads']:
        x,y=L(a['x'],a['y'])
        if a['t']=='npth': obj(1,x,y,0,0,a['drill'][0]/2,3,1,1,.3); continue
        n=p['pins'].get(a['n']); md=min(a['w'],a['h']); cl=3 if md>=.7 else 2 if md>=.35 else 1 if md>=.24 else 0
        pads.append((nid[n] if n else -1,a['mask'],*shape(a),x,y,md,int(a['t']=='smd'),cl)); i=len(pads)-1
        if not n: continue
        if (p['ref'],a['n']) in fx.DONE: grp[n].append(i); continue
        if n in PLANE:
            if a['mask']==1 and md<3: units.append((nid[n],1,min(cl,2),0,[i],[]))
        else: bynet[n].append(i)
done_only=[]
for n,v in bynet.items():
    g_=grp.get(n,[])
    if len(v)+bool(g_)<2: done_only.append(n); continue
    xs=[pads[i][8] for i in v]; ys=[pads[i][9] for i in v]; units.append((nid[n],0,CL(n),max(xs)-min(xs)+max(ys)-min(ys)+5,v,g_))
with open(f'/tmp/route_{bd}.in','w') as f:
    w=lambda *a:print(*a,file=f)
    w(BW,BH,len(names)); w(len(K)); [w(*(round(v,4) if isinstance(v,float) else v for v in k)) for k in K]
    w(len(pads)); [w(*(round(v,4) if isinstance(v,float) else v for v in p)) for p in pads]
    w(len(units)); [w(n,pl,c,round(pr,2),len(v),*v,len(g),*g) for n,pl,c,pr,v,g in units]
    w(0); w(nid['~'],nid['~']); w(0)
json.dump(dict(names=names,x0=X0,y0=Y0,gnd=nid['GND'+SFX]),open(f'/tmp/route_{bd}.json','w')); print(bd,'%.1f x %.1f'%(BW,BH),'things',len(K),'pads',len(pads),'jobs',len(units),'with one end only',done_only)
