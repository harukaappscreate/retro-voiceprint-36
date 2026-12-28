"""How strong is the lid magnet at the sensor?  Disc 5 x 2 mm, Br 1.17 T (N35), charge model, no steel nearby."""
from geom import *
BR=1.17; R_=2.5; H_=2.0; HALL=[p for p in PARTS if p['name'].startswith('U4')][0]
def disc(p,z0,s):                       # field of a charged disc at p (mm), in mT
    n=24; r=(np.arange(n)+.5)/n*R_; a=np.linspace(0,2*np.pi,48,endpoint=False); rr,aa=np.meshgrid(r,a); q=np.stack([rr*np.cos(aa),rr*np.sin(aa),np.full_like(rr,z0)],-1); dA=rr*(R_/n)*(2*np.pi/48); d=p-q; return s*BR*1000/(4*np.pi)*(d*(dA/np.linalg.norm(d,axis=-1)**3)[...,None]).sum((0,1))
def at(deg,mags):
    S_=(matrix('front',0)@np.array([HALL['u'],HALL['v'],HALL['h']*.6,1]))[:3]; nrm=matrix('front',0)[:3,2]; B=np.zeros(3)
    for u,v in mags:
        M=matrix('lid',deg)@np.array([[1,0,0,u],[0,1,0,LID['top']-v],[0,0,1,0],[0,0,0,1]]); p=(np.linalg.inv(M)@np.array([*S_,1]))[:3]; b=disc(p,H_,1)+disc(p,0,-1); B+=M[:3,:3]@b
    return abs(B@nrm)
if __name__=='__main__':
    print('closed, corner magnet only: %.1f mT'%at(0,[POST[1]])); print('with the one in front of the sensor: '+', '.join('%g deg %.1f mT'%(d,at(d,MAGNETS)) for d in(0,2,4,6,8,12,20)))
