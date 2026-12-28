"""frames -> motion.gif, with what it says underneath"""
from PIL import Image, ImageDraw, ImageFont; import glob, os
G='../out/gif/'; W,H=760,536; F=ImageFont.truetype('fonts/Michroma-Regular.ttf',21); J=ImageFont.truetype('fonts/Michroma-Regular.ttf',15)
WORDS=[('hello,',4,45),('haruka',59,102),('apps.',107,141),('I',161,179),('am',182,200),('Darwin.',204,256)]
def bar(im,word=None,text=None):
    o=Image.new('RGB',(W,H+52),(66,56,70)); o.paste(im.convert('RGB'),(0,0)); d=ImageDraw.Draw(o)
    if text: d.text((W/2,H+26),text,font=J,fill=(240,230,236),anchor='mm')
    else:
        w=[d.textlength(x[0]+' ',font=F) for x in WORDS]; x=(W-sum(w))/2
        for i,(t,a,b) in enumerate(WORDS): d.text((x,H+26),t,font=F,fill=(255,207,124) if i==word else (206,194,204) if word is not None and i<word or word==-2 else (126,112,130),anchor='lm'); x+=w[i]
    return o
A=[Image.open(f) for f in sorted(glob.glob(G+'a*.png'))]; B=[Image.open(f) for f in sorted(glob.glob(G+'b*.png'))]; assert len(A)==12 and len(B)==34,(len(A),len(B))
fr=[(bar(A[0],text='OPEN THE LID'),1300)]+[(bar(a,text='OPEN THE LID'),70) for a in A[1:-1]]+[(bar(A[-1],text='IT TELLS YOU ITS NAME, IN ITS OWN VOICE'),900)]
for i,b in enumerate(B):
    c=i/12*100; k=[j for j,w in enumerate(WORDS) if c>=w[1]-4]; fr.append((bar(b,word=max(k) if k else -1),83))
fr[-1]=(bar(B[-1],word=-2),2600)
pal=fr[20][0].quantize(200,method=Image.Quantize.MEDIANCUT); sm=Image.new('RGB',(W,(H+52)*3)); [sm.paste(fr[k][0],(0,n*(H+52))) for n,k in enumerate((0,24,40))]; pal=sm.quantize(255,method=Image.Quantize.MEDIANCUT)
q=[f.quantize(palette=pal,dither=Image.Dither.FLOYDSTEINBERG) for f,_ in fr]; q[0].save('../images/open.gif',save_all=True,append_images=q[1:],duration=[t for _,t in fr],loop=0,optimize=True); print(len(fr),'frames',os.path.getsize('../images/open.gif')//1024,'KiB',sum(t for _,t in fr)/1000,'s')
s=Image.new('RGB',(W*3,(H+52)*2)); [s.paste(fr[k][0],(W*(n%3),(H+52)*(n//3))) for n,k in enumerate((0,6,12,18,32,45))]; s.save('../out/gif_sheet.png')
