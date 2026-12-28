// npm i three@0.186.1 esbuild@0.28.2 ; NODE_PATH=... node build.mjs  -> ../../docs/index.html (one file, no network)
import {build} from 'esbuild'; import fs from 'fs';
const r=await build({entryPoints:['app.js'],bundle:true,minify:true,write:false,format:'iife',target:'es2020',legalComments:'none',charset:'utf8',nodePaths:(process.env.NODE_PATH||'').split(':').filter(Boolean)});
const lic='/* RETRO VOICEPRINT 36, haruka_apps, MIT. three.js r186.1, MIT, (c) 2010-2026 three.js authors. Letters on the boards: Michroma, OFL 1.1. Screen letters: font8x8, public domain, Daniel Hepper. No kernel code or binary is in this file. */\n';
fs.writeFileSync('../../docs/index.html',fs.readFileSync('page.html','utf8').replace('@@FONT@@',()=>fs.readFileSync('michroma.woff2').toString('base64')).replace('@@APP@@',()=>lic+r.outputFiles[0].text.replace(/<\/script/gi,'<\\/script'))); console.log('docs/index.html',Math.round(fs.statSync('../../docs/index.html').size/1024),'KiB');
