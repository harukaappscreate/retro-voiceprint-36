"""placed.py - writes data/placed.json: every part of the four boards with its place, read back from the finished KiCad board (millimetres of its own board, y up), with the size of its body."""
import json, pcbnew, design as d, place as q
b=pcbnew.LoadBoard('../'+d.NAME+'.kicad_pcb'); T=pcbnew.ToMM; out=[]
HIGH={'ESP32-S3-WROOM-1_no_radio':3.2,'SOIC-8_5.23x5.23mm_P1.27mm':2.16,'TQFN-16-1EP_3x3mm_P0.5mm_EP1.23x1.23mm':.8,'QFN-28-1EP_4x4mm_P0.4mm_EP2.3x2.3mm':.8,'TSSOP-24_4.4x7.8mm_P0.65mm':1.2,'SOT-23':1.12,'SOT-23-5':1.45,'SOT-23-6':1.45,'C_0603_1608Metric':.9,'C_0805_2012Metric':1.4,'R_0603_1608Metric':.55,'LED_0603_1608Metric':.8,
 'Fuse_1812_4532Metric':1.2,'D_SMF':1.1,'Omron_XF2M-4015-1A_1x40-1MP_P0.5mm_Horizontal':2.0,'Wuerth_68610614422_1x06_P1.0mm':2.6,'USB_C_GCT_USB4120-03-C':6.5,'Bourns_PTV09A-4':6.8,'SW_SPST_TL3342':2.5,'SW_Wuerth_430182050816':5.0}
by={p['ref']:p for p in d.PARTS}
for f in b.GetFootprints():
    r=f.GetReference()
    if r not in by: continue
    p=by[r]; x,y=T(f.GetPosition().x)-30,T(f.GetPosition().y)-40; ox,oy=q.OFF[p['board']]; n=str(f.GetFPID().GetLibItemName()); xs=[];ys=[]
    for s in f.GraphicalItems():
        if s.GetLayer()==pcbnew.F_Fab and s.GetClass() in('MGRAPHIC','FP_SHAPE'): B=s.GetBoundingBox(); w=T(s.GetWidth())/2; xs+=[T(B.GetLeft())-30+w-ox,T(B.GetRight())-30-w-ox]; ys+=[d.PH-T(B.GetTop())+40-w-oy,d.PH-T(B.GetBottom())+40+w-oy]
    e=dict(ref=r,board=p['board'],value=f.GetValue(),fp=n,x=round(x-ox,3),y=round(d.PH-y-oy,3),rot=round(f.GetOrientationDegrees()%360,1),height=HIGH.get(n,0))
    if xs and n in HIGH: e['body']=[round(v,2) for v in(min(xs),min(ys),max(xs),max(ys))]
    out.append(e)
out.sort(key=lambda e:(e['ref'].rstrip('0123456789'),int(e['ref'].lstrip('ABCDEFGHIJKLMNOPQRSTUVWXYZ'))))
json.dump(out,open('../../data/placed.json','w'),indent=0); bad=[(e['ref'],e['x'],e['y'],by[e['ref']]['pos']) for e in out if max(abs(e['x']-by[e['ref']]['pos'][0]),abs(e['y']-by[e['ref']]['pos'][1]))>.002]
print(len(out),'parts; not where design.py says:',bad); print('no size:',sorted({e['fp'] for e in out if 'body' not in e})); print([(e['ref'],e.get('body'),e['height']) for e in out if e['ref'] in('U1','J1','J2','J3','J4','RV1','SW35','SW1','U5','J7')])
