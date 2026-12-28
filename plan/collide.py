"""Do any two solid things share space?  Closed, half open, open."""
import trimesh, itertools, sys, math
import numpy as np
from geom import *
def solid(n,deg):
    m=trimesh.creation.extrude_polygon(PIECES[n]['poly'],T); m.apply_translation((0,0,-T)); m.apply_transform(matrix(n,deg)); return m
def boxm(bd,u,v,z0,du,dv,h,deg):
    m=trimesh.creation.box((du,dv,h)); m.apply_translation((u,v,z0+h/2)); m.apply_transform(matrix(bd,deg)); return m
def cyl(bd,u,v,z0,r,h,deg):
    m=trimesh.creation.cylinder(r,h,sections=32); m.apply_translation((u,v,z0+h/2)); m.apply_transform(matrix(bd,deg)); return m
def scene(deg):
    S={n:solid(n,deg) for n in PIECES}
    for p in PARTS: S['part:'+p['name']]=boxm(p['board'],p['u'],p['v'],.01,p['du'],p['dv'],p['h']-.02,deg)
    for k in keys():
        for i,(u,v) in enumerate(k['sw']): S[f"stem:{k['ch']}{i}"]=cyl('lid',u,v,3.42,1.75,SWH-3.44,deg)
    for i,(i_,j,x,z) in enumerate(lamps()): S[f'lamp:{i}']=boxm('voice',x,z,.01,.8,1.6,.78,deg)
    S['part:LCD']=boxm('front',LCD['x0']+LCD['w']/2,LCD['z0']+25,-T-.2-LCD['t'],LCD['w'],50,LCD['t']-.02,deg)
    S['part:LCD tail']=boxm('front',LCD['x0']+LCD['w']+5.05,LCD['z0']+25,-T-.2-1.4,10,39,1.38,deg)
    S['part:speaker']=cyl('front',SPK[0],SPK[1],-T-.5-5.3,14.2,5.28,deg)
    for i,(u,v) in enumerate(MAGNETS): S[f'magnet:{i}']=cyl('lid',u,LID['top']-v,.01,2.5,2.0,deg)
    for i,(u,v) in enumerate(POST):
        S[f'post:{i}']=cyl('front',u,v,.01,2.75,7.0,deg); S[f'posthead:{i}']=cyl('front',u,v,7.01,2.85,1.65,deg); S[f'postnut:{i}']=cyl('front',u,v,-T-2.42,3.2,2.4,deg)
    for i,(u,v) in enumerate(VOICE_BOLT): S[f'vbolt:{i}']=cyl('front',u,v,.01,2.85,1.65,deg); S[f'vnut:{i}']=cyl('voice',u,v,-T-2.42,3.2,2.4,deg)
    for s in(-1,1):
        def cx(x0,x1,r):
            m=trimesh.creation.cylinder(r,abs(x1-x0),sections=32); m.apply_transform(trimesh.transformations.rotation_matrix(math.pi/2,(0,1,0))); m.apply_translation(((x0+x1)/2,*PIV)); m.apply_transform(lean_matrix()); return m
        S[f'hinge head {s}']=cx(s*(OUT+.02),s*(OUT+1.7),2.85); S[f'hinge spacer {s}']=cx(s*(EAR_X+T+.05),s*(IN-.05),2.6); S[f'hinge nut {s}']=cx(s*(EAR_X-.05),s*(EAR_X-3.9),3.2)
    for i,(x,z) in enumerate(pins()): S[f'pin:{i}']=boxm('voice',x,z,.02,2.5,2.5,2.5,deg)
    return S
def hits(deg,out=True):
    S=scene(deg); bad=[]
    for a,b in itertools.combinations(S,2):
        A,B=S[a],S[b]
        if (A.bounds[0]>B.bounds[1]-1e-6).any() or (B.bounds[0]>A.bounds[1]-1e-6).any(): continue
        try: v=trimesh.boolean.intersection([A,B],engine='manifold').volume
        except Exception: v=0
        if v>.03: bad.append((a,b,round(v,2)))
    return bad,S
if __name__=='__main__':
    tot=0
    for d in [OPEN if x=="open" else float(x) for x in sys.argv[1:]] or (0,15,30,45,60,75,90,OPEN):
        b,S=hits(d); tot+=len(b); print(f'lid at {d:6.1f} deg: {len(b)} hits',b[:8])
    pcs=[S[n] for n in PIECES]; V=sum(m.volume for m in pcs); cm=sum(m.volume*m.center_mass for m in pcs)/V; print('open: boards',round(V*1.85e-3),'g, centre of mass y',round(cm[1],1),'z',round(cm[2],1),'; body feet y 0 to 56, lid edge y',round(S['lid'].bounds[0][1],1))
    print('NO HITS' if tot==0 else 'HITS')
