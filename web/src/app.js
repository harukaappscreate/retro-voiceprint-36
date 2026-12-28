import G from './geo.json'; import TX from './tex.json';
import {m,wire,wake,sleep,key,type,birth,skip,tick,busy} from './machine.js'; import {screen,lamps,LX0,LZ0,LW,LH,PX} from './draw.js'; import * as SND from './sound.js'; import {scene3d} from './scene.js'; import {TEXT} from './text.js';
let ja=0; const T=k=>TEXT[k][ja]; const speak=()=>{ document.documentElement.lang=ja?'ja':'en'; document.querySelectorAll('[data-t]').forEach(e=>{ e.innerHTML=T(e.dataset.t); }); document.querySelector('#lang').textContent=ja?'English':'日本語'; document.querySelector('#say').setAttribute('aria-label',T('a_say')); const g=document.querySelector('#gl'); if(g) g.setAttribute('aria-label',T('a_gl')); };
const $=q=>document.querySelector(q), calm=matchMedia('(prefers-reduced-motion: reduce)').matches; window.__err=[]; addEventListener('error',e=>window.__err.push(String(e.message)));
const cs=document.createElement('canvas'); cs.width=320; cs.height=240; const s2=cs.getContext('2d'), cl=document.createElement('canvas'); cl.width=LW*PX; cl.height=LH*PX; const l2=cl.getContext('2d');
let lid=0, want=0, view3=null, press=()=>{};
const words=$('#words'), st=$('#st');
wire({speak:p=>SND.play(p),stop:()=>SND.stop()});
const open=()=>{ SND.unlock(); want=1; if(calm) lid=1; ui(); }, close=()=>{ want=0; sleep(); if(calm) lid=0; ui(); };
function need(f){ SND.unlock(); if(lid<1||!m.on){ pend=f; open(); } else f(); } let pend=null;
const KEYS={'<':'\b','~':'\n',SPACE:' '};
function hit(c){ SND.unlock(); if(!m.on) return; press(c); if(c==='HELLO') type('hello'); else key(KEYS[c]||c.toLowerCase()); }
addEventListener('keydown',e=>{ if(/INPUT|BUTTON|SUMMARY/.test(document.activeElement.tagName)&&document.activeElement!==document.body) return; if(e.ctrlKey||e.metaKey||e.altKey) return; let c=e.key; if(c==='Enter') c='~'; else if(c==='Backspace') c='<'; else if(c===' ') c='SPACE'; else if(/^[a-z]$/i.test(c)) c=c.toUpperCase(); else if(!/^[,.]$/.test(c)) return; if(m.on){ e.preventDefault(); hit(c); } });
$('#lid').onclick=()=>want?close():open(); $('#hello').onclick=()=>need(()=>type('hello')); $('#birth').onclick=()=>need(()=>birth()); $('#skip').onclick=skip;
$('#f').onsubmit=e=>{ e.preventDefault(); const t=$('#say').value.toLowerCase().replace(/[^a-z ,.!?]/g,'').trim().slice(0,60); if(!t){ st.textContent=T('bad'); return; } $('#say').blur(); need(()=>type('say '+t)); };
document.querySelectorAll('[data-s]').forEach(b=>b.onclick=()=>{ $('#say').value=b.dataset.s; need(()=>type('say '+b.dataset.s)); });
$('#vol').oninput=e=>SND.volume(+e.target.value); $('#real').onchange=e=>{ m.real=e.target.checked; };
let last='';
function ui(){ const k=[m.mode,m.word,want,m.say,lid===1,ja].join(); if(k===last) return; last=k; $('#lid').textContent=T(want?'lid_close':'lid_open'); const b=busy()||!!pend; for(const q of['#hello','#birth','#go']) $(q).disabled=b; document.querySelectorAll('[data-s]').forEach(x=>x.disabled=b); $('#skip').hidden=!(m.mode==='birth'||m.mode==='compute');
  st.textContent=!want?T('st_closed'):m.mode==='birth'?T('st_birth'):m.mode==='compute'?T('st_compute'):m.mode==='speak'?T('st_speak'):m.mode==='idle'?T('st_idle'):'';
  words.replaceChildren(...(m.mode==='speak'||m.mode==='idle'?(m.words?m.words.map((w,i)=>{ const e=document.createElement('span'); e.textContent=w[0]+' '; if(i===m.word) e.className='now'; return e; }):[document.createTextNode(m.say)]):[document.createTextNode('\u00a0')])); }
const flat=()=>{ // no WebGL: the same machine on flat pictures of the boards
  document.body.classList.add('flat'); $('#gl').remove(); const box=$('#flat'); box.hidden=false; const pc=(e,l,t,w,h)=>Object.assign(e.style,{left:l+'%',top:t+'%',width:w+'%',height:h+'%'}), A=$('#face'), K=$('#kb'); A.style.backgroundImage='url('+TX.front[0]+')'; K.style.backgroundImage='url('+TX.lidin[0]+')';
  const X=x=>(x+79)/158*100, Z=z=>(102-z)/103*100; pc(cs,X(G.lcd[0]),Z(G.lcd[1]+43.2),57.6/158*100,43.2/103*100); pc(cl,X(LX0),Z(LZ0+LH),LW/158*100,LH/103*100); A.append(cs,cl);
  G.keys.forEach(([c,u,v,w,h],i)=>{ const b=document.createElement('button'); b.textContent=c==='<'?'←':c==='~'?'⏎':c==='SPACE'?'':c; b.setAttribute('aria-label',c==='<'?'Backspace':c==='~'?'Enter':c); pc(b,(u-w/2+75.3)/150.6*100,(100-v-h/2)/100*100,w/150.6*100,h/100*100); if(c.length===1&&'<~'.includes(c)||c==='HELLO') b.className='au'; b.onclick=()=>hit(c); K.append(b); }); };
try{ if(new URLSearchParams(location.search).has('flat')||location.hash==='#flat') throw 0; view3=scene3d($('#gl'),cs,cl,{hit,lid:()=>{ if(!want) open(); }}); press=view3.press; $('#views').hidden=false; document.querySelectorAll('[data-v]').forEach(b=>b.onclick=()=>view3.view(b.dataset.v)); }catch(e){ if(e) window.__flat=String(e); view3=null; flat(); }
let t=performance.now(); function loop(n){ const dt=Math.min(.1,Math.max(0,(n-t)/1000)); t=n; if(lid!==want){ lid+=Math.sign(want-lid)*dt/1.25; lid=Math.min(1,Math.max(0,lid));  }
  if(want===1&&lid===1&&!m.on){ if(pend){ m.on=true; m.mode='idle'; m.lines=[['hello from haruka_apps',0]]; const f=pend; pend=null; f(); } else wake(); }
  tick(dt); screen(s2); lamps(l2); if(view3) view3.frame(dt,lid,want); else { $('#kb').classList.toggle('off',lid<1); } ui(); requestAnimationFrame(loop); }
document.querySelector('#lang').onclick=()=>{ ja=1-ja; speak(); ui(); }; speak(); window.__m=m; window.__lid=()=>lid; ui(); requestAnimationFrame(loop);
