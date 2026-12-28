"""Break-away bridges, 2.4 mm wide, each with three 0.5 mm holes at every edge it cuts. What is left of the panel is the frame."""
from nest import *
from shapely.ops import nearest_points
def bridges(D):
    P_=D['pieces']; rect=box(0,0,D['w'],D['h']); free=rect.difference(unary_union([q.buffer(GAPR,join_style=1) for q in P_.values()])); fr=free.buffer(-1.4).buffer(1.4); fr=[f for f in(fr.geoms if fr.geom_type=='MultiPolygon' else [fr]) if f.area>25]
    N=dict(P_)
    for i,f in enumerate(sorted(fr,key=lambda f:-f.area)): N[f'frame{i}']=f
    def keep(n):                                  # never on a tab that must slide into a slot
        if n in('front','back','top','bottom','slope1','slope2'):
            b=P_[n].bounds; return unary_union([box(b[0]-1,b[1]-9,b[0]+3.6,b[3]+9),box(b[2]-3.6,b[1]-9,b[2]+1,b[3]+9)])
        if n=='grip2': b=P_[n].bounds; return unary_union([box(b[0]-1,b[1]-2,b[0]+14,b[1]+3),box(b[2]-14,b[1]-2,b[2]+1,b[1]+3)]+[box(b[0]-1,b[3]-3,b[0]+14,b[3]+2),box(b[2]-14,b[3]-3,b[2]+1,b[3]+2)])
        return None
    KP={n:keep(n) for n in N}; cand=[]; names=list(N)
    for i,a in enumerate(names):
        for b in names[:i]:
            Aa,Bb=N[a],N[b]
            if Aa.distance(Bb)>3.0: continue
            step=1.0 if min(Aa.area,Bb.area)<250 else 2.5; near=[o for o in names if o not in(a,b) and N[o].distance(Aa)<4]
            for L_ in [Aa.exterior]+[r for r in Aa.interiors if r.length>60]:
                for k in range(int(L_.length/step)):
                    p=L_.interpolate(k*step); d=Bb.distance(p)
                    if d>3.0 or d<.2: continue
                    q=nearest_points(Bb.boundary,p)[0]
                    if any(z is not None and (z.contains(p) or z.contains(q)) for z in(KP[a],KP[b])): continue
                    br=LineString([p,q]).buffer(1.2,cap_style=2)
                    if any(N[o].intersects(br) for o in near): continue
                    # straight edges only: both ends of the bridge must really meet the two pieces
                    if br.buffer(.02).intersection(Aa.boundary).length<1.9 or br.buffer(.02).intersection(Bb.boundary).length<1.9: continue
                    cand.append((a,b,round(d,2),p,q,br))
    deg={n:0 for n in N}; comp={n:n for n in N}
    def root(n):
        while comp[n]!=n: n=comp[n]
        return n
    TB=[]; far=lambda p,n,m: all(t[5].distance(p)>m for t in TB if n in t[:2])
    def take(t): TB.append(t); a,b=t[:2]; deg[a]+=1; deg[b]+=1; comp[root(a)]=root(b)
    want=lambda n: 5 if P_[n].area>5000 else 4 if P_[n].area>1500 else 3 if P_[n].area>700 else 2
    cand.sort(key=lambda t:(t[2],t[0],t[1]))
    # spread them out: each new bridge goes where the piece has the longest way to the ones it has
    mid={id(t):np.array(t[5].centroid.coords[0]) for t in cand}; by={n:[t for t in cand if n in t[:2]] for n in N}
    for n in sorted(N,key=lambda n:-N[n].area):
        w_=want(n) if n in P_ else 2
        while deg[n]<w_ and by[n]:
            have=[mid[id(t)] for t in TB if n in t[:2]]; c0=np.array(N[n].centroid.coords[0])
            def score(t):
                m=mid[id(t)]; near=min((np.linalg.norm(m-h) for h in have),default=0); o=t[1] if t[0]==n else t[0]
                if have and near<4.5: return -1
                if not far(t[5],o,4): return -1
                return (near if have else np.linalg.norm(m-c0))+(6 if deg[o]<(want(o) if o in P_ else 2) else 0)-4*max(0,t[2]-GAPR)
            t=max(by[n],key=score)
            if score(t)<=0: break
            take(t)
    for t in cand:
        if root(t[0])!=root(t[1]) and far(t[5],t[0],3) and far(t[5],t[1],3): take(t)
    holes=[]
    for a,b,d,p,q,br in TB:
        u=np.array([q.x-p.x,q.y-p.y]); u/=np.linalg.norm(u); w=np.array([-u[1],u[0]])
        for e,s,n in((p,1,a),(q,-1,b)):
            if n.startswith('frame'): continue
            for k in(-.85,0,.85): c=np.array([e.x,e.y])+w*k+u*s*.05; holes.append((round(float(c[0]),3),round(float(c[1]),3)))
    return N,TB,holes,deg,{root(n) for n in N}
OUTB={k:bridges(D) for k,D in PANELS.items()}
if __name__=='__main__':
    for k,(N,TB,H,deg,gr) in OUTB.items(): print(k,'bridges',len(TB),'holes',len(H),'separate groups',len(gr),'fewest',sorted((deg[n],n) for n in PANELS[k]['pieces'])[:4],'frames',[round(N[n].area) for n in N if n.startswith('frame')][:8])
