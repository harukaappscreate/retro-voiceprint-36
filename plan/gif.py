"""frames of the moving picture.  python3 gif.py open i   |   python3 gif.py talk first last"""
import sys, os, json, math
[os.environ.setdefault(*a) for a in(('MOOD','dusk'),('GLOSS','2.4'),('EXPO','.25'))]
import scene as S
from geom import *
import wave
import numpy as np
O=os.path.join(S.HERE,'..','out','gif'); os.makedirs(O,exist_ok=True); W,H,SPP=760,536,14
NOPEN=12; FPS=12
def light():
    S.world((128,116,124),(.80,.78,.90),.5,1.45); S.camera(*S.VIEWS['hero'])
if sys.argv[1]=='open':
    i=int(sys.argv[2]); t=i/(NOPEN-1); e=t*t*(3-2*t); S.build(max(0,OPEN*e),None,os.path.join(S.HERE,'..','tex','screen.png') if t>.75 else None,1.1); light(); S.render(f'{O}/a{i:02d}.png',W,H,SPP)
else:
    a,b=int(sys.argv[2]),int(sys.argv[3]); S.build(OPEN,[1+.01*i for i in range(36)],os.path.join(S.HERE,'..','tex','screen.png'),1.1); light()
    m=[S._m[f'glow{round(1+.01*i,2)}'].node_tree.nodes['Principled BSDF'].inputs['Emission Strength'] for i in range(36)]; col=[S._m[f'glow{round(1+.01*i,2)}'].node_tree.nodes['Principled BSDF'].inputs['Base Color'] for i in range(36)]
    for f in range(a,b):
        x=f/FPS/2.64*36                       # where the voice is, in bars
        for i in range(36):
            d=x-(i+.5); g=0.0 if d<-1.2 else (.42+.68*math.exp(-(max(d,0)/2.2)) if d>0 else .42+.68*(1+d/1.2) if d>-1.2 else 0)
            if d<0: g*=max(0,1+d/1.2)
            m[i].default_value=max(g,.02)
            k=min(1,g); col[i].default_value=(.72*(1-k)+1*k,.50*(1-k)+.30*k,.20*(1-k)+.03*k,1)
        S.render(f'{O}/b{f:02d}.png',W,H,SPP)
