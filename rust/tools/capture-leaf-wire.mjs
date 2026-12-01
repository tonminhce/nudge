import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const side = process.env.WIRE_SIDE ?? 'reference';
const routes = (process.env.WIRE_ROUTES ?? '/settings/layout,/settings/ai').split(',');
const outDir = new URL(process.env.WIRE_OUT_DIR ?? '../parity/settings/wire/', import.meta.url)
  .pathname;
mkdirSync(outDir, { recursive: true });
const prefix = process.env.WIRE_PREFIX ?? side;

const creds = JSON.parse(
  readFileSync(
    side === 'nudge'
      ? (process.env.NUDGE_TOKEN_FILE ?? '/tmp/nudge-token-mine.json')
      : (process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json'),
    'utf8',
  ),
);
const origin = (creds.origin ?? '').replace(/\/$/, '');
if (!origin) throw new Error('creds file has no origin');

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) throw new Error('Refusing the production Chrome bundle');

const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, label, ms = 90000) => {
  const s = Date.now();
  while (Date.now() - s < ms) { try { if (await cond()) return true; } catch {} await delay(250); }
  throw new Error('Timed out waiting for ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), `nudge-wire-${side}-`));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  '--disable-background-networking', '--disable-extensions',
  '--remote-allow-origins=*', '--remote-debugging-port=' + port,
  '--user-data-dir=' + profileDir, 'about:blank',
], { stdio: 'ignore' });

let socket;
const pending = new Map();
const requests = new Map();
const order = [];

try {
  await waitFor(async () => (await fetch(`http://127.0.0.1:${port}/json/version`)).ok, 'devtools');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = targets.find((t) => t.type === 'page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((open, fail) => { socket.onopen = open; socket.onerror = fail; });

  let nextId = 0;
  socket.onmessage = (event) => {
    const msg = JSON.parse(event.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(msg.error.message)); else resolve(msg.result);
      return;
    }
    if (msg.method === 'Network.requestWillBeSent') {
      const req = msg.params.request;
      if (!/(\/metadata|\/graphql|\/rest\/)/.test(req.url ?? '')) return;
      requests.set(msg.params.requestId, {
        route: currentRoute,
        method: req.method,
        url: req.url,
        postData: req.postData ?? null,
      });
      order.push(msg.params.requestId);
    }
    if (msg.method === 'Network.responseReceived') {
      const entry = requests.get(msg.params.requestId);
      if (entry) entry.status = msg.params.response.status;
    }
  };

  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error('evaluate: ' + (r.exceptionDetails.exception?.description ?? r.exceptionDetails.text));
    return r.result.value;
  };
  const centerOf = async (expression) => await evaluate(`(() => {
    const el = ${expression}; if (!el) return null;
    el.scrollIntoView({ block: 'center' });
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

  let currentRoute = '/welcome';
  if (side === 'nudge') {
    await send('Page.navigate', { url: origin + '/welcome' });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
    await evaluate(`(() => { localStorage.setItem('nudge.token', ${JSON.stringify(creds.token)}); localStorage.setItem('nudge.workspaceId', ${JSON.stringify(creds.workspaceId)}); localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)}); return true; })()`);
  } else {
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

  const result = {};
  for (const route of routes) {
    currentRoute = route;
    const mark = order.length;
    await send('Page.navigate', { url: origin + route });
    await waitFor(settled, 'settings mount ' + route);
    await delay(side === 'nudge' ? 2500 : 4500);
    const bodies = [];
    for (const id of order.slice(mark)) {
      const entry = requests.get(id);
      if (!entry) continue;
      let body = null;
      try {
        const r = await send('Network.getResponseBody', { requestId: id });
        body = r.base64Encoded ? Buffer.from(r.body, 'base64').toString('utf8') : r.body;
      } catch { body = null; }
      bodies.push({ ...entry, response: body ? body.slice(0, 4000) : null });
    }
    const dom = await evaluate(`(() => {
      const links = [...document.querySelectorAll('a[href]')].map((a) => ({ href: a.getAttribute('href'), text: (a.textContent ?? '').trim().slice(0, 40) }));
      const values = [...document.querySelectorAll('[class*=stat], [class*=Stat]')].map((el) => (el.textContent ?? '').trim().slice(0, 120));
      return { url: location.pathname, links, values, text: (document.body.innerText ?? '').slice(0, 2000) };
    })()`);
    const slug = route.replace(/^\/+|\/+$/g, '').replace(/\//g, '-');
    result[slug] = { dom, requests: bodies };
    await writeFile(join(outDir, `${prefix}-${slug}-wire.json`), JSON.stringify({ side, origin, ...result[slug] }, null, 2));
    process.stdout.write(`${side} ${route}: ${bodies.length} api requests\n`);
  }
  await writeFile(join(outDir, `${prefix}-routes-summary.json`), JSON.stringify(
    Object.entries(result).map(([slug, r]) => ({
      slug,
      operations: r.requests.map((q) => (q.postData ?? '').slice(0, 220)),
    })), null, 2));
} finally {
  chrome.kill();
  await rm(profileDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }).catch(() => {});
  socket?.close();
}
