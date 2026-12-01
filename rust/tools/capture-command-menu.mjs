import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) {
      const value = list[index + 1];
      pairs.push([token.slice(2), value && !value.startsWith('--') ? value : 'true']);
    }
    return pairs;
  }, []),
);

const mode = args.mode ?? 'reference';
const credsPath = args.creds ?? '/tmp/nudge-ref-creds.json';
const route = args.route ?? '/objects/people';
const query = args.query ?? 'acme';
const label = args.label ?? `command-menu-${mode}`;
const theme = args.theme ?? 'light';
const tokenFile = args.token;
const outDir = args.out ?? join(HERE, '..', 'parity', 'ui');
mkdirSync(outDir, { recursive: true });
const seededOrigin = args.origin;
const profileDir = args.reuse ? (mkdirSync(args.reuse, { recursive: true }), args.reuse) : await mkdtemp(join(tmpdir(), 'nudge-cmdmenu-'));
const keepProfile = Boolean(args.reuse);

const creds = existsSync(credsPath) ? JSON.parse(readFileSync(credsPath, 'utf8')) : {};
const seeded = tokenFile && existsSync(tokenFile) ? JSON.parse(readFileSync(tokenFile, 'utf8')) : null;
const origin = seededOrigin ?? creds.origin ?? 'http://127.0.0.1:3001';

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
]
  .filter(Boolean)
  .find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) throw new Error('Refusing the production Chrome bundle');

const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, labelText, ms = 90000) => { const s = Date.now(); while (Date.now() - s < ms) { try { if (await cond()) return true; } catch {} await delay(250); } throw new Error('timeout ' + labelText); };

const chrome = spawn(chromePath, ['--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage', '--disable-background-networking', '--disable-extensions', '--force-color-profile=srgb', '--remote-allow-origins=*', '--window-size=1440,900', `--remote-debugging-port=${9400 + (process.pid % 300)}`, `--user-data-dir=${profileDir}`, 'about:blank'], { stdio: 'ignore' });

const EXTRACT = `(() => {
  const cls = (el) => (el.getAttribute('class')||'');
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { if (!el) return null; const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const pick = (el, props) => { if (!el) return null; const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s[p]; return o; };
  const bodyAncestor = (el) => { let n = el; for (let d=0; d<20 && n && n.parentElement !== document.body; d++) n = n.parentElement; return n; };
  const inputSel = 'input[placeholder="Type anything..."], .command-menu-input, [role=dialog] input, [data-testid="side-panel-focus"]';
  const inputs = [...document.querySelectorAll(inputSel)].filter((el) => el.getBoundingClientRect().height > 0);
  const input = inputs.sort((a,b)=>b.getBoundingClientRect().width-a.getBoundingClientRect().width)[0] || document.querySelector(inputSel);
  const panelFromInput = (() => { let el = input; for (let d=0; d<12 && el; d++) { el = el.parentElement; if (!el) break; const r = el.getBoundingClientRect(); if (r.height > 250 && r.width > 200 && r.width < innerWidth*0.9) return el; } let e2 = input; for (let d=0; d<12 && e2; d++){ e2=e2.parentElement; if (e2 && e2.tagName==='ASIDE') return e2; } return bodyAncestor(input); })();
  const overlay = panelFromInput || document.querySelector('[role=dialog], .command-menu-panel');
  const backdrop = [...document.querySelectorAll('div,aside')].filter((el)=>{const r=el.getBoundingClientRect();const s=getComputedStyle(el);return (s.position==='fixed'||s.position==='absolute') && r.width>=innerWidth*0.9 && r.height>=innerHeight*0.9 && (parseFloat(s.backgroundColor.split(',')[3]||'1')>0.01 || s.backdropFilter!=='none' || s.backgroundColor!=='rgba(0, 0, 0, 0)');})[0] || null;
  const iconInfo = (el) => { const svg = el && el.querySelector ? el.querySelector('svg') : null; if (!svg) return null; return { rect: box(svg), stroke: getComputedStyle(svg).stroke, strokeWidth: svg.getAttribute('stroke-width'), width: svg.getAttribute('width'), height: svg.getAttribute('height') }; };
  const avatarInfo = (el) => { const img = el.querySelector('img'); if (img) return { kind: 'img', src: (img.getAttribute('src')||'').slice(0,48), rect: box(img), style: pick(img,['width','height','borderRadius','backgroundColor','fontSize','fontWeight','color']) }; const rowX = el.getBoundingClientRect().x; const cands = [...el.querySelectorAll('*')].filter((c)=>{const r=c.getBoundingClientRect();return r.width>=12&&r.width<=36&&r.height>=12&&r.height<=36&&r.x<=rowX+24;}); const chip = cands.find((c)=>{const b=getComputedStyle(c).backgroundColor;return b!=='rgba(0, 0, 0, 0)'&&b!=='transparent';}) || cands[cands.length-1]; const letter = chip ? (chip.innerText||chip.textContent||'').trim() : ''; return { kind: chip && chip.querySelector('svg') ? 'svg' : (letter ? 'letter' : 'none'), letter: letter && letter.length<=2 ? letter : null, rect: box(chip), style: pick(chip, ['width','height','borderRadius','backgroundColor','fontSize','fontWeight','color','padding','margin','textAlign','lineHeight']), glyphStyle: chip ? (()=>{const g=[...chip.querySelectorAll('*')].find((n)=>n.children.length===0&&(n.textContent||'').trim());return g?{fs:getComputedStyle(g).fontSize,fw:getComputedStyle(g).fontWeight,color:getComputedStyle(g).color.slice(0,26)}:null;})() : null, svg: iconInfo(chip || el) }; };
  const panelW = overlay ? overlay.getBoundingClientRect().width : 0;
  const rowLike = (el) => { const r = el.getBoundingClientRect(); if (r.height < 24 || r.height > 60 || r.width < Math.max(180, panelW * 0.5)) return false; const t = (el.innerText || '').trim(); if (!t || t.length > 80) return false; if (!(el.querySelector('svg') || el.querySelector('img') || /[A-Za-z0-9]/.test(t))) return false; return true; };
  const itemCands = overlay ? [...overlay.querySelectorAll('a,button,li,[role=option],[role=menuitem],[data-selectable-id],div')].filter(rowLike) : [];
  const seen = new Set(); const items = [];
  for (const el of itemCands) { const key = Math.round(el.getBoundingClientRect().y) + '|' + (el.innerText||'').trim().slice(0,20); if (seen.has(key)) continue; seen.add(key); if (items.length>=24) break;
    const leafs = [...el.querySelectorAll('div,span,p')].filter((c)=>c.children.length===0 && (c.innerText||c.textContent||'').trim()).map((c)=>({ t:(c.innerText||c.textContent||'').replace(/\\s+/g,' ').trim(), rect:box(c), fs:getComputedStyle(c).fontSize, fw:getComputedStyle(c).fontWeight, color:getComputedStyle(c).color.slice(0,26) }));
    const bgChild = [...el.querySelectorAll('*')].map((c)=>{const s=getComputedStyle(c);const r=c.getBoundingClientRect();return {cls:cls(c).split(' ').slice(0,2).join('.'),rect:box(c),bg:s.backgroundColor,borderRadius:s.borderRadius,transition:s.transition,dur:s.transitionDuration};}).find((c)=>c.bg!=='rgba(0, 0, 0, 0)'&&c.bg!=='transparent'&&c.rect.height>=20&&c.rect.width>=el.getBoundingClientRect().width*0.6);
    items.push({ tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), cls: cls(el).split(' ').slice(0,2).join('.'), text: (el.innerText||'').replace(/\\s+/g,' ').trim().slice(0,120), rect: box(el), style: pick(el, ['display','alignItems','gap','height','minHeight','padding','borderRadius','backgroundColor','color','fontSize','cursor']), highlight: bgChild || null, descendants: [...el.querySelectorAll('*')].slice(0,14).map((c)=>{const r=c.getBoundingClientRect();const s=getComputedStyle(c);return {tag:c.tagName.toLowerCase(),cls:cls(c).split(' ').slice(0,2).join('.'),rect:box(c),bg:s.backgroundColor,radius:s.borderRadius,fs:s.fontSize,fw:s.fontWeight,color:s.color.slice(0,30),pos:s.position,pad:s.padding};}), html: el.outerHTML.slice(0,900), avatar: avatarInfo(el), leafs: leafs.slice(0,6), hotkey: (el.querySelector('kbd,[class*="hotkey" i],[class*="shortcut" i]')?.innerText||'').trim() || null });
  }
  const headerCands = overlay ? [...overlay.querySelectorAll('*')].filter((el)=>el.children.length===0 && /^[A-Za-z][A-Za-z ()/0-9]{1,26}$/.test((el.textContent||'').trim()) && el.getBoundingClientRect().height>4 && el.getBoundingClientRect().height<40) : [];
  const headers = headerCands.map((el)=>({ text:(el.textContent||'').trim(), cls:cls(el).split(' ')[0], rect:box(el), style: pick(el,['fontSize','fontWeight','color','textTransform','letterSpacing','height','padding','margin','opacity']) })).slice(0,20);
  const footerCands = overlay ? [...overlay.querySelectorAll('*')].filter((el)=>/navigate|select|close|to create|up and down|move/i.test(el.innerText||'') && (el.innerText||'').length<200 && el.getBoundingClientRect().height>0) : [];
  const footer = footerCands.sort((a,b)=>a.innerText.length-b.innerText.length)[0] ? { text: (footerCands.sort((a,b)=>a.innerText.length-b.innerText.length)[0].innerText||'').replace(/\\s+/g,' ').trim().slice(0,200), rect: box(footerCands.sort((a,b)=>a.innerText.length-b.innerText.length)[0]), style: pick(footerCands.sort((a,b)=>a.innerText.length-b.innerText.length)[0], ['fontSize','color','padding','gap','display','justifyContent','borderTop','backgroundColor']) } : null;
  const PANEL = ['position','width','maxWidth','minWidth','height','maxHeight','top','left','right','bottom','margin','padding','borderRadius','border','boxShadow','backgroundColor','color','zIndex','transform','transition','transitionDuration','transitionTimingFunction','overflow','display','flexDirection'];
  const anims = (el) => el ? el.getAnimations({ subtree: true }).slice(0,6).map((a) => ({ state: a.playState, dur: a.effect?.getTiming?.().duration ?? null, easing: a.effect?.getTiming?.().easing ?? null, fill: a.effect?.getTiming?.().fill ?? null })) : [];
  const themed = document.querySelector('.light, .dark') ?? document.documentElement;
  const headerEl = (() => { let h = input; for (let d = 0; d < 8 && h; d++) { h = h.parentElement; if (!h) break; const r = h.getBoundingClientRect(); if (r.height >= 40 && r.height <= 64 && r.width >= 200) return h; } return null; })();
  const headerButtons = headerEl ? [...headerEl.querySelectorAll('button,[role=button],svg')].map((el) => { const host = el.tagName.toLowerCase()==='svg' ? el.closest('button,[role=button]') || el.parentElement : el; const r = host.getBoundingClientRect(); return { tag: host.tagName.toLowerCase(), aria: host.getAttribute('aria-label'), title: (host.getAttribute('title')||'').slice(0,30), rect: box(host), style: pick(host, ['width','height','padding','backgroundColor','border','borderRadius','color']), svg: iconInfo(host) }; }).filter((b,i,arr)=>arr.findIndex((x)=>x.rect.x===b.rect.x && b.tag==='button')===i) : [];
  const dock = (() => { let el = overlay; for (let d = 0; d < 12 && el; d++) { if (el.tagName === 'ASIDE' || el.parentElement === document.body) return el; el = el.parentElement; } return overlay; })();
  const rs = getComputedStyle(themed);
  const tokens = {};
  for (const t of ['--t-font-size-md','--t-font-size-sm','--t-font-weight-medium','--t-background-primary','--t-background-tertiary','--t-background-quaternary','--t-font-color-primary','--t-font-color-tertiary','--t-border-radius-md','--t-border-radius-lg','--t-animation-duration-fast','--t-animation-duration-normal','--t-spacing-1','--t-spacing-2','--t-spacing-4','--t-icon-size-md']) tokens[t] = rs.getPropertyValue(t).trim();
  return JSON.stringify({
    href: location.href, hasInput: Boolean(input),
    overlayCls: overlay ? cls(overlay).split(' ').slice(0,2).join('.') : null, overlayTag: overlay ? overlay.tagName.toLowerCase() : null,
    panelRect: box(overlay), panelStyle: pick(overlay, PANEL), panelAnimations: anims(overlay),
    backdrop: backdrop ? { cls: cls(backdrop).split(' ').slice(0,2).join('.'), rect: box(backdrop), style: pick(backdrop,['position','inset','top','left','width','height','backgroundColor','backdropFilter','zIndex']) } : null,
    input: input ? { placeholder: input.getAttribute('placeholder'), value: input.value, testid: input.getAttribute('data-testid'), ariaLabel: input.getAttribute('aria-label'), role: input.getAttribute('role'), rect: box(input), style: pick(input,['fontSize','color','backgroundColor','border','padding','height']) } : null,
    headerBar: headerEl ? { rect: box(headerEl), style: pick(headerEl, ['height','backgroundColor','padding','gap','borderBottom','display','alignItems','borderRadius']) } : null,
    headerButtons,
    dock: dock ? { tag: dock.tagName.toLowerCase(), cls: cls(dock).split(' ').slice(0,2).join('.'), rect: box(dock), style: pick(dock, ['position','width','borderLeft','borderRight','boxShadow','backgroundColor','zIndex','transition','transitionDuration','transform']) } : null,
    activeTag: document.activeElement ? document.activeElement.tagName : null,
    items, headers, footer, tokens,
    panelChain: (() => { const out=[]; let el=input; for(let d=0;d<10&&el;d++){const r=el.getBoundingClientRect();const s=getComputedStyle(el);out.push({d,tag:el.tagName.toLowerCase(),cls:cls(el).split(' ').slice(0,2).join('.'),role:el.getAttribute('role'),pos:s.position,x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height),z:s.zIndex,bg:s.backgroundColor.slice(0,26)});el=el.parentElement;} return out; })(),
    innerW: window.innerWidth, innerH: window.innerHeight,
  });
})()`;

let socket;
const pending = new Map();
const netEvents = [];
try {
  const port = 9400 + (process.pid % 300);
  await waitFor(async () => (await fetch(`http://127.0.0.1:${port}/json/version`)).ok, 'devtools');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  socket = new WebSocket(targets.find((t) => t.type === 'page').webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let id = 0;
  socket.onmessage = (m) => { const p = JSON.parse(m.data); if (p.id && pending.has(p.id)) { const { resolve, reject } = pending.get(p.id); pending.delete(p.id); p.error ? reject(new Error(p.error.message)) : resolve(p.result); return; } if (p.method === 'Network.requestWillBeSent') { const req = p.params.request ?? {}; const url = req.url ?? ''; if (/search|graphql|metadata|rest|\/rpc/i.test(url) || /searchTerm|search_input|searchInput|SearchRecords/i.test(req.postData ?? '')) netEvents.push({ url: url.slice(0, 160), method: req.method, postData: (req.postData ?? '').slice(0, 1200) }); } };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const i = ++id; pending.set(i, { resolve, reject }); socket.send(JSON.stringify({ id: i, method, params })); });
  const ev = async (e) => { const r = await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) { const d = r.exceptionDetails; throw new Error('evaluate failed @line' + (d.lineNumber ?? '?') + 'col' + (d.columnNumber ?? '?') + ': ' + (d.exception?.description ?? d.text)); } return r.result.value; };
  await send('Page.enable'); await send('Runtime.enable'); await send('Network.enable');
  const centerOf = async (e) => await ev(`(() => { const el = ${e}; if (!el) return null; el.scrollIntoView({block:'center'}); const r = el.getBoundingClientRect(); return (r.width===0&&r.height===0)?null:{x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  const clickAt = async (pt) => { await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y }); await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 }); await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 }); };
  const clickEl = async (e) => { const pt = await centerOf(e); if (pt) { await clickAt(pt); return true; } return false; };
  const typeInto = async (e, t) => { const pt = await centerOf(e); if (pt) { await clickAt(pt); await send('Input.insertText', { text: t }); } };
  const pressKey = async ({ key, ctrl = false, meta = false }) => { const codes = { k: 75, Escape: 27, Enter: 13 }; const keyCode = codes[key] ?? key.toUpperCase().charCodeAt(0); const code = key.length === 1 ? 'Key' + key.toUpperCase() : key; const modifiers = (ctrl ? 2 : 0) | (meta ? 4 : 0); const text = key.length === 1 ? key : undefined; await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers }); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: text ?? key, code, text, unmodifiedText: text, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: text ?? key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers }); };

  const menuOpen = () => ev(`(() => { const sel='input[placeholder="Type anything..."], .command-menu-input, [role=dialog] input, [data-testid="side-panel-focus"]'; const ins=[...document.querySelectorAll(sel)].filter((el)=>el.getBoundingClientRect().height>0); return ins.length>0; })()`);
  const kidsCount = () => ev('document.body.children.length');

  if (seeded) {
    await send('Page.navigate', { url: `${origin}/welcome` });
    await waitFor(async () => (await ev('document.readyState')) === 'complete', 'welcome');
    await delay(1500);
    await ev(`(() => { localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)}); localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)}); localStorage.setItem('nudge.serverUrl', ${JSON.stringify(seeded.serverUrl ?? seeded.origin ?? origin)}); localStorage.setItem('nudge.theme', ${JSON.stringify(theme)}); })()`);
  } else {
    await send('Page.navigate', { url: `${origin}${route}` });
    await waitFor(async () => (await ev('document.readyState')) === 'complete', 'route');
    await delay(3500);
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
    }
  }
  await send('Page.navigate', { url: `${origin}${route}` });
  await waitFor(async () => (await ev('document.querySelectorAll("button, [role=button], table, [class*=index-table]").length')) > 0, 'app shell mounted', 90000);
  await delay(2500);
  if (process.env.DUMP) {
    console.log('DUMP', await ev(`JSON.stringify({ path: location.pathname, buttons: [...document.querySelectorAll('button')].map((b)=>b.getAttribute('aria-label')||b.textContent.trim().slice(0,18)).slice(0,24), menu: { backdrop: document.querySelectorAll('.command-menu-backdrop').length, panel: document.querySelectorAll('.command-menu-panel').length, input: document.querySelectorAll('.command-menu-input').length, testid: document.querySelectorAll('[data-testid=side-panel-focus]').length }, inputs: [...document.querySelectorAll('input')].map((i)=>({ph:i.placeholder,h:Math.round(i.getBoundingClientRect().height)})).slice(0,8), shell: (document.body.innerText||'').slice(0,140) })`, null));
  }

  netEvents.length = 0;
  const baseline = await kidsCount();
  let opened = false;
  const attempts = [];
  for (const [name, fn] of [
    ['search-button', async () => clickEl('document.querySelector(\'button[aria-label="Search"], button[aria-label*="earch"]\')')],
    ['global-search', async () => clickEl('document.querySelector(\'button.global-search, [class*=global-search]\')')],
    ['search-text', async () => clickEl('([...document.querySelectorAll("button,[role=button]")].filter((b)=>/search/i.test(b.textContent||"")).sort((a,b)=>a.textContent.length-b.textContent.length)[0])')],
    ['search-input', async () => clickEl('document.querySelector(\'input[placeholder="Type anything..."], .command-menu-input\')')],
    ['meta-k', async () => pressKey({ key: 'k', meta: true })],
    ['slash', async () => pressKey({ key: '/' })],
  ]) {
    await fn();
    await delay(2500);
    const o = await menuOpen();
    attempts.push({ name, open: o, kids: `${baseline}->${await kidsCount()}` });
    if (o) { opened = true; break; }
  }
  await delay(1200);

  const defaultState = opened ? JSON.parse(await ev(EXTRACT)) : { error: 'menu did not open', attempts };
  writeFileSync(join(outDir, `${label}-default.json`), JSON.stringify(defaultState, null, 2));
  writeFileSync(join(outDir, `${label}-default.png`), Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));

  let typedState = null;
  if (opened) {
    const before = netEvents.length;
    await typeInto('(() => { const ins=[...document.querySelectorAll(\'input[placeholder="Type anything..."], .command-menu-input\')].filter((el)=>el.getBoundingClientRect().height>0); return ins[0]; })()', query);
    await delay(3200);
    typedState = JSON.parse(await ev(EXTRACT));
    typedState.wireRequests = netEvents.slice(before);
    writeFileSync(join(outDir, `${label}-typed.json`), JSON.stringify(typedState, null, 2));
    writeFileSync(join(outDir, `${label}-typed.png`), Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
  }

  let filterState = null;
  if (opened) {
    const filterBtn = 'document.querySelector(\'button[aria-label="Filter by object type"], button[aria-label*="Filter by"]\')';
    if (await clickEl(filterBtn)) {
      await delay(1500);
      filterState = JSON.parse(await ev(`(() => {
        const box = (el) => { const r = el.getBoundingClientRect(); return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }; };
        const pick = (el, props) => { const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s[p]; return o; };
        const popups = [...document.querySelectorAll('div,ul')].filter((el) => { const s = getComputedStyle(el); const r = el.getBoundingClientRect(); return (s.position === 'fixed' || s.position === 'absolute') && r.height > 60 && r.width > 120 && el.innerText && el.innerText.length < 2000 && !el.closest('aside'); });
        const popup = document.querySelector('#command-menu-filter-popup') || document.querySelector('[data-dropdown-content][data-type="picker"]') || popups.sort((a, b) => b.querySelectorAll('*').length - a.querySelectorAll('*').length)[0] || null;
        const rows = popup ? [...popup.querySelectorAll('li,button,[role=option],[role=menuitem],div')].filter((el) => { const r = el.getBoundingClientRect(); return r.height >= 20 && r.height <= 48 && (el.innerText || '').trim().length > 0 && (el.innerText || '').trim().length < 60; }).slice(0, 20).map((el) => ({ tag: el.tagName.toLowerCase(), text: (el.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 50), rect: box(el), style: pick(el, ['height','padding','gap','alignItems','borderRadius','backgroundColor','fontSize','color']), hasSvg: Boolean(el.querySelector('svg')), svg: (() => { const s = el.querySelector('svg'); return s ? { w: s.getAttribute('width'), stroke: getComputedStyle(s).stroke } : null; })() })) : [];
        return JSON.stringify({ popup: popup ? { rect: box(popup), style: pick(popup, ['position','width','maxHeight','padding','borderRadius','boxShadow','backgroundColor','border','zIndex']), html: popup.outerHTML.slice(0, 1400), text: (popup.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 400) } : null, rows, headerText: popup ? [...popup.querySelectorAll('*')].filter((el)=>el.children.length===0&&(el.innerText||'').trim()&&(el.innerText||'').length<30).slice(0,6).map((el)=>({t:el.innerText.trim(),fs:getComputedStyle(el).fontSize,fw:getComputedStyle(el).fontWeight,color:getComputedStyle(el).color.slice(0,26)})) : [] });
      })()`));
      writeFileSync(join(outDir, `${label}-filter.json`), JSON.stringify(filterState, null, 2));
      writeFileSync(join(outDir, `${label}-filter.png`), Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
      await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
      await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    }
  }

  const summary = {
    label, mode, origin, route, opened, attempts,
    panelRect: defaultState.panelRect ?? null,
    overlayTag: defaultState.overlayTag ?? null, overlayCls: defaultState.overlayCls ?? null,
    backdrop: defaultState.backdrop ? defaultState.backdrop.style?.backgroundColor : null,
    placeholder: defaultState.input?.placeholder ?? null,
    defaultItemCount: defaultState.items?.length ?? 0,
    defaultHeaders: (defaultState.headers ?? []).map((h) => h.text).filter((v, i, a) => a.indexOf(v) === i),
    footer: defaultState.footer?.text ?? null,
    typedItemCount: typedState?.items?.length ?? null,
    typedHeaders: (typedState?.headers ?? []).map((h) => h.text).filter((v, i, a) => a.indexOf(v) === i),
    wireCount: typedState?.wireRequests?.length ?? 0,
    filterPopup: filterState?.popup ? (filterState.popup.text || '').slice(0, 70) : null,
    filterRowCount: filterState?.rows?.length ?? 0,
    wireSample: (typedState?.wireRequests ?? []).slice(0, 3).map((w) => ({ url: w.url, hasSearch: /search/i.test(w.postData || w.url) })),
  };
  writeFileSync(join(outDir, `${label}.json`), JSON.stringify({ label, mode, origin, route, query, opened, attempts, viewport: { innerW: defaultState.innerW, innerH: defaultState.innerH }, default: defaultState, typed: typedState, summary }, null, 2));
  console.log(JSON.stringify(summary, null, 2));
} catch (error) {
  console.error('CAPTURE_FAILED', error && error.message ? error.message : String(error));
  process.exitCode = 1;
} finally {
  try { socket?.close(); } catch {}
  chrome.kill('SIGKILL');
  if (!keepProfile) await rm(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }).catch(() => {});
}
