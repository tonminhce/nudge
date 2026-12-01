import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const creds = JSON.parse(readFileSync(process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
const origin = creds.origin ?? 'http://127.0.0.1:3001';
const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('CHROME_BIN required');
if (chromePath.includes('Google Chrome.app')) throw new Error('refusing production chrome');

const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, label, ms = 60000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { try { if (await cond()) return true; } catch {} await delay(200); }
  throw new Error('timeout ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), 'ovl-ref-disc-'));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, ['--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  '--disable-background-networking', '--remote-allow-origins=*', `--remote-debugging-port=${port}`,
  `--user-data-dir=${profileDir}`, 'about:blank'], { stdio: 'ignore' });

const pending = new Map();
let socket;
try {
  await waitFor(async () => (await fetch(`http://127.0.0.1:${port}/json/version`)).ok, 'devtools');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = targets.find((t) => t.type === 'page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let id = 0;
  socket.onmessage = (m) => { const p = JSON.parse(m.data); if (p.id && pending.has(p.id)) { const { resolve, reject } = pending.get(p.id); pending.delete(p.id); p.error ? reject(new Error(p.error.message)) : resolve(p.result); } };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); socket.send(JSON.stringify({ id: i, method, params })); });
  const evaluate = async (expr) => { const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
  await send('Page.enable'); await send('Runtime.enable'); await send('Network.enable');

  const centerOf = (expr) => evaluate(`(() => { const el = ${expr}; if(!el) return null; el.scrollIntoView({block:'center',inline:'center'}); const r=el.getBoundingClientRect(); if(r.width===0&&r.height===0) return null; return {x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  const clickAt = async (pt) => { if(!pt) return false; await send('Input.dispatchMouseEvent', { type:'mouseMoved', x:pt.x, y:pt.y }); await send('Input.dispatchMouseEvent', { type:'mousePressed', x:pt.x, y:pt.y, button:'left', clickCount:1 }); await send('Input.dispatchMouseEvent', { type:'mouseReleased', x:pt.x, y:pt.y, button:'left', clickCount:1 }); return true; };
  const clickEl = async (expr) => clickAt(await centerOf(expr));
  const typeInto = async (expr, text) => { const pt = await centerOf(expr); if(!pt) return false; await clickAt(pt); await send('Input.insertText', { text }); return true; };
  const key = async (k) => { const map={Enter:13,Escape:27}; const vk=map[k]??0; const text=k==='Enter'?'\r':''; await send('Input.dispatchKeyEvent',{type:'keyDown',key:k,code:k,windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk,text}); await send('Input.dispatchKeyEvent',{type:'keyUp',key:k,code:k,windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk}); };

  const dump = `(() => {
    const px=(n)=>Math.round(n);
    const box=(el)=>{const r=el.getBoundingClientRect();return{x:px(r.x),y:px(r.y),w:px(r.width),h:px(r.height)};};
    const st=(el)=>{const s=getComputedStyle(el);return{position:s.position,zIndex:s.zIndex,display:s.display,bg:s.backgroundColor,color:s.color,border:s.border,borderRadius:s.borderRadius,boxShadow:s.boxShadow,opacity:s.opacity,padding:s.padding,gap:s.gap,fontFamily:s.fontFamily,fontSize:s.fontSize,fontWeight:s.fontWeight,lineHeight:s.lineHeight,backdropFilter:s.backdropFilter,filter:s.filter,transition:s.transition};};
    const node=(el)=>el?{tag:el.tagName,role:el.getAttribute('role'),id:el.id,cls:(el.getAttribute('class')||'').slice(0,120),dataTestId:el.getAttribute('data-testid'),rect:box(el),style:st(el)}:null;
    const highZ=[...document.querySelectorAll('body > *, [data-portal-root] > *, [class*="portal"] > *')].filter(el=>{const s=getComputedStyle(el);const r=el.getBoundingClientRect();return (s.position==='fixed'||(s.position==='absolute'&&parseInt(s.zIndex||'0')>=10))&&r.width>40&&r.height>40&&s.opacity!=='0'&&s.display!=='none';}).slice(0,12).map(node);
    return { url:location.pathname, dialogs:[...document.querySelectorAll('[role="dialog"]')].map(node), menus:[...document.querySelectorAll('[role="menu"]')].map(node), menuitems:[...document.querySelectorAll('[role="menuitem"],[role="menuitemradio"]')].slice(0,6).map(node), backdrops:[...document.querySelectorAll('[class*="ackdrop"],[class*="odal-overlay"],[class*="utside"]')].slice(0,6).map(node), highZ };
  })()`;

  // auth
  await send('Page.navigate', { url: origin + '/welcome' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
  await delay(3000);
  const gate = `([...document.querySelectorAll('button,a,div,span,p')].filter(e=>/^continue$/i.test((e.textContent||'').trim())).sort((a,b)=>a.children.length-b.children.length)[0])`;
  if (await evaluate(`Boolean(${gate})`)) { await clickEl(gate); await delay(2000); }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'login input');
  const emailExpr = `([...document.querySelectorAll('input')].find(i=>/email/i.test(i.placeholder||'')) || document.querySelector('input'))`;
  const submitExpr = `([...document.querySelectorAll('button')].find(b=>/sign in|continue/i.test(b.textContent||'')))`;
  await typeInto(emailExpr, creds.email); await delay(600); await clickEl(submitExpr); await delay(1500);
  if (!(await evaluate('Boolean(document.querySelector("input[type=password]"))'))) { await clickEl(submitExpr); await delay(1500); }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password');
  await typeInto(`document.querySelector('input[type=password]')`, creds.password); await delay(600); await clickEl(submitExpr);
  await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authed', 60000);
  await delay(4000);

  const inv = { authedUrl: await evaluate('location.href') };
  inv.baseline = await evaluate(dump);

  // helper to close any overlay
  const esc = async () => { await key('Escape'); await delay(600); };

  // 1) workspace switcher (top-left, aria-haspopup=menu) -> Menu
  const wsOpened = await clickEl(`document.querySelector('[aria-haspopup="menu"]')`);
  await delay(1200);
  inv.workspaceMenu = await evaluate(dump);
  inv.workspaceMenu.openedVia = wsOpened;
  await esc();

  // 2) command menu via "/" hotkey then search-bar click fallback
  await typeInto(`document.activeElement`, ''); await key('Slash'); await delay(500);
  await send('Input.dispatchKeyEvent', { type:'keyDown', key:'/', code:'Slash', text:'/', windowsVirtualKeyCode:191, nativeVirtualKeyCode:191 });
  await send('Input.dispatchKeyEvent', { type:'keyUp', key:'/', code:'Slash', windowsVirtualKeyCode:191 });
  await delay(1200);
  inv.slashMenu = await evaluate(dump);
  await esc();

  // 3) global portal inventory (document-wide, no z assumption)
  inv.portalInv = await evaluate(`(() => {
    const px=(n)=>Math.round(n);
    const box=(el)=>{const r=el.getBoundingClientRect();return{x:px(r.x),y:px(r.y),w:px(r.width),h:px(r.height)};};
    const st=(el)=>{const s=getComputedStyle(el);return{position:s.position,zIndex:s.zIndex,bg:s.backgroundColor,boxShadow:s.boxShadow,borderRadius:s.borderRadius,opacity:s.opacity,display:s.display};};
    const node=(el)=>({tag:el.tagName,role:el.getAttribute('role'),cls:(el.getAttribute('class')||'').slice(0,80),rect:box(el),style:st(el)});
    const roles={}; [...document.querySelectorAll('[role]')].forEach(e=>{const r=e.getAttribute('role');(roles[r]=roles[r]||[]).push(node(e));});
    const fixed=[...document.querySelectorAll('*')].filter(e=>{const s=getComputedStyle(e);const r=e.getBoundingClientRect();return s.position==='fixed'&&r.width>60&&r.height>60&&parseFloat(s.opacity)>0.01&&parseInt(s.zIndex||'0')>=2;}).slice(0,15).map(node);
    return { roleCounts:Object.fromEntries(Object.entries(roles).map(([k,v])=>[k,v.length])), roleSamples:Object.fromEntries(Object.entries(roles).map(([k,v])=>[k,v.slice(0,2)])), fixed };
  })()`);

  await writeFile('/tmp/overlay-ref-discover.json', JSON.stringify(inv, null, 2));
  const summarize = (name) => { const d = inv[name]; if (!d) return; process.stdout.write(`\n[${name}] url=${d.url} dialogs=${d.dialogs?.length||0} menus=${d.menus?.length||0} menuitems=${d.menuitems?.length||0} highZ=${d.highZ?.length||0}\n`); (d.highZ||[]).slice(0,4).forEach(n=>process.stdout.write(`   highZ <${n.tag} role=${n.role} cls="${(n.cls||'').slice(0,40)}"> ${n.rect.w}x${n.rect.h} radius=${n.style.borderRadius} shadow=${(n.style.boxShadow||'').slice(0,30)} bg=${n.style.bg}\n`)); (d.dialogs||[]).slice(0,3).forEach(n=>process.stdout.write(`   dialog cls="${(n.cls||'').slice(0,40)}" radius=${n.style.borderRadius} shadow=${(n.style.boxShadow||'').slice(0,24)} bg=${n.style.bg}\n`)); (d.menus||[]).slice(0,2).forEach(n=>process.stdout.write(`   menu cls="${(n.cls||'').slice(0,40)}" radius=${n.style.borderRadius} shadow=${(n.style.boxShadow||'').slice(0,24)} bg=${n.style.bg}\n`)); };
  ['baseline','workspaceMenu','slashMenu'].forEach(summarize);
  const pi = inv.portalInv || {};
  process.stdout.write('\n[portalInv] roleCounts=' + JSON.stringify(pi.roleCounts) + '\n');
  (pi.fixed||[]).slice(0,8).forEach(n=>process.stdout.write(`   fixed <${n.tag} role=${n.role}> ${n.rect.w}x${n.rect.h} z=${n.style.zIndex} radius=${n.style.borderRadius} shadow=${(n.style.boxShadow||'').slice(0,26)} bg=${n.style.bg} op=${n.style.opacity}\n`));
  process.stdout.write('\nwrote /tmp/overlay-ref-discover.json\n');
} finally {
  socket?.close(); try { chrome.kill(); } catch {}
  rm(profileDir, { recursive: true, force: true, maxRetires: 5 }).catch(() => {});
}
