"""The picture on the 320 x 240 screen: the text cells of the firmware (font8x8) and the wave strip, in amber."""
import re, os, sys, json, wave, struct
from PIL import Image
HERE=os.path.dirname(os.path.abspath(__file__))
def glyphs():
    src=open(os.environ.get('FONT_RS',os.path.join(HERE,'..','software','voicebox','src','font.rs'))).read()
    rows=re.findall(r'\[\s*((?:0x[0-9A-Fa-f]{2}\s*,\s*){7}0x[0-9A-Fa-f]{2}\s*),?\s*\]',src); return [[int(v,16) for v in re.findall(r'0x([0-9A-Fa-f]{2})',r)] for r in rows]
G=glyphs()
AMBER=(255,176,40); DIM=(150,96,20); BG=(6,4,2); HI=(255,214,130)
def draw(lines,prog=1.0,play=None,samples=None):
    im=Image.new('RGB',(320,240),BG); px=im.load()
    for r,(txt,c) in enumerate(lines[-17:]):
        for i,ch in enumerate(txt[:38]):
            g=G[ord(ch)-32] if 32<=ord(ch)<32+len(G) else G[0]
            for y in range(8):
                for x in range(8):
                    if g[y]&(0x80>>x): px[8+i*8+x,8+r*10+y]=c
    if samples:
        n=len(samples); 
        for x in range(8,312): px[x,184]=DIM; px[x,234]=DIM
        for x in range(8,312):
            f=(x-8)/304
            if f>prog: px[x,209]=DIM; continue
            a=samples[int(n*f):max(int(n*f)+1,int(n*(x-7)/304))]; lo=min(a)*22//26000; hi=max(a)*22//26000
            c=HI if play is not None and f<=play else AMBER
            for y in range(209-hi,209-lo+1): px[x,min(233,max(185,y))]=c
    return im
def pcm():
    w=wave.open(os.path.join(HERE,'..','data','hello.wav')); return struct.unpack('<%dh'%w.getnframes(),w.readframes(w.getnframes()))
TALK=[('hello from haruka_apps',AMBER),('> hello',HI),('hello, haruka_apps. I am Darwin 25.5.0',AMBER),(' on ESP32-S3.',AMBER),('> ',HI)]
if __name__=='__main__':
    print(len(G)); draw(TALK,1,1,pcm()).save(sys.argv[1] if len(sys.argv)>1 else os.path.join(HERE,'..','tex','screen.png'))
