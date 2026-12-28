// init/synth.c of esp32-xnu (haruka_apps, MIT), carried over line by line. The tables come from the C file (synth_tables.json).
import TB from './synth_tables.json';
const N=TB.names, P={}; N.forEach((n,i)=>P[n]=i); const T=TB.table, COS=TB.cos, ONE=16384, Q=Math.trunc, FS=80;
export const RATE=8000, HELLO=TB.hello;
function cosQ(f){ if(f<=0) return ONE; if(f>=4000) return -ONE; const pos=Q(f*128*256/4000); let ix=pos>>8, fr=pos&255, neg=0; if(ix>=64){ neg=1; ix=128-ix; if(ix>0&&fr>0){ ix--; fr=256-fr; } } const a=COS[ix], b=ix<64?COS[ix+1]:0, v=a+(((b-a)*fr)>>8); return neg?-v:v; }
function rad(bw){ if(bw<=0) return ONE; if(bw>1600) bw=1600; const x=Q(bw*6434/1000), x2=(x*x)>>15, x3=Q(x2*x/(3*ONE)); return Math.min(16300,Math.max(4000,ONE-x+x2-x3)); }
const mac=(a,x,b,y,c,z)=>Math.floor((a*x+b*y+c*z)/ONE)|0;
export function render(segs){
  const out=new Int16Array(segs.reduce((s,g)=>s+g[1]*FS,0)); let pos=0;
  const c=[500,1500,2500,100,140,200,2000,500,0,0,0,0]; let f0=122, phase=0, pg=0, rng=0x13579BDF|0;
  const y=[0,0,0,0,0,0], bn={x1:0,x2:0,y1:0,y2:0,r:0,g:0,a1:0,a2:0};
  segs.forEach(([ph,frames,hz],si)=>{ const next=si+1<segs.length?segs[si+1][0]:0; let t=T[ph].slice();
    if(ph===P.H&&next>=P.A&&next<=P.AX){ const v=T[next]; t[0]=v[0]; t[1]=v[1]; t[2]=v[2]; t[3]=v[3]+50; t[4]=v[4]+50; t[5]=v[5]+50; }
    const tf=hz>0?hz:f0, sharp=ph>=P.B_CL||ph===P.SIL||ph===P.S||ph===P.SH||ph===P.F||ph===P.H, ramp=Math.min(sharp?1:2,frames);
    for(let f=0;f<frames;f++){ const rem=f<ramp?ramp-f:1; for(let i=0;i<12;i++) c[i]+=Q((t[i]-c[i])/rem); f0+=Q((tf-f0)/(frames-f));
      const co=[0,1,2].map(i=>{ const r=rad(c[3+i]), k=cosQ(c[i]), a1=(r*k)>>13, a2=-((r*r)>>14); return [ONE-a1-a2,a1,a2]; });
      const [, , , , , , nf,nb,vcd,noi,asp,gain]=c, uN=noi>15, uA=asp>15, uV=vcd>15; if(uN){ const r=rad(nb), k=cosQ(nf); bn.r=r; bn.g=ONE-r; bn.a1=(r*k)>>13; bn.a2=-((r*r)>>14); }
      const inc=Q(f0*65536/RATE);
      if(!uV&&!uA&&!uN){ for(let n=0;n<FS;n++){ y[0]=Math.imul(y[0],15)>>4; y[2]=Math.imul(y[2],15)>>4; y[4]=Math.imul(y[4],15)>>4; out[pos++]=0; } y[1]=y[3]=y[5]=0; bn.x1=bn.x2=bn.y1=bn.y2=0; pg=0; }
      else for(let n=0;n<FS;n++){ let e=0; if(uV){ phase+=inc; if(phase>=65536) phase-=65536; const p=phase>>6; let g; if(p<580) g=Q(p*(1160-p)/110); else if(p<720){ const d=720-p; g=Q(d*d/6); } else g=0; const d=g-pg; pg=g; e=(d*vcd)>>8; }
        let ns=0; if(uA||uN){ rng^=rng<<13; rng^=rng>>>17; rng^=rng<<5; ns=((rng>>>16)<<16)>>16; } if(uA) e+=(ns*asp)>>13;
        const y1=mac(co[0][0],e,co[0][1],y[0],co[0][2],y[1]); y[1]=y[0]; y[0]=y1; const y2=mac(co[1][0],y1,co[1][1],y[2],co[1][2],y[3]); y[3]=y[2]; y[2]=y2; const y3=mac(co[2][0],y2,co[2][1],y[4],co[2][2],y[5]); y[5]=y[4]; y[4]=y3;
        let o=y3; if(uN){ const nx=ns>>3, bx=(nx-Math.floor(bn.r*bn.x2/ONE))|0, by=mac(bn.g,bx,bn.a1,bn.y1,bn.a2,bn.y2); bn.x2=bn.x1; bn.x1=nx; bn.y2=bn.y1; bn.y1=by; o=(o+(Math.imul(by,noi)>>8))|0; }
        o=Math.imul(o,gain)>>9; out[pos++]=o>26000?26000:o<-26000?-26000:o; } } });
  return out; }
export function fnv(pcm){ let h=0x811C9DC5; for(const s of pcm) for(const b of[s&255,(s>>8)&255]){ h^=b; h=Math.imul(h,0x01000193); } return (h>>>0).toString(16).padStart(8,'0'); }
const isV=c=>c!==''&&'aiueo'.includes(c), V=c=>({a:P.A,i:P.I,u:P.U,e:P.E,o:P.O}[c]??P.A);
export function parse(text){ const s=text.toLowerCase(), o=[], CAP=160, at=i=>s[i]||'', p=(ph,f,hz)=>{ if(o.length<CAP) o.push([P[ph]??ph,f,hz]); }; let i=0; p('SIL',4,126);
  const pair={k:[['K_CL',5],['K_BR',2]],g:[['G_CL',4],['G_BR',2]],n:[['N',5]],m:[['M',5]],h:[['H',5]],r:[['RJ',3]],b:[['B_CL',4],['B_BR',2]],p:[['P_CL',5],['P_BR',2]],j:[['J_CL',4],['J_BR',5]]};
  while(i<s.length&&o.length+6<CAP){ const c=at(i), c1=at(i+1), c2=c1?at(i+2):'';
    if(c===' '||c==='\t'){ p('SIL',8,120); i++; continue; } if(c===','||c===';'){ p('SIL',14,118); i++; continue; } if(c==='.'||c==='!'||c==='?'){ p('SIL',20,110); i++; continue; }
    const n=o.length, f=n<6?132:n<14?128:118, w=s.slice(i,i+3);
    if(c===c1&&!isV(c)&&c!=='n'&&c>='a'&&c<='z'){ p('SIL',9,f); i++; continue; } if(w==='tch'){ p('CH_CL',10,f); i++; continue; }
    if(c==='n'&&(c1==='n'||(!isV(c1)&&c1!=='y'))){ p('NN',9,f); i+=(c1==='n'&&!isV(c2)&&c2!=='y')?2:1; continue; }
    if(['sha','shu','sho','shi'].includes(w)){ p('SH',9,f); p(V(c2),10,f); i+=3; continue; }
    if(['cha','chu','cho','chi'].includes(w)){ p('CH_CL',5,f); p('CH_BR',7,f); p(V(c2),9,f); i+=3; continue; }
    if(w==='tsu'){ p('TS_CL',5,f); p('TS_BR',7,f); p('U',9,f); i+=3; continue; }
    if(c1==='y'&&isV(c2)){ (pair[c]||[]).forEach(([a,b])=>p(a,b,f)); p('Y',5,f); p(V(c2),10,f); i+=3; continue; }
    if(isV(c)){ p(V(c),11,f); i++; continue; }
    if(isV(c1)){ const m={k:pair.k,g:pair.g,s:[[c1==='i'?'SH':'S',9]],z:[[c1==='i'?'ZH':'Z',8]],j:pair.j,t:c1==='i'?[['CH_CL',5],['CH_BR',6]]:c1==='u'?[['TS_CL',5],['TS_BR',6]]:[['T_CL',5],['T_BR',2]],d:[['D_CL',4],['D_BR',2]],n:[['N',6]],h:[[c1==='u'?'F':'H',7]],f:[['F',8]],b:pair.b,p:pair.p,m:[['M',6]],y:[['Y',6]],r:[['RJ',3]],w:[['W',5]],l:[['L',5]]}[c]||[]; m.forEach(([a,b])=>p(a,b,f)); p(V(c1),c2===''?15:10,c2===''?110:f); i+=2; continue; }
    i++; }
  p('SIL',8,108); if(o.length>=2) o[o.length-2][2]=108; return o; }
// one level per bar: how many of its lamps are lit, from the middle outwards
export function levels(pcm,bars){ const n=pcm.length, r=bars.map((_,i)=>{ let s=0,a=Math.floor(n*i/36),b=Math.floor(n*(i+1)/36); for(let k=a;k<b;k++) s+=pcm[k]*pcm[k]; return Math.sqrt(s/Math.max(1,b-a)); }), m=Math.max(...r,1); return bars.map((h,i)=>Math.max(1,Math.min(h,Math.round(h*Math.pow(r[i]/m,.7))))); }
