# Pictures of the finished sheets, made from the KiCad files: what is purple paint, copper under the paint, gold, print, bare board.
# python3 look.py A|B [dots per mm]  ->  /tmp/look_A_front.png, /tmp/look_A_back.png (the back is drawn as seen through the board, from the front)
import subprocess, sys, numpy as np, cv2, design as d
from shapely.geometry import Polygon
import ezdxf
import json
K=sys.argv[1]; Z=float(sys.argv[2]) if len(sys.argv)>2 else 10; SUF='' if K=='A' else '-case'; PJ=json.load(open(d.D+f'panel_{K}.json')); d_w,d_h=PJ['size']; P='../'+d.NAME+SUF+'.kicad_pcb'; W,H=round(d_w*Z),round(d_h*Z)
def layer(n):
    o=f'/tmp/l_{n}.svg'; subprocess.run(['kicad-cli','pcb','export','svg',P,'-l',n+',Edge.Cuts','-o',o,'--page-size-mode','2','--exclude-drawing-sheet','--black-and-white'],capture_output=True)
    subprocess.run(['rsvg-convert','-w',str(W),'-h',str(H),'-b','white','-o',o[:-3]+'png',o],check=True); a=255-cv2.imread(o[:-3]+'png',0); return a.astype(np.float32)/255
ed=layer('Eco1.User')
M=np.zeros((H,W),np.uint8)                                                # where there is board
for e in ezdxf.readfile(f'../../data/panel_{K}.dxf').modelspace():
    if e.dxf.layer in('EDGE','INSIDE'): pts=np.array([[x*Z*16,(d_h-y)*Z*16] for x,y,*_ in e.get_points()]).round().astype(np.int32); L=globals().setdefault('LL',[]); L.append((abs(Polygon(pts).area),pts))
for i,(a,p) in enumerate(sorted(LL,key=lambda q:-q[0])): cv2.fillPoly(M,[p],255 if i==0 else 0,cv2.LINE_AA,4)
for x,y in PJ['bite_holes']: cv2.circle(M,(round(x*Z),round((d_h-y)*Z)),round(.25*Z),0,-1,cv2.LINE_AA)
C=dict(paint=(46,24,84),under=(64,36,108),gold=(226,178,88),white=(236,234,226),bare=(150,132,84))
mix=lambda a,b,m:a*(1-m[...,None])+np.array(b,np.float32)*m[...,None]
for s,n in(('F','front'),('B','back')):
    cu,ma,si=(np.clip(layer(s+x)-ed,0,1) for x in('.Cu','.Mask','.SilkS')); a=np.zeros((H,W,3),np.float32)+C['paint']; a=mix(a,C['under'],cu); g=np.zeros_like(a)+C['bare']; g=mix(g,C['gold'],cu); a=a*(1-ma[...,None])+g*ma[...,None]; a=mix(a,C['white'],si*(1-ma)); m=M/255.; a=a*m[...,None]+np.array((255,255,255))*(1-m[...,None])
    np.save(f'/tmp/look_{K}_{n}_l.npy',np.stack([M]+[np.uint8(np.clip(v,0,1)*255) for v in(cu,ma,si)],-1))
    cv2.imwrite(f'/tmp/look_{K}_{n}.png',a[...,::-1].clip(0,255).astype(np.uint8)); np.save(f'/tmp/look_{K}_{n}_k.npy',np.uint8(np.where(m<.5,0,np.where(ma>.5,np.where(cu>.5,3,5),np.where(si>.5,4,np.where(cu>.5,2,1))))))
print(W,H)
