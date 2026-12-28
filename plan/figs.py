"""Drawings for the README, all words in English.  python3 figs.py  ->  ../images/section.png, wiring.png, birth.png, boards.png"""
import os, sys, json, math, struct, wave
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
from matplotlib.path import Path; from matplotlib.patches import PathPatch, FancyBboxPatch, Rectangle, Circle, FancyArrowPatch
from matplotlib import font_manager as fm
from geom import *
O=os.path.join(HERE,'..','images'); os.makedirs(O,exist_ok=True); fm.fontManager.addfont(os.path.join(HERE,'fonts','Michroma-Regular.ttf')); MI=fm.FontProperties(fname=os.path.join(HERE,'fonts','Michroma-Regular.ttf')); plt.rcParams['font.family']='DejaVu Sans'
INK='#2a2333'; PUR='#4a2a78'; GOLD='#a87a1e'; PAPER='#ffffff'; GREY='#6f6776'; AMB='#c4700a'; SOFT='#efeaf4'
def patch(p,**k):
    v=[];c=[]
    for q in (p.geoms if p.geom_type=='MultiPolygon' else [p]):
        for r in [q.exterior]+list(q.interiors): a=np.array(r.coords); v+=a.tolist(); c+=[Path.MOVETO]+[Path.LINETO]*(len(a)-2)+[Path.CLOSEPOLY]
    return PathPatch(Path(v,c),**k)
def section():
    f,ax=plt.subplots(1,2,figsize=(12.6,6.2),gridspec_kw=dict(width_ratios=[1,1.75])); f.patch.set_facecolor(PAPER)
    for a,deg in zip(ax,(0,OPEN)):
        L=lean_matrix(); P=lambda y,z:(L@np.array([0,y,z,1]))[1:3]
        a.add_patch(PathPatch(Path([P(y,z) for y,z in SD.exterior.coords]),fc=SOFT,ec=GREY,lw=1))
        def bar(n,lo,hi,col=PUR,z0=-T,z1=0,ec=INK):
            M=matrix(n,deg); q=[M@np.array([0,v,h,1]) for v,h in((lo,z0),(hi,z0),(hi,z1),(lo,z1))]; a.add_patch(PathPatch(Path([(p[1],p[2]) for p in q]+[(q[0][1],q[0][2])]),fc=col,ec=ec,lw=.7)); return q
        for n,lo,hi in(('front',0,101),('voice',4.5,91.5),('top',.3,42.7),('slope1',-5.8,5.8),('back',11,91.8),('slope2',-5.8,5.8),('bottom',-42.7,-16),('grip2',0,27)): bar(n,lo,hi)
        bar('lid',0,100,'#8d6a24')
        for k in(67.4,55.0,42.6,30.2): bar('lid',k-3,k+3,'#222222',0,3.4); bar('lid',k-5.4,k+5.4,'#b98a2e',5.1,6.7)
        bar('front',64.2,89.8,'#9a9a98',0,3.2); bar('front',49.5,99.5,'#26232b',-T-3.6,-T-.2); bar('front',62.5,90.5,'#777777',-T-5.8,-T-.5); bar('voice',12,41,'#e08a1e',0,.8); bar('front',.8,6.4,'#222222',0,2.6); bar('back',34.4,37.6,'#b3b3b0',0,6.5); bar('back',30,42,'#333333',8.8,18.8)
        q=(lean_matrix()@np.array([0,*PIV,1]))[1:3]; a.add_patch(Circle(q,1.6,fc='white',ec=INK,lw=1.2,zorder=5)); a.plot([-120,75],[0,0],color=GREY,lw=1.4); a.set_aspect('equal'); a.axis('off')
        def say(t,n,v,h,dx,dy,ha='left'): p=matrix(n,deg)@np.array([0,v,h,1]); a.annotate(t,(p[1],p[2]),(p[1]+dx,p[2]+dy),fontsize=10.5,color=INK,ha=ha,va='center',arrowprops=dict(arrowstyle='-',color=GREY,lw=.8,shrinkB=0))
        if deg==0: a.set_xlim(-46,96); a.set_ylim(-6,146); a.set_title('closed',fontsize=14,color=INK); say('handle, three boards',"grip2",20,0,14,6); say('lid = keyboard','lid',50,0,-14,-26,'right'); say('back wall','back',70,0,14,8)
        else: a.set_xlim(-100,112); a.set_ylim(-6,146); a.set_title('open, the lid turns 103.4 degrees',fontsize=14,color=INK); say('ESP32-S3','front',77,3.2,-26,10,'right'); say('display','front',96,-3.4,32,30); say('loudspeaker','front',72,-7,34,-2); say('144 lamps, 2.54 mm behind','voice',28,.8,-42,16,'right'); say('flat cable','front',3.6,2.6,-38,30,'right'); say('keys','lid',55,6.7,-24,18,'right'); say('volume','back',36,18.8,2,30); say('USB-C','back',36,6.5,10,-24)
    f.tight_layout(); f.savefig(f'{O}/section.png',dpi=110,facecolor=PAPER); plt.close(f)
def wiring():
    f,a=plt.subplots(figsize=(12.6,6.9)); f.patch.set_facecolor(PAPER); a.set_xlim(0,126); a.set_ylim(0,69); a.axis('off')
    def bd(x,y,w,h,t,s): a.add_patch(FancyBboxPatch((x,y),w,h,boxstyle='round,pad=0,rounding_size=1.2',fc=SOFT,ec=PUR,lw=1.6,zorder=-1)); a.text(x+1.6,y+h-2.6,t,fontproperties=MI,fontsize=12.5,color=PUR,va='center'); a.text(x+w-1.6,y+h-2.6,s,fontsize=10,color=GREY,va='center',ha='right')
    def bx(x,y,w,h,t,s='',c='white'): a.add_patch(Rectangle((x,y),w,h,fc=c,ec=INK,lw=1)); a.text(x+w/2,y+h/2+(1.35 if s else 0),t,ha='center',va='center',fontsize=10.5,color=INK,weight='bold'); s and a.text(x+w/2,y+h/2-1.6,s,ha='center',va='center',fontsize=9.3,color=INK,linespacing=1.15)
    def ln(p,t='',at=None,c=GOLD): a.plot([q[0] for q in p],[q[1] for q in p],color=c,lw=2,solid_capstyle='round',zorder=0); t and a.text(*at,t,fontsize=9.3,color=INK,ha='center',va='center',bbox=dict(fc='white',ec='none',pad=1.2))
    bd(1,33,72,35,'FRONT','the brain'); bd(80,33,45,35,'VOICE','behind the bars'); bd(1,2,58,25,'KEYS','the lid'); bd(66,2,59,25,'BACK','the wall')
    bx(26,39,22,20,'ESP32-S3','two cores, 240 MHz\n8 MB + 16 MB inside',c='#e9d7ae'); bx(4,50,17,10,'birth memory','16 MB flash'); bx(4,37,17,9,'lid sensor','magnet switch'); bx(53,47,17,12,'amplifier','2 W loudspeaker\n8 kHz, 16 bit'); bx(84,49,19,11,'display','320 x 240'); bx(84,36,19,10,'lamp driver','18 lines'); bx(107,36,15,24,'144 lamps','36 bars\n1.4 mA each,\nset by a resistor')
    bx(5,6,15,13,'2 key readers','TCA9555'); bx(26,6,30,13,'32 keys','34 switches'); bx(70,6,15,13,'USB-C','5 V, fuse,\nguard'); bx(89,6,13,13,'3.3 V',''); bx(106,6,16,13,'volume,\nBIRTH','')
    ln([(21,55),(26,55)],'SPI',(23.5,57)); ln([(21,41.5),(26,41.5)]); ln([(48,53),(53,53)],'I2S',(50.5,55)); ln([(48,42.5),(84,42.5)],'14 pins',(76.5,42.5)); ln([(93.5,46),(93.5,49)]); ln([(103,41),(107,41)]); ln([(34,39),(34,29.5),(12.5,29.5),(12.5,19)],'flat cable, 6 ways',(24,29.8)); ln([(20,12.5),(26,12.5)]); ln([(42,39),(42,30.2),(77.5,30.2),(77.5,19)],'8 wires',(62.5,30.2)); ln([(85,12.5),(89,12.5)]); ln([(95.5,19),(95.5,30.2),(77.5,30.2)]); ln([(114,19),(114,30.2),(95.5,30.2)])
    f.tight_layout(); f.savefig(f'{O}/wiring.png',dpi=110,facecolor=PAPER); plt.close(f)
def birth():
    f,a=plt.subplots(figsize=(12.6,4.3)); f.patch.set_facecolor(PAPER); a.set_xlim(0,126); a.set_ylim(0,43); a.axis('off')
    def bx(x,y,w,h,t,s,c): a.add_patch(FancyBboxPatch((x,y),w,h,boxstyle='round,pad=0,rounding_size=1',fc=c,ec=INK,lw=1)); a.text(x+w/2,y+h-3,t,ha='center',va='center',fontsize=11,weight='bold',color=INK); a.text(x+w/2,y+(h-5)/2,s,ha='center',va='center',fontsize=9.8,color=INK,linespacing=1.3)
    ar=lambda p,q,c=INK:a.add_patch(FancyArrowPatch(p,q,arrowstyle='-|>',mutation_scale=14,color=c,lw=1.6))
    a.text(1,39.5,'The first time',fontsize=12.5,color=PUR,weight='bold',va='center'); a.text(1,15.6,'Every other time',fontsize=12.5,color=PUR,weight='bold',va='center')
    bx(1,21,30,15,'start','the kernel runs from\nits first instruction',SOFT); bx(38,21,34,15,'129 million instructions','about 12 and a half minutes\n(measured on another board)','#e9d7ae'); bx(79,21,22,15,'the voice is ready','it says its name',SOFT); bx(107,21,18,15,'save','up to 8.1 MB,\n30 to 60 s',SOFT)
    bx(1,1,30,11.5,'start','read the marks',SOFT); bx(38,1,34,11.5,'wake','fetch only the pages it touches','#e9d7ae'); bx(79,1,46,11.5,'it says its name','about 2 seconds after the power (calculated)',SOFT)
    for x0,x1,y in((31,38,28.5),(72,79,28.5),(101,107,28.5),(31,38,6.7),(72,79,6.7)): ar((x0+.4,y),(x1-.4,y))
    ar((116,21),(60,12.7),AMB)
    f.tight_layout(); f.savefig(f'{O}/birth.png',dpi=110,facecolor=PAPER); plt.close(f)
def boards():
    import cv2
    A,B=cv2.imread('/tmp/look_A_front.png'),cv2.imread('/tmp/look_B_front.png'); H_=2600; k=H_/A.shape[0]; A=cv2.resize(A,None,fx=k,fy=k,interpolation=cv2.INTER_AREA); B=cv2.resize(B,None,fx=k,fy=k,interpolation=cv2.INTER_AREA); g_=60; o=np.full((H_+2*g_,A.shape[1]+B.shape[1]+3*g_,3),255,np.uint8); o[g_:g_+A.shape[0],g_:g_+A.shape[1]]=A; o[g_+H_-B.shape[0]:g_+H_,2*g_+A.shape[1]:2*g_+A.shape[1]+B.shape[1]]=B; s=2000/o.shape[1]; o=cv2.resize(o,None,fx=s,fy=s,interpolation=cv2.INTER_AREA); cv2.imwrite(f'{O}/boards.jpg',o,[cv2.IMWRITE_JPEG_QUALITY,90]); os.makedirs(HERE+'/../docs/img',exist_ok=True); cv2.imwrite(HERE+'/../docs/img/boards.jpg',cv2.resize(o,(1600,round(o.shape[0]*.8)),interpolation=cv2.INTER_AREA),[cv2.IMWRITE_JPEG_QUALITY,85]); print(o.shape)
if __name__=='__main__': section(); wiring(); birth(); os.path.exists('/tmp/look_A_front.png') and boards()
