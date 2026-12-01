import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const creds = JSON.parse(readFileSync(process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
const origin = creds.origin ?? 'http://127.0.0.1:3001';
const outDir = new URL('../parity/settings/', import.meta.url).pathname;
const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((candidate) => candidate.startsWith('/') && existsSync(candidate));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) throw new Error('Refusing the production Chrome bundle');

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (condition, label, timeoutMs = 60000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try { if (await condition()) return true; } catch {}
    await delay(200);
  }
  throw new Error('Timed out waiting for ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-settings-ref-'));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  '--disable-background-networking', '--disable-extensions',
  '--remote-allow-origins=*', '--remote-debugging-port=' + port,
  '--user-data-dir=' + profileDir, 'about:blank',
], { stdio: 'ignore' });

let socket;
const pending = new Map();
try {
  await waitFor(async () => (await fetch('http://127.0.0.1:' + port + '/json/version')).ok, 'devtools');
  const targets = await (await fetch('http://127.0.0.1:' + port + '/json/list')).json();
  const page = targets.find((t) => t.type === 'page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { socket.onopen = res; socket.onerror = rej; });
  let nextId = 0;
  socket.onmessage = (msg) => {
    const p = JSON.parse(msg.data);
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

  await send('Network.enable'); await send('Page.enable'); await send('Runtime.enable');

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

  await send('Page.navigate', { url: origin + '/welcome' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
  await delay(3000);
  const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
  if (await evaluate(`Boolean(${gate})`)) { await clickEl(gate); await delay(2000); }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'login input');
  const emailExpr = `([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`;
  const passExpr = `document.querySelector('input[type=password]')`;
  const submitExpr = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
  await typeInto(emailExpr, creds.email); await delay(600);
  await clickEl(submitExpr); await delay(1500);
  if (!(await evaluate('Boolean(document.querySelector("input[type=password]"))'))) { await clickEl(submitExpr); await delay(1500); }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field');
  await typeInto(passExpr, creds.password); await delay(600);
  await clickEl(submitExpr);
  await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app', 60000);
  await delay(3000);

  const iconOfJs = `
    const iconOf = (el) => {
      const svg = el.querySelector('svg'); if (!svg) return null;
      const use = svg.querySelector('use'); const path = svg.querySelector('path');
      return { use: use ? (use.getAttribute('href') ?? use.getAttribute('xlink:href')) : null, viewBox: svg.getAttribute('viewBox'), cls: (svg.getAttribute('class') ?? ''), fill: getComputedStyle(svg).fill, pathD: path ? (path.getAttribute('d') ?? '').slice(0, 160) : null };
    };`;
  const navJs = `
    const navAnchors = [...document.querySelectorAll('a[href^="/settings"], a[href="/logout"]')].map((el) => ({
      tag: el.tagName.toLowerCase(), text: (el.textContent ?? '').trim().slice(0, 40), href: el.getAttribute('href'),
      icon: iconOf(el), rect: box(el), style: styleOf(el),
    })).filter((n) => n.text.length > 0);
    const groupHeaders = [...document.querySelectorAll('a[href^="/settings"], a[href="/logout"], div, span')]
      .filter((el) => el.children.length === 0)
      .map((el) => { const t = (el.textContent ?? '').trim(); const s = getComputedStyle(el); return { text: t, fs: s.fontSize, fw: s.fontWeight, tt: s.textTransform, ls: s.letterSpacing, color: s.color, op: s.opacity }; })
      .filter((n) => ['User','Workspace','Communication','Community'].includes(n.text));`;
  const routes = ['/settings', '/settings/profile', '/settings/general', '/settings/members', '/settings/roles', '/settings/api-keys', '/settings/data-model', '/settings/layout', '/settings/developers', '/settings/apps'];
  const pages = {};
  for (const route of routes) {
    await send('Page.navigate', { url: origin + route });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'page ' + route);
    await delay(2500);
    if (route === '/settings/profile') {
      const shell = await evaluate(`(() => {
        const px = (n) => Math.round(n);
        const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
        const styleOf = (el) => { const s = getComputedStyle(el); return { fontSize: s.fontSize, fontWeight: s.fontWeight, color: s.color, bg: s.backgroundColor, padding: s.padding, gap: s.gap, textTransform: s.textTransform, letterSpacing: s.letterSpacing, lineHeight: s.lineHeight, borderRadius: s.borderRadius, border: s.border, opacity: s.opacity }; };
        ${iconOfJs}
        ${navJs}
        return { url: location.pathname, title: document.title, bodyText: (document.body.innerText ?? '').slice(0, 900), navAnchors, groupHeaders };
      })()`);
      await writeFile(join(outDir, 'reference-nav.json'), JSON.stringify(shell, null, 2));
      const rows = await evaluate(`(() => {
        const a = document.querySelector('a[href="/settings/profile"], a[href^="/settings"]');
        let sidebar = a; for (let i = 0; i < 9 && sidebar && sidebar.parentElement; i++) { sidebar = sidebar.parentElement; const r = sidebar.getBoundingClientRect(); if (r.height > 420 && r.width < 420) break; }
        const out = []; const seen = new Set();
        [...(sidebar || document).querySelectorAll('*')].forEach((el) => {
          const direct = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim();
          if (!direct || direct.length > 34 || seen.has(direct)) return;
          const s = getComputedStyle(el); const r = el.getBoundingClientRect(); if (r.width === 0 || r.height === 0) return;
          seen.add(direct);
          out.push({ text: direct, href: el.closest('a')?.getAttribute('href') ?? null, fs: s.fontSize, fw: s.fontWeight, tt: s.textTransform, ls: s.letterSpacing, op: s.opacity, y: Math.round(r.y), x: Math.round(r.x) });
        });
        return { url: location.pathname, rows: out.sort((p, q) => p.y - q.y) };
      })()`);
      await writeFile(join(outDir, 'reference-sidebar-rows.json'), JSON.stringify(rows, null, 2));
    }
    pages[route] = await evaluate(`(() => {
      const px = (n) => Math.round(n);
      const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
      const pick = (el) => { const s = getComputedStyle(el); return { fontSize: s.fontSize, fontWeight: s.fontWeight, color: s.color, bg: s.backgroundColor, padding: s.padding }; };
      const head = (sel) => [...document.querySelectorAll(sel)].map((el) => ({ text: (el.textContent ?? '').trim().slice(0, 60), rect: box(el), style: pick(el) }));
      const labels = head('label').concat(head('[class*=Label]')).slice(0, 30);
      const inputs = [...document.querySelectorAll('input, textarea, select')].map((el) => ({ tag: el.tagName.toLowerCase(), type: el.type ?? null, placeholder: el.placeholder ?? null, value: (el.value ?? '').slice(0, 30), rect: box(el) })).slice(0, 20);
      return { url: location.pathname, headings: head('h1,h2,h3'), labels, inputs, bodyText: (document.body.innerText ?? '').slice(0, 1200) };
    })()`);
  }
  await writeFile(join(outDir, 'reference-pages.json'), JSON.stringify(pages, null, 2));
  process.stdout.write('captured routes: ' + Object.keys(pages).join(', ') + '\\n');
} finally {
  socket?.close(); chrome.kill();
  rm(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }).catch(() => {});
}
