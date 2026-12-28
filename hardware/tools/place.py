# Puts every part of the four boards in its place (with KiCad itself), so that pads, courtyards and overlaps are the real ones.
# Units: millimetres on sheet A as KiCad sees it: x to the right, y DOWN, zero = the upper left corner of the sheet. S(board, x, y) comes from the board (y up).
import pcbnew, math, json
from shapely.geometry import Polygon, Point, box
from shapely.ops import unary_union
from shapely import affinity
import design as d
MM=lambda v:pcbnew.FromMM(float(v)); T=pcbnew.ToMM; LIBP='../lib/'+d.L+'.pretty'; PW,PH=d.PW,d.PH; OFF=d.OFF; GEO=d.GEO; FULL={'front':'front','voice':'voice','lid':'lid','back':'back'}
def S(bd,x,y): return (OFF[bd][0]+x,PH-OFF[bd][1]-y)
def sheet(bd,g): return affinity.affine_transform(g,[1,0,0,-1,OFF[bd][0],PH-OFF[bd][1]])                                          # board -> sheet
def home(bd,g): return affinity.affine_transform(g,[1,0,0,-1,-OFF[bd][0],PH-OFF[bd][1]])                                         # sheet -> board
SHAPE={k:Polygon(GEO['pieces'][k]['outline'],GEO['pieces'][k]['holes']) for k in OFF}; BOARD={k:sheet(k,g) for k,g in SHAPE.items()}
V=lambda x,y:pcbnew.VECTOR2I(MM(round(float(x),4)),MM(round(float(y),4)))
_b=pcbnew.BOARD(); _b.SetCopperLayerCount(2); _c={}
def poly(ps): return unary_union([Polygon([(T(ps.Outline(i).CPoint(k).x),T(ps.Outline(i).CPoint(k).y)) for k in range(ps.Outline(i).PointCount())]).buffer(0) for i in range(ps.OutlineCount())])
def load(name,pos,rot=0):
    f=pcbnew.FootprintLoad(LIBP,name); _b.Add(f); f.SetPosition(V(*pos)); f.SetOrientationDegrees(rot); return f
def pads(f):
    o=[]
    for a in f.Pads():
        ps=pcbnew.SHAPE_POLY_SET(); a.TransformShapeToPolygon(ps,pcbnew.F_Cu,0,MM(.005))
        k={pcbnew.PAD_ATTRIB_SMD:'smd',pcbnew.PAD_ATTRIB_CONN:'smd',pcbnew.PAD_ATTRIB_PTH:'pth',pcbnew.PAD_ATTRIB_NPTH:'npth'}[a.GetAttribute()]
        m=3 if k!='smd' else (1 if a.IsOnLayer(pcbnew.F_Cu) else 0); p=a.GetPosition(); dr=a.GetDrillSize()
        if not m: continue
        o.append(dict(n=a.GetNumber(),t=k,mask=m,x=T(p.x),y=T(p.y),w=T(a.GetSize().x),h=T(a.GetSize().y),a=a.GetOrientation().AsDegrees(),shape=a.GetShape(),poly=poly(ps),drill=(T(dr.x),T(dr.y))))
    return o
def court(f):
    ps=f.GetPolyCourtyard(pcbnew.F_CrtYd) if hasattr(f,'GetPolyCourtyard') else f.GetCourtyard(pcbnew.F_CrtYd)
    if not ps.OutlineCount(): f.BuildCourtyardCaches() if hasattr(f,'BuildCourtyardCaches') else None; ps=f.GetCourtyard(pcbnew.F_CrtYd)
    return poly(ps) if ps.OutlineCount() else None
for p in d.PARTS:
    p['s']=S(p['board'],*p['pos']); f=load(p['fp'].split(':')[1],p['s'],p['rot']); p['pads']=pads(f); c=court(f); p['court']=c if c is not None else unary_union([a['poly'] for a in p['pads']])
BY={p['ref']:p for p in d.PARTS}; PAD={(p['ref'],k['n']):k for p in d.PARTS for k in p['pads'] if k['n']}
def at(ref,n):                                                          # a pad, in millimetres of its own board, y up
    k=PAD[ref,str(n)]; o=OFF[BY[ref]['board']]; return (round(k['x']-o[0],4),round(PH-o[1]-k['y'],4))
# round holes with a gold ring (bolts, posts), loudspeaker holes: they are drilled, all other openings are cut
BOLT={'front':[(-71.8,95.5),(71.8,95.5),(-72,9),(72,9),(-72,45),(72,45)],'voice':[(-72,9),(72,9),(-72,45),(72,45)]}; SPKH=[tuple(q) for q in GEO['speaker']['holes']]
WIN=[sheet('front',__import__('shapely.geometry',fromlist=['x']).LineString([(b['x'],b['z_middle']-(b['length']-b['width'])/2-1e-4),(b['x'],b['z_middle']+(b['length']-b['width'])/2+1e-4)]).buffer(b['width']/2,16)) for b in GEO['bars']]   # the 36 windows
if __name__=='__main__':
    err=[]; import itertools
    for bd in OFF:
        L=[p for p in d.PARTS if p['board']==bd]
        for i,a in enumerate(L):
            c=a['court']; n=(a['ref'],a['value'],tuple(round(v,2) for v in a['pos'])); body=unary_union([k['poly'] for k in a['pads']])
            if not BOARD[bd].buffer(-.3).contains(body): err.append(('over the edge',*n))
            for w in WIN if bd=='front' else []:
                if w.buffer(.6).intersects(body): err.append(('in a window',*n))
            for h in BOLT.get(bd,[]):
                if Point(S(bd,*h)).buffer(3.3).intersects(body): err.append(('at a bolt',*n,h))
            for q in L[i+1:]:
                A=c.intersection(q['court']).area
                if A>.002: err.append(('overlap',*n,q['ref'],tuple(round(v,2) for v in q['pos']),round(A,3)))
        print(bd,len(L),'parts')
    print('problems',len(err)); [print('  ',e) for e in err[:70]]
