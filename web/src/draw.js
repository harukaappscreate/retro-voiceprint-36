// the amber screen (320 x 240, font8x8) and the 36 bars, on two small canvases
import F from './font.json'; import G from './geo.json'; import {m} from './machine.js';
const GL=F.map(h=>h.match(/../g).map(v=>parseInt(v,16))), A='#ffb028', D='#966014', H='#ffd682';
function text(c,s,x,y,col){ c.fillStyle=col; for(let i=0;i<s.length;i++){ const g=GL[s.charCodeAt(i)-32]; if(!g) continue; for(let r=0;r<8;r++) for(let b=0;b<8;b++) if(g[r]&(128>>b)) c.fillRect(x+i*8+b,y+r,1,1); } }
const STRIP=184;
export function screen(c){ c.fillStyle=m.on?'#060402':'#050506'; c.fillRect(0,0,320,240); if(!m.on) return;
  const rows=m.lines.slice(); if(m.mode!=='birth'&&m.mode!=='compute'&&m.mode!=='speak'){ let s='> '+m.typed+'_'; while(s.length){ rows.push([s.slice(0,38),1]); s=s.slice(38); } }
  rows.slice(-17).forEach(([s,h],r)=>text(c,s,8,8+r*10,h?H:A));
  c.fillStyle=D; c.fillRect(8,STRIP,304,1); c.fillRect(8,234,304,1);
  if(m.mode==='birth'){ text(c,m.clock+' OF 11:58',8,194,H); text(c,m.insn.toFixed(1)+' MILLION INSTRUCTIONS',8,206,A); c.fillStyle=D; c.fillRect(8,222,304,4); c.fillStyle=A; c.fillRect(8,222,304*m.birth,4); return; }
  if(!m.pcm){ c.fillRect(8,209,304,1); return; } const p=m.pcm,n=p.length;
  for(let x=0;x<304;x++){ const f=x/304; if(f>m.prog){ c.fillStyle=D; c.fillRect(8+x,209,1,1); continue; } let lo=0,hi=0; for(let k=Math.floor(n*f),e=Math.floor(n*(x+1)/304);k<e;k+=3){ if(p[k]<lo) lo=p[k]; if(p[k]>hi) hi=p[k]; } const u=Math.round(hi*22/26000), v=Math.round(-lo*22/26000); c.fillStyle=m.play>=0&&f<=m.play?H:A; c.fillRect(8+x,209-u,1,u+v+1); } }
export const LX0=-74, LZ0=G.barz-19, LW=148, LH=38, PX=8; // the lamp picture in mm
export function lamps(c){ c.clearRect(0,0,LW*PX,LH*PX); c.lineCap='round';
  for(let i=0;i<36;i++){ const g=m.glow[i], F0=G.barh[i]; c.globalAlpha=.88; c.strokeStyle='#4a3d28'; c.lineWidth=2.3*PX; c.beginPath(); c.moveTo((G.barx[i]-LX0)*PX,LH*PX/2-(F0/2-1.2)*PX); c.lineTo((G.barx[i]-LX0)*PX,LH*PX/2+(F0/2-1.2)*PX+.01); c.stroke(); if(g<.012) continue; const x=(G.barx[i]-LX0)*PX, y=LH*PX/2, full=G.barh[i], h=Math.min(full,Math.max(1,m.lit[i])*G.barp-.8), s=Math.max(.01,h/2-G.barw/2)*PX;
    const line=(w,a,col)=>{ c.globalAlpha=a; c.strokeStyle=col; c.lineWidth=w*PX; c.beginPath(); c.moveTo(x,y-s); c.lineTo(x,y+s); c.stroke(); };
    line(7.6,.07*g,'#ff8a1e'); line(5.2,.12*g,'#ff8a1e'); line(3.4,.20*g,'#ff8a1e'); line(2.4,Math.min(1,.30+g*1.3),'#ff9a34'); line(1.5,Math.min(1,g*1.05),'#ffd08a'); }
  c.globalAlpha=1; }
