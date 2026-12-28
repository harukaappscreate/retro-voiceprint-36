"""Two panels. A: the four boards that carry parts. B: the 44 pieces of the body.  PANELS[name] = dict(pieces={name: polygon on the panel}, place={name: (rot, mirror, dx, dy)}, w, h)"""
from geom import *
from shapely.affinity import rotate,translate,scale
GAPR=1.6; g=2.0; RAIL=5.0; R0=RAIL+GAPR
def put(D,n,x,y,rot=0,mir=False):
    """mir: the parts or print side of this piece lies on the other side of the panel"""
    p=PIECES[n]['poly']; q=scale(p,-1,1,origin=(0,0)) if mir else p; q=rotate(q,rot,origin=(0,0)); b=q.bounds; dx,dy=x-b[0],y-b[1]; q=translate(q,dx,dy); D['pieces'][n]=q; D['place'][n]=(rot,mir,round(dx,3),round(dy,3)); return q.bounds
def drop(D,n,x,rots=(0,),y0=None,mir=False,step=.1):
    """as low as it goes at this x"""
    best=None
    for r_ in rots:
        lo=R0 if y0 is None else y0; hi=500; put(D,n,x,hi,r_,mir); q0=D['pieces'].pop(n); others=[q for q in D['pieces'].values()]
        def ok(y): t=translate(q0,0,y-hi); return all(t.distance(o)>=g for o in others)
        y=lo
        while y<hi and not ok(y): y+=1.0
        while y-step>=lo and ok(y-step): y-=step
        if best is None or y+(q0.bounds[3]-q0.bounds[1])<best[0]: best=(y+(q0.bounds[3]-q0.bounds[1]),r_,y)
    return put(D,n,x,best[2],best[1],mir)
A=dict(pieces={},place={}); y=R0
for n in('front','voice','lid','back'):
    w=PIECES[n]['poly'].bounds; b=put(A,n,R0+(2*(OUT+TAB)-(w[2]-w[0]))/2,y); y=b[3]+g
A['w']=round(2*(OUT+TAB)+2*R0,1); A['h']=round(b[3]+R0,1)
B=dict(pieces={},place={}); y=R0
for n in('top','bottom','slope1','slope2'): b=put(B,n,R0,y); y=b[3]+g
# the 32 key tops keep the pitch they have on the lid, so that they can be glued in one go
KX=R0+5.6; KY=y; uv=[(k['u']-k['w']/2,k['v']-k['h']/2,k['u']+k['w']/2,k['v']+k['h']/2) for k in keys()]; u0=min(a[0] for a in uv); v0=min(a[1] for a in uv); v1=max(a[3] for a in uv); u1=max(a[2] for a in uv)
for k in keys(): b=put(B,'key'+k['ch'],KX+k['u']-k['w']/2-u0,KY+k['v']-k['h']/2-v0)
yk=KY+v1-v0+g; X2=R0+2*(OUT+TAB)+g
b=put(B,'sideL',X2,R0,0); b=drop(B,'sideR',X2,(0,180))
for n in('grip1','grip2','grip3'): b=drop(B,n,R0+1,(0,180),y0=yk)
b=drop(B,'bezel',b[2]+g,(90,),y0=yk)
for n,x in(('earL',b[2]-20),('earR',b[2]-20)): drop(B,n,b[0]+ (4 if n=='earL' else 4),(0,90,180,270),y0=yk)
B['w']=round(max(q.bounds[2] for q in B['pieces'].values())+R0,1); B['h']=round(max(q.bounds[3] for q in B['pieces'].values())+R0,1)
PANELS=dict(A=A,B=B)
if __name__=='__main__':
    seen=[]
    for k,D in PANELS.items():
        P=list(D['pieces'].items()); seen+=[n for n,_ in P]; near=[(round(p.distance(q),2),a,b) for i,(a,p) in enumerate(P) for b,q in P[:i] if p.distance(q)<GAPR-1e-6]
        print(k,len(P),'pieces',D['w'],'x',D['h'],'use',round(100*sum(q.area for _,q in P)/(D['w']*D['h'])),'%','too close',near[:5]); [print('  ',n,[round(v,1) for v in q.bounds]) for n,q in P if not n.startswith('key')]
    assert sorted(seen)==sorted(PIECES),set(PIECES)^set(seen)
