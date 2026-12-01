import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const creds = JSON.parse(readFileSync(process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
const origin = creds.origin ?? 'http://127.0.0.1:3001';
const chromePath = [process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('CHROME_BIN required');
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, label, ms = 60000) => { const t = Date.now(); while (Date.now() - t < ms) { try { if (await cond()) return true; } catch {} await delay(200); } throw new Error('timeout ' + label); };

const profileDir = await mkdtemp(join(tmpdir(), 'ovl-ref-'));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, ['--headless=new','--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--disable-background-networking','--remote-allow-origins=*',`--remote-debugging-port=${port}`,`--user-data-dir=${profileDir}`,'about:blank'], { stdio: 'ignore' });
const pending = new Map(); let socket;
const detail = `(() => {
  const px=(n)=>Math.round(n*100)/100;
  const box=(el)=>{const r=el.getBoundingClientRect();return{x:px(r.x),y:px(r.y),w:px(r.width),h:px(r.height)};};
  const st=(el)=>{const s=getComputedStyle(el);return{position:s.position,zIndex:s.zIndex,display:s.display,width:s.width,height:s.height,minHeight:s.minHeight,minWidth:s.minWidth,maxWidth:s.maxWidth,padding:s.padding,gap:s.gap,border:s.border,borderTopWidth:s.borderTopWidth,borderColor:s.borderColor,borderRadius:s.borderRadius,cornerShape:s.cornerShape||s.getPropertyValue?.('corner-shape')||'',boxShadow:s.boxShadow,backgroundColor:s.backgroundColor,color:s.color,fontFamily:s.fontFamily,fontSize:s.fontSize,fontWeight:s.fontWeight,lineHeight:s.lineHeight,backdropFilter:s.backdropFilter,opacity:s.opacity,transition:s.transition,transitionDuration:s.transitionDuration,transitionTimingFunction:s.transitionTimingFunction,transform:s.transform};};
  const node=(el)=>el?{tag:el.tagName,role:el.getAttribute('role'),cls:(el.getAttribute('class')||'').slice(0,140),aria:el.getAttribute('aria-modal'),rect:box(el),style:st(el)}:null;
  // find the topmost overlay panel: role=dialog or role=menu, prefer the one with visible size
  const panels=[...document.querySelectorAll('[role="dialog"],[role="menu"],[role="alertdialog"]')].filter(e=>{const r=e.getBoundingClientRect();return r.width>40&&r.height>40;});
  const panel=panels[panels.length-1]||null;
  // backdrop: fixed full-viewport element behind panel
  const backdrops=[...document.querySelectorAll('*')].filter(e=>{const s=getComputedStyle(e);const r=e.getBoundingClientRect();return s.position==='fixed'&&r.width>=innerWidth*0.9&&r.height>=innerHeight*0.9&&/rgba?|color|\\d/.test(s.backgroundColor)&&s.backgroundColor!=='rgba(0, 0, 0, 0)';}).slice(0,4).map(node);
  const items = panel? [...panel.querySelectorAll('[role="menuitem"],[role="menuitemradio"],[role="option"],li')].slice(0,3).map((e)=>({cls:(e.getAttribute('class')||'').slice(0,60),rect:box(e),style:{minHeight:getComputedStyle(e).minHeight,padding:getComputedStyle(e).padding,gap:getComputedStyle(e).gap,fontSize:getComputedStyle(e).fontSize,fontWeight:getComputedStyle(e).fontWeight,color:getComputedStyle(e).color,bg:getComputedStyle(e).backgroundColor,borderRadius:getComputedStyle(e).borderRadius}})) : [];
  const title = panel? [...panel.querySelectorAll('h1,h2,h3,[class*="itle"]')].slice(0,2).map((e)=>({tag:e.tagName,rect:box(e),style:{fontSize:getComputedStyle(e).fontSize,fontWeight:getComputedStyle(e).fontWeight,color:getComputedStyle(e).color,textAlign:getComputedStyle(e).textAlign,fontFamily:getComputedStyle(e).fontFamily}})):[];
  return { url: location.pathname, panelCount: panels.length, panel: panel?node(panel):null, panelChildren: panel? [...panel.children].map(node).slice(0,6):[], backdrops, items, title };
})()`;

try {
  await waitFor(async () => (await fetch(`http://127.0.0.1:${port}/json/version`)).ok, 'devtools');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  socket = new WebSocket(targets.find((t) => t.type === 'page').webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let id = 0;
  socket.onmessage = (m) => { const p = JSON.parse(m.data); if (p.id && pending.has(p.id)) { const { resolve, reject } = pending.get(p.id); pending.delete(p.id); p.error ? reject(new Error(p.error.message)) : resolve(p.result); } };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); socket.send(JSON.stringify({ id: i, method, params })); });
  const evaluate = async (expr) => { const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
  await send('Page.enable'); await send('Runtime.enable'); await send('Network.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 2, mobile: false });
  const centerOf = (e) => evaluate(`(()=>{const el=${e};if(!el)return null;el.scrollIntoView({block:'center',inline:'center'});const r=el.getBoundingClientRect();if(r.width===0&&r.height===0)return null;return{x:r.x+r.width/2,y:r.y+r.height/2};})()`);
  const clickAt = async (pt) => { if(!pt) return false; await send('Input.dispatchMouseEvent',{type:'mouseMoved',x:pt.x,y:pt.y}); await send('Input.dispatchMouseEvent',{type:'mousePressed',x:pt.x,y:pt.y,button:'left',clickCount:1}); await send('Input.dispatchMouseEvent',{type:'mouseReleased',x:pt.x,y:pt.y,button:'left',clickCount:1}); return true; };
  const clickEl = async (e) => clickAt(await centerOf(e));
  const typeInto = async (e, t) => { const pt = await centerOf(e); if(!pt) return false; await clickAt(pt); await send('Input.insertText', { text: t }); return true; };
  const pressKey = async (k, mods=0) => { const vk={Enter:13,Escape:27}[k]??0; await send('Input.dispatchKeyEvent',{type:'keyDown',key:k,code:k,text:k==='Enter'?'\r':'',windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk,modifiers:mods}); await send('Input.dispatchKeyEvent',{type:'keyUp',key:k,code:k,windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk,modifiers:mods}); };
  const esc = async () => { await pressKey('Escape'); await delay(600); };
  const findModalOnSettings = `(() => { const b=[...document.querySelectorAll('button,[role="button"]')].find(el=>{const t=(el.textContent||'').trim(); const r=el.getBoundingClientRect(); return r.width>0 && /edit|change|update|upload|new|add|rename/i.test(t) && t.length<24;}); if(b){b.click();return (b.textContent||'').trim().slice(0,24);} return null; })()`;

  // auth
  await send('Page.navigate', { url: origin + '/welcome' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome');
  await delay(3000);
  const gate = `([...document.querySelectorAll('button,a,div,span,p')].filter(e=>/^continue$/i.test((e.textContent||'').trim())).sort((a,b)=>a.children.length-b.children.length)[0])`;
  if (await evaluate(`Boolean(${gate})`)) { await clickEl(gate); await delay(2000); }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'login input');
  await typeInto(`([...document.querySelectorAll('input')].find(i=>/email/i.test(i.placeholder||''))||document.querySelector('input'))`, creds.email); await delay(600);
  await clickEl(`([...document.querySelectorAll('button')].find(b=>/sign in|continue/i.test(b.textContent||'')))`)
  await delay(1500);
  if (!(await evaluate('Boolean(document.querySelector("input[type=password]"))'))) { await clickEl(`([...document.querySelectorAll('button')].find(b=>/sign in|continue/i.test(b.textContent||'')))`); await delay(1500); }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password');
  await typeInto(`document.querySelector('input[type=password]')`, creds.password); await delay(600);
  await clickEl(`([...document.querySelectorAll('button')].find(b=>/sign in|continue/i.test(b.textContent||'')))`);
  await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authed', 60000);
  await delay(4000);

  const out = { authedUrl: await evaluate('location.href'), surfaces: {} };

  // MENU (workspace switcher)
  await clickEl(`document.querySelector('[aria-haspopup="menu"]')`); await delay(1200);
  out.surfaces.menu = await evaluate(detail); await esc();

  // POPOVER via record-index filters toolbar on people page
  await send('Page.navigate', { url: origin + '/objects/people' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'people');
  await delay(6000);
  out.peoplePre = await evaluate(detail);
  const filterBtn = `([...document.querySelectorAll('button,[role="button"]')].find(e=>/^filters?$/i.test((e.textContent||'').trim()) || /add|sort|group/i.test((e.textContent||'').trim())))`;
  out.popoverVia = await evaluate(`(()=>{const b=${filterBtn};if(b){b.click();return (b.textContent||'').trim().slice(0,20);}return null;})()`);
  await delay(1200); out.surfaces.popover = await evaluate(detail); await esc();

  // TABS (view switcher) on people page
  out.tabsVia = await evaluate(`(()=>{const t=[...document.querySelectorAll('[role="tablist"]')][0];if(t){return {tabs:[...t.querySelectorAll('[role="tab"]')].map(e=>(e.textContent||'').trim())};}return null;})()`);
  out.surfaces.tabs = await evaluate(`(()=>{const list=document.querySelector('[role="tablist"]');const tab=list&&list.querySelector('[role="tab"]');const ind=list&&[...list.querySelectorAll('*')].find(e=>{const s=getComputedStyle(e);const r=e.getBoundingClientRect();return e!==tab&&e.parentElement===list&&r.height<=3&&r.width>4&&parseFloat(getComputedStyle(e).backgroundColor.split(',')[3]||'1')>0.01;});const st=(el)=>el?{cls:(el.getAttribute('class')||'').slice(0,80),rect:{w:Math.round(el.getBoundingClientRect().width),h:Math.round(el.getBoundingClientRect().height)},style:(()=>{const s=getComputedStyle(el);return{borderBottom:s.borderBottom,borderRight:s.borderRight,fontSize:s.fontSize,fontWeight:s.fontWeight,color:s.color,bg:s.backgroundColor,height:s.height,minHeight:s.minHeight,padding:s.padding,gap:s.gap,borderRadius:s.borderRadius,position:s.position,width:s.width,transition:s.transition};})()}:null;return {url:location.pathname, list:st(list), tab:st(tab), indicator:st(ind)};})()`);
  await esc();

  // MODAL: try settings pages
  for (const route of ['/settings/general', '/settings/profile', '/settings/roles']) {
    await send('Page.navigate', { url: origin + route });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'settings ' + route);
    await delay(3500);
    const clicked = await evaluate(findModalOnSettings);
    await delay(1500);
    const d = await evaluate(detail);
    out['modal_' + route] = { clicked, panelRole: d.panel?.role, panelCls: d.panel?.cls, panelRadius: d.panel?.style?.borderRadius, panelShadow: (d.panel?.style?.boxShadow || '').slice(0, 40), panelBg: d.panel?.style?.backgroundColor, backdropBg: d.backdrops?.[0]?.style?.backgroundColor };
    if (d.panel && d.panelCount > 0 && d.panel.role === 'dialog' || (d.backdrops && d.backdrops.length)) { out.surfaces.modal = d; out.modalRoute = route; break; }
    await esc();
  }

  await writeFile('/tmp/overlay-ref-detail.json', JSON.stringify(out, null, 2));
  const S = out.surfaces;
  const brief = (k) => { const p = S[k]; if (!p || !p.panel) { process.stdout.write(`\n[${k}] NO PANEL (count=${p?.panelCount})\n`); return; } const s = p.panel.style; process.stdout.write(`\n[${k}] role=${p.panel.role} cls="${(p.panel.cls||'').slice(0,50)}"\n  radius=${s.borderRadius} cornerShape=${s.cornerShape} border=${s.border} shadow=${(s.boxShadow||'').slice(0,50)}\n  bg=${s.backgroundColor} backdrop=${(s.backdropFilter||'').slice(0,40)} transition=${(s.transition||'').slice(0,44)}\n  padding=${s.padding} minW=${s.minWidth} rect=${p.panel.rect.w}x${p.panel.rect.h} fs=${s.fontSize} fw=${s.fontWeight}\n  backdrop=${(p.backdrops?.[0]?.style?.backgroundColor||'n/a')} opacity=${p.backdrops?.[0]?.style?.opacity||''} title=${JSON.stringify((p.title||[]).map(t=>({fs:t.style.fontSize,fw:t.style.fontWeight,ta:t.style.textAlign})))}\n  items=${JSON.stringify((p.items||[]).slice(0,2))}`); };
  ['menu','popover','modal'].forEach(brief);
  process.stdout.write('\n\n[tabs] ' + JSON.stringify(S.tabs) + '\n');
  process.stdout.write('\nmodal probes: ' + JSON.stringify(Object.fromEntries(Object.entries(out).filter(([k])=>k.startsWith('modal_')).map(([k,v])=>[k,v.panelRadius+' sh:'+(v.panelShadow||'').slice(0,20)+' bd:'+(v.backdropBg||'').slice(0,22)])), null, 1) + '\n');
  process.stdout.write('\nwrote /tmp/overlay-ref-detail.json\n');
} finally {
  socket?.close(); try { chrome.kill(); } catch {}
  rm(profileDir, { recursive: true, force: true }).catch(() => {});
}
