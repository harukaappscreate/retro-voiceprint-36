"""3D pictures (Blender's bpy).  python3 scene.py out.png view open_deg samples w h [glow list json]"""
import bpy, sys, math, os, json
from mathutils import Matrix, Vector
from geom import *
HERE=os.path.dirname(os.path.abspath(__file__)); U=.1
TEX=os.path.join(HERE,'..','tex',os.environ.get('COLOR','purple'))
RGB=dict(green=(24,68,51),purple=(60,36,96),black=(28,28,31),blue=(20,46,104),red=(134,22,29))[os.environ.get('COLOR','purple')]
bpy.ops.wm.read_factory_settings(use_empty=True); sc=bpy.context.scene
_m={}
def srgb(c): return tuple(((x/255)/12.92 if x/255<=.04045 else ((x/255+.055)/1.055)**2.4) for x in c)
def img(p,cs='sRGB'): i=bpy.data.images.load(p); i.colorspace_settings.name=cs; return i
def flat(name,col,met=0,rough=.5,emit=0,ecol=None):
    if name in _m: return _m[name]
    m=bpy.data.materials.new(name); m.use_nodes=True; b=m.node_tree.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value=(*srgb(col),1); b.inputs['Metallic'].default_value=met; b.inputs['Roughness'].default_value=rough
    if emit: b.inputs['Emission Color'].default_value=(*srgb(ecol or col),1); b.inputs['Emission Strength'].default_value=emit
    _m[name]=m; return m
def tmat(name):
    if 't_'+name in _m: return _m['t_'+name]
    m=bpy.data.materials.new(name); m.use_nodes=True; nt=m.node_tree; b=nt.nodes['Principled BSDF']
    c=nt.nodes.new('ShaderNodeTexImage'); c.image=img(f'{TEX}/{name}_c.png'); c.extension='EXTEND'
    r=nt.nodes.new('ShaderNodeTexImage'); r.image=img(f'{TEX}/{name}_m.png','Non-Color'); r.extension='EXTEND'
    s=nt.nodes.new('ShaderNodeSeparateColor'); nt.links.new(c.outputs[0],b.inputs['Base Color']); nt.links.new(r.outputs[0],s.inputs[0])
    nt.links.new(s.outputs[0],b.inputs['Metallic']); nt.links.new(s.outputs[1],b.inputs['Roughness'])
    bp=nt.nodes.new('ShaderNodeBump'); bp.inputs['Strength'].default_value=.3; bp.inputs['Distance'].default_value=.004
    nt.links.new(s.outputs[2],bp.inputs['Height']); nt.links.new(bp.outputs[0],b.inputs['Normal']); _m['t_'+name]=m; return m
def screenmat(path,power):
    m=bpy.data.materials.new('screen'); m.use_nodes=True; nt=m.node_tree; b=nt.nodes['Principled BSDF']
    c=nt.nodes.new('ShaderNodeTexImage'); c.image=img(path); c.interpolation='Closest'; nt.links.new(c.outputs[0],b.inputs['Emission Color']); b.inputs['Base Color'].default_value=(.004,.004,.004,1)
    b.inputs['Emission Strength'].default_value=power; b.inputs['Roughness'].default_value=.12; return m
MASKM=lambda:flat('mask',RGB,0,.42)
EDGE=lambda:flat('fr4e',(150,128,78),0,.7)
root=bpy.data.objects.new('root',None); sc.collection.objects.link(root)
def mtx(M): 
    m=Matrix([list(map(float,r)) for r in M]); m[0][3]*=U; m[1][3]*=U; m[2][3]*=U; return m
def plate(name,poly,M,front=None,back=None,bounds=None,bbounds=None,t=T,z0=-T,edge=None):
    cu=bpy.data.curves.new(name,'CURVE'); cu.dimensions='2D'; cu.fill_mode='BOTH'; cu.extrude=t/2*U
    for p in (list(poly.geoms) if poly.geom_type=='MultiPolygon' else [poly]):
        for ring in [p.exterior]+list(p.interiors):
            pts=list(ring.coords)[:-1]; s=cu.splines.new('POLY'); s.points.add(len(pts)-1); s.use_cyclic_u=True
            for q,pt in zip(s.points,pts): q.co=(pt[0]*U,pt[1]*U,0,1)
    ob=bpy.data.objects.new(name,cu); sc.collection.objects.link(ob); dg=bpy.context.evaluated_depsgraph_get(); me=bpy.data.meshes.new_from_object(ob.evaluated_get(dg)); bpy.data.objects.remove(ob)
    ob=bpy.data.objects.new(name,me); sc.collection.objects.link(ob)
    for v in me.vertices: v.co.z+=(z0+t/2)*U
    me.materials.clear()
    for m in (front or MASKM(), back or MASKM(), edge or EDGE()): me.materials.append(m)
    if not me.uv_layers: me.uv_layers.new()
    uv=me.uv_layers.active.data; bf=bounds or poly.bounds; bb=bbounds or bf
    for f in me.polygons:
        f.use_smooth=False; f.material_index=0 if f.normal.z>.5 else 1 if f.normal.z<-.5 else 2
        bx=bf if f.normal.z>0 else bb
        for li in f.loop_indices:
            c=me.vertices[me.loops[li].vertex_index].co; uv[li].uv=((c.x/U-bx[0])/(bx[2]-bx[0]),(c.y/U-bx[1])/(bx[3]-bx[1]))
    ob.matrix_world=mtx(M); ob.parent=root; return ob
def on(bd,u,v,h,deg): M=np.eye(4); M[:3,3]=(u,v,h); return matrix(bd,deg)@M
def boxo(n,bd,u,v,z,du,dv,h,mat,deg,r=0): return plate(n,rbox(-du/2,-dv/2,du/2,dv/2,r) if r else box(-du/2,-dv/2,du/2,dv/2),on(bd,u,v,z,deg),mat,mat,t=h,z0=0,edge=mat)
def cyl(n,bd,u,v,z,r,h,mat,deg,k=24): return plate(n,Point(0,0).buffer(r,k),on(bd,u,v,z,deg),mat,mat,t=h,z0=0,edge=mat)
def dome(bd,u,v,z,r,h,mat,deg): 
    for i,(a,b) in enumerate(((1,.55),(.86,.8),(.6,1))): cyl('dome',bd,u,v,z,r*a,h*b,mat,deg)
def build(deg,glow=None,screen=None,power=1.0,off=()):
    blk=flat('ic',(26,26,29),0,.5); steel=flat('steel',(196,196,192),1,.28); solder=flat('solder',(206,206,200),1,.3); gold=flat('gold',(230,184,104),1,.26); white=flat('pas',(168,146,112),0,.5)
    B=dict(front=(-79,-1,79,102),lid=(-LID['hw'],0,LID['hw'],100),back=(-79,10,79,93),top=(-79,0,79,RY-C),side=(-2,-12,57,106),grip=(-W2-1,-3,W2+1,GRIP['h']+1))
    ks={k['ch']:n for n,k in enumerate(keys())}
    for n,p in PIECES.items():
        if n in off: continue
        M=matrix(n,deg); q=p['poly']; f=b=None; bd=bk=None; e=None
        if n=='front': f,bd=tmat('front'),B['front']
        elif n=='bezel': f,bd=tmat('bezel'),(LCD['ax']-8,LCD['az']-6,LCD['ax']+66,LCD['az']+49); e=gold
        elif n=='voice': f,bd=tmat('voice'),(-76,3,76,96)
        elif n=='lid': f,bd=tmat('lidin'),B['lid']; b=tmat('lidout'); bk=(-LID['hw'],LID['top'],LID['hw'],LID['top']-100)
        elif n=='back': f,bd=tmat('back'),B['back']
        elif n=='top': f,bd=tmat('top'),B['top']
        elif n=='sideR': f,bd=tmat('sideR'),B['side']
        elif n=='sideL': f,bd=tmat('sideL'),(-57,-12,2,106)
        elif n.startswith('grip'): f=b=tmat('grip'); bd=B['grip']; bk=(W2+1,-3,-W2-1,GRIP['h']+1); e=gold if n=='grip2' else None
        elif n.startswith('slope'): f,bd=tmat('slope'),(-78.6,-C*r2+.7,78.6,C*r2-.7)
        elif n.startswith('ear'): f=b=gold
        elif n.startswith('key'):
            f=tmat('caps'); i=ks[n[3:]]; k=keys()[i]
            if i<30: x=(i%10)*12+6; y=72-((i//10)*12+6)
            else: x=2+k['w']/2; y=72-42 if i==30 else 72-54
            bd=(-x,-y,120-x,72-y)
        if n=='lid': bk=(-LID['hw'],100-0,LID['hw'],0)    # seen from outside the picture stands upright when closed
        plate(n,q,M,f,b,bd,bk,edge=e)
    ob=bpy.data.objects.get('lid')
    # tabs: solder where they leave the sides
    for y,z,an,w,_ in SLOTS:
        for s in(-1,1):
            c_,s_=math.cos(an),math.sin(an); F=np.eye(4); F[:3,0]=(0,c_,s_); F[:3,1]=(0,-s_,c_); F[:3,2]=(1,0,0); F[:3,3]=(s*OUT,y,z)
            for d in(-1.3,1.3):
                G_=np.eye(4); G_[:3,3]=(0,d,0 if s>0 else -.45); plate('sld',box(-w/2+.3,-.5,w/2-.3,.5),lean_matrix()@F@G_,solder,solder,t=.45,z0=0,edge=solder)
    for p in PARTS:
        bd,u,v,du,dv,h,k,n=p['board'],p['u'],p['v'],p['du'],p['dv'],p['h'],p['kind'],p['name']
        if k=='module':
            boxo(n,bd,u,v,0,du,dv,.8,flat('modpcb',(20,20,22),0,.45),deg); boxo('can',bd,u,v-3.2,.8,15.8,17.6,2.4,steel,deg,.6)
            for i in range(7): boxo('ant',bd,u-6+2*i,v+9.3,.8,.5,3.2,.05,gold,deg)
        elif k=='sw': boxo(n,bd,u,v,0,6,6,3.4,blk,deg); boxo('swt',bd,u,v,3.4,5.4,5.4,.12,steel,deg); cyl('st',bd,u,v,3.4,1.75,SWH-3.4,blk,deg)
        elif k=='pas':
            big=du>dv; boxo(n,bd,u,v,0,du,dv,h,white,deg)
            for s in(-1,1): boxo('end',bd,u+(s*du*.38 if big else 0),v+(0 if big else s*dv*.38),-.001,du*.26 if big else du*1.02,dv*1.02 if big else dv*.26,h*1.02,solder,deg)
        elif k=='conn': boxo(n,bd,u,v,0,du,dv,h,flat('conn',(30,28,27),0,.5),deg); 
        elif k=='usb': boxo(n,bd,u,v,0,9.0,3.2,h,steel,deg,1.5); boxo('hole',bd,u,v,h,7.9,2.2,.02,flat('hole',(8,8,8),0,.9),deg,1.05)
        elif k=='pot': boxo(n,bd,u,v,0,du,dv,h,flat('potb',(70,72,76),.6,.4),deg); cyl('shaft',bd,u,v,h,3,9.0,steel,deg); cyl('knob',bd,u,v,h+2.0,7.2,2,gold,deg,48); cyl('knob',bd,u,v,h+4.0,6.6,8.0,blk,deg,48); boxo('mark',bd,u,v+4.2,h+12,.8,4.4,.08,gold,deg)
        elif k=='tact': boxo(n,bd,u,v,0,du,dv,h-.5,steel,deg); boxo('b',bd,u,v,h-.5,3,2,.8,flat('red',(172,40,36),0,.5),deg,.6)
        else:
            boxo(n,bd,u,v,.1,du*(.72 if du>5 and 'reader' not in n else .94),dv*(1 if 'reader' not in n else .7),h-.1,blk,deg)
    for i,(u,v) in enumerate(POST): cyl('post',"front",u,v,0,2.75,7.0,steel,deg,6); cyl('ph','front',u,v,7,2.85,1.65,steel,deg); cyl('hp','front',u,v,8.65,1.0,.03,blk,deg,6)
    for u,v in MAGNETS: cyl('mag','lid',u,LID['top']-v,0,2.5,2.0,steel,deg)
    for u,v in VOICE_BOLT: cyl('vb','front',u,v,0,2.85,1.5,gold,deg); cyl('hv','front',u,v,1.5,1.0,.03,blk,deg,6)
    for s in(-1,1):
        F=np.eye(4); F[:3,0]=(0,s,0); F[:3,1]=(0,0,1); F[:3,2]=(s,0,0); F[:3,3]=(s*OUT,*PIV); plate('hs',Point(0,0).buffer(2.85,24),lean_matrix()@F,gold,gold,t=1.65,z0=0,edge=gold); plate('hx',Point(0,0).buffer(1.0,6),lean_matrix()@F,blk,blk,t=.03,z0=1.65,edge=blk)
        G_=np.eye(4); G_[:3,2]=(1,0,0); G_[:3,0]=(0,1,0); G_[:3,1]=(0,0,1); G_[:3,3]=(EAR_X+T if s>0 else -IN,*PIV); plate('sp',Point(0,0).buffer(2.6,24),lean_matrix()@G_,gold,gold,t=IN-EAR_X-T,z0=0,edge=gold)
    # pin row on the front
    for x,z in pins(): cyl('pin','front',x,z,0,.62,.7,solder,deg,8)
    # screen
    w=box(-28.8,-21.6,28.8,21.6); sm=screenmat(screen,power) if screen else flat('dark',(5,5,7),0,.12)
    plate('screen',w,on('front',LCD['ax']+28.8,LCD['az']+21.6,-T-.25,deg),sm,blk,t=.1,z0=-.1,edge=blk); boxo('lcd','front',LCD['x0']+LCD['w']/2,LCD['z0']+25,-T-.4-3.3,LCD['w'],50,3.2,blk,deg)
    cyl('spk','front',*SPK,-T-5.8,14,5.2,blk,deg,48)
    # bars: a thin sheet just over the glass fibre that shines
    for i in range(36):
        g=0 if glow is None else glow[i]
        if g<=0: continue
        nm=f'glow{round(g,2)}'; plate('bar',bar_poly(i,-.05),on('front',0,0,.012,deg),flat(nm,(255,150,40),0,.6,emit=float(os.environ.get('LAMP','1.1'))*g,ecol=(255,138,10)),t=.01,z0=0)
    # flat cable from the lid to the brain
    c=[lid_matrix(deg)@np.array([0,T+1.4,LID['top']-81.5,1]),lid_matrix(deg)@np.array([0,T+1.0,LID['top']-90,1]),lid_matrix(deg)@np.array([0,T+1.6,LID['top']-96.5,1]),np.array([0,9.5,-3.4 if deg<60 else -.6,1]),np.array([0,11.6,-1.5,1]),np.array([0,11.8,1.6,1])]
    c=[(lean_matrix()@p)[1:3] for p in c]
    from scipy.interpolate import splprep,splev
    tck,_=splprep(np.array(c).T,s=0,k=3); yy,zz=splev(np.linspace(0,1,40),tck)
    me=bpy.data.meshes.new('ffc'); vs=[(s*3.5*U,y*U,z*U) for y,z in zip(yy,zz) for s in(-1,1)]; me.from_pydata(vs,[],[(2*i,2*i+1,2*i+3,2*i+2) for i in range(39)]); ob=bpy.data.objects.new('ffc',me); sc.collection.objects.link(ob); me.materials.append(flat('ffc',(34,33,34),0,.35)); ob.parent=root
def world(bg=(206,198,184),env=(.95,.92,.88),estr=.55,lights=1.0,floor=True):
    w=bpy.data.worlds.new('w'); sc.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(*env,1); w.node_tree.nodes['Background'].inputs[1].default_value=estr
    # what the gold mirrors is brighter than what lights the room, so metal reads as metal
    nt=w.node_tree; bg1=nt.nodes['Background']; bg2=nt.nodes.new('ShaderNodeBackground'); bg2.inputs[0].default_value=(1,.95,.86,1); bg2.inputs[1].default_value=float(os.environ.get('GLOSS',str(max(estr,.95)))); lp=nt.nodes.new('ShaderNodeLightPath'); mx=nt.nodes.new('ShaderNodeMixShader')
    nt.links.new(lp.outputs['Is Glossy Ray'],mx.inputs[0]); nt.links.new(bg1.outputs[0],mx.inputs[1]); nt.links.new(bg2.outputs[0],mx.inputs[2]); nt.links.new(mx.outputs[0],nt.nodes['World Output'].inputs[0])
    if floor:
        # floor that turns up into a wall far behind
        n=24; pr=[(-400,0)]+[(26,0)]+[(26+16*math.sin(a),16-16*math.cos(a)) for a in np.linspace(0,math.pi/2,n)]+[(42,300)]
        me=bpy.data.meshes.new('floor'); vs=[(s*400,y,z) for y,z in pr for s in(-1,1)]; me.from_pydata(vs,[],[(2*i,2*i+1,2*i+3,2*i+2) for i in range(len(pr)-1)]); ob=bpy.data.objects.new('floor',me); sc.collection.objects.link(ob); ob.location.z=float(os.environ.get('FLOORZ','0')); me.materials.append(flat('floor',bg,0,.55))
        for p in me.polygons: p.use_smooth=True
    def area(loc,to,size,power,col=(1,1,1)):
        l=bpy.data.lights.new('a','AREA'); l.size=size; l.energy=power*lights; l.color=col; o=bpy.data.objects.new('a',l); sc.collection.objects.link(o); o.visible_camera=False; o.location=loc; o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler()
    area((-24,-18,30),(0,-2,5),14,3600,(1,.95,.88)); area((28,-16,20),(0,0,6),12,1300,(.86,.93,1)); area((6,20,30),(0,2,8),10,1500,(1,.96,.9)); area((0,-44,14),(0,0,6),14,420); area((10,-34,24),(3,-6,1),10,900,(1,.97,.93))
def camera(loc,to,lens):
    c=bpy.data.cameras.new('c'); c.lens=lens; o=bpy.data.objects.new('c',c); sc.collection.objects.link(o); o.location=[x*U for x in loc]; o.rotation_euler=(Vector([x*U for x in to])-o.location).to_track_quat('-Z','Y').to_euler(); sc.camera=o
    if os.environ.get('DOF'): c.dof.use_dof=True; c.dof.focus_distance=float(os.environ['DOF']); c.dof.aperture_fstop=float(os.environ.get('FST','5.6'))
    return o
def render(path,w,h,spp):
    r=sc.render; r.engine='CYCLES'; sc.cycles.device='CPU'; sc.cycles.samples=spp; sc.cycles.use_denoising=True; sc.cycles.denoiser='OPENIMAGEDENOISE'; sc.cycles.max_bounces=7; sc.cycles.sample_clamp_indirect=4
    r.resolution_x=w; r.resolution_y=h; r.resolution_percentage=100; sc.view_settings.view_transform=os.environ.get('VT','Khronos PBR Neutral'); sc.view_settings.look='AgX - Medium High Contrast' if os.environ.get('VT','Khronos PBR Neutral')=='AgX' else 'None'; sc.view_settings.exposure=float(os.environ.get('EXPO','0.1'))
    r.image_settings.file_format='PNG'; r.filepath=os.path.abspath(path); r.use_persistent_data=True; bpy.ops.render.render(write_still=True)
def explode():
    mv={'sideR':(90,0,0),'sideL':(-90,0,0),'top':(0,0,46),'grip1':(0,-18,78),'grip2':(0,0,78),'grip3':(0,18,78),'slope1':(0,96,30),'back':(0,150,0),'slope2':(0,110,-6),'bottom':(0,0,-34),'bezel':(0,-34,0),'voice':(0,66,0)}
    lidn={'ffc','mag','swt','st'}
    for o in list(root.children):
        n=o.name.split('.')[0]; d=mv.get(n)
        if n in('sld',): d=(0,0,-9000)
        elif n in('hs','hx','sp') and abs(o.matrix_world.translation.x/U)>60: x=o.matrix_world.translation.x; d=((95 if x>0 else -95) if n!='sp' else (48 if x>0 else -48),0,0)
        elif n in('J4 USB-C','RV1 volume','SW BIRTH','U8 3','U9 USB guard','F1 fuse','D1 guard','shaft','knob','mark','b','hole') : d=mv['back']
        elif n in('J2 display','U5 lamp driver'): d=mv['voice']
        elif n=='bar': d=(0,0,0)
        elif n in('screen','lcd'): d=(0,30,0)
        elif n=='spk': d=(0,30,0)
        elif n in('vb','hv'): d=(0,-20,0)
        elif n in lidn or n=='lid' or n.startswith(('key','ear','SW ','U6','U7','J3')):
            d=(0,-58,-26)
            if n.startswith('key'): d=(0,-60,2)
        if d: o.matrix_world=Matrix.Translation(Vector(d)*U)@o.matrix_world
VIEWS=dict(explode=((-520,-560,310),(0,18,50),58),hero=((-215,-520,262),(0,-19,50),70),front=((0,-620,250),(0,-18,52),72),back=((-245,-500,215),(0,12,64),70),closed=((-300,-430,190),(0,15,64),70),side=((-420,-60,95),(0,-10,55),60),close=((-60,-190,130),(14,0,58),50),top=((0,-60,520),(0,-20,40),60))
if __name__=='__main__':
    out,view,deg,spp,w,h=sys.argv[1],sys.argv[2],float(sys.argv[3]) if sys.argv[3]!='open' else OPEN,int(sys.argv[4]),int(sys.argv[5]),int(sys.argv[6])
    glow=json.loads(sys.argv[7]) if len(sys.argv)>7 else None
    if glow==1: glow=[1.0]*36
    mood=os.environ.get('MOOD','day')
    build(deg,glow,os.environ.get('SCREEN',os.path.join(HERE,'..','tex','screen.png')) if glow else None,float(os.environ.get('SPOW','1.1')))
    if mood=='day': world()
    elif mood=='dusk': world((128,116,124),(.80,.78,.90),.5,1.45)
    else: world((52,50,58),(.5,.55,.75),.22,.5)
    if view=='explode': explode()
    if view=='back': root.rotation_euler[2]=math.pi; root.location=(0,2.6,0)
    camera(*VIEWS[view]); render(out,w,h,spp)
