# Builds the two KiCad 7 boards.  Sheet A: 170.4 x 388 mm, the four boards with parts.  Sheet B: 229.6 x 308.4 mm, the 44 pieces of the case, no parts.  Both: 2 layers, 1.6 mm.
import sys, json, math, pcbnew, ezdxf
from pcbnew import VECTOR2I
import design as d, place as q, fixed as fx, art
from shapely.geometry import Polygon, box, Point, LineString
from shapely.ops import unary_union
from shapely import affinity
g=art.g; OUT='../'; NAME=d.NAME; rec=json.load(open(OUT+'symbol_records.json')); MM=lambda v:pcbnew.FromMM(float(v)); OX,OY=30.0,40.0
F,B=pcbnew.F_Cu,pcbnew.B_Cu; FS,BS,FM,BM=pcbnew.F_SilkS,pcbnew.B_SilkS,pcbnew.F_Mask,pcbnew.B_Mask; E=pcbnew.Edge_Cuts; LIB=OUT+'lib/'+d.L+'.pretty'
def V(x,y): return VECTOR2I(MM(round(float(OX+x),4)),MM(round(float(OY+y),4)))
polys=lambda s:[a for a in getattr(s,'geoms',[s]) if a.geom_type=='Polygon' and not a.is_empty]
class Sheet:
    def __init__(s,letter):
        s.k=letter; P=json.load(open(d.D+f'panel_{letter}.json')); s.w,s.h=P['size']; s.off={n:(v['dx'],v['dy']) for n,v in P['pieces'].items()}; s.bites=P['bite_holes']; assert all(v['rot'] in(0,90,180,270) for v in P['pieces'].values()); s.rot={n:v['rot'] for n,v in P['pieces'].items()}
        b=s.b=pcbnew.BOARD(); b.SetCopperLayerCount(2); ds=b.GetDesignSettings(); ds.SetBoardThickness(MM(1.6)); ds.SetAuxOrigin(V(0,s.h)); ds.SetGridOrigin(V(0,s.h)); ds.m_TrackMinWidth=MM(.15); ds.m_ViasMinSize=MM(.5); ds.m_MinThroughDrill=MM(.2); ds.m_MinClearance=MM(.15); ds.m_CopperEdgeClearance=MM(.25); ds.m_HoleToHoleMin=MM(.25); ds.m_SilkClearance=0; ds.m_NetSettings.m_DefaultNetClass.SetClearance(MM(.15)); ds.m_HoleClearance=MM(.2); ds.m_MinResolvedSpokes=1; s.nets={}
    def net(s,n):
        if n not in s.nets: i=pcbnew.NETINFO_ITEM(s.b,n); s.b.Add(i); s.nets[n]=i
        return s.nets[n]
    def at(s,n):                                                          # piece -> sheet, y down
        dx,dy=s.off[n]; r=s.rot[n]; c,u={0:(1,0),90:(0,1),180:(-1,0),270:(0,-1)}[r]; return lambda x,y:(dx+c*x-u*y,s.h-dy-u*x-c*y)
    def fpt(s,name,pos,rot=0,ref='',art_=False,net=None):
        f=pcbnew.FootprintLoad(LIB,name); f.SetFPID(pcbnew.LIB_ID(d.L,name)); f.SetReference(ref); s.b.Add(f); f.SetPosition(V(*pos))
        if rot: f.SetOrientationDegrees(rot)
        f.Reference().SetVisible(False); f.Value().SetVisible(False)
        if art_: f.SetAttributes(f.GetAttributes()|pcbnew.FP_BOARD_ONLY|pcbnew.FP_EXCLUDE_FROM_BOM|pcbnew.FP_EXCLUDE_FROM_POS_FILES)
        if net: [(a.SetNet(s.net(net)),a.SetZoneConnection(pcbnew.ZONE_CONNECTION_FULL)) for a in f.Pads()]
        return f
    def shp(s,layer,w,kind): z=pcbnew.PCB_SHAPE(s.b); z.SetLayer(layer); z.SetWidth(MM(w)); z.SetShape(kind); return z
    def ring(s,pts,layer=E,w=.1):
        p=[]
        for c in (V(*a) for a in pts):
            if not p or math.hypot(c.x-p[-1].x,c.y-p[-1].y)>=MM(.012): p.append(c)
        while math.hypot(p[0].x-p[-1].x,p[0].y-p[-1].y)<MM(.012): p.pop()
        for a,c in zip(p,p[1:]+p[:1]): z=s.shp(layer,w,pcbnew.SHAPE_T_SEGMENT); z.SetStart(a); z.SetEnd(c); s.b.Add(z)
    def geo(s,shape,layer,tr,least=.004):
        n=0; shape=shape.simplify(.003)
        for a in polys(shape):
            if a.area<least: continue
            ps=pcbnew.SHAPE_POLY_SET(); ps.NewOutline(); P=lambda x,y:V(*tr(x,y)); [ps.Append(P(x,y)) for x,y in list(a.exterior.coords)[:-1]]
            for h in a.interiors: hi=ps.NewHole(0); [ps.Append(P(x,y).x,P(x,y).y,0,hi) for x,y in list(h.coords)[:-1]]
            ps.Fracture(pcbnew.SHAPE_POLY_SET.PM_FAST)
            for i in range(ps.OutlineCount()): one=pcbnew.SHAPE_POLY_SET(); one.AddOutline(ps.Outline(i)); z=s.shp(layer,0,pcbnew.SHAPE_T_POLY); z.SetFilled(True); z.SetPolyShape(one); s.b.Add(z); n+=1
        return n
    def cuts(s,drilled):                                                  # the outline: every closed line of panel_*.dxf, except the holes that are drilled
        n=m=0
        for e in ezdxf.readfile(d.D+f'panel_{s.k}.dxf').modelspace():
            if e.dxf.layer not in('EDGE','INSIDE'): continue
            pts=[(x,y) for x,y,*_ in e.get_points()]; a=Polygon(pts); c=a.centroid
            if e.dxf.layer=='INSIDE' and any(math.hypot(c.x-x,c.y-y)<.05 for x,y in drilled): m+=1; continue
            s.ring([(x,s.h-y) for x,y in list(a.simplify(.003).exterior.coords)[:-1]]); n+=1
        assert m==len(drilled),(m,len(drilled)); print('sheet',s.k,'cut lines',n,'drilled',m)
    def frame(s,words):
        s.fpt('Bites_'+s.k,(0,0),ref='BITES',art_=True)
        for i,(x,y) in enumerate(((2.5,2.5),(s.w-2.5,2.5),(2.5,s.h-2.5))): s.fpt('Fiducial_1mm_Mask2mm',(x,y),ref=f'FID{i+1}',art_=True)
        for i,(x,y) in enumerate(((10,2.5),(s.w-10,2.5),(10,s.h-2.5),(s.w-10,s.h-2.5))): s.fpt('Tooling_3mm',(x,y),ref=f'TOOL{i+1}',art_=True)
        for x,y,t,h in words: s.geo(art.text(0,0,t,h),FS,lambda a,c:(x+a,s.h-y-c))
        t=pcbnew.PCB_TEXT(s.b); t.SetText('WayWayWay'); t.SetLayer(FS); t.SetTextSize(VECTOR2I(MM(1.4),MM(1.4))); t.SetTextThickness(MM(.2)); t.SetPosition(V(s.w-28,2.5)); s.b.Add(t)
    def zone(s,layer,n,shape,tr,clr=.2,th=.2):
        for a in polys(shape):
            z=pcbnew.ZONE(s.b); z.SetLayer(layer); z.SetNet(s.net(n)); o=z.Outline(); o.NewOutline()
            for x,y in list(a.exterior.coords)[:-1]: c=V(*tr(x,y)); o.Append(c.x,c.y)
            for h in a.interiors:
                hi=o.NewHole(0)
                for x,y in list(h.coords)[:-1]: c=V(*tr(x,y)); o.Append(c.x,c.y,0,hi)
            z.SetLocalClearance(MM(clr)); z.SetMinThickness(MM(th)); z.SetThermalReliefGap(MM(.2)); z.SetThermalReliefSpokeWidth(MM(.4)); z.SetPadConnection(pcbnew.ZONE_CONNECTION_THERMAL); z.SetIslandRemovalMode(pcbnew.ISLAND_REMOVAL_MODE_ALWAYS); s.b.Add(z)
    def save(s,name): s.b.Save(OUT+name+'.kicad_pcb'); print('saved',name)
def trim(p,sd,no):                                                      # print: not on gold, pads, holes; not nearer than 0.3 mm to the edge
    A=art.A[p][sd]; bad=unary_union([x.buffer(.13) for x in A['gold']+A['iso']]+no); return unary_union(A['silk']).difference(bad).intersection(art.SHAPE[p].buffer(-.3)).buffer(-.03).buffer(.03)
# ==================================================================== sheet A
S=Sheet('A'); b=S.b
for p in d.PARTS:
    f=S.fpt(p['fp'].split(':')[1],p['s'],p['rot'],p['ref']); f.SetValue(p['value']); r=rec[p['ref']]; f.SetPath(pcbnew.KIID_PATH('/'+r['sheet']+'/'+r['sym'])); f.SetProperty('Sheetname',r['sheetname']); f.SetProperty('Sheetfile',r['sheetfile'])
    if p['mpn']: f.SetProperty('MPN',p['mpn'])
    if p['nobom']: f.SetAttributes(f.GetAttributes()|pcbnew.FP_EXCLUDE_FROM_BOM|pcbnew.FP_EXCLUDE_FROM_POS_FILES)
    for a in f.Pads():
        n=p['pins'].get(a.GetNumber())
        if n: a.SetNet(S.net(n))
        if n and n.startswith('GND') and min(a.GetSize().x,a.GetSize().y)>MM(1.2) and a.GetAttribute()==pcbnew.PAD_ATTRIB_SMD: a.SetZoneConnection(pcbnew.ZONE_CONNECTION_FULL)
dr=[]; k=0
for bd,L in q.BOLT.items():
    for x,y in L: k+=1; S.fpt('Bolt_M3' if bd=='front' else 'Bolt_M3_small',q.S(bd,x,y),ref=f'BOLT{k}',art_=True,net='GND'+d.SUF[bd]); dr.append((S.off[bd][0]+x,S.off[bd][1]+y))
for i,(x,y) in enumerate(q.SPKH): S.fpt('Speaker_hole',q.S('front',x,y),ref=f'SOUND{i+1}',art_=True,net='GND'); dr.append((S.off['front'][0]+x,S.off['front'][1]+y))
EAR=[(sg*(g.EAR_X+g.T/2),g.PV-3.2) for sg in(-1,1)]                       # where the ears stand in the lid
for i,(x,y) in enumerate(EAR): S.fpt('Slot_4.6',q.S('lid',x,y),90,ref=f'SLOT{i+1}',art_=True); dr.append((S.off['lid'][0]+x,S.off['lid'][1]+y))
S.cuts(dr); S.frame([(85.2,2.5,'RETRO VOICEPRINT 36   SHEET A: FOUR BOARDS WITH PARTS   2 LAYERS, 1.6 MM, PURPLE, ENIG',.9),(85.2,385.5,'BREAK OFF: FRONT / VOICE / KEYS / BACK. FILE THE EDGES',.9)])
# ---- wires
LY={0:F,1:B}; cnt=0; vias=[]
def track(n,l,a,c,w):
    global cnt
    if math.dist(a,c)<.004: return
    t=pcbnew.PCB_TRACK(b); t.SetStart(V(*a)); t.SetEnd(V(*c)); t.SetWidth(MM(w)); t.SetLayer(LY[l]); t.SetNet(S.net(n)); b.Add(t); cnt+=1
for bd in q.OFF:
    J=json.load(open(f'routes/{bd}.json')); names=J['names']; X0,Y0=J['x0'],J['y0']
    for l in open(f'routes/{bd}.txt'):
        a=l.split(); n=names[int(a[1])]
        if a[0]=='S': x0,y0,x1,y1,w=map(float,a[2:7]); track(n,int(a[7]),(X0+x0,Y0+y0),(X0+x1,Y0+y1),w)
        else: vias.append((X0+float(a[2]),Y0+float(a[3]),n))
for bd,n,l,x0,y0,x1,y1,w in fx.SEG: track(n,l,q.S(bd,x0,y0),q.S(bd,x1,y1),w)
vias+=[(*q.S(bd,x,y),n) for bd,n,x,y in fx.VIA]; seen=set()
for x,y,n in vias:
    if any(m==n and math.hypot(a-x,c-y)<.3 for a,c,m in seen): continue
    seen.add((x,y,n)); v=pcbnew.PCB_VIA(b); v.SetPosition(V(x,y)); v.SetDrill(MM(.2)); v.SetWidth(MM(.5)); v.SetNet(S.net(n)); b.Add(v)
print('tracks',cnt,'holes for wires',len(seen))
# ---- copper areas: GND on both sides of every board. None in the 36 windows, none under the tabs
for bd in q.OFF:
    s0=art.SHAPE[bd]; tab=unary_union([x.buffer(.35) for x in art.A[bd]['F']['iso']]+[Point(0,-50).buffer(.1)]); tr=S.at(bd); base=s0.buffer(-.35,join_style=2).difference(tab)
    fr,bk=base,base
    if bd=='front': W_=unary_union(art.BARS); fr=base.difference(W_); bk=base.difference(unary_union([w.buffer(.25) for w in art.BARS]))
    S.zone(F,'GND'+d.SUF[bd],fr,tr); S.zone(B,'GND'+d.SUF[bd],bk,tr)
# ---- gold and print
back2=lambda bd,x,y,t,h:affinity.scale(art.text(x,y,t,h),-1,1,origin=(x,y))
for bd,x,y,t,h in art.BT: art.A[bd]['B']['silk'].append(back2(bd,x,y,t,h))
def dots(bd):                                                            # pin 1 and the cathode of the diodes
    o=[]
    for p in d.PARTS:
        if p['board']!=bd: continue
        k={a['n']:a for a in p['pads'] if a['n']}
        if p['kind']=='D' and '1' in k and '2' in k:
            x0,y0=q.at(p['ref'],'1'); x1,y1=q.at(p['ref'],'2'); L=math.hypot(x0-x1,y0-y1); ux,uy=(x0-x1)/L,(y0-y1)/L; e=.72 if p['ref']!='D145' else 1.35; w=.42 if p['ref']!='D145' else .9; c=(x0+ux*e,y0+uy*e); o.append(LineString([(c[0]-uy*w,c[1]+ux*w),(c[0]+uy*w,c[1]-ux*w)]).buffer(.09))
        if p['kind']=='U' and p['ref']!='U1':
            a=k['1']; x,y=q.at(p['ref'],'1'); cx,cy=p['pos']; w,h=(a['w'],a['h']) if a['a']%180==0 else (a['h'],a['w']); sx=-1 if x<cx else 1; sy=-1 if y<cy else 1; o.append(Point(x+(sx*(w/2+.45) if w>=h else 0)+0,y+(sy*(h/2+.45) if h>w else 0)).buffer(.2))
        if p['ref'] in('J1','J3','J2'): x,y=q.at(p['ref'],'1'); o.append(Point(x+{'J1':-.95,'J3':.95,'J2':1.6}[p['ref']],y).buffer(.22))
    return o
for bd in q.OFF:
    tr=S.at(bd); L=[p for p in d.PARTS if p['board']==bd]; PADS=unary_union([q.home(bd,a['poly']) for p in L for a in p['pads']]); TH=[q.home(bd,a['poly']) for p in L for a in p['pads'] if a['mask']==3]; HL=[Point(h).buffer(3.1) for h in q.BOLT.get(bd,[])]+([Point(h).buffer(1.05) for h in q.SPKH] if bd=='front' else [])+([LineString([(x,y-2),(x,y+2)]).buffer(1.85) for x,y in EAR] if bd=='lid' else [])
    art.A[bd]['F']['silk']+=dots(bd); no=[x.buffer(.13) for x in HL+TH]
    for sd,cu,ma,si in(('F',F,FM,FS),('B',B,BM,BS)):
        A=art.A[bd][sd]; gold=unary_union(A['gold']) if A['gold'] else Polygon(); keep=unary_union([PADS.buffer(.25)] if sd=='F' else TH or [Polygon()]); gold=gold.difference(keep) 
        n=[S.geo(gold,ma,tr)]; n.append(sum(S.geo(x,cu,tr)+S.geo(x.buffer(.05),ma,tr) for x in A['iso']))
        wires=unary_union([LineString(pts).buffer(w/2+.05,8,cap_style=1) for z,pts,w in fx.GOLD if z==bd]) if sd=='F' and any(z==bd for z,*_ in fx.GOLD) else Polygon(); bare=wires.difference(unary_union([PADS.buffer(.6)]+[Point(x,y).buffer(.45) for z,_,x,y in fx.VIA if z==bd])) if not wires.is_empty else wires; n.append(S.geo(bare,ma,tr))
        if bd=='front': n.append(S.geo(unary_union(art.BARS),ma,tr))                  # the windows: no paint on either side
        w=[bare.buffer(.13)]+([x.buffer(.2) for x in art.BARS] if bd=='front' else []); n.append(S.geo(trim(bd,sd,no+w+([PADS.buffer(.13)] if sd=='F' else [])),si,tr)); print(bd,sd,'gold, tabs, wires, windows, print:',n)
S.save(NAME)
# ==================================================================== sheet B
S=Sheet('B'); dr=[]; k=0; HO={n:[] for n in S.off}                       # HO: what the copper must leave free
def slot(n,x,y,w,deg):
    global k; k+=1; t=S.at(n)(x,y); S.fpt(f'Slot_{w}',t,deg+S.rot[n],ref=f'SLOT{k}',art_=True); dr.append((t[0],S.h-t[1])); l=(w+3.0-3.6)/2; a=math.radians(deg); HO[n].append(LineString([(x-l*math.cos(a),y-l*math.sin(a)),(x+l*math.cos(a),y+l*math.sin(a))]).buffer(1.8))
def hole(n,x,y): global k; k+=1; t=S.at(n)(x,y); S.fpt('Hole_M3',t,ref=f'HOLE{k}',art_=True); dr.append((t[0],S.h-t[1])); HO[n].append(Point(x,y).buffer(1.6))
for x,y in g.gs: slot('top',x,y,11,0)
for n,m in(('sideR',1),('sideL',-1)):
    for y,z,an,w,_ in g.SLOTS: slot(n,m*float(y),float(z),w,m*math.degrees(an))
    hole(n,m*g.PIV[0],g.PIV[1])
for n in('earL','earR'): hole(n,g.PV,g.PH)
S.cuts(dr); S.frame([(105,2.5,'RETRO VOICEPRINT 36   SHEET B: 44 PIECES OF THE CASE, NO PARTS   2 LAYERS, 1.6 MM, PURPLE, ENIG',.9),(70,250.0,'GLUE THE 32 KEYS ON IN ONE GO, THEN CUT THE BRIDGES',.9)]); t=0
BIT=[Point(x,y) for x,y in S.bites]; from shapely.strtree import STRtree; BT_=STRtree(BIT)
for n in S.off:
    tr=S.at(n); sh=art.SHAPE[n]; pan=Polygon([(lambda c:(c[0],S.h-c[1]))(tr(*c)) for c in sh.exterior.coords]); near=[BIT[i] for i in BT_.query(pan.buffer(.6)) if BIT[i].distance(pan)<.6]
    dx,dy=S.off[n]; r=S.rot[n]; inv=lambda p:affinity.rotate(affinity.translate(p,-dx,-dy),-r,origin=(0,0)); bt=unary_union([inv(p).buffer(.25+.22) for p in near]+[Point(0,-999).buffer(.1)])
    for sd,cu,ma,si in(('F',F,FM,FS),('B',B,BM,BS)):
        A=art.A[n][sd]; iso=unary_union(A['iso']) if A['iso'] else Polygon(); free=unary_union([h.buffer(.3) for h in HO[n]]+[iso.buffer(.3)]); cop=sh.buffer(-.3,join_style=2).difference(free).difference(bt); cop=cop.buffer(-.1).buffer(.1); gold=(unary_union(A['gold']) if A['gold'] else Polygon()).intersection(cop.buffer(-.02))
        t+=S.geo(cop,cu,tr,.2)+S.geo(gold,ma,tr)+S.geo(iso.difference(bt),cu,tr)+S.geo(iso.difference(bt).buffer(.05),ma,tr); w=trim(n,sd,[h.buffer(.15) for h in HO[n]]); t+=S.geo(w,si,tr)
print('sheet B shapes',t); S.save(NAME+'-case')
