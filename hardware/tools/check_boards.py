"""check_boards.py - reads the finished KiCad files (not the plan) and asks: right shape, held together, every pin on the right net, every lamp with its own address, the windows clear, the cables the right way round?"""
import pcbnew, math, json, sys, os, re, csv, collections, ezdxf
from shapely.geometry import Polygon, Point, LineString, box
from shapely.ops import unary_union, polygonize
import design as d, place as q, art, libinfo
T=pcbnew.ToMM; ng=0; D=d.D
def ok(s,c,x=''):
    global ng; ng+=not c; print('OK ' if c else 'NG ',s,x if x!='' else '')
def poly(ps): return unary_union([Polygon([(T(ps.Outline(i).CPoint(k).x),T(ps.Outline(i).CPoint(k).y)) for k in range(ps.Outline(i).PointCount())],[[(T(ps.Hole(i,h).CPoint(k).x),T(ps.Hole(i,h).CPoint(k).y)) for k in range(ps.Hole(i,h).PointCount())] for h in range(ps.HoleCount(i))]).buffer(0) for i in range(ps.OutlineCount())])
def outline(b,K):
    PN=json.load(open(D+f'panel_{K}.json')); w_,h_=PN['size']; xy=lambda p:(T(p.x)-30,h_-(T(p.y)-40)); F={f.GetReference():f for f in b.GetFootprints()}
    want=[(e.dxf.layer,Polygon([(x,y) for x,y,*_ in e.get_points()])) for e in ezdxf.readfile(D+f'panel_{K}.dxf').modelspace() if e.dxf.layer in('EDGE','INSIDE')]
    E=[LineString([xy(s.GetStart()),xy(s.GetEnd())]) for s in b.GetDrawings() if s.GetLayer()==pcbnew.Edge_Cuts]; have=[Polygon(p.exterior) for p in polygonize(unary_union(E))]
    for f in F.values():
        for a in f.Pads():
            z=a.GetDrillSize(); h=[T(z.x),T(z.y)]
            if a.GetAttribute()==pcbnew.PAD_ATTRIB_SMD or not h[0]: continue
            c=xy(a.GetPosition()); r=min(h)/2; l=max(h)/2-r; t=math.radians(a.GetOrientation().AsDegrees()+(90 if h[1]>h[0] else 0)); have.append((LineString([(c[0]-l*math.cos(t),c[1]-l*math.sin(t)),(c[0]+l*math.cos(t),c[1]+l*math.sin(t))]) if l>1e-6 else Point(c)).buffer(r,32))
    worst=0; un=0
    for _,w in want:
        e=min((max(w.exterior.hausdorff_distance(z.exterior),z.exterior.hausdorff_distance(w.exterior)) for z in have if abs(z.area-w.area)<.5+w.area*.01),default=99); worst=max(worst,e); un+=e>.02
        if e>.02: print('   not found:',[round(v,2) for v in w.bounds],round(w.area,2),round(e,3))
    ok(f'sheet {K}: {len(want)} closed lines of panel_{K}.dxf found in the board, largest difference {worst:.4f} mm (limit 0.02)',un==0); big=max((w for _,w in want),key=lambda p:p.area); x0,y0,x1,y1=big.bounds; th=T(b.GetDesignSettings().GetBoardThickness()); ok(f'sheet {K}: {x1-x0:.1f} x {y1-y0:.1f} mm, {th:.2f} mm thick, {b.GetCopperLayerCount()} layers',abs(th-1.6)<.001 and b.GetCopperLayerCount()==2)
    bites=[xy(a.GetPosition()) for f in F.values() for a in f.Pads() if abs(T(a.GetDrillSize().x)-.5)<.001 and a.GetAttribute()==pcbnew.PAD_ATTRIB_NPTH]; near=min(math.dist(a,c) for i,a in enumerate(bites) for c in bites[:i])-.5; ok(f'sheet {K}: {len(bites)} breaking holes, at least 0.34 mm between two',len(bites)==len(PN['bite_holes']) and near>.34,'%.3f'%near)
    mat=big.difference(unary_union([w for _,w in want if w is not big])); ok(f'sheet {K}: one piece',mat.geom_type=='Polygon'); pl={}
    from shapely.affinity import rotate,translate
    for n,v in PN['pieces'].items(): pl[n]=translate(rotate(art.SHAPE[n],v['rot'],origin=(0,0)),v['dx'],v['dy'])
    ok(f'sheet {K}: all {len(pl)} pieces are there, whole',all(mat.buffer(.02).contains(p) for p in pl.values()))
    def feet(n): c=pl[n].buffer(.35).intersection(mat).difference(pl[n].buffer(.05)); return sum(p.area>.15 for p in getattr(c,'geoms',[c]))
    n={k:feet(k) for k in pl}; ok(f'sheet {K}: every piece hangs on two bridges or more',min(n.values())>=2,dict(collections.Counter(n.values()))); gap=min(pl[a].distance(pl[c]) for a in pl for c in pl if a<c); ok(f'sheet {K}: pieces at least 1.6 mm apart (router)',gap>=1.599,'%.2f'%gap)
    v=collections.Counter((T(v.GetDrillValue()),T(v.GetWidth())) for v in b.GetTracks() if v.Type()==pcbnew.PCB_VIA_T); w=collections.Counter(T(t.GetWidth()) for t in b.GetTracks() if t.Type()!=pcbnew.PCB_VIA_T); ok(f'sheet {K}: holes of wires {dict(v)}, lines {sorted(w)} mm',(min(w) if w else 1)>=.15)
    return F
A=pcbnew.LoadBoard('../'+d.NAME+'.kicad_pcb'); FA=outline(A,'A'); BB=pcbnew.LoadBoard('../'+d.NAME+'-case.kicad_pcb'); outline(BB,'B')
net=lambda r,k:next(a for a in FA[r].Pads() if a.GetNumber()==str(k)).GetNetname().split('/')[-1]; pos=lambda r,k:next((T(a.GetPosition().x)-30-q.OFF[q.BY[r]['board']][0],d.PH-(T(a.GetPosition().y)-40)-q.OFF[q.BY[r]['board']][1]) for a in FA[r].Pads() if a.GetNumber()==str(k))
# ---- data/connections.csv against the pads of the board
S3={**{f'GPIO{g}':str(p) for p,g in d.S3PIN.items()},'3V3':'2','GND':'1','EN':'3'}; MAP={'U1':S3,'U2':dict(CS=1,DO=2,WP=3,GND=4,DI=5,CLK=6,HOLD=7,VCC=8),'U3':dict(VDD=7,GND=3,DIN=1,BCLK=16,LRCLK=14,SD_MODE=4,GAIN_SLOT=2,OUTP=9,OUTN=10),'U4':dict(VDD=1,OUT=2,GND=3),'J2':dict(SCK=30,SDI=32,CS=31,DC=29,RES=11,VDD=34,GND=28,LED_A=3,LED_K=4),'Q1':dict(G=1,S=2,D=3),
 'U5':dict(VCC=2,GND=17,SDA=19,SCL=20,SDB=3,AD=5,R_EXT=6,C_FILT=16),'U6':dict(VCC=24,GND=12,SDA=23,SCL=22,INT=1,A0=21,A1=2,A2=3,**{f'P{p}{b}':d.PIN16[p*8+b] for p in(0,1) for b in range(8)}),'J4':dict(VBUS='A4',GND='A1',DP='A6',DM='A7',CC1='A5',CC2='B5'),'U9':dict(IO1_in=1,GND=2,IO2_in=3,IO2_out=4,VBUS=5,IO1_out=6),'D145':dict(K=1,A=2),'U8':dict(VIN=1,GND=2,EN=3,VOUT=5)}; MAP['U7']=MAP['U6']
REN={}; keysw=collections.defaultdict(list); [keysw[k].append(f'SW{i+1}') for i,(k,_,_) in enumerate(d.SWS)]; seen=set(); wrong=[]; skip=[]; n=0
for r in csv.DictReader(open(D+'connections.csv')):
    part,pin,want=r['part'],r['pin'],r['net']; ref=part.split()[0].rstrip(','); L=[]
    if part.startswith('SW ') and not part.startswith('SW35'): k=part[3:].rsplit(' ',1)[0]; b_=k[-1] if k[:-1] in('HELLO','SPACE') else ''; k=k[:-1] if b_ else k; L=[(keysw[k]['ab'.index(b_) if b_ else 0],pin)]
    elif part.startswith('JH'): L=[('J5' if r['board']=='FRONT' else 'J6',pin)]
    elif part.startswith('JW'): L=[('J7' if r['board']=='FRONT' else 'J8',pin)]
    elif part.startswith('TP'): L=[(p['ref'],1) for p in d.PARTS if p['kind']=='TP' and p['pins']['1']==want][:1]
    elif part.startswith('C 0.1uF at'): L=[({'U6':'C8','U7':'C9'}[part.split()[-1]],pin)]
    elif part.startswith('D1..D144') or 'CA1_9' in pin or 'CB1_9' in pin: skip.append(part); continue                # compared below with lamps.csv
    elif ',' in part and part[0] in 'CR': L=[(m,pin) for m in re.findall(r'\b([CR]\d+) ',part)]
    else: ref=REN.get(ref,ref); L=[(ref,MAP[ref][pin] if ref in MAP else pin)]
    for ref,k in L:
        n+=1
        if not any(a.GetNumber()==str(k) for a in FA[ref].Pads()): wrong.append((ref,k,want,'no such pad')); continue
        g2=net(ref,k); s_=d.SUF[q.BY[ref]['board']]; g2=g2[:-len(s_)] if s_ and g2.endswith(s_) else g2; seen.add((ref,str(k)))
        if g2!=want: wrong.append((ref,k,want,g2))
ok(f'{n} pins of data/connections.csv: each on the net it should be',not wrong,wrong[:6] or '')
# ---- the design itself: every pad
bad=[(p['ref'],a.GetNumber()) for p in d.PARTS for a in FA[p['ref']].Pads() if a.GetNumber() and (net(p['ref'],a.GetNumber()) if not a.GetNetname().startswith('unconnected') else '')!=(p['pins'].get(a.GetNumber()) or '')]; ok(f'{sum(len(p["pins"]) for p in d.PARTS)} pins of design.py on the pads of the board',not bad,bad[:5] or '')
# ---- lamps, keys
L=list(csv.DictReader(open(D+'lamps.csv'))); line=lambda s:'LAMP_'+s[1:]+'_V'; w=[l['lamp'] for l in L if (net(f"D{int(l['lamp'])+1}",1),net(f"D{int(l['lamp'])+1}",2))!=(line(l['cathode_line']),line(l['anode_line']))]; ok('144 lamps: cathode and anode on the lines that data/lamps.csv says',not w and len(L)==144,w[:5] or ''); ok('144 different addresses',len({l['pwm_register'] for l in L})==144)
u5={**{f'LAMP_A{i+1}_V':p for i,p in enumerate(d.CA)},**{f'LAMP_B{i+1}_V':p for i,p in enumerate(d.CB)}}; ok('the 18 lines at the driver (CA1 = 21 ... CA8 = 28, CA9 = 1, CB1 = 7 ... CB9 = 15)',all(net('U5',p)==k for k,p in u5.items()))
off=[l['lamp'] for l in L if math.dist((float(l['x_mm']),float(l['z_mm'])),d.LD.LAMP[int(l['lamp'])][2:4])>.01 or math.dist([sum(c)/2 for c in zip(pos(f"D{int(l['lamp'])+1}",1),pos(f"D{int(l['lamp'])+1}",2))],(float(l['x_mm']),float(l['z_mm'])))>.01]; ok('every lamp stands behind its window',not off and all(art.BARS[int(l['bar'])-1].contains(Point(float(l['x_mm']),float(l['z_mm']))) for l in L))
ks={}; [ks.setdefault(k['key'],set()).add((k['tca9555'],k['port'],k['bit'])) for k in d.KEYS]; ok('32 keys on 32 different inputs',len(ks)==32 and len(set.union(*ks.values()))==32); ok('every key: contacts 1 and 3 = signal, 2 and 4 = GND, two pads each',all(sorted((a.GetNetname().endswith('GND_K'),a.GetNumber()) for a in FA[f'SW{i+1}'].Pads())==[(False,'1'),(False,'1'),(True,'2'),(True,'2')] for i in range(34)))
# ---- cables: which way of the one is which way of the other, from the places of the pads
x1=[pos('J1',k)[0] for k in range(1,7)]; x3=[pos('J3',k)[0] for k in range(1,7)]; pair=[(net('J1',k),net('J3',min(range(1,7),key=lambda j:abs(x3[j-1]-x1[k-1])))) for k in range(1,7)]; ok('flat cable (not twisted, contacts on the same side): the same signal at both ends',all(b==a+'_K' for a,b in pair),pair)
ok('flat cable: both mouths look at the hinge',FA['J1'].GetOrientationDegrees()%360==0 and FA['J3'].GetOrientationDegrees()%360==180); ok('14 pins: FRONT and VOICE lie on each other, pin by pin',all(math.dist(pos('J5',k),pos('J6',k))<.002 and net('J6',k)==net('J5',k)+'_V' for k in range(1,15))); ok('8 wires: the same order on FRONT and BACK',all(net('J8',k)==net('J7',k)+'_B' for k in range(1,9)))
ok('display: contact 1 of the film is contact 40 of the connector and lies below',pos('J2',40)[1]<pos('J2',1)[1] and net('J2',3)=='BL_A_V' and net('J2',32)=='LCD_MOSI_V' and FA['J2'].GetOrientationDegrees()%360==270); ok('four screws go through FRONT and VOICE',all(b in q.BOLT['front'] for b in q.BOLT['voice']))
# ---- windows: nothing on either side
def layer(b,l,bd):
    o=[]; ps=pcbnew.SHAPE_POLY_SET()
    for z in b.Zones():
        if z.GetLayer()==l: o.append(poly(z.GetFilledPolysList(l)))
    for t in b.GetTracks():
        if t.IsOnLayer(l): p0,p1=t.GetStart(),t.GetEnd(); v=(T(p0.x),T(p0.y)); w_=(T(p1.x),T(p1.y)); o.append((Point(v) if v==w_ else LineString([v,w_])).buffer(T(t.GetWidth())/2))
    for s in b.GetDrawings():
        if s.GetLayer()==l and s.GetClass()=='PCB_SHAPE' and s.GetShape()==pcbnew.SHAPE_T_POLY: o.append(poly(s.GetPolyShape()))
    for f in b.GetFootprints():
        for a in f.Pads():
            if a.IsOnLayer(l): q_=pcbnew.SHAPE_POLY_SET(); a.TransformShapeToPolygon(q_,l,0,MM(.005)); o.append(poly(q_))
    return o
MM=lambda v:pcbnew.FromMM(float(v)); from shapely.strtree import STRtree; off_=q.OFF['front']; W=[Polygon([(30+off_[0]+x,40+d.PH-off_[1]-y) for x,y in w.exterior.coords]) for w in art.BARS]
for l,nm,want in((pcbnew.F_Cu,'copper, front',0),(pcbnew.B_Cu,'copper, back',0),(pcbnew.F_SilkS,'print, front',0),(pcbnew.B_SilkS,'print, back',0),(pcbnew.F_Mask,'paint opened, front',1),(pcbnew.B_Mask,'paint opened, back',1)):
    o=layer(A,l,'front'); t=STRtree(o); f=[unary_union([o[i] for i in t.query(w)]).intersection(w).area/w.area if len(t.query(w)) else 0 for w in W]; ok(f'36 windows, {nm}: {100*min(f):.1f} to {100*max(f):.1f} % of the area',(max(f)<.002 if not want else min(f)>.995))
# ---- parts: which way round, heights
ok('module: pin 1 upper left, the antenna end up',pos('U1',1)[0]<16 and pos('U1',1)[1]>80); ok('USB, knob and button on the back wall',all(q.BY[r]['board']=='back' for r in('J4','RV1','SW35')))
txt=(open('../'+d.NAME+'.kicad_pcb').read()+open('../'+d.NAME+'-case.kicad_pcb').read()).lower(); words=[x for x in('darwin','xnu','macos','macintosh') if x in txt]; ok('no name of an operating system on the boards',not words,words or ''); 
print('ALL OK' if not ng else '%d WRONG'%ng); sys.exit(ng>0)
