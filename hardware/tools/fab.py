# Files for the factory: Gerber, drill, positions, parts list, notes. One folder and one zip for each sheet
import subprocess, os, csv, shutil, glob, zipfile, design as d
P='../'; O=P+'manufacturing/'; shutil.rmtree(O,ignore_errors=True); r=lambda *a:subprocess.run(['kicad-cli',*a],capture_output=True,text=True,check=True)
for n,k in((d.NAME,'sheet_A'),(d.NAME+'-case','sheet_B')):
    os.makedirs(O+k+'/gerber'); G=O+k+'/gerber/'
    r('pcb','export','gerbers',P+n+'.kicad_pcb','-o',G,'-l','F.Cu,B.Cu,'+('F.Paste,' if k=='sheet_A' else '')+'F.SilkS,'+('B.SilkS,' if k=='sheet_A' else '')+'F.Mask,B.Mask,Edge.Cuts','--use-drill-file-origin')
    r('pcb','export','drill',P+n+'.kicad_pcb','-o',G,'--format','excellon','--excellon-separate-th','--drill-origin','plot','--generate-map','--map-format','gerberx2')
    z=zipfile.ZipFile(O+k+f'/{n}_gerbers.zip','w',zipfile.ZIP_DEFLATED); [z.write(x,os.path.basename(x)) for x in sorted(glob.glob(G+'*'))]; z.close()
r('pcb','export','pos',P+d.NAME+'.kicad_pcb','-o',O+'pos.tmp','--format','csv','--units','mm','--side','front','--use-drill-file-origin')
B=[x for x in csv.DictReader(open(d.D+'bom.csv')) if x['soldered by']=='factory']; buy={y for x in B for y in x['ref'].split()}; q=[x for x in csv.reader(open(O+'pos.tmp'))]; os.remove(O+'pos.tmp'); body=[x for x in q[1:] if x[0] in buy]; assert {x[0] for x in body}==buy,buy^{x[0] for x in body}
with open(O+f'sheet_A/{d.NAME}_positions.csv','w',newline='') as f: w=csv.writer(f); w.writerow(['Ref','Value','Package','X mm','Y mm','Rotation','Side']); w.writerows(body)
with open(O+f'sheet_A/{d.NAME}_bom.csv','w',newline='') as f:
    w=csv.writer(f); w.writerow(['Refs','Qty','What','Package','Manufacturer','MPN','Side','Stock seen','Notes']); w.writerows([[x['ref'],x['qty'],x['what'],x['package'],x['maker'],x['part number'],'top',(x['stock seen']+' at ' if x['seen at'] else '')+x['seen at'],x['note']] for x in B])
open(O+'ORDER_NOTES.txt','w').write('''RETRO VOICEPRINT 36 - what to write in the order (rev %s, %s)

Two orders. One machine needs one sheet A and one sheet B.

SHEET A   170.4 x 388 mm, four boards with parts on ONE side
   2 layers, FR-4, 1.6 mm, 1 oz.  Solder mask: purple, both sides.  Print: white, both sides.  Surface: ENIG (immersion gold).
   Panel by customer: 4 different boards, held by 19 bridges with 0.5 mm holes, 0.35 mm between two holes.
   Smallest line 0.15 mm, smallest gap 0.15 mm.  Smallest hole 0.2 mm in a 0.5 mm pad.
   Parts: 229 pieces, 26 kinds, all on the front. Positions in millimetres, the origin is the lower left corner of the sheet, y up.
   J4 (upright USB-C): its legs end inside the 1.6 mm board. Please put enough paste on the four plated slots, or solder them by hand.
   RV1 (volume) goes through the board.
   NOT put in by the factory: display, loudspeaker, flat cable, the 14 pins (J5, J6), the 8 wires (J7, J8), magnets.

SHEET B   229.6 x 308.4 mm, 44 pieces of the case, NO parts
   2 layers, FR-4, 1.6 mm, 1 oz.  Purple, white print, ENIG.  Panel by customer: 44 pieces of the case (41 different ones), held by 74 bridges.
   24 plated slots 1.9 mm wide: please keep them open and gold. The tabs of the other pieces are soldered into them.

THE 36 WINDOWS on the board with the long bars (sheet A, lower end): NO copper, NO solder mask and NO print there, on both sides.
   This is on purpose. Light shines through the bare glass fibre. Please do not fill them.

The large gold areas on both sheets are on purpose, too.
''' % (d.REV,d.DATE))
for x in sorted(glob.glob(O+'**',recursive=True)):
    if os.path.isfile(x): print(os.path.getsize(x),x[len(O):])
