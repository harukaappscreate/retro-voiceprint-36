# Wires that are drawn by rule and not by the router: the gold bundle from the module to the 14 pins, the three lines of the sound, the wires of the 144 lamps.
# Coordinates are millimetres of the board itself (y up). SEG: board, net, layer (0 = front, 1 = back), x0, y0, x1, y1, width. VIA: board, net, x, y. GOLD: the wires that lie bare, without paint.
import place as q, design as d, lamps_draw as LD
SEG=[]; VIA=[]; DONE=set(); GOLD=[]; W=.4
def path(bd,net,l,pts,w=W,gold=False):
    for a,b in zip(pts,pts[1:]):
        if max(abs(a[0]-b[0]),abs(a[1]-b[1]))>1e-6: SEG.append((bd,net,l,*a,*b,w))
    if gold: GOLD.append((bd,pts,w))
def cut(pts,r=.7):                                                      # right angles become 45 degrees
    o=[pts[0]]
    for a,b,c in zip(pts,pts[1:],pts[2:]):
        la=max(abs(b[0]-a[0]),abs(b[1]-a[1])); lc=max(abs(c[0]-b[0]),abs(c[1]-b[1])); k=min(r,la/2,lc/2); u=lambda p:((p[0]>b[0])-(p[0]<b[0]),(p[1]>b[1])-(p[1]<b[1])); ua,uc=u(a),u(c)
        o+=[(b[0]+ua[0]*k,b[1]+ua[1]*k),(b[0]+uc[0]*k,b[1]+uc[1]*k)] if k>.02 else [b]
    return o+[pts[-1]]
def done(*a): DONE.update(a)
P=q.at
# ---- FRONT: the light of the screen, then I2C, SPI, command, reset: seven lines, one inside the other
def net(r,n): return q.BY[r]['pins'][str(n)]
a=P('U1',26); h=P('J5',4); path('front','LCD_BL',0,cut([a,(a[0],62.3),(34.6,62.3),(34.6,48.2),(h[0],48.2),h],.9),gold=True); done(('U1','26'),('J5','4'))
for i,(pin,to) in enumerate(((32,5),(33,6),(34,7),(35,8),(38,11),(39,12))):
    a,h=P('U1',pin),P('J5',to); n=net('U1',pin); assert n==net('J5',to); lx=35.55+.95*i; y=49.1+.85*i; path('front',n,0,cut([a,(lx,a[1]),(lx,y),(h[0],y),h],.9),gold=True); done(('U1',str(pin)),('J5',str(to)))
# ---- the sound: three lines dive under the bundle and come up again at the amplifier
for i,(pin,to) in enumerate(((25,14),(24,16),(23,1))):
    a,u=P('U1',pin),P('U3',to); n=net('U1',pin); assert n==net('U3',to); y=61.0-.85*i; x0,x1=33.4,42.2
    path('front',n,0,cut([a,(a[0],y),(x0,y)],.8),gold=True); VIA.append(('front',n,x0,y)); path('front',n,1,[(x0,y),(x1,y)],.3); VIA.append(('front',n,x1,y))
    if to==1: path('front',n,0,cut([(x1,y),(54.95,y),(54.95,u[1])],.6)+[u],.2,gold=False); 
    else: path('front',n,0,cut([(x1,y),(u[0],y),u],.6),.2)
    done(('U1',str(pin)),('U3',str(to)))
# ---- VOICE: the lamps
for n,l,x0,z0,x1,z1,w in LD.SEG: SEG.append(('voice',n+'_V',l,x0,z0,x1,z1,w))
for n,x,z in LD.VIA: VIA.append(('voice',n+'_V',x,z))
for (m,k),z in LD.LZ.items(): n=LD.net(m,k); SEG.append(('voice',n+'_V',1,min(LD.reach[n]),z,max(LD.reach[n]),z,.25))
done(*[('D%d'%i,str(k)) for i in range(1,145) for k in(1,2)])
# ---- VOICE: from the driver to the 18 lines. Nine wires leave to the left, nine to the right, one inside the other; each comes down in a gap between two columns of lamps
from shapely.geometry import LineString as _L, Point as _P, box as _B
from shapely.strtree import STRtree as _T
_obs=[(n,_L([(a,b),(c,e)]).buffer(w/2)) for n,l,a,b,c,e,w in LD.SEG]+[(n,_P(x,z).buffer(.25)) for n,x,z in LD.VIA]+[('',LD.affinity_pad(x,z)) for i,j,x,z in LD.LAMP]; _tr=_T([g for _,g in _obs])
def _free(n,g,c=.155): return not any(_obs[i][0]!=n and _obs[i][1].distance(g)<c for i in _tr.query(g.buffer(c)))
_w=.16; TOPZ=42.2
def _come(names,lanes,sg):                                                # sg -1: to the left. names from the innermost to the outermost
    best={}; prev={None:(0,[])}
    for n,ln in zip(names,lanes):
        z=dict((LD.net(*k),v) for k,v in LD.LZ.items())[n]; cand=[round(ln+sg*.05*i,3) for i in range(0,900)]; ok=[x for x in cand if abs(x)<71 and _free(n,_L([(x,z),(x,TOPZ)]).buffer(_w/2)) and _free(n,_P(x,z).buffer(.25))]; new={}
        P_=sorted(((x,c,h) for x,(c,h) in prev.items() if x is not None),key=lambda t:t[1]) if None not in prev else None
        for x in ok:
            if P_ is None: new[x]=(abs(x-ln),[x]); continue
            for y,c,h in P_:
                if sg*(x-y)>=.4899: new[x]=(c+abs(x-ln),h+[x]); break
        prev=new
    return min(prev.values(),key=lambda t:t[0])[1]
_P5=lambda k:P('U5',k); A_=[('LAMP_A%d'%i,[21,22,23,24,25,26,27,28,1][i-1]) for i in range(9,0,-1)]; B_=[('LAMP_B%d'%i,[7,8,9,10,11,12,13,14,15][i-1]) for i in range(1,10)]
for grp_,sg,l0,zl,dz in((A_,-1,18.8,44.0,.33),(B_,1,26.2,41.95,.315)):
    lanes=[round(l0+sg*.33*i,3) for i in range(9)]; xs=_come([n for n,_ in grp_],lanes,sg)
    for i,((n,pin),ln,x) in enumerate(zip(grp_,lanes,xs)):
        a=_P5(pin); lv=round(zl+dz*i,3); z=dict((LD.net(*k),v) for k,v in LD.LZ.items())[n]
        st=[a,(a[0],a[1]-.55 if i==0 else a[1]+.55)] if i in(0,8) else [a]                                     # the pins at the corners leave down or up first
        path('voice',n+'_V',0,cut(st+[(ln,st[-1][1]),(ln,lv),(x,lv),(x,z)],.3),_w); VIA.append(('voice',n+'_V',x,z)); done(('U5',str(pin)))
for k in(3,10,14): a=P('J6',k); path('voice','GND_V',1,[a,(a[0],42.7)],.5)                # the GND pins of the row reach the large copper area below it
if __name__=='__main__':
    # every wire of one net against every other wire, hole and pad of the same board
    from shapely.geometry import LineString, Point
    from shapely.strtree import STRtree
    tot=0
    for bd in q.OFF:
        S=lambda x,y:q.S(bd,x,y)
        I=[(n,(l,),LineString([S(a,b),S(c,e)]).buffer(w/2)) for z,n,l,a,b,c,e,w in SEG if z==bd]+[(n,(0,1),Point(S(x,y)).buffer(.25)) for z,n,x,y in VIA if z==bd]; m0=len(I)
        I+=[(p['pins'].get(k['n']),(0,1) if k['mask']==3 else (0,),k['poly']) for p in d.PARTS if p['board']==bd for k in p['pads']]
        T=STRtree([g for *_,g in I]); bad={}
        for i,(n,l,g) in enumerate(I[:m0]):
            for j in T.query(g.buffer(.16)):
                m,k,h=I[j]
                if j!=i and (m!=n or n is None) and set(l)&set(k):
                    D=g.distance(h)
                    if D<.1499: c=q.home(bd,g).centroid; bad[(n,m)]=(round(D,3),round(c.x,2),round(c.y,2),l)
        print(bd,'wires',sum(s[0]==bd for s in SEG),'holes',sum(v[0]==bd for v in VIA),'too close',len(bad)); [print('  ',k,v) for k,v in sorted(bad.items(),key=str)[:40]]
