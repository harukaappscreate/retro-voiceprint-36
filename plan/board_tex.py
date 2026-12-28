"""Turns the finished boards (hardware/tools/look.py) into the pictures that lie on the 3D pieces: colour, and metal / roughness / height.
python3 board_tex.py  ->  ../tex/purple/<name>_c.png, _m.png      (first: hardware/tools/look.py A 24 ; look.py B 24)"""
import os, sys, json, numpy as np, cv2
from geom import *
H=os.path.dirname(os.path.abspath(__file__)); D=H+'/../data/'; OUT=H+'/../tex/purple/'; os.makedirs(OUT,exist_ok=True); L={}; Z=None
for k in 'AB':
    for s in('front','back'): L[k,s]=np.load(f'/tmp/look_{k}_{s}_l.npy',mmap_mode='r')            # board, copper, open paint, print (0 to 255)
P={k:json.load(open(D+f'panel_{k}.json')) for k in 'AB'}; Z=L['A','front'].shape[1]/P['A']['size'][0]; where={n:(k,v) for k in 'AB' for n,v in P[k]['pieces'].items()}
MASK,MCU,GOLD,SILK,FR4,HOLE=(48,28,80),(66,41,104),(230,184,104),(238,236,226),(186,158,96),(12,11,10)
def piece(n,x0,y0,x1,y1,side='front',z=16):
    """the part x0..x1, y0..y1 (millimetres of the piece, y up) as four pictures, z dots a millimetre"""
    k,v=where[n]; a=L[k,side]; w,h=round((x1-x0)*z),round((y1-y0)*z); r=v['rot']; c,s={0:(1,0),90:(0,1),180:(-1,0),270:(0,-1)}[r]; PH=P[k]['size'][1]; out=[]
    pts=[(x0,y1),(x1,y1),(x0,y0)]; src=np.float32([[(v['dx']+c*x-s*y)*Z-.5,(PH-v['dy']-s*x-c*y)*Z-.5] for x,y in pts]); M=cv2.getAffineTransform(np.float32([[-.5,-.5],[w-.5,-.5],[-.5,h-.5]]),src)
    lo=np.maximum(np.floor(np.min(np.vstack([src,src[1]+src[2]-src[0]]),0)).astype(int)-4,0); hi=np.ceil(np.max(np.vstack([src,src[1]+src[2]-src[0]]),0)).astype(int)+4; M[:,2]-=lo
    for i in range(4): im=np.ascontiguousarray(a[lo[1]:hi[1],lo[0]:hi[0],i]); im=cv2.GaussianBlur(im,(0,0),max(.01,Z/z/2.6)) if Z>z*1.2 else im; out.append(cv2.warpAffine(im,M,(w,h),flags=cv2.INTER_LINEAR|cv2.WARP_INVERSE_MAP,borderMode=cv2.BORDER_CONSTANT))
    return out
def paint(name,lay,flip=None):
    bd,cu,ma,si=[a.astype(np.float32)[...,None]/255 for a in lay]; mix=lambda a,b,m:a*(1-m)+np.float32(b)*m; si=si*(1-ma)
    c=np.zeros(bd.shape[:2]+(3,),np.float32)+np.float32(MASK); c=mix(c,MCU,cu); bare=mix(np.zeros_like(c)+np.float32(FR4),GOLD,cu); c=c*(1-ma)+bare*ma; c=mix(c,SILK,si); c=mix(np.zeros_like(c)+np.float32(HOLE),c,bd)
    g=(ma*cu)[...,0]; b=(ma*(1-cu))[...,0]; one=lambda *a:np.float32(a[0])+sum(m*(v-a[0]) for v,m in a[1:]); met=255*g*bd[...,0]; rou=one(112,(66,g),(150,b),(150,si[...,0])); rou=rou*bd[...,0]+255*(1-bd[...,0]); hei=one(90,(140,(cu*(1-ma))[...,0]),(110,g),(50,b),(180,si[...,0]))
    m=np.stack([met,rou,hei],-1); 
    if flip=='v': c,m=c[::-1],m[::-1]
    if flip=='h': c,m=c[:,::-1],m[:,::-1]
    for t,a in(('c',c),('m',m)): cv2.imwrite(f'{OUT}{name}_{t}.png',a.clip(0,255).astype(np.uint8)[...,::-1])
HW=LID['hw']; J=dict(front=('front',-79,-1,79,102),lidin=('lid',-HW,0,HW,100),back=('back',-79,10,79,93),top=('top',-79,0,79,RY-C),sideR=('sideR',-2,-12,57,106),sideL=('sideL',-57,-12,2,106),bezel=('bezel',LCD['ax']-8,LCD['az']-6,LCD['ax']+66,LCD['az']+49),grip=('grip1',-W2-1,-3,W2+1,GRIP['h']+1),voice=('voice',-76,3,76,96),slope=('slope1',-78.6,-C*r2+.7,78.6,C*r2-.7),bottom=('bottom',-78.6,-(RY-C-.9)-.5,78.6,-15.5),frontb=('front',-79,-1,79,102))
if __name__=='__main__':
    for n,(p,*b) in J.items(): paint(n,piece(p,*b,side='back' if n=='frontb' else 'front'))
    paint('lidout',piece('lid',-HW,0,HW,100,'back'),'v')                                          # drawn upright, as it is seen with the lid closed
    S=[np.zeros((72*16,120*16),np.uint8) for _ in range(4)]                                        # the key tops on one picture
    for i,k in enumerate(keys()):
        x,y=((i%10)*12+6,72-((i//10)*12+6)) if i<30 else (2+k['w']/2,72-42 if i==30 else 72-54); w,h=k['w']+.6,k['h']+.6; q=piece('key'+k['ch'],-w/2,-h/2,w/2,h/2); X,Y=round((x-w/2)*16),round((72-y-h/2)*16)
        for a,b in zip(S,q): a[Y:Y+b.shape[0],X:X+b.shape[1]]=b
    paint('caps',S); print('pictures of',len(J)+2,'pieces, sheet at',round(Z,1),'dots a millimetre')
