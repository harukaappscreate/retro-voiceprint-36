# Symbols and footprints. The standard ones are copied from KiCad 7, so they look the same in every version of KiCad.
# My own, from the makers' drawings: USB4120 (upright USB-C), the 6-way flat-cable connector, the key switch, pads for wires and pins.
import os, shutil, copy, uuid, random, json
from sexp import *
import libinfo, design as d
OUT='../lib/'; LB=d.L; PT=OUT+LB+'.pretty/'; shutil.rmtree(PT,ignore_errors=True); os.makedirs(PT); S=Sym; SRC='../lib/src/'
_R=random.Random(36); U=lambda:str(uuid.UUID(int=_R.getrandbits(128),version=4))
own=[]
for l,n in d.SRC_SYM:
    q=copy.deepcopy(libinfo.resolve(l,n))
    for p in find(q,'property'):
        if p[1]=='Footprint' and p[2]: p[2]=LB+':'+p[2].split(':')[-1]
    if n=='MAX98357A':                    # its thermal pad has no type in the standard symbol, and KiCad warns about that
        def fix(x):
            for e in x:
                if isinstance(e,list) and e: (e.__setitem__(1,S('passive')) if e[0]=='pin' and str(e[1])=='unspecified' else fix(e))
        fix(q)
    own.append(q)
open(OUT+LB+'.kicad_sym','w').write(dump([S('kicad_symbol_lib'),[S('version'),S('20220914')],[S('generator'),S('kicad_symbol_editor')],*own])+'\n')
ln=lambda x1,y1,x2,y2,ly,w:[S('fp_line'),[S('start'),x1,y1],[S('end'),x2,y2],[S('stroke'),[S('width'),w],[S('type'),S('solid')]],[S('layer'),ly],[S('tstamp'),S(U())]]
rect=lambda x0,y0,x1,y1,ly,w:[ln(*a,ly,w) for a in ((x0,y0,x1,y0),(x1,y0,x1,y1),(x1,y1,x0,y1),(x0,y1,x0,y0))]
circ=lambda x,y,r,ly,w=0,fill='solid':[S('fp_circle'),[S('center'),x,y],[S('end'),round(x+r,3),y],[S('stroke'),[S('width'),w],[S('type'),S('solid')]],[S('fill'),S(fill)],[S('layer'),ly],[S('tstamp'),S(U())]]
tx=lambda k,v,x,y,s=1:[S('fp_text'),S(k),v,[S('at'),x,y],[S('layer'),'F.Fab'],[S('effects'),[S('font'),[S('size'),s,s],[S('thickness'),s*.15]]],[S('tstamp'),S(U())]]
def pad(n,t,shape,x,y,w,h,layers,drill=None,extra=()): return [S('pad'),str(n),S(t),S(shape),[S('at'),round(x,4),round(y,4)],[S('size'),w,h]]+([[S('drill'),*drill]] if drill else [])+[[S('layers'),*layers],*extra,[S('tstamp'),S(U())]]
FCM=('F.Cu','F.Mask'); FCP=('F.Cu','F.Paste','F.Mask'); ALL=('*.Cu','*.Mask'); RR=lambda r:([S('roundrect_rratio'),r],)
own3d=lambda n:[S('model'),'${KIPRJMOD}/lib/'+LB+'.3dshapes/'+n+'.wrl',[S('offset'),[S('xyz'),0,0,0]],[S('scale'),[S('xyz'),1,1,1]],[S('rotate'),[S('xyz'),0,0,0]]]
def fp(n,desc,body,attr=('smd',)): open(PT+n+'.kicad_mod','w').write(dump([S('footprint'),n,[S('version'),S('20221018')],[S('generator'),S('pcbnew')],[S('layer'),'F.Cu'],[S('descr'),desc],[S('attr'),*[S(a) for a in attr]],tx('reference','REF**',0,-1.2),tx('value',n,0,1.2),*body])+'\n')
HAND=('exclude_from_pos_files','exclude_from_bom'); ART=('board_only','exclude_from_pos_files','exclude_from_bom')
def take(l,n,src=None,new=None,descr=None,mod=None):
    q=parse(open(src or f'/usr/share/kicad/footprints/{l}.pretty/{n}.kicad_mod').read())[0]; q[1]=new or n
    q=[x for x in q if not(isinstance(x,list) and x and (x[0]=='zone' or str(x[0]).startswith('fp_') and x[0]!='fp_text' and find1(x,'layer')[1]=='F.SilkS'))]
    if descr: find1(q,'descr')[1]=descr
    if mod: q=mod(q)
    s=dump(q)+'\n'; open(PT+(new or n)+'.kicad_mod','w').write(s.replace('SignParts',LB))
def usb():
    """GCT drawing USB4120 Rev. A6. The socket stands upright, its mouth looks away from the board. Row A in front (y > 0 here), row B behind"""
    b=[]; col={'1':0,'4':3,'5':4,'6':5,'7':6,'8':7,'9':8,'12':11}
    for r,sy,sx in(('A',1,1),('B',-1,-1)):
        for k,i in col.items(): b.append(pad(r+k,'smd','rect',sx*(-2.75+.5*i),sy*.87,.30,.72,FCP))
    for x in(-2.75,2.75):
        for y in(-2.15,2.15): b.append(pad('S1','thru_hole','oval',x,y,1.35,.85,ALL,(S('oval'),1.1,.6)))
    for x in(-3.75,3.75): b.append(pad('','np_thru_hole','circle',x,0,.52,.52,ALL,(.52,)))
    b+=rect(-4.47,-1.58,4.47,1.58,'F.Fab',.1)+rect(-4.8,-2.9,4.8,2.9,'F.CrtYd',.05)
    fp('USB_C_GCT_USB4120-03-C','Upright USB-C socket, USB 2.0, 16 contacts (GCT USB4120-03-C)',b,('smd',))
def ffc6():
    b=[pad(i+1,'smd','rect',i-2.5,-1.35,.6,2.2,FCP) for i in range(6)]+[pad('MP','smd','rect',s*5.15,1.15,1.7,2.6,FCP) for s in(-1,1)]
    b+=rect(-6.5,-1.35,6.5,4.25,'F.Fab',.1)+rect(-7,-2.95,7,4.75,'F.CrtYd',.05)
    fp('Wuerth_68610614422_1x06_P1.0mm','Connector for a flat cable, 6 ways, 1 mm, contacts below, mouth towards +y (Wuerth 68610614422; same row as 68611214422 of the KiCad library)',b)
def switch():
    q=lambda f:[x for x in f if not(isinstance(x,list) and x and x[0]=='model')]
    take('',"SW",SRC+'SW_Wuerth_430182095816.kicad_mod','SW_Wuerth_430182050816','Wuerth 430182050816, 6 x 6 mm, height 5.0 mm. Pads 1.55 x 1.3 mm at +-3.975, +-2.25. Upper pair = contacts 1 and 3 of the maker (joined inside) = pad 1, lower pair = contacts 2 and 4 = pad 2',q)
OWN={'USB_C_GCT_USB4120-03-C':usb,'Wuerth_68610614422_1x06_P1.0mm':ffc6,'SW_Wuerth_430182050816':switch,
 'ESP32-S3-WROOM-1_no_radio':lambda:take('','E',SRC+'ESP32-S3-WROOM-1_no_radio.kicad_mod','ESP32-S3-WROOM-1_no_radio'),'Bourns_PTV09A-4':lambda:take('','E',SRC+'Bourns_PTV09A-4.kicad_mod','Bourns_PTV09A-4'),
 'Pad_1.4mm':lambda:fp('Pad_1.4mm','Round test pad, 1.4 mm',[pad(1,'smd','circle',0,0,1.4,1.4,FCM),circ(0,0,.95,'F.CrtYd',.05,'none')],HAND),
 'Pad_2mm':lambda:fp('Pad_2mm','Round pad to touch with a wire, 2 mm',[pad(1,'smd','circle',0,0,2,2,FCM),circ(0,0,1.25,'F.CrtYd',.05,'none')],HAND),
 'PinHeader_1x14_P2.54mm':lambda:fp('PinHeader_1x14_P2.54mm','14 pins, 2.54 mm. The origin is the middle of the row, pin 1 at the left',[pad(i+1,'thru_hole','rect' if i==0 else 'circle',(i-6.5)*2.54,0,1.7,1.7,ALL,(1.0,)) for i in range(14)]+rect(-18,-1.3,18,1.3,'F.Fab',.1)+rect(-18.2,-1.5,18.2,1.5,'F.CrtYd',.05),HAND+('through_hole',)),
 'Wires_1x08_P2.54mm':lambda:fp('Wires_1x08_P2.54mm','8 holes for wires, 2.54 mm. The origin is the middle of the row, wire 1 at the left',[pad(i+1,'thru_hole','rect' if i==0 else 'circle',(i-3.5)*2.54,0,1.8,1.8,ALL,(1.0,)) for i in range(8)]+rect(-10.3,-1.4,10.3,1.4,'F.CrtYd',.05),HAND+('through_hole',)),
 'Speaker_Pads':lambda:fp('Speaker_Pads','2 holes for the wires of the speaker, which is glued behind the board. 1 = red (+), 2 = black (-)',[pad(i+1,'thru_hole','rect' if i==0 else 'circle',(i-.5)*2.54,0,1.8,1.8,ALL,(1.0,)) for i in range(2)]+rect(-2.7,-1.4,2.7,1.4,'F.CrtYd',.05),HAND+('through_hole',))}
for f in d.SRC_FP:
    l,n=f.split(':'); OWN[n]() if l==LB else take(l,n)
# ---- only on the board
def hole(n,dia,desc): fp(n,desc,[pad('','np_thru_hole','circle',0,0,dia,dia,ALL,(dia,))],ART)
hole('Tooling_3mm',3.0,'Hole of 3 mm in the frame, for the factory'); hole('Hole_M3',3.2,'Hole for an M3 screw, no copper'); take('Fiducial','Fiducial_1mm_Mask2mm')
for sh,W_,H_ in(('A',d.PW,d.PH),('B',*json.load(open(d.D+'panel_B.json'))['size'])):
    B=json.load(open(d.D+f'panel_{sh}.json'))['bite_holes']; fp('Bites_'+sh,f'{len(B)} holes of 0.5 mm where the pieces of sheet {sh} break apart',[pad('','np_thru_hole','circle',round(x,3),round(H_-y,3),.5,.5,ALL,(.5,)) for x,y in B],ART)
fp('Bolt_M3','Hole for an M3 screw with a gold ring on both sides',[pad(1,'thru_hole','circle',0,0,6.2,6.2,ALL,(3.2,))],ART); fp('Bolt_M3_small','Hole for an M3 screw with a smaller gold ring on both sides',[pad(1,'thru_hole','circle',0,0,5.0,5.0,ALL,(3.2,))],ART); fp('Speaker_hole','Hole of 1.4 mm for the sound, with a gold ring',[pad(1,'thru_hole','circle',0,0,2.1,2.1,ALL,(1.4,))],ART)
for w in(6,8,11,12,4.6): l=round(w+1.3,2); fp(f'Slot_{w}',f'Plated slot {l} x 1.9 mm for a tab of {w} mm, gold on both sides',[pad(1,'thru_hole','oval',0,0,round(l+1.7,2),3.6,ALL,(S('oval'),l,1.9))],ART)
for k,e in(('sym','kicad_sym'),('fp','pretty')): open(f'../{k}-lib-table','w').write(f'({k}_lib_table\n  (version 7)\n  (lib (name "{LB}")(type "KiCad")(uri "${{KIPRJMOD}}/lib/{LB}.{e}")(options "")(descr "{d.TITLE}"))\n)\n')
print(len(os.listdir(PT)),'footprints',len(own),'symbols')
