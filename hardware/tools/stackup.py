# Writes the layers and colours into both boards: 1.6 mm, two copper layers, purple, white print, gold
import design as d
def stackup(p,mask,copper,core,finish='ENIG',material='FR4',cover=.01,name='core'):
    s=open(p).read(); L=lambda n,t,th,x='':f'      (layer "{n}" (type "{t}") (thickness {th}){x})\n'
    k='    (stackup\n      (layer "F.SilkS" (type "Top Silk Screen") (color "White"))\n      (layer "F.Paste" (type "Top Solder Paste"))\n'+f'      (layer "F.Mask" (type "Top Solder Mask") (color "{mask}") (thickness {cover}))\n'+L('F.Cu','copper',copper)+L('dielectric 1',name,core,f' (material "{material}") (epsilon_r 4.5) (loss_tangent 0.02)')+L('B.Cu','copper',copper)+f'      (layer "B.Mask" (type "Bottom Solder Mask") (color "{mask}") (thickness {cover}))\n'+f'      (layer "B.Paste" (type "Bottom Solder Paste"))\n      (layer "B.SilkS" (type "Bottom Silk Screen") (color "White"))\n      (copper_finish "{finish}")\n      (dielectric_constraints no)\n    )\n'
    assert s.count('  (setup\n')==1
    if '(stackup' not in s: open(p,'w').write(s.replace('  (setup\n','  (setup\n'+k,1))
[stackup(f'../{d.NAME}{x}.kicad_pcb','#3A1D6BE6',.035,1.51) for x in('','-case')]; print('stackup ok')
