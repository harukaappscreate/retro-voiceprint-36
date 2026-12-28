// 8 kHz -> 24 kHz with a short filter, soft start and end. Nothing sounds before a press.
import {RATE} from './synth.js'; let ac=null,gain=null,src=null,vol=.4; const L=36, h=new Float32Array(2*L+1); for(let i=-L;i<=L;i++) h[i+L]=(i?Math.sin(Math.PI*i/3)/(Math.PI*i/3):1)*(.5+.5*Math.cos(Math.PI*i/(L+1)));
export function up3(p){ const n=p.length*3,o=new Float32Array(n); for(let i=0;i<n;i++){ let s=0; const a=Math.max(0,Math.ceil((i-L)/3)),b=Math.min(p.length-1,Math.floor((i+L)/3)); for(let k=a;k<=b;k++) s+=p[k]*h[i-3*k+L]; o[i]=s/32768; } const f=240; for(let i=0;i<f;i++){ o[i]*=i/f; o[n-1-i]*=i/f; } return o; }
export const unlock=()=>{ try{ if(!ac){ ac=new (window.AudioContext||window.webkitAudioContext)(); gain=ac.createGain(); gain.gain.value=vol*vol; gain.connect(ac.destination); } if(ac.state==='suspended') ac.resume(); }catch(e){ ac=null; } };
export const volume=v=>{ vol=v; if(gain) gain.gain.setTargetAtTime(v*v,ac.currentTime,.05); };
export function stop(){ if(src){ try{src.stop();}catch(e){} src=null; } }
export function play(pcm){ stop(); if(!ac) return; const d=up3(pcm), b=ac.createBuffer(1,d.length,RATE*3); b.getChannelData(0).set(d); src=ac.createBufferSource(); src.buffer=b; src.connect(gain); src.start(ac.currentTime+.05); }
