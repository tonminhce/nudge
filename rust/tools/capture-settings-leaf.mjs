import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const side = process.env.LEAF_SIDE ?? 'reference';
const routes = (process.env.LEAF_ROUTES ?? '/settings/profile').split(',');
const outDir = new URL(process.env.LEAF_OUT_DIR ?? '../parity/settings/leaf/', import.meta.url)
  .pathname;
mkdirSync(outDir, { recursive: true });
const prefix = process.env.LEAF_PREFIX ?? side;

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) throw new Error('Refusing the production Chrome bundle');

let origin;
let nudgeState;
if (side === 'nudge') {
  nudgeState = JSON.parse(readFileSync(process.env.NUDGE_TOKEN_FILE ?? '/tmp/nudge-token-mine.json', 'utf8'));
  origin = nudgeState.origin.replace(/\/$/, '');
} else {
  const creds = JSON.parse(readFileSync(process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
  origin = (creds.origin ?? 'http://127.0.0.1:3001').replace(/\/$/, '');
}

const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, label, ms = 90000) => {
  const s = Date.now();
  while (Date.now() - s < ms) { try { if (await cond()) return true; } catch {} await delay(250); }
  throw new Error('Timed out waiting for ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), `nudge-leaf-${side}-`));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  '--disable-background-networking', '--disable-extensions',
  '--remote-allow-origins=*', '--remote-debugging-port=' + port,
  '--user-data-dir=' + profileDir, 'about:blank',
], { stdio: 'ignore' });

const EXTRACT = `(() => {
  const px = (n) => Math.round(n);
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const KEYS = ['fontSize','fontFamily','fontWeight','color','backgroundColor','padding','gap','borderRadius','border','lineHeight','transform','whiteSpace','textOverflow','overflow','flexShrink','display','flexDirection','maxWidth','margin','textAlign','justifyContent','alignItems','textTransform','letterSpacing','height'];
  const styleOf = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of KEYS) o[k] = s[k]; return o; };
  const ownText = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim();
  const cls = (el) => (typeof el.className === 'string' ? el.className : el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 2).join(' ').slice(0, 48);
  const pickContainer = () => {
    const all = [...document.querySelectorAll('body *')];
    const capped = all.filter((el) => getComputedStyle(el).maxWidth === '760px' && el.getBoundingClientRect().height > 120);
    if (capped.length) return capped.sort((a, b) => a.querySelectorAll('*').length - b.querySelectorAll('*').length).pop();
    return document.querySelector('.settings-content') ?? document.querySelector('main') ?? document.body;
  };
  const container = pickContainer();
  const kindOf = (el) => {
    const tag = el.tagName.toLowerCase();
    if (/^h[1-3]$/.test(tag)) return 'heading';
    if (tag === 'label') return 'label';
    if (tag === 'input' || tag === 'textarea' || tag === 'select') return 'input';
    if (tag === 'button') return 'button';
    if (tag === 'a' && el.getAttribute('href')) return 'link';
    if (el.getAttribute('role') === 'status') return 'status';
    if (el.children.length === 0 && ownText(el)) return 'text';
    return null;
  };
  const leafModel = [...container.querySelectorAll('*')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && kindOf(el) !== null;
  }).slice(0, ${Number(process.env.LEAF_MAX_NODES ?? 300)}).map((el) => {
    const s = styleOf(el);
    return {
      kind: kindOf(el), text: ownText(el) || (el.value ?? '').toString().slice(0, 60) || null,
      tag: el.tagName.toLowerCase(), cls: cls(el), href: el.getAttribute('href'),
      inputType: el.type ?? null, placeholder: el.placeholder ?? null, readonly: el.readOnly ?? null,
      aria: el.getAttribute('aria-label'), rect: box(el), style: s,
    };
  });
  const outline = [];
  const walk = (el, depth) => {
    if (outline.length >= 320 || depth > 14) return;
    const r = el.getBoundingClientRect();
    if (r.width === 0 && r.height === 0) return;
    outline.push({ d: depth, tag: el.tagName.toLowerCase(), cls: cls(el), text: ownText(el).slice(0, 70) || null, src: el.tagName === 'IMG' ? (el.currentSrc || el.src || el.getAttribute('src')) : null, alt: el.tagName === 'IMG' ? el.getAttribute('alt') : null, rect: box(el), style: styleOf(el) });
    for (const c of el.children) walk(c, depth + 1);
  };
  walk(container, 0);
  const cssVars = (() => {
    const s = getComputedStyle(document.documentElement);
    const names = ['--t-font-size-md','--t-font-size-sm','--t-font-size-xs','--t-spacing-4','--t-spacing-8','--t-font-color-primary','--t-font-color-secondary','--t-font-color-light','--t-background-secondary','--t-border-color-medium'];
    const out = {};
    for (const n of names) out[n] = s.getPropertyValue(n).trim() || null;
    return out;
  })();
  const headerBand = [...document.querySelectorAll('body *')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.y < 64 && r.width > 0 && r.height > 0 && el.children.length === 0 && ownText(el);
  }).slice(0, 40).map((el) => ({ text: ownText(el).slice(0, 50), tag: el.tagName.toLowerCase(), href: el.getAttribute('href'), aria: el.closest('[aria-label]')?.getAttribute('aria-label') ?? null, rect: box(el), style: styleOf(el) }));
  const topBars = [...document.querySelectorAll('body *')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.y < 64 && r.width > 600 && r.height >= 32 && r.height <= 96;
  }).slice(0, 12).map((el) => ({ cls: cls(el), rect: box(el), style: styleOf(el) }));
  return { url: location.pathname, containerClass: cls(container), containerStyle: styleOf(container), headerBand, topBars, leafModel, outline, cssVars, bodyText: (document.body.innerText ?? '').slice(0, 2000) };
})()`;

let socket;
const pending = new Map();
try {
  await waitFor(async () => (await fetch('http://127.0.0.1:' + port + '/json/version')).ok, 'devtools');
  const targets = await (await fetch('http://127.0.0.1:' + port + '/json/list')).json();
  const page = targets.find((t) => t.type === 'page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let nextId = 0;
  socket.onmessage = (m) => {
    const p = JSON.parse(m.data);
    if (p.id && pending.has(p.id)) {
      const { resolve, reject } = pending.get(p.id);
      pending.delete(p.id);
      if (p.error) reject(new Error(p.error.message)); else resolve(p.result);
    }
  };
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++nextId; pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error('evaluate failed: ' + (r.exceptionDetails.exception?.description ?? r.exceptionDetails.text));
    return r.result.value;
  };
  const centerOf = async (expression) => await evaluate(`(() => {
    const el = ${expression}; if (!el) return null;
    el.scrollIntoView({ block: 'center', inline: 'center' });
    const r = el.getBoundingClientRect();
    if (r.width === 0 && r.height === 0) return null;
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`);
  const clickAt = async (pt) => {
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  };
  const clickEl = async (expr) => { const pt = await centerOf(expr); if (!pt) return false; await clickAt(pt); return true; };
  const typeInto = async (expr, text) => { const pt = await centerOf(expr); if (!pt) return false; await clickAt(pt); await send('Input.insertText', { text }); return true; };

  await send('Network.enable'); await send('Page.enable'); await send('Runtime.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });

  if (side === 'nudge') {
    await send('Page.navigate', { url: origin + '/welcome' });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
    await evaluate(`(() => { localStorage.setItem('nudge.token', ${JSON.stringify(nudgeState.token)}); localStorage.setItem('nudge.workspaceId', ${JSON.stringify(nudgeState.workspaceId)}); localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)}); ${process.env.LEAF_THEME ? `localStorage.setItem('nudge.theme', ${JSON.stringify(process.env.LEAF_THEME)});` : ''} return true; })()`);
  } else {
    const creds = JSON.parse(readFileSync(process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
    await send('Page.navigate', { url: origin + '/welcome' });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
    await delay(3000);
    const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await evaluate(`Boolean(${gate})`)) { await clickEl(gate); await delay(2000); }
    await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'login input');
    const emailExpr = `([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`;
    const submitExpr = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await typeInto(emailExpr, creds.email); await delay(600);
    await clickEl(submitExpr); await delay(1500);
    await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field');
    await typeInto(`document.querySelector('input[type=password]')`, creds.password); await delay(600);
    await clickEl(submitExpr);
    await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app', 90000);
    await delay(3000);
  }

  const settled = side === 'nudge'
    ? async () => (await evaluate('document.querySelectorAll(".settings-nav-item").length')) > 0
    : async () => (await evaluate('document.querySelectorAll(\'a[href^="/settings"]\').length')) > 0;

  await send('Page.navigate', { url: origin + routes[0] });
  await waitFor(settled, `${side} settings mount`);

  for (const entry of routes) {
    const [route, tab] = entry.split('#');
    await send('Page.navigate', { url: origin + route });
    await waitFor(settled, 'page ' + route);
    await delay(side === 'nudge' ? 1500 : 3000);
    if (tab) {
      const target = `([...document.querySelectorAll('button,a,[role=tab],div,span')].filter((el) => (el.textContent ?? '').trim() === ${JSON.stringify(tab)} && el.getBoundingClientRect().width > 0 && el.getBoundingClientRect().height > 0 && el.getBoundingClientRect().y > 0).sort((a, b) => a.children.length - b.children.length)[0])`;
      await clickEl(target);
      await delay(side === 'nudge' ? 1200 : 2500);
    }
    const data = await evaluate(EXTRACT);
    const slug = route.replace(/^\/+|\/+$/g, '').replace(/\//g, '-') + (tab ? '-' + tab.toLowerCase() : '');
    await writeFile(join(outDir, `${prefix}-${slug}.json`), JSON.stringify(data, null, 2));
    const shot = await send('Page.captureScreenshot', { format: 'png' });
    await writeFile(join(outDir, `${prefix}-${slug}.png`), Buffer.from(shot.data, 'base64'));
    process.stdout.write(`${side} ${route} -> ${data.url} (${data.leafModel.length} leaf nodes)\n`);
  }
} finally {
  socket?.close();
  chrome.kill();
  rm(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }).catch(() => {});
}
