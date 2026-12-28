// what the little computer does. No drawing here, only its state, so that the 3D page and the flat page share it.
import {render,parse,levels,HELLO,RATE} from './synth.js'; import SES from './session.json'; import G from './geo.json';
export const BARS=G.bars, HELLO_SEC=11.7, HELLO_N=21120, BIRTH_INSN=127.06;
const WAKE=[['hello from haruka_apps',0],['> hello',1],['hello, haruka_apps. I am Darwin 25.5.0 on ESP32-S3.',0]];
// what the real board answered on 25 December 2026 (captures/talk_20261225_112753Z/session.log)
const UNAME=['Darwin 25.5.0','Darwin Kernel Version 25.5.0: Fri Dec 25 04:45:40 UTC 2026; haruka_apps:xnu-12377.121.6/RELEASE_ARM64_VMAPPLE'], MEM=['free: not available','total: 49152 KiB','usermem: 23392 KiB','wired: not available'];
const WORDS=[['hello,',4,45],['haruka',59,102],['apps.',107,141],['I',161,179],['am',182,200],['Darwin.',204,256]];
export const m={on:false,mode:'off',lines:[],typed:'',pcm:null,lev:BARS.slice(),lit:new Float32Array(36),glow:new Float32Array(36),prog:0,play:-1,real:false,words:null,word:-1,say:'',clock:'',birth:0,insn:0};
const hook={speak:null,stop:null,note:null}; export const wire=h=>Object.assign(hook,h);
const hello=render(HELLO); let t0=0, dur=0, after=null, ri=0; const now=()=>performance.now()/1000;
const put=(s,hi=0)=>{ let first=true; do{ m.lines.push([s.slice(0,38),hi]); s=s.slice(38); first=false; }while(s.length); if(m.lines.length>120) m.lines.splice(0,60); };
const prompt=()=>{ m.typed=''; };
export function wake(){ m.on=true; m.lines=[]; WAKE.forEach(([s,h])=>put(s,h)); m.typed=''; m.pcm=hello; m.lev=BARS.slice(); m.prog=1; m.words=WORDS; m.say='hello, haruka apps. I am Darwin.'; speak(); }
export function sleep(){ hook.stop&&hook.stop(); m.on=false; m.mode='off'; m.play=-1; m.birth=0; m.word=-1; }
function speak(){ m.mode='speak'; m.play=0; t0=now()+.05; dur=m.pcm.length/RATE; hook.speak&&hook.speak(m.pcm); }
function compute(pcm,words,say,then){ m.pcm=pcm; m.lev=words?BARS.slice():levels(pcm,BARS); m.words=words; m.say=say; m.mode='compute'; m.prog=0; m.play=-1; m.word=-1; t0=now(); dur=HELLO_SEC*pcm.length/HELLO_N; if(!m.real) dur=Math.max(.9,dur/6); after=then||null; }
export const busy=()=>m.mode==='speak'||m.mode==='compute'||m.mode==='birth';
export function key(c){ if(!m.on||busy()) return false; if(c==='\n'){ const l=m.typed; m.typed=''; put('> '+l,1); run(l.trim()); return true; } if(c==='\b'){ m.typed=m.typed.slice(0,-1); return true; } if(c>=' '&&c<'\x7f'&&m.typed.length<126){ m.typed+=c; return true; } return false; }
export function run(l){ if(!l) return; const w=l.split(/\s+/)[0];
  if(l==='hello'){ put('hello, haruka_apps. I am Darwin 25.5.0 on ESP32-S3.'); compute(hello,WORDS,'hello, haruka apps. I am Darwin.'); }
  else if(l==='help') put('commands: hello, help, uname, mem, say <romaji>'); else if(l==='uname') UNAME.forEach(s=>put(s)); else if(l==='mem') MEM.forEach(s=>put(s)); else if(l==='say') put('usage: say <romaji>');
  else if(w==='say'){ const a=l.slice(4).trim(); put('saying: '+a); const p=render(parse(a)); if(p.some(x=>x)) compute(p,null,a); } else put('unknown: '+l); }
export function type(line){ if(!m.on||busy()) return; m.typed=''; let i=0; const f=()=>{ if(i<line.length){ if(!key(line[i++])) return; setTimeout(f,38); } else setTimeout(()=>key('\n'),120); }; f(); }
export const BIRTH_SHOW=26; // seconds for the 12 and a half minutes
export function birth(){ hook.stop&&hook.stop(); m.on=true; m.lines=[]; m.typed=''; m.pcm=null; m.mode='birth'; m.birth=0; m.play=-1; m.word=-1; m.words=null; m.lev=BARS.slice(); ri=0; t0=now(); put('BORN FROM ZERO. NOTHING SAVED YET.',1); }
export function skip(){ if(m.mode==='birth') t0=now()-BIRTH_SHOW; else if(m.mode==='compute') t0=now()-dur; }
export function tick(dt){ const t=now();
  if(m.mode==='birth'){ const f=Math.min(1,(t-t0)/BIRTH_SHOW); m.birth=f; m.insn=f*BIRTH_INSN; while(ri<SES.length&&SES[ri][0]<=m.insn+1e-6){ const r=SES[ri++]; m.ips=r[1]; if(r[2]!==null) put(r[2]); } const s=Math.round(m.insn*1e6/176861); m.clock=String(Math.floor(s/60)).padStart(2,'0')+':'+String(s%60).padStart(2,'0');
    if(f>=1){ m.mode='idle'; m.birth=0; put('hello from haruka_apps'); put('> hello',1); put('hello, haruka_apps. I am Darwin 25.5.0 on ESP32-S3.'); compute(hello,WORDS,'hello, haruka apps. I am Darwin.',()=>{ put('SAVED. NEXT TIME I ONLY WAKE UP.',1); }); } }
  else if(m.mode==='compute'){ m.prog=Math.min(1,(t-t0)/dur); if(m.prog>=1){ if(after){ after(); after=null; } speak(); } }
  else if(m.mode==='speak'){ m.play=Math.max(0,(t-t0)/dur); const fr=(t-t0)*100; m.word=m.words?m.words.findIndex(w=>fr>=w[1]-2&&fr<w[2]):-1; if(m.play>=1.02){ m.mode='idle'; m.play=-1; m.word=-1; hook.note&&hook.note(); } }
  // the bars: every change is slow and soft, nothing blinks
  const x=m.play*36; for(let i=0;i<36;i++){ let lit=0,g=0; if(m.mode==='birth'){ const p=m.birth*36-i; lit=p>0?1:0; g=.42; } else if(m.mode==='compute'){ lit=m.prog*36-i>0?1:0; g=.42; } else if(m.mode==='speak'){ const d=x-(i+.5); lit=1; g=d<-1.2?.16:d<0?.16+.84*(1+d/1.2):.42+.58*Math.exp(-d/2.2); } else if(m.mode==='idle'){ lit=1; g=.30; }
    const k=1-Math.exp(-dt*9); m.glow[i]+=(lit*g-m.glow[i])*k; m.lit[i]+=(Math.max(1,m.lev[i])-m.lit[i])*k; } }
