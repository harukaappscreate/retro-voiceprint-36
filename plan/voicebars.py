"""The 36 bars on the face, made from the real recording of the voice (captures/.../audio_01_hello.wav).
144 lamps are shared out so that every bar has 1..8 and the shape follows the loudness of the voice."""
import wave, struct, json, sys, os
HERE=os.path.dirname(os.path.abspath(__file__)); WAV=os.path.join(HERE,'..','data','hello.wav')
N=36; LAMPS=144; MAXN=8
def pcm(p=WAV):
    w=wave.open(p); assert (w.getframerate(),w.getsampwidth(),w.getnchannels())==(8000,2,1)
    return struct.unpack('<%dh'%w.getnframes(),w.readframes(w.getnframes()))
def fnv(p):
    h=0x811C9DC5
    for b in struct.pack('<%dh'%len(p),*p): h=((h^b)*0x01000193)&0xFFFFFFFF
    return h
def loud(p):
    # 99th percentile of |x| in each of the 36 equal parts: louder than the mean, calmer than the peak
    out=[]
    for i in range(N):
        s=sorted(abs(v) for v in p[len(p)*i//N:len(p)*(i+1)//N]); out.append(s[int(len(s)*.99)-1])
    return out
def bars(p):
    a=loud(p); g=lambda e,k:[max(1,min(MAXN,round(k*(v/max(a))**e))) for v in a]
    best=None
    for e in [x/100 for x in range(45,131)]:
        for k in [x/20 for x in range(100,241)]:
            b=g(e,k)
            if sum(b)==LAMPS and max(b)==MAXN:
                c=abs(e-.8)+abs(k-8)/20
                if best is None or c<best[0]: best=(c,e,k,b)
    return best
if __name__=='__main__':
    p=pcm(); print(len(p),hex(fnv(p))); c,e,k,b=bars(p); print('exponent',e,'gain',k,'sum',sum(b)); print(b)
    json.dump(dict(samples=len(p),fnv32=hex(fnv(p)),bars=b,exponent=e,gain=k),open(os.path.join(HERE,'..','data','bars.json'),'w'))
