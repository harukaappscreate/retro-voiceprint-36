# Gold and white print of all 48 pieces, as shapes (shapely), in millimetres of the piece itself, y up. Letters: Michroma.
# gold = bare copper that belongs to GND, iso = bare copper of its own (tabs that get soldered), silk = white print. (side F = the side with the parts, B = the other side, given as seen THROUGH the board from the front)
import os, sys, json, math
H=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,H+'/../../plan')
import geom as g
from fontTools.ttLib import TTFont
from fontTools.pens.basePen import BasePen
from shapely.geometry import Polygon, LineString, Point, box, MultiPolygon
from shapely.ops import unary_union
from shapely import affinity
_t=TTFont(H+'/../../plan/fonts/Michroma-Regular.ttf'); _gs=_t.getGlyphSet(); _cm=_t.getBestCmap(); _up=_t['head'].unitsPerEm; _G={}
class _P(BasePen):
    def __init__(s): super().__init__(_gs); s.c=[]
    def _moveTo(s,p): s.c.append([p])
    def _lineTo(s,p): s.c[-1].append(p)
    def _qCurveToOne(s,a,b): p=s.c[-1][-1]; s.c[-1]+=[((1-t)**2*p[0]+2*(1-t)*t*a[0]+t*t*b[0],(1-t)**2*p[1]+2*(1-t)*t*a[1]+t*t*b[1]) for t in(.25,.5,.75,1)]
def glyph(c):
    if c not in _G:
        p=_P(); n=_cm[ord(c)]; _gs[n].draw(p); o=Polygon()
        for r in p.c: o=o.symmetric_difference(Polygon(r).buffer(0)) if len(r)>2 else o
        _G[c]=(o,_gs[n].width)
    return _G[c]
CAP=glyph('H')[0].bounds[3]
def text(x,y,t,mm,anchor='m',sp=0,st=0,rot=0,least=.15):
    """cap height mm, the middle of the capitals at y. Strokes are made at least `least` mm wide"""
    k=mm*1.04/CAP; o=[]; u=0; L=k*0
    for c in t: a,w=glyph(c); o.append(affinity.affine_transform(a,[k,0,0,k,u,0])); u+=w*k+sp
    u-=sp; o=unary_union(o); stroke=.0757*_up*k; gr=max(st,(least-stroke)/2,0); o=o.buffer(gr,4) if gr else o
    o=affinity.translate(o,-u/2 if anchor=='m' else -u if anchor=='r' else 0,-mm*.52)
    if rot: o=affinity.rotate(o,rot,origin=(0,0))
    return affinity.translate(o,x,y)
_s=glyph('I')[0].bounds; STROKE=_s[2]-_s[0]
line=lambda pts,w,cap=1:LineString(pts).buffer(w/2,8,cap_style=cap)
ring=lambda s,w:s.buffer(w/2).difference(s.buffer(-w/2))
rb=g.rbox
class Side(dict):
    def __init__(s): super().__init__(gold=[],iso=[],silk=[])
    def __getattr__(s,k): return lambda *a:s[k].extend(a)
A={}                                                                    # piece -> {'F': Side, 'B': Side}
def piece(n): A[n]=dict(F=Side(),B=Side()); return A[n]['F'],A[n]['B']
SHAPE={k:v['poly'] for k,v in g.PIECES.items()}
# ---- FRONT
f,b=piece('front'); BARS=[g.bar_poly(i) for i in range(36)]
e=box(-76,0,76,101).buffer(-1.0,join_style=1); f.gold(ring(e,.35).difference(box(-7.6,0,7.6,3)))
f.gold(*[g.bar_poly(i,.55).difference(BARS[i]) for i in range(36)])
f.gold(text(-64.4,46.5,'RETRO  VOICEPRINT  36',2.05,'l',st=.05)); f.gold(ring(Point(g.SPK).buffer(14.2,48),.5),ring(Point(g.SPK).buffer(14.85,48),.25))
for t0,t1,w in((40,450,'hello,'),(590,1020,'haruka'),(1070,1410,'apps.'),(1610,1790,'I'),(1820,2000,'am'),(2040,2560,'. . .')): f.silk(text(((t0+t1)/2)/2640*144-72,8.75,w,1.3))
f.silk(box(-72,43.0,72,43.15),*[box(-72+k*100/2640*144-.075,43.0,-72+k*100/2640*144+.075,43.0+(1.1 if k%5==0 else .6)) for k in range(27)])
hp=g.pins(); f.silk(ring(rb(hp[0][0]-1.5,44.0,hp[-1][0]+1.5,47.2,.6),.16),text(hp[0][0]-2.4,45.6,'SCREEN AND LIGHTS',.95,'r'))
f.silk(text(24,95.4,'THE WHOLE COMPUTER',1.15),text(24,93.0,'RUNS IN HERE',1.15),ring(rb(13.8,62.8,34.2,91.2,1.4),.2),text(3.9,85.8,'BIRTH',1.0),text(3.9,83.8,'MEMORY',1.0),text(65.2,59.7,'VOICE',1.0),text(59.9,95.5,'LID',.9),text(-8.0,4.0,'KEYS',.95,'r'))
f.silk(text(-64,4.6,'haruka_apps 2026   rev 0.1',.95,'l'),text(64,4.6,'MIT LICENSE',.95,'r'))
f.silk(text(41.2,93.75,'BOOT',.85),text(46.1,93.75,'GND',.85),text(50.6,93.75,'EN',.85),*[text(41.0+3.5*i,97.25,t,.8) for i,t in enumerate(('TX','RX','5V','3V3'))])
f.silk(*[text(71.2,67.19-2.54*i,t,.8,'r') for i,t in enumerate(('5V','3V3','GND','D+','D-','GND','VOL','BIRTH'))],text(61.3,57.0,'+',1.0),text(67.4,57.0,'-',1.0))
b.silk(ring(Point(g.SPK).buffer(13.9,48),.2)); BT=[]                     # words on the back: (x, y, text, height), written mirrored so that they read right from behind
BT+=[('front',57,93.2,'SPEAKER',1.3),('front',-33,46.6,'<  THE FILM OF THE DISPLAY GOES THIS WAY',1.1),('front',24,56.0,'VOICE BOARD COMES HERE, 2.54 MM BEHIND',.95)]
# ---- KEY, the lid: inside the keyboard, outside the shape of the voice
f,b=piece('lid'); hw=g.LID['hw']; e=box(-hw,0,hw,100).buffer(-1.4,join_style=1); notch=box(-14.6,92.6,14.6,101); bd_=e.difference(notch)
f.gold(ring(bd_,.35).intersection(SHAPE['lid'].buffer(-.4))); f.gold(text(0,15.2,'RETRO VOICEPRINT 36',4.1,sp=.5,st=.08),box(-63,20.4,63,20.75)); f.silk(text(0,8.6,'OPEN THE LID AND IT TELLS YOU ITS NAME',1.35,sp=.25),text(9.0,80,'TO THE BRAIN',.95,'l'),text(-58,91.5,'32 KEYS, 6 WIRES',.95,'l'))
f.silk(*[ring(Point(x,g.LID['top']-y).buffer(2.7,24),.2) for x,y in g.MAGNETS])
up=lambda s:affinity.affine_transform(s,[1,0,0,-1,0,100])                # drawn as seen from outside with the lid closed (upright)
zc=56.0; b.gold(*[up(line([(g.bar_x(i),zc-max(2.6,g.bar_h(i)*1.55)/2+1.3-1e-3),(g.bar_x(i),zc+max(2.6,g.bar_h(i)*1.55)/2-1.3+1e-3)],2.6)) for i in range(36)])
b.gold(*[up(box(-71.5,zc+k*29.5-.18,71.5,zc+k*29.5+.18)) for k in(-1,1)],up(text(0,18.0,'RETRO VOICEPRINT 36',4.4,sp=.6,st=.1)),ring(bd_,.4).intersection(SHAPE['lid'].buffer(-.4)))
b.silk(up(text(0,11.0,'THIS IS THE SHAPE OF ITS VOICE',1.45,sp=.35)),up(text(-69,91.6,'hello from haruka_apps',1.5,'l')),up(text(69,91.6,'8 kHz   2.64 s',1.5,'r')))
# ---- BACK
f,b=piece('back'); C,ZT=g.C,g.ZT; f.gold(ring(box(-76,C+1,76,ZT-C-1).buffer(-1.0,join_style=1),.35)); side=54.0; x0,y0=10.0,22.0; k=side/math.sqrt(48); s8=k*math.sqrt(8)
f.gold(ring(box(x0,y0,x0+side,y0+side),.45)); eight=box(x0,y0,x0+s8,y0+s8).difference(unary_union([text(x0+s8/2,y0+s8/2+1.6,'8 MiB',2.6),text(x0+s8/2,y0+s8/2-3.0,'IS HERE',1.35)])); f.gold(eight)
grid=[box(x0+side*i/8-.075,y0+.6,x0+side*i/8+.075,y0+side-.6) for i in range(1,8)]+[box(x0+.6,y0+side*i/8-.075,x0+side-.6,y0+side*i/8+.075) for i in range(1,8)]; words=[text(x0+side-1.6,y0+side-3.4,'48 MiB',3.0,'r'),text(x0+side-1.6,y0+side-7.0,'THE KERNEL BELIEVES',1.2,'r')]
f.silk(unary_union(grid).difference(box(words[1].bounds[0]-.8,words[1].bounds[1]-.6,x0+side,y0+side)).difference(box(x0,y0,x0+s8,y0+s8).buffer(.3)),*words,text(x0+side/2,y0-3.2,'BOTH SQUARES ARE DRAWN TO THE SAME SCALE',.95))
f.gold(text(-41,84.0,'BORN ONCE.',2.3),text(-41,79.4,'WAKES EVERY TIME.',2.3)); f.silk(text(-41,74.6,'THE FIRST START RUNS THE WHOLE KERNEL. AFTER THAT IT ONLY WAKES UP.',.85))
f.silk(text(-44,26.4,'5 V  USB-C',1.2),text(-20,26.4,'VOLUME',1.2),text(4,26.4,'BIRTH',1.2),text(4,24.2,'HOLD 3 S',.85),text(-22.11,69.6,'TO THE BRAIN',.95),*[text(-31+2.54*i,65.9,t,.8,rot=90) for i,t in enumerate(('5V','3V3','GND','D+','D-','GND','VOL','BIRTH'))])
f.silk(text(-73,14.6,'RETRO VOICEPRINT 36   rev 0.1   haruka_apps 2026   MIT',.95,'l'),text(73,14.6,'NOT AFFILIATED WITH APPLE',.95,'r'))
# ---- VOICE
f,b=piece('voice'); f.silk(text(-66,45.2,'VOICE  rev 0.1   36 BARS, 144 LAMPS',1.0,'l'),*[text(g.bar_x(i),7.4,str(i+1),.9) for i in range(36) if i%5==4 or i==0],text(50.5,42.6,'PIN 1 IS LEFT, AS ON FRONT',.85),text(16.7,60.2,'1',1.0))
# ---- pieces without parts: the drawings of the plan
f,b=piece('top'); e=box(-76,.3,76,g.RY-C-.9); f.gold(ring(e.buffer(-1.0,join_style=1),.35),text(0,8.4,'RETRO VOICEPRINT 36',2.5,sp=.35),*[line([(g.bar_x(i)*.5,33.5-max(1,g.bar_h(i)*.35)/2),(g.bar_x(i)*.5,33.5+max(1,g.bar_h(i)*.35)/2)],.9) for i in range(36)])
SDF=Polygon(g.SD.exterior)
for n,m in(('sideR',1),('sideL',-1)):
    f,b=piece(n); fl=lambda s:affinity.scale(s,m,1,origin=(0,0)); lou=[fl(LineString([(27,34+4.4*q),(43,34+4.4*q)])) for q in range(9)]
    for s in(f,b): s.gold(ring(fl(SDF).buffer(-1.7,join_style=1),.4),ring(Point(m*g.PIV[0],g.PIV[1]).buffer(2.75,24),1.7)) if s is f else s.gold(ring(Point(m*g.PIV[0],g.PIV[1]).buffer(2.75,24),1.7))
    f.gold(*[l.buffer(1.45,10).difference(l.buffer(1.05,10)) for l in lou],text(m*35,81.5,'36',5.4,st=.12))
for n,y0_,y1_ in(('slope1',-C*g.r2+1.2,C*g.r2-1.2),('slope2',-C*g.r2+1.2,C*g.r2-1.2),('bottom',-(g.RY-C-.9),-16.0)): f,b=piece(n); f.gold(ring(box(-76,y0_,76,y1_).buffer(-1.0,join_style=1),.35))
GH=g.GRIP['h']-g.GRIP['bar']/2; pill=LineString([(-26,GH),(26,GH)]).buffer(1.6).difference(text(0,GH,'CARRY ME.  OPEN ME.',1.3,sp=.3,st=.05))
for n in('grip1','grip2','grip3'):
    f,b=piece(n)
    if n!='grip3': f.gold(ring(g.arch.buffer(-1.3,join_style=1),.45),pill)
    if n!='grip1': b.gold(ring(g.arch.buffer(-1.3,join_style=1),.45),affinity.scale(pill,-1,1,origin=(0,0)))
f,b=piece('bezel'); f.gold(SHAPE['bezel'].buffer(-.35))
for n in('earL','earR'): f,b=piece(n); [s.gold(SHAPE[n].buffer(-.35)) for s in(f,b)]
for k in g.keys():
    c=k['ch']; f,b=piece('key'+c); r=rb(-k['w']/2,-k['h']/2,k['w']/2,k['h']/2,1.8); full=r.buffer(-.55); rim=ring(r.buffer(-.75),.35)
    if c=='<': f.gold(full.difference(unary_union([line([(2.6,0),(-2.4,0)],.84),line([(-.6,1.8),(-2.6,0),(-.6,-1.8)],.84)])))
    elif c=='~': f.gold(full.difference(unary_union([line([(2.5,1.9),(2.5,-.6),(-2.2,-.6)],.84),line([(-.5,1.1),(-2.4,-.6),(-.5,-2.3)],.84)])))
    elif c=='HELLO': f.gold(full.difference(text(0,0,'HELLO',4.0,sp=.8,st=.16)))
    elif c=='SPACE': f.gold(rim,*[line([(i*1.5,-h/2),(i*1.5,h/2)],.55) for i in range(-9,10) for h in[[.8,1.8,3.2,2.2,4.2,1.4,2.8,1.0,2.0,3.4][abs(i*7)%10]]])
    elif c in',.': f.gold(rim,Point(0,-1.0).buffer(.75,16),*([line([(.2,-1.1),(-.6,-2.8)],.6)] if c==',' else []))
    else: f.gold(rim,text(0,0,c,4.1,st=.13))
# ---- tabs: gold on both sides where they come out of the sides, for the solder
def tabs(n,rects):
    for r in rects:
        for s in A[n].values(): s['iso'].append(r)
for y,z,an,w,n in g.SLOTS: pass
for n,pl in(('front',[(20,12),(52,12),(84,12)]),('top',[(10,8),(36,8)]),('slope1',[(0,6)]),('back',[(26,12),(78,12)]),('slope2',[(0,6)]),('bottom',[(-22,8),(-38,8)])): tabs(n,[box(s*77.45-.8,c-w/2+.35,s*77.45+.8,c+w/2-.35) for c,w in pl for s in(-1,1)])
tabs('grip2',[box(x-g.GRIP['tab']/2+.35,-g.T-g.TAB+.35,x+g.GRIP['tab']/2-.35,-.2) for x,_ in g.gs])
GOLD={n:v['F']['gold'] for n,v in A.items()}; GOLDB={n:v['B']['gold'] for n,v in A.items()}
def show(n,sd,Z=12,out=None):
    import cairocffi as cairo
    S=SHAPE[n]; X0,Y0,X1,Y1=S.bounds; s=cairo.ImageSurface(cairo.FORMAT_RGB24,int((X1-X0)*Z+20),int((Y1-Y0)*Z+20)); c=cairo.Context(s); c.set_source_rgb(.8,.78,.75); c.paint(); m=lambda x,y:(((x-X0) if sd=='F' else (X1-x))*Z+10,(Y1-y)*Z+10)
    def fill(gm,col):
        for q in getattr(gm,'geoms',[gm]):
            if q.geom_type!='Polygon': continue
            for r in[q.exterior,*q.interiors]:
                for j,p in enumerate(r.coords): (c.line_to if j else c.move_to)(*m(*p))
                c.close_path()
            c.set_fill_rule(cairo.FILL_RULE_EVEN_ODD); c.set_source_rgb(*col); c.fill()
    fill(S,(.24,.15,.38)); [fill(q,(.9,.72,.41)) for k in('gold','iso') for q in A[n][sd][k]]; [fill(q,(.93,.92,.89)) for q in A[n][sd]['silk']]; s.write_to_png(out or f'/tmp/art_{n}_{sd}.png')
if __name__=='__main__':
    print('stroke of the capital I at height 1:',round(STROKE/CAP*1.04,3)); 
    for n in(sys.argv[1:] or ['front','lid','back','voice']): show(n,'F'); show(n,'B')
