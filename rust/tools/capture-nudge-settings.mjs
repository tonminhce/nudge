import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const src = JSON.parse(readFileSync('/tmp/nudge-token-mine.json', 'utf8'));
const state = { base: src.origin, accessToken: src.token, workspaceId: src.workspaceId };
const origin = state.base;
const outDir = new URL('../parity/settings/', import.meta.url).pathname;
const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) throw new Error('Refusing the production Chrome bundle');

const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, label, ms = 60000) => {
  const s = Date.now();
  while (Date.now() - s < ms) { try { if (await cond()) return true; } catch {} await delay(200); }
  throw new Error('Timed out waiting for ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-settings-n-'));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, ['--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  '--disable-background-networking', '--disable-extensions', '--remote-allow-origins=*',
  '--remote-debugging-port=' + port, '--user-data-dir=' + profileDir, 'about:blank'], { stdio: 'ignore' });

let socket; const pending = new Map();
try {
  await waitFor(async () => (await fetch('http://127.0.0.1:' + port + '/json/version')).ok, 'devtools');
  const targets = await (await fetch('http://127.0.0.1:' + port + '/json/list')).json();
  const page = targets.find((t) => t.type === 'page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let nextId = 0;
  socket.onmessage = (m) => { const p = JSON.parse(m.data); if (p.id && pending.has(p.id)) { const { resolve, reject } = pending.get(p.id); pending.delete(p.id); if (p.error) reject(new Error(p.error.message)); else resolve(p.result); } };
  const send = (method, params = {}) => new Promise((resolve, reject) => { const id = ++nextId; pending.set(id, { resolve, reject }); socket.send(JSON.stringify({ id, method, params })); });
  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error('evaluate failed: ' + (r.exceptionDetails.exception?.description ?? r.exceptionDetails.text));
    return r.result.value;
  };

  await send('Network.enable'); await send('Page.enable'); await send('Runtime.enable');
  await send('Page.navigate', { url: origin + '/welcome' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'load');
  await evaluate(`(() => { localStorage.setItem('nudge.token', ${JSON.stringify(state.accessToken)}); localStorage.setItem('nudge.workspaceId', ${JSON.stringify(state.workspaceId)}); localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)}); return true; })()`);

  const EXTRACT = `(() => {
    const px = (n) => Math.round(n);
    const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
    const styleOf = (el) => { const s = getComputedStyle(el); return { fontSize: s.fontSize, fontWeight: s.fontWeight, color: s.color, bg: s.backgroundColor, padding: s.padding, gap: s.gap, textTransform: s.textTransform, letterSpacing: s.letterSpacing, lineHeight: s.lineHeight, borderRadius: s.borderRadius, border: s.border, opacity: s.opacity }; };
    const iconOf = (el) => { const svg = el.querySelector('svg'); if (!svg) return null; const use = svg.querySelector('use'); const path = svg.querySelector('path'); return { use: use ? (use.getAttribute('href') ?? use.getAttribute('xlink:href')) : null, viewBox: svg.getAttribute('viewBox'), fill: getComputedStyle(svg).fill, pathD: path ? (path.getAttribute('d') ?? '').slice(0, 30) : null }; };
    const navAnchors = [...document.querySelectorAll('nav a, a[href^="/settings"], a[href="/logout"]')].map((el) => ({ tag: el.tagName.toLowerCase(), text: (el.textContent ?? '').trim().slice(0, 40), href: el.getAttribute('href'), icon: iconOf(el), rect: box(el), style: styleOf(el) })).filter((n) => n.text.length > 0);
    const head = (sel) => [...document.querySelectorAll(sel)].map((el) => ({ text: (el.textContent ?? '').trim().slice(0, 60), rect: box(el), style: styleOf(el) }));
    return { url: location.pathname, title: document.title, bodyText: (document.body.innerText ?? '').slice(0, 900), navAnchors, headings: head('h1,h2,h3'), labels: head('label').slice(0, 30), inputs: [...document.querySelectorAll('input, textarea, select')].map((el) => ({ tag: el.tagName.toLowerCase(), type: el.type ?? null, placeholder: el.placeholder ?? null, value: (el.value ?? '').slice(0, 30), rect: box(el) })).slice(0, 20) };
  })()`;

  const routes = ['/settings', '/settings/profile', '/settings/general', '/settings/members', '/settings/experience', '/settings/objects'];
  await send('Page.navigate', { url: origin + routes[0] });
  await waitFor(async () => { const n = await evaluate('document.querySelectorAll(".settings-nav-item").length'); return n > 0; }, 'settings nav mount', 60000);
  const pages = {};
  for (const route of routes) {
    await send('Page.navigate', { url: origin + route });
    await waitFor(async () => { const n = await evaluate('document.querySelectorAll(".settings-nav-item").length'); return n > 0; }, 'page ' + route, 60000);
    await delay(1200);
    pages[route] = await evaluate(EXTRACT);
  }
  await writeFile(join(outDir, 'nudge-pages.json'), JSON.stringify(pages, null, 2));
  await writeFile(join(outDir, 'nudge-nav.json'), JSON.stringify(pages['/settings'] ?? {}, null, 2));
  process.stdout.write('nudge routes: ' + Object.keys(pages).map((k) => k + '->' + pages[k].url).join(', ') + '\n');
} finally {
  socket?.close(); chrome.kill();
  rm(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }).catch(() => {});
}
