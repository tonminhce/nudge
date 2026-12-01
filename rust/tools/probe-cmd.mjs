import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const creds = JSON.parse(readFileSync('/tmp/nudge-ref-creds.json', 'utf8'));
const origin = creds.origin;
const route = process.env.ROUTE ?? '/objects/people';
const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, label, ms = 90000) => { const s = Date.now(); while (Date.now() - s < ms) { try { if (await cond()) return true; } catch {} await delay(250); } throw new Error('timeout ' + label); };

const profileDir = process.env.FRESH ? await (await import('node:fs/promises')).mkdtemp('/tmp/nudge-cmd-fresh-') : '/tmp/nudge-cmdmenu-ref-profile';
const port = 9450 + (process.pid % 100);
const chrome = spawn(chromePath, ['--headless=new', '--no-sandbox', '--disable-gpu', '--remote-allow-origins=*', '--window-size=1440,900', `--remote-debugging-port=${port}`, `--user-data-dir=${profileDir}`, 'about:blank'], { stdio: 'ignore' });
let socket; const pending = new Map();
try {
  await waitFor(async () => (await fetch(`http://127.0.0.1:${port}/json/version`)).ok, 'devtools');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  socket = new WebSocket(targets.find((t) => t.type === 'page').webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let id = 0;
  socket.onmessage = (m) => { const p = JSON.parse(m.data); if (p.id && pending.has(p.id)) { const { resolve, reject } = pending.get(p.id); pending.delete(p.id); p.error ? reject(new Error(p.error.message)) : resolve(p.result); } };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); socket.send(JSON.stringify({ id: i, method, params })); });
  const ev = async (e) => { const r = await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
  await send('Page.enable'); await send('Runtime.enable');
  await send('Emulation.clearDeviceMetricsOverride').catch(() => {});

  const centerOf = async (e) => await ev(`(() => { const el = ${e}; if (!el) return null; el.scrollIntoView({block:'center'}); const r = el.getBoundingClientRect(); return (r.width===0&&r.height===0)?null:{x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  const clickAt = async (pt) => { await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y }); await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 }); await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 }); };
  const clickEl = async (e) => { const pt = await centerOf(e); if (pt) { await clickAt(pt); return true; } return false; };
  const typeInto = async (e, t) => { const pt = await centerOf(e); if (pt) { await clickAt(pt); await send('Input.insertText', { text: t }); } };

  await send('Page.navigate', { url: `${origin}${route}` });
  await waitFor(async () => (await ev('document.readyState')) === 'complete', 'load');
  await delay(4000);
  if (await ev('location.pathname').then((p) => p.startsWith('/welcome'))) {
    await send('Page.navigate', { url: `${origin}/welcome` });
    await delay(2500);
    await clickEl('([...document.querySelectorAll("button,a,div,span,p")].filter((el)=>/^continue$/i.test((el.textContent||"").trim())).sort((a,b)=>a.children.length-b.children.length)[0])');
    await delay(2000);
    await waitFor(async () => await ev('Boolean(document.querySelector("input"))'), 'email');
    await typeInto('([...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||""))||document.querySelector("input"))', creds.email); await delay(700);
    await clickEl('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|next/i.test(b.textContent||"")))'); await delay(1600);
    if (!(await ev('Boolean(document.querySelector("input[type=password]"))'))) await clickEl('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|next/i.test(b.textContent||"")))');
    await waitFor(async () => await ev('Boolean(document.querySelector("input[type=password]"))'), 'password');
    await typeInto('document.querySelector("input[type=password]")', creds.password); await delay(700);
    await clickEl('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|next/i.test(b.textContent||"")))');
    await waitFor(async () => !(await ev('location.pathname')).startsWith('/welcome'), 'authed');
    await send('Page.navigate', { url: `${origin}${route}` });
    await delay(4000);
  }
  console.log('path', await ev('location.pathname'), 'authed?', await ev('!location.pathname.startsWith("/welcome")'));
  const overlayOpen = () => ev(`(() => { const kids=[...document.body.children]; return kids.some((el,i)=>i>=2 && el.querySelector && el.querySelector('input[placeholder="Type anything..."]')); })()`);
  const pressMetaK = async () => { await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'k', code: 'KeyK', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75, modifiers: 4 }); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'k', code: 'KeyK', text: 'k', unmodifiedText: 'k', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75, modifiers: 4 }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'k', code: 'KeyK', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75, modifiers: 4 }); };
  const btnInfo = await ev(`(() => { const b = document.querySelector('button[aria-label="Search"], button[aria-label*="earch"]'); if (!b) return null; const r = b.getBoundingClientRect(); return { x: r.x + r.width/2, y: r.y + r.height/2, w: Math.round(r.width), h: Math.round(r.height), label: b.getAttribute('aria-label') }; })()`);
  console.log('searchBtn', JSON.stringify(btnInfo));
  await ev(`(() => { window.__kd = 0; window.__lastKey = ''; document.addEventListener('keydown', (e) => { window.__kd++; window.__lastKey = e.key + (e.metaKey?'+meta':'') + (e.ctrlKey?'+ctrl':''); }, true); return true; })()`);
  const state = () => ev(`JSON.stringify({ kd: window.__kd, lastKey: window.__lastKey, active: String(document.activeElement && (document.activeElement.tagName + ':' + (document.activeElement.getAttribute && document.activeElement.getAttribute('placeholder') || ''))), kids: document.body.children.length, portalInput: [...document.body.children].some((el,i)=>i>=2 && el.querySelector && el.querySelector('input[placeholder="Type anything..."]')) })`);
  console.log('state-before', await state());
  const jsClick = (sel) => ev(`(() => { const el = document.querySelector(${JSON.stringify(sel)}); if (!el) return false; el.scrollIntoView(); el.click(); return true; })()`);
  const esc = async () => { await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 }); };
  for (let i = 0; i < 3; i++) { await esc(); await delay(400); }
  await delay(600);
  const baseline = JSON.parse(await state()).kids;
  const OPENONLY = process.env.OPENONLY;
  const openers = [
    ['button-js', async () => jsClick('button[aria-label="Search"], button[aria-label*="earch"]')],
    ['meta-k', pressMetaK],
    ['ctrl-k', async () => { await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'k', code: 'KeyK', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75, modifiers: 2 }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'k', code: 'KeyK', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75, modifiers: 2 }); }],
  ].filter((o) => !OPENONLY || o[0] === OPENONLY);
  let opened = false;
  for (const [name, fn] of openers) {
    await fn();
    await delay(1800);
    const s = JSON.parse(await state());
    console.log('after', name, JSON.stringify({ ...s, baseline }));
    if (s.kids > baseline) { opened = true; console.log('OPENED via', name, 'kids', baseline, '->', s.kids); break; }
  }
  console.log('opened?', opened);
  await delay(1000);
  { const { data } = await send('Page.captureScreenshot', { format: 'png' }); const { writeFileSync } = await import('node:fs'); writeFileSync('rust/parity/ui/probe-ref-open.png', Buffer.from(data, 'base64')); console.log('wrote rust/parity/ui/probe-ref-open.png'); }
  const dump = await ev(`(() => {
    const cls = (el) => (el.getAttribute('class')||'');
    const px = (n) => Math.round(n * 100) / 100;
    const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
    const pick = (el, props) => { const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s[p]; return o; };
    const kids = [...document.body.children];
    const inputs = [...document.querySelectorAll('input[placeholder="Type anything..."]')].filter((el)=>el.getBoundingClientRect().height>0);
    const input = inputs.sort((a,b)=>b.getBoundingClientRect().width-a.getBoundingClientRect().width)[0] || [...document.querySelectorAll('input[placeholder="Type anything..."]')][0];
    // overlay = the body-level ancestor of the input (the portal), if any beyond kids[1]
    const bodyAncestor = (el) => { let n = el; while (n && n.parentElement !== document.body) n = n.parentElement; return n; };
    const inputPortal = input ? bodyAncestor(input) : null;
    const resultPortal = kids.filter((el,i)=>i>=2 && /Results|Navigation|Commands|Create/i.test(el.innerText||'')).sort((a,b)=>b.querySelectorAll('*').length-a.querySelectorAll('*').length)[0];
    const overlay = (inputPortal && inputPortal !== kids[1] ? inputPortal : null) || resultPortal || (input ? bodyAncestor(input.closest('div') || input) : null);
    if (!overlay) return JSON.stringify({ error: 'no overlay', kids: kids.map((el,i)=>({i,tag:el.tagName,cls:cls(el).slice(0,40),h:Math.round(el.getBoundingClientRect().height),txt:(el.innerText||'').slice(0,50)})) });
    // The visible panel is the positioned container that holds both header and results.
    let panel = input; for (let d=0; d<8 && panel; d++){ panel = panel.parentElement; if (panel && panel.getBoundingClientRect().height > 250) break; }
    // backdrop: any fixed element covering most of viewport
    const backdrop = [...document.querySelectorAll('div')].filter((el)=>{const r=el.getBoundingClientRect();const s=getComputedStyle(el);return s.position==='fixed' && r.width>=innerWidth*0.95 && r.height>=innerHeight*0.95;})[0] || null;
    // section headers: short text leaf nodes with uppercase-ish or standalone labels
    const leafs = [...overlay.querySelectorAll('div,span,p')].filter((el)=>el.children.length===0);
    const texts = leafs.map((el)=>({t:(el.innerText||el.textContent||'').replace(/\\s+/g,' ').trim(), tag:el.tagName.toLowerCase(), cls:cls(el).split(' ')[0], rect:box(el), style:pick(el,['fontSize','fontWeight','color','textTransform','letterSpacing','height','padding','margin','opacity','textOverflow','whiteSpace'])})).filter((n)=>n.t && n.rect.h>0);
    // result rows: siblings that contain an svg/img + text, height 24-64, under a scroll wrapper
    const rowSel = 'li, [class*="StyledItem"], div';
    const allRows = [...overlay.querySelectorAll('div')].filter((el)=>{const r=el.getBoundingClientRect();return r.height>=26 && r.height<=64 && r.width>300 && (el.querySelector('svg')||el.querySelector('img')) && [...el.querySelectorAll('*')].some((c)=>(c.innerText||c.textContent||'').trim().length>0);});
    const rows = allRows.slice(0,14).map((el)=>({ cls:cls(el).split(' ').slice(0,2).join('.'), rect:box(el), style:pick(el,['display','alignItems','gap','height','padding','borderRadius','backgroundColor','fontSize','cursor']), hasImg: Boolean(el.querySelector('img')), imgSrc:(el.querySelector('img')?.getAttribute('src')||'').slice(0,40), hasSvg: Boolean(el.querySelector('svg')), svgSize:(()=>{const s=el.querySelector('svg');return s?{w:s.getAttribute('width'),h:s.getAttribute('height'),stroke:getComputedStyle(s).stroke}:null})(), parts:[...el.querySelectorAll('div,span,p')].map((c)=>({t:(c.innerText||c.textContent||'').replace(/\\s+/g,' ').trim(),rect:box(c),fs:getComputedStyle(c).fontSize,fw:getComputedStyle(c).fontWeight,color:getComputedStyle(c).color.slice(0,20)})).filter((c)=>c.t).slice(0,6) }));
    return JSON.stringify({
      overlayCls: cls(overlay).split(' ')[0], panelCls: panel?cls(panel).split(' ')[0]:null, panelRect: panel?box(panel):null, panelStyle: panel?pick(panel,['position','width','maxWidth','height','top','left','right','borderRadius','boxShadow','backgroundColor','border','zIndex','margin','padding','transform','transition']):null,
      backdrop: backdrop?{cls:cls(backdrop).split(' ')[0], rect:box(backdrop), style:pick(backdrop,['position','inset','backgroundColor','backdropFilter','zIndex'])}:null,
      input: { rect:box(input), style:pick(input,['fontSize','color','backgroundColor','border','padding','height','placeholderColor']), placeholder: input.getAttribute('placeholder') },
      headerRect: (()=>{let h=input;for(let d=0;d<6&&h;d++){h=h.parentElement;if(h&&h.getBoundingClientRect().height>=44&&h.getBoundingClientRect().height<=80)return box(h);}return null})(),
      texts, rowCount: allRows.length, rows,
      panelChain: (() => { const out = []; let el = input; for (let d = 0; d < 10 && el; d++) { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); out.push({ d, tag: el.tagName.toLowerCase(), cls: cls(el).split(' ').slice(0,2).join('.'), role: el.getAttribute('role'), pos: s.position, x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height), z: s.zIndex, bg: s.backgroundColor.slice(0,24) }); el = el.parentElement; } return out; })(),
      innerW: window.innerWidth, innerH: window.innerHeight,
    }, null, 2);
  })()`);
  console.log(dump);
} catch (e) { console.error('FAILED', e.message); } finally { try { socket?.close(); } catch {} chrome.kill('SIGKILL'); }
