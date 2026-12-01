import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const creds = JSON.parse(readFileSync('/tmp/nudge-ref-creds.json', 'utf8'));
const origin = creds.origin ?? 'http://127.0.0.1:3001';
const chromePath = [process.env.CHROME_BIN, `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (c, l, ms = 60000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await c()) return true; } catch {} await delay(200); } throw new Error('timeout ' + l); };
const profileDir = await mkdtemp(join(tmpdir(), 'ovl-ref-m-'));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, ['--headless=new','--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--remote-allow-origins=*',`--remote-debugging-port=${port}`,`--user-data-dir=${profileDir}`,'about:blank'], { stdio: 'ignore' });
const pending = new Map(); let socket;
const detail = `(() => {
  const px=(n)=>Math.round(n*100)/100; const box=(el)=>{const r=el.getBoundingClientRect();return{x:px(r.x),y:px(r.y),w:px(r.width),h:px(r.height)};};
  const st=(el)=>{const s=getComputedStyle(el);return{position:s.position,zIndex:s.zIndex,width:s.width,maxWidth:s.maxWidth,height:s.height,minHeight:s.minHeight,padding:s.padding,border:s.border,borderRadius:s.borderRadius,cornerShape:(s.getPropertyValue&&s.getPropertyValue('corner-shape'))||'',boxShadow:s.boxShadow,backgroundColor:s.backgroundColor,color:s.color,fontSize:s.fontSize,fontWeight:s.fontWeight,fontFamily:s.fontFamily,lineHeight:s.lineHeight,textAlign:s.textAlign,backdropFilter:s.backdropFilter,opacity:s.opacity,transitionDuration:s.transitionDuration,transitionTimingFunction:s.transitionTimingFunction};};
  const node=(el)=>el?{tag:el.tagName,role:el.getAttribute('role'),cls:(el.getAttribute('class')||'').slice(0,140),ariaModal:el.getAttribute('aria-modal'),rect:box(el),style:st(el),childClasses:[...el.children].map(c=>((c.getAttribute('class')||'').split(' ')[0]||c.tagName)).slice(0,6)}:null;
  const dialogs=[...document.querySelectorAll('[role="dialog"],[role="alertdialog"]')].filter(e=>{const r=e.getBoundingClientRect();return r.width>80&&r.height>80;});
  const fixed=[...document.querySelectorAll('*')].filter(e=>{const s=getComputedStyle(e);const r=e.getBoundingClientRect();return s.position==='fixed'&&r.width>=innerWidth*0.85&&r.height>=innerHeight*0.85&&s.backgroundColor!=='rgba(0, 0, 0, 0)'&&parseFloat(s.opacity||'1')>0.01;}).slice(0,4).map(node);
  return { url:location.pathname, dialogCount:dialogs.length, dialog:dialogs.length?node(dialogs[dialogs.length-1]):null, dialogInner:dialogs.length&&dialogs[dialogs.length-1].querySelectorAll('h1,h2,h3,[class*="itle"]').length?[...dialogs[dialogs.length-1].querySelectorAll('h1,h2,h3,[class*="itle"]')].slice(0,2).map(e=>({tag:e.tagName,txt:(e.textContent||'').trim().slice(0,30),style:{fontSize:getComputedStyle(e).fontSize,fontWeight:getComputedStyle(e).fontWeight,color:getComputedStyle(e).color,textAlign:getComputedStyle(e).textAlign,padding:0}})):[], fixed };
})()`;
try {
  await waitFor(async () => (await fetch(`http://127.0.0.1:${port}/json/version`)).ok, 'devtools');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  socket = new WebSocket(targets.find((t)=>t.type==='page').webSocketDebuggerUrl);
  await new Promise((res,rej)=>{socket.onopen=res;socket.onerror=rej;});
  let id=0; socket.onmessage=(m)=>{const p=JSON.parse(m.data);if(p.id&&pending.has(p.id)){const{resolve,reject}=pending.get(p.id);pending.delete(p.id);p.error?reject(new Error(p.error.message)):resolve(p.result);}};
  const send=(method,params={})=>new Promise((resolve,reject)=>{const i=++id;pending.set(i,{resolve,reject});socket.send(JSON.stringify({id:i,method,params}));});
  const evaluate=async(expr)=>{const r=await send('Runtime.evaluate',{expression:expr,awaitPromise:true,returnByValue:true});if(r.exceptionDetails)throw new Error(r.exceptionDetails.exception?.description??r.exceptionDetails.text);return r.result.value;};
  await send('Page.enable');await send('Runtime.enable');await send('Network.enable');
  await send('Emulation.setDeviceMetricsOverride',{width:1280,height:800,deviceScaleFactor:2,mobile:false});
  const centerOf=(e)=>evaluate(`(()=>{const el=${e};if(!el)return null;el.scrollIntoView({block:'center',inline:'center'});const r=el.getBoundingClientRect();if(!r.width&&!r.height)return null;return{x:r.x+r.width/2,y:r.y+r.height/2};})()`);
  const clickAt=async(pt)=>{if(!pt)return false;await send('Input.dispatchMouseEvent',{type:'mouseMoved',x:pt.x,y:pt.y});await send('Input.dispatchMouseEvent',{type:'mousePressed',x:pt.x,y:pt.y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x:pt.x,y:pt.y,button:'left',clickCount:1});return true;};
  const clickEl=async(e)=>clickAt(await centerOf(e));
  const typeInto=async(e,t)=>{const pt=await centerOf(e);if(!pt)return false;await clickAt(pt);await send('Input.insertText',{text:t});return true;};
  const pressKey=async(k,mods=0)=>{const vk={Enter:13,Escape:27}[k]??0;await send('Input.dispatchKeyEvent',{type:'keyDown',key:k,code:k,text:k==='Enter'?'\r':'',windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk,modifiers:mods});await send('Input.dispatchKeyEvent',{type:'keyUp',key:k,code:k,windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk,modifiers:mods});};
  const esc=async()=>{await pressKey('Escape');await delay(500);};

  await send('Page.navigate',{url:origin+'/welcome'});
  await waitFor(async()=>(await evaluate('document.readyState'))==='complete','welcome'); await delay(3000);
  const gate=`([...document.querySelectorAll('button,a,div,span,p')].filter(e=>/^continue$/i.test((e.textContent||'').trim())).sort((a,b)=>a.children.length-b.children.length)[0])`;
  if(await evaluate(`Boolean(${gate})`)){await clickEl(gate);await delay(2000);}
  await waitFor(async()=>await evaluate('Boolean(document.querySelector("input"))'),'login');
  await typeInto(`([...document.querySelectorAll('input')].find(i=>/email/i.test(i.placeholder||''))||document.querySelector('input'))`,creds.email);await delay(500);
  await clickEl(`([...document.querySelectorAll('button')].find(b=>/sign in|continue/i.test(b.textContent||'')))`);await delay(1200);
  await waitFor(async()=>await evaluate('Boolean(document.querySelector("input[type=password]"))'),'pwd');
  await typeInto(`document.querySelector('input[type=password]')`,creds.password);await delay(500);
  await clickEl(`([...document.querySelectorAll('button')].find(b=>/sign in|continue/i.test(b.textContent||'')))`);
  await waitFor(async()=>!(await evaluate('location.pathname')).startsWith('/welcome'),'authed',60000); await delay(3000);
  const out={authedUrl:await evaluate('location.href')};
  await send('Page.navigate',{url:origin+'/objects/people'});
  await waitFor(async()=>(await evaluate('document.readyState'))==='complete','people'); await delay(7000);
  out.toolbar=await evaluate(`(()=>[...document.querySelectorAll('button,[role="button"],[aria-haspopup]')].map(e=>{const r=e.getBoundingClientRect();return{t:(e.textContent||'').trim().slice(0,20),popup:e.getAttribute('aria-haspopup'),exp:e.getAttribute('aria-expanded'),x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width)};}).filter(o=>o.w>0&&o.y<220&&o.x>240))()`);
  out.views=await evaluate(`(()=>{const tabs=[...document.querySelectorAll('[role="tab"],[data-viewport-id],[class*="view"]')].map(e=>({role:e.getAttribute('role'),t:(e.textContent||'').trim().slice(0,18),cls:(e.getAttribute('class')||'').slice(0,40)})).filter(o=>o.t); return tabs.slice(0,12);})()`);
  const modals={};
  for (const label of ['Filters','Sort','Group by','Display settings','More','Show fields','Fields']) {
    await esc();
    const hit = await evaluate(`(()=>{const b=[...document.querySelectorAll('button,[role="button"]')].find(e=>new RegExp(${JSON.stringify('^'+label+'$')},'i').test((e.textContent||'').trim()));if(b){b.click();return true;}return false;})()`);
    if(!hit) { modals[label]='no-button'; continue; }
    await delay(1500);
    const d=await evaluate(detail);
    modals[label]={dialogCount:d.dialogCount, r:d.dialog?.style?.borderRadius, corner:d.dialog?.style?.cornerShape, w:d.dialog?.rect?.w, h:d.dialog?.rect?.h, shadow:(d.dialog?.style?.boxShadow||'').slice(0,26), bg:d.dialog?.style?.backgroundColor, backdrop:(d.fixed||[]).map(f=>f.style.backgroundColor+' op'+f.style.opacity)[0]||'none'};
    if(d.dialog) { out.modal=d; out.modalLabel=label; break; }
  }
  out.modals=modals;
  // genuine centered Modal attempts: Options button, then a record row, then "+" create
  const probes={};
  const tryOpen = async (key, expr, waitMs=1600) => { await esc(); await evaluate(expr).catch(()=>{}); await delay(waitMs); const d=await evaluate(detail); probes[key]={dc:d.dialogCount,role:d.dialog?.role,ariaModal:d.dialog?.ariaModal,cls:(d.dialog?.cls||'').slice(0,60),r:d.dialog?.style?.borderRadius,corner:d.dialog?.style?.cornerShape,maxW:d.dialog?.style?.maxWidth,rect:d.dialog?[d.dialog.rect.w,d.dialog.rect.h]:null,shadow:(d.dialog?.style?.boxShadow||'').slice(0,40),bg:d.dialog?.style?.backgroundColor,inner:(d.dialog?.dialogInner||[]).length,fixed:(d.fixed||[]).map(f=>f.style.backgroundColor+' o'+f.style.opacity).slice(0,2)}; return d; };
  let d = await tryOpen('options', `(()=>{const b=[...document.querySelectorAll('button,[role="button"]')].find(e=>/^options$/i.test((e.textContent||'').trim()));if(b)b.click();return !!b;})()`);
  if(d.dialog && !out.modal) { out.modal=d; out.modalLabel='options'; }
  d = await tryOpen('create', `(()=>{const b=[...document.querySelectorAll('button,[role="button"]')].find(e=>/^create|^new|add record/i.test((e.textContent||'').trim()));if(b)b.click();return !!b;})()`);
  if(d.dialog && d.dialog.ariaModal==='true' && !out.centeredModal) { out.centeredModal=d; out.centeredLabel='create'; }
  d = await tryOpen('row', `(()=>{const c=[...document.querySelectorAll('[role="gridcell"],td,[class*="cell"]')].find(e=>{const r=e.getBoundingClientRect();return r.width>40&&r.y>120;});if(c){const r=c.getBoundingClientRect();['mousedown','mouseup','click'].forEach(t=>c.dispatchEvent(new MouseEvent(t,{bubbles:true,clientX:r.x+5,clientY:r.y+5})));return true;}return false;})()`);
  if(d.dialog && d.dialog.ariaModal==='true' && !out.centeredModal) { out.centeredModal=d; out.centeredLabel='row'; }
  out.probes=probes;
  await writeFile('/tmp/overlay-ref-modal.json',JSON.stringify(out,null,2));
  process.stdout.write('\nprobes: '+JSON.stringify(probes,null,1)+'\n');
  const cm=out.centeredModal&&out.centeredModal.dialog;
  if(cm){const s=cm.style;process.stdout.write(`\nCENTERED MODAL[${out.centeredLabel}] cls="${cm.cls}" ariaModal=${cm.ariaModal}\n  radius=${s.borderRadius} corner=${s.cornerShape} maxW=${s.maxWidth} rect=${cm.rect.w}x${cm.rect.h}\n  border=${s.border} shadow=${(s.boxShadow||'').slice(0,60)}\n  bg=${s.backgroundColor} transition=${s.transitionDuration} ${s.transitionTimingFunction} backdrop=${(s.backdropFilter||'').slice(0,30)}\n  inner=${JSON.stringify(out.centeredModal.dialogInner)}\n  scrim=${JSON.stringify((out.centeredModal.fixed||[]).map(f=>({cls:(f.cls||'').slice(0,24),bg:f.style.backgroundColor,op:f.style.opacity,z:f.style.zIndex})))}`);}
  process.stdout.write('\nwrote /tmp/overlay-ref-modal.json\n');
  process.stdout.write('toolbar: '+JSON.stringify(out.toolbar)+'\n\nviews: '+JSON.stringify(out.views)+'\n\nmodals: '+JSON.stringify(modals,null,1)+'\n');
  if(out.modal){const s=out.modal.dialog.style;process.stdout.write(`\nMODAL[${out.modalLabel}] cls="${out.modal.dialog.cls}"\n  radius=${s.borderRadius} corner=${s.cornerShape} maxW=${s.maxWidth} rect=${out.modal.dialog.rect.w}x${out.modal.dialog.rect.h}\n  border=${s.border} shadow=${(s.boxShadow||'').slice(0,50)} bg=${s.backgroundColor} backdrop=${(s.backdropFilter||'').slice(0,30)}\n  transitionDur=${s.transitionDuration} ${s.transitionTimingFunction}\n  dialogInner=${JSON.stringify(out.modal.dialogInner)}\n  fixedBackdrops=${JSON.stringify((out.modal.fixed||[]).map(f=>({cls:f.cls.slice(0,30),bg:f.style.backgroundColor,op:f.style.opacity})))}`);}
  process.stdout.write('\nwrote /tmp/overlay-ref-modal.json\n');
} finally { socket?.close(); try{chrome.kill();}catch{} rm(profileDir,{recursive:true,force:true}).catch(()=>{}); }
