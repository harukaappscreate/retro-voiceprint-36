"""RETRO VOICEPRINT 36: one source of truth for the shape (mm).
Body axes: x right, y back, z up, before the whole body leans back by LEAN degrees.
Every board: 2D outline + origin o, local x-axis a, local y-axis b; the parts side is the side of a x b, the board fills local z -T..0."""
import json, math, os
import numpy as np
from shapely.geometry import Polygon, Point, LineString, box
from shapely.ops import unary_union
from shapely import affinity
HERE=os.path.dirname(os.path.abspath(__file__))
T=1.6; IN=76.2; GAP=.1; OUT=IN+T; TAB=.8; L=IN-GAP; SLOT=1.9
LEAN=8.0
X=(1,0,0); Y=(0,1,0); Z=(0,0,1)
neg=lambda v:tuple(-c for c in v)
BARS=json.load(open(os.path.join(HERE,'..','data','bars.json')))['bars']
BAR_P=4.0; BAR_W=2.4; BAR_ZC=26.5
def bar_x(i): return -70.0+BAR_P*i
def bar_h(i): return BAR_P*BARS[i]-.8
def bar_poly(i,grow=0): 
    h=bar_h(i)/2-BAR_W/2; return LineString([(bar_x(i),BAR_ZC-h),(bar_x(i),BAR_ZC+h)]).buffer(BAR_W/2+grow,12)
def lamps(): return [(i,j,bar_x(i),BAR_ZC+(j-(BARS[i]-1)/2)*BAR_P) for i in range(36) for j in range(BARS[i])]
PIECES={}; SLOTS=[]
def rbox(x0,y0,x1,y1,r): return box(x0+r,y0+r,x1-r,y1-r).buffer(r,12)
def piece(name,poly,o,a,b,**k): PIECES[name]=dict(poly=poly,o=tuple(map(float,o)),a=a,b=b,**k)
def tabs(poly,places):
    p=[poly]
    for c,w in places: p+=[box(-OUT-TAB,c-w/2,-IN+1,c+w/2),box(IN-1,c-w/2,OUT+TAB,c+w/2)]
    return unary_union(p)
def across(name,o,b,lo,hi,places,a=X,cut=None):
    """a board that runs from side to side"""
    p=tabs(box(-L,lo,L,hi),places)
    if cut is not None: p=p.difference(cut)
    piece(name,p,o,a,b)
    n=np.cross(a,b); B=np.array(b,float)
    for c,w in places:
        m=np.array(o,float)+B*c-n*T/2; SLOTS.append((m[1],m[2],math.atan2(b[2],b[1]),w,name))
# ---- the front: the board with the brain
FY=13.1; HT=101.0
LCD=dict(x0=-67.0,z0=49.5,w=69.2,h=50.0,t=3.39,tail=30.0); LCD['ax']=LCD['x0']+3.05; LCD['az']=LCD['z0']+3.4
WIN=rbox(LCD['ax']-.3,LCD['az']-.3,LCD['ax']+57.6+.3,LCD['az']+43.2+.3,3.0)
SPK=(57.0,76.5); SPK_R=14.0
def grille():
    out=[Point(SPK).buffer(.7,8)]
    for r,n in((3.0,6),(6.0,12),(9.0,18),(11.8,24)):
        out+=[Point(SPK[0]+r*math.cos(2*math.pi*k/n+.13*r),SPK[1]+r*math.sin(2*math.pi*k/n+.13*r)).buffer(.7,8) for k in range(n)]
    return out
POST=[(-71.8,95.5),(71.8,95.5)]
MAGNETS=POST+[(64.0,95.5)]          # on the lid: two against the posts, one in front of the lid sensor
M3=1.6
VOICE_BOLT=[(-72.0,9.0),(72.0,9.0),(-72.0,45.0),(72.0,45.0)]
across('front',(0,FY,0),Z,0,HT,[(20,12),(52,12),(84,12)],cut=unary_union([WIN]+grille()+[Point(p).buffer(M3) for p in POST+VOICE_BOLT]))
FT=dict(o=(0,FY,0),a=X,b=Z)
# frame round the screen, glued on the front
bz=rbox(LCD['ax']-4.6,LCD['az']-3.6,LCD['ax']+57.6+4.6,LCD['az']+43.2+3.6,6.5).difference(WIN.buffer(.4))
piece('bezel',bz,(0,FY-T,0),X,Z,glued=True)
# ---- the voice board: lamps, their driver, the connector of the display
VG=2.54; VY=FY+T+VG
CONN=(30.0,LCD['z0']+25.0)          # middle of the display connector on the voice board; the film is 30 mm long
vp=unary_union([rbox(-75,4.5,75,47.8,1),box(CONN[0]-15,47,CONN[0]+8,LCD['z0']+42)])
vp=vp.buffer(-1,join_style=1).buffer(1).difference(unary_union([Point(p).buffer(M3) for p in VOICE_BOLT]))
piece('voice',vp,(0,VY,0),X,Z)
HEAD=(34.0,45.6,14)                 # first pin x, z, pins, 2.54 apart
def pins(): return [(HEAD[0]+2.54*k,HEAD[1]) for k in range(HEAD[2])]
# ---- top, back, bottom and the two slanted boards
ZT=102.8; RY=53.6; C=10.0
GRIP=dict(y=25.0,w=106.0,h=27.0,leg=13.0,bar=11.5,tab=11.0)
gs=[(s*(GRIP['w']/2-GRIP['leg']/2),GRIP['y']) for s in(-1,1)]
def slot2(x,y,w,ang=0): d=(w+1.3-SLOT)/2; return affinity.rotate(LineString([(x-d,y),(x+d,y)]).buffer(SLOT/2,12),ang,origin=(x,y))
across('top',(0,0,ZT),Y,.3,RY-C-.9,[(10,8),(36,8)],cut=unary_union([slot2(x,y,GRIP['tab']) for x,y in gs]))
r2=math.sqrt(.5)
across('slope1',(0,RY-C/2,ZT-C/2),(0,r2,-r2),-C*r2+1.2,C*r2-1.2,[(0,6)])
across('back',(0,RY,0),Z,C+1.0,ZT-C-1.0,[(26,12),(78,12)],a=neg(X))
across('slope2',(0,RY-C/2,C/2),(0,-r2,-r2),-C*r2+1.2,C*r2-1.2,[(0,6)])
across('bottom',(0,0,0),neg(Y),-(RY-C-.9),-16.0,[(-22,8),(-38,8)])
BK=dict(o=(0,RY,0),a=neg(X),b=Z)
# ---- grip: three boards glued to one bar
W2=GRIP['w']/2
arch=unary_union([box(-W2,0,W2,GRIP['h'])]).difference(box(-W2,GRIP['h']-9,-W2+9,GRIP['h']+1)).difference(box(W2-9,GRIP['h']-9,W2,GRIP['h']+1))
arch=unary_union([arch,Point(-W2+9,GRIP['h']-9).buffer(9,24),Point(W2-9,GRIP['h']-9).buffer(9,24)])
hole=rbox(-W2+GRIP['leg'],-3,W2-GRIP['leg'],GRIP['h']-GRIP['bar'],5).union(box(-W2+GRIP['leg'],-3,W2-GRIP['leg'],1))
arch=arch.difference(hole)
ft=unary_union([arch]+[box(x-GRIP['tab']/2,-T-TAB,x+GRIP['tab']/2,1) for x,_ in gs])
for k,p in((1,arch),(2,ft),(3,arch)): piece(f'grip{k}',p,(0,GRIP['y']-T/2+(k-2)*T,ZT),X,Z,glued=k!=2)
# ---- the lid: keyboard. v=0 is the edge near the person when it is open
LID=dict(top=100.6,len=100.0,hw=75.3); PIV=(5.6,5.6); PV=LID['top']-PIV[1]; PH=PIV[0]-T
PITCH=12.4; KEYW=10.8
ROWS=['QWERTYUIOP','ASDFGHJKL<','ZXCVBNM,.~']; ROWV=[67.4,55.0,42.6]; LASTV=30.2
def keys():
    k=[dict(ch=c,u=(i-4.5)*PITCH,v=ROWV[r],w=KEYW,h=KEYW,sw=[((i-4.5)*PITCH,ROWV[r])]) for r,row in enumerate(ROWS) for i,c in enumerate(row)]
    k.append(dict(ch='HELLO',u=-3.0*PITCH,v=LASTV,w=3*PITCH+KEYW,h=KEYW,sw=[(-4.0*PITCH,LASTV),(-2.0*PITCH,LASTV)]))
    k.append(dict(ch='SPACE',u=2.0*PITCH,v=LASTV,w=5*PITCH+KEYW,h=KEYW,sw=[(.6*PITCH,LASTV),(3.4*PITCH,LASTV)]))
    return k
EAR_X=70.7
lid=rbox(-LID['hw'],0,LID['hw'],LID['len'],2.0)
lid=lid.difference(unary_union([box(-13,LID['len']-5.5,13,LID['len']+1)]+[affinity.rotate(LineString([(s*(EAR_X+T/2),PV-5.2),(s*(EAR_X+T/2),PV-1.2)]).buffer(SLOT/2,12),0) for s in(-1,1)]))
def lid_frame(deg):
    """0 = closed. The lid turns forward about the two screws."""
    t=math.radians(deg); 
    def rot(y,z): y-=PIV[0]; z-=PIV[1]; return (PIV[0]+y*math.cos(t)-z*math.sin(t), PIV[1]+y*math.sin(t)+z*math.cos(t))
    o=rot(T,LID['top']); d=rot(T,LID['top']-1); return dict(o=(0,o[0],o[1]),a=X,b=(0,d[0]-o[0],d[1]-o[1]))
piece('lid',lid,(0,T,LID['top']),X,neg(Z),lid=True)
# ears: they stand on the lid and hold it on the two screws. local x = v on the lid, local y = height over it
SWH=5.0; KH=SWH+.1
ear=unary_union([box(PV-8.5,0,PV+3.6,3.0),Point(PV,PH).buffer(4.6,24),Polygon([(PV-8.5,0),(PV-8.5,2.5),(PV-3.0,PH+3.4),(PV,PH+4.6),(PV+3.6,2)]) ,box(PV-4.6-.9,-T-TAB,PV-.9,1)])
ear=ear.buffer(-.8).buffer(.8).intersection(box(0,.02,200,40)).union(box(PV-5.5,-T-TAB,PV-.9,1)).difference(Point(PV,PH).buffer(M3,16))
for s in(-1,1): piece('earL' if s<0 else 'earR',ear,(s*(EAR_X+T/2)+T/2,T,LID['top']),neg(Z),Y,lid=True)   # a x b = -Z x Y = +X
for k in keys():
    r=1.8; piece('key'+k['ch'],rbox(-k['w']/2,-k['h']/2,k['w']/2,k['h']/2,r),(k['u'],T+KH+T,LID['top']-k['v']),X,neg(Z),lid=True,glued=True)
# ---- sides
def desk_z(y): return -2.0-(56.0-y)*math.tan(math.radians(LEAN))
def side():
    p=Polygon([(-1.2,desk_z(-1.2)),(9,desk_z(9)),(14.5,-2.0),(40,-2.0),(45,desk_z(45)),(56,desk_z(56)),(56,ZT-C+2.2),(RY-C+1.8,105),(-1.2,105)])
    p=p.buffer(-1.6,join_style=1).buffer(1.6).buffer(1.2).buffer(-1.2)
    cut=[Point(PIV).buffer(M3,16)]
    for y,z,an,w,_ in SLOTS:
        d=(w+1.3-SLOT)/2; cut.append(LineString([(y-d*math.cos(an),z-d*math.sin(an)),(y+d*math.cos(an),z+d*math.sin(an))]).buffer(SLOT/2,12))
    # louvres: nine slits
    for k in range(9): cut.append(LineString([(27,34+4.4*k),(43,34+4.4*k)]).buffer(.9,10))
    return p.difference(unary_union(cut))
SD=side()
piece('sideR',SD,(OUT,0,0),Y,Z); piece('sideL',affinity.scale(SD,-1,1,origin=(0,0)),(-OUT,0,0),neg(Y),Z)
# ---- parts, as boxes on a board: name, board, u, v, du, dv, height
PARTS=[]
def part(n,bd,u,v,du,dv,h,kind='ic'): PARTS.append(dict(name=n,board=bd,u=u,v=v,du=du,dv=dv,h=h,kind=kind))
KIND={'U1':'module','J1':'conn','J2':'conn','J3':'conn','J4':'usb','RV1':'pot','SW35':'tact'}
for p in json.load(open(os.path.join(HERE,'..','data','placed.json'))):                                     # read back from the finished board (hardware/tools/placed.py)
    r=p['ref']
    if 'body' not in p or r[0]=='D' and r!='D145': continue
    x0,y0,x1,y1=p['body']; sw=r[:2]=='SW' and r!='SW35'; part(r,p['board'],(x0+x1)/2,(y0+y1)/2,x1-x0,y1-y0,3.4 if sw else p['height'],'sw' if sw else KIND.get(r,'pas' if r[0] in 'CRF' else 'ic'))
def frame(o,a,b):
    a=np.array(a,float); b=np.array(b,float); n=np.cross(a,b); M=np.eye(4); M[:3,0]=a; M[:3,1]=b; M[:3,2]=n; M[:3,3]=o; return M
def lid_matrix(deg):
    """moves everything that was placed for the closed lid"""
    t=math.radians(deg); c,s=math.cos(t),math.sin(t); M=np.eye(4); M[1,1]=c; M[1,2]=-s; M[2,1]=s; M[2,2]=c
    M[1,3]=PIV[0]-c*PIV[0]+s*PIV[1]; M[2,3]=PIV[1]-s*PIV[0]-c*PIV[1]; return M
def lean_matrix():
    """stand on the desk: rotate about x so that the line through the feet is flat, desk = 0"""
    t=-math.radians(LEAN); c,s=math.cos(t),math.sin(t); M=np.eye(4); M[1,1]=c; M[1,2]=-s; M[2,1]=s; M[2,2]=c
    p=M@np.array([0,56,desk_z(56),1]); M[2,3]=-p[2]; return M
def matrix(name,deg):
    p=PIECES[name]; M=frame(p['o'],p['a'],p['b'])
    if p.get('lid'): M=lid_matrix(deg)@M
    return lean_matrix()@M
def open_angle():
    lo,hi=80,130
    def low(d):
        M=matrix('lid',d); pts=[M@np.array([0,v,z,1]) for v in(0,LID['len']) for z in(0,-T)]; return min(p[2] for p in pts)
    for _ in range(50):
        m=(lo+hi)/2
        if low(m)>.0: lo=m
        else: hi=m
    return lo
OPEN=open_angle()
if __name__=='__main__':
    print('pieces',len(PIECES),'lamps',len(lamps()),'open angle',round(OPEN,2))
    M=matrix('lid',OPEN); b=M[:3,1]; print('keyboard slope',round(math.degrees(math.asin(b[2])),2),'deg; near edge y',round((M@np.array([0,0,0,1]))[1],1))
    A=0
    for n,p in PIECES.items():
        q=p['poly']; assert q.geom_type=='Polygon',(n,q.geom_type); A+=q.area; bb=q.bounds
        if not n.startswith('key'): print(n,round(bb[2]-bb[0],1),'x',round(bb[3]-bb[1],1),round(q.area))
    print('area',round(A),'mm2, boards weigh',round(A*T*1.85e-3),'g')
    pts=[matrix(n,OPEN)@np.array([x,y,z,1]) for n,p in PIECES.items() for x,y in p['poly'].exterior.coords for z in(0,-T)]; pts=np.array(pts); print('open size',np.round(pts.max(0)-pts.min(0),1)[:3])
    pts=[matrix(n,0)@np.array([x,y,z,1]) for n,p in PIECES.items() for x,y in p['poly'].exterior.coords for z in(0,-T)]; pts=np.array(pts); print('closed size',np.round(pts.max(0)-pts.min(0),1)[:3])
