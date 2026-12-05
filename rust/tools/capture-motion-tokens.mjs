import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { mkdtemp } from 'node:fs/promises';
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
const creds = existsSync('/tmp/nudge-ref-creds.json')
  ? JSON.parse(readFileSync('/tmp/nudge-ref-creds.json', 'utf8'))
  : {};
const seeded = args.token ? JSON.parse(readFileSync(args.token, 'utf8')) : null;
const origin = args.origin ?? seeded?.origin ?? creds.origin ?? 'http://127.0.0.1:3001';
const routes = (args.routes ?? '/objects/people,/settings').split(',');
const label = args.label ?? `motion-${mode}`;
const outDir = args.out ?? join(HERE, '..', 'parity', 'ui');
mkdirSync(outDir, { recursive: true });

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
]
  .filter(Boolean)
  .find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) throw new Error('Refusing the production Chrome bundle');

const profileDir = args.reuse
  ? (mkdirSync(args.reuse, { recursive: true }), args.reuse)
  : await mkdtemp(join(tmpdir(), 'nudge-motion-'));
const port = 9500 + (process.env.PORT_OFFSET ? Number(process.env.PORT_OFFSET) : process.pid % 90);

const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, text, ms = 120000) => {
  const start = Date.now();
  while (Date.now() - start < ms) {
    try {
      if (await cond()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('timeout ' + text);
};

const chrome = spawn(
  chromePath,
  [
    '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    '--disable-background-networking', '--disable-extensions', '--force-color-profile=srgb',
    '--allow-file-access-from-files',
    '--remote-allow-origins=*', '--window-size=1440,900',
    `--remote-debugging-port=${port}`, `--user-data-dir=${profileDir}`, 'about:blank',
  ],
  { stdio: 'ignore' },
);

const SCAN = `(() => {
  const desc = (el) => {
    const cls = (el.getAttribute('class') || '').split(/\\s+/).filter(Boolean).slice(0, 3).join('.');
    const text = (el.innerText || el.getAttribute('aria-label') || el.getAttribute('placeholder') || '').replace(/\\s+/g, ' ').trim().slice(0, 28);
    return [el.tagName.toLowerCase(), cls, el.getAttribute('role') || '', text].filter(Boolean).join('#');
  };
  const numeric = (v) => v.split(',').map((x) => x.trim()).filter((x) => x !== '0s');
  const out = [];
  const seen = new Map();
  for (const el of document.querySelectorAll('*')) {
    const s = getComputedStyle(el);
    const hasTransition = numeric(s.transitionDuration).length > 0 && s.transitionProperty !== 'all';
    const allOnly = s.transitionProperty === 'all' && numeric(s.transitionDuration).length > 0;
    const hasAnimation = s.animationName !== 'none' && s.animationName !== '';
    if (!hasTransition && !hasAnimation && !allOnly) continue;
    const r = el.getBoundingClientRect();
    const row = {
      kind: hasAnimation ? 'animation' : 'transition',
      selectorClass: (el.getAttribute('class') || '').split(/\\s+/)[0] || el.tagName.toLowerCase(),
      desc: desc(el).slice(0, 90),
      visible: r.width > 0 && r.height > 0,
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      transitionTimingFunction: s.transitionTimingFunction,
      transitionDelay: s.transitionDelay,
      animationName: s.animationName,
      animationDuration: s.animationDuration,
      animationTimingFunction: s.animationTimingFunction,
      animationIterationCount: s.animationIterationCount,
      tokenFast: getComputedStyle(document.querySelector('.light, .dark') ?? document.documentElement).getPropertyValue('--t-animation-duration-fast').trim(),
      tokenNormal: getComputedStyle(document.querySelector('.light, .dark') ?? document.documentElement).getPropertyValue('--t-animation-duration-normal').trim(),
      tokenInstant: getComputedStyle(document.querySelector('.light, .dark') ?? document.documentElement).getPropertyValue('--t-animation-duration-instant').trim(),
    };
    const key = row.desc + '|' + row.transitionProperty + '|' + row.transitionDuration + '|' + row.animationName;
    const prev = seen.get(key);
    if (prev) { prev.count += 1; if (!prev.visible && row.visible) prev.visible = true; continue; }
    row.count = 1;
    seen.set(key, row);
    out.push(row);
  }
  return JSON.stringify({ href: location.href, count: out.length, rows: out });
})()`;

const socket = await new Promise(async (resolve, reject) => {
  await waitFor(async () => (await fetch(`http://127.0.0.1:${port}/json/version`)).ok, 'devtools');
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const ws = new WebSocket(targets.find((t) => t.type === 'page').webSocketDebuggerUrl);
  ws.onopen = () => resolve(ws);
  ws.onerror = reject;
});

let id = 0;
const pending = new Map();
socket.onmessage = (m) => {
  const p = JSON.parse(m.data);
  if (p.id && pending.has(p.id)) {
    const { resolve, reject } = pending.get(p.id);
    pending.delete(p.id);
    p.error ? reject(new Error(p.error.message)) : resolve(p.result);
  }
};
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const i = ++id;
    pending.set(i, { resolve, reject });
    socket.send(JSON.stringify({ id: i, method, params }));
  });
const ev = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error('evaluate: ' + (r.exceptionDetails.exception?.description ?? r.exceptionDetails.text));
  return r.result.value;
};
const centerOf = (e) =>
  ev(`(() => { const el = ${e}; if (!el) return null; el.scrollIntoView({block:'center'}); const r = el.getBoundingClientRect(); return (r.width===0&&r.height===0)?null:{x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
const clickEl = async (e) => {
  const pt = await centerOf(e);
  if (!pt) return false;
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  return true;
};
const hoverEl = async (e) => {
  const pt = await centerOf(e);
  if (!pt) return false;
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  return true;
};
const typeInto = async (e, t) => {
  const pt = await centerOf(e);
  if (!pt) return false;
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await send('Input.insertText', { text: t });
  return true;
};
const pressKey = async (key, meta = false) => {
  const codes = { Escape: 27, Enter: 13 };
  const keyCode = codes[key] ?? key.toUpperCase().charCodeAt(0);
  const code = key.length === 1 ? 'Key' + key.toUpperCase() : key;
  const text = key.length === 1 ? key : undefined;
  const modifiers = meta ? 4 : 0;
  await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: text ?? key, code, text, unmodifiedText: text, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: text ?? key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
};

const PROBE = (pairs) => `(() => {
  const out = {};
  for (const [name, sel] of ${JSON.stringify(pairs)}) {
    const el = document.querySelector(sel);
    if (!el) { out[name] = null; continue; }
    const s = getComputedStyle(el);
    out[name] = {
      tag: el.tagName.toLowerCase(),
      cls: el.getAttribute('class') || '',
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      transitionTimingFunction: s.transitionTimingFunction,
      animationName: s.animationName,
      animationDuration: s.animationDuration,
    };
  }
  return JSON.stringify(out);
})()`;

const PROBE_PAIRS = [
  ['auth-email', 'input[autocomplete="email"], input[type="email"]'],
  ['auth-password', 'input[type="password"]'],
  ['auth-submit', 'button[type="submit"]'],
  ['nav-drawer', 'nav'],
  ['table-row', '[role="row"], tbody tr, [data-testid*="row"]'],
  ['side-panel', 'aside'],
  ['header-button', 'button'],
];

const results = { mode, origin, capturedAt: new Date().toISOString(), surfaces: {}, probes: {} };
try {
  await send('Page.enable');
  await send('Runtime.enable');

  if (mode === 'nudge' && seeded) {
    await send('Page.navigate', { url: `${origin}/welcome` });
    await waitFor(async () => (await ev('document.readyState')) === 'complete', 'welcome');
    await delay(1200);
    await ev(`(() => {
      localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
      localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)});
      localStorage.setItem('nudge.serverUrl', ${JSON.stringify(seeded.serverUrl ?? seeded.origin ?? origin)});
      localStorage.setItem('nudge.theme', 'light');
    })()`);
  } else {
    await send('Page.navigate', { url: `${origin}/welcome` });
    await waitFor(async () => (await ev('document.readyState')) === 'complete', 'welcome');
    await delay(2500);
    results.surfaces.welcome = JSON.parse(await ev(SCAN));
    results.probes.welcome = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
    await clickEl('([...document.querySelectorAll("button,a,div,span,p")].filter((el)=>/^continue$/i.test((el.textContent||"").trim())).sort((a,b)=>a.children.length-b.children.length)[0])');
    await delay(1500);
    await waitFor(async () => await ev('Boolean(document.querySelector("input"))'), 'email input');
    await typeInto('([...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||""))||document.querySelector("input"))', creds.email);
    await delay(600);
    await clickEl('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|next/i.test(b.textContent||"")))');
    await delay(1200);
    if (!(await ev('Boolean(document.querySelector("input[type=password]"))'))) {
      await clickEl('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|next/i.test(b.textContent||"")))');
    }
    await waitFor(async () => await ev('Boolean(document.querySelector("input[type=password]"))'), 'password input');
    results.probes['welcome-password'] = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
    await typeInto('document.querySelector("input[type=password]")', creds.password);
    await delay(600);
    await clickEl('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|log in|next/i.test(b.textContent||"")))');
    await waitFor(async () => !(await ev('location.pathname')).startsWith('/welcome'), 'authed');
    await delay(2000);
  }

  for (const route of routes) {
    await send('Page.navigate', { url: `${origin}${route}` });
    await waitFor(async () => (await ev('document.readyState')) === 'complete', route);
    await delay(Number(args.settle ?? (mode === 'nudge' ? 4000 : 5000)));
    results.surfaces[route] = JSON.parse(await ev(SCAN));
    results.probes[route] = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
    if (route.startsWith('/objects')) {
      const rowSel = '([...document.querySelectorAll("[data-testid*=row],tr,[class*=tableRow],[class*=table-row],[role=row]")].find((el)=>el.getBoundingClientRect().height>20&&el.getBoundingClientRect().height<70))';
      if (await hoverEl(rowSel)) {
        await delay(120);
        results.surfaces[route + ':row-hover'] = JSON.parse(await ev(SCAN));
      }
      if (await clickEl(rowSel)) {
        await delay(2500);
        results.surfaces[route + ':side-panel'] = JSON.parse(await ev(SCAN));
        results.probes[route + ':side-panel'] = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
        await pressKey('Escape');
        await delay(900);
      }
      const searchBtn = '([...document.querySelectorAll(\'button[aria-label*="Search" i],button[class*=search i]\')][0])';
      if (await clickEl(searchBtn)) {
        await delay(2500);
        results.surfaces[route + ':command-menu'] = JSON.parse(await ev(SCAN));
        results.probes[route + ':command-menu'] = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
        await pressKey('Escape');
        await delay(800);
      } else {
        await pressKey('k', true);
        await delay(2500);
        results.surfaces[route + ':command-menu'] = JSON.parse(await ev(SCAN));
        await pressKey('Escape');
        await delay(800);
      }
      const filterBtn = '([...document.querySelectorAll(\'button[aria-label*="filter" i],[class*=filter-button i],button[class*=filter]\')][0])';
      if (await clickEl(filterBtn)) {
        await delay(1800);
        results.surfaces[route + ':popover'] = JSON.parse(await ev(SCAN));
        results.probes[route + ':popover'] = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
        await pressKey('Escape');
        await delay(800);
      }
      const iconBtn = '([...document.querySelectorAll("aside button,nav button,header button,button")].find((b)=>{const r=b.getBoundingClientRect();return r.width>0&&r.width<44&&String(b.textContent||"").trim()===""&&r.top<700&&r.top>0;})||[...document.querySelectorAll("aside button,nav button,header button")].find((b)=>{const r=b.getBoundingClientRect();return r.width>0&&r.width<48;})||null)';
      if (await hoverEl(iconBtn)) {
        await delay(2000);
        results.surfaces[route + ':tooltip'] = JSON.parse(await ev(SCAN));
        results.probes[route + ':tooltip'] = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
      }
    }
  }

  if (mode === 'nudge') {
    await send('Page.navigate', { url: `${origin}/welcome` });
    await delay(1500);
    await ev("localStorage.removeItem('nudge.token')");
    await send('Page.navigate', { url: `${origin}/welcome` });
    await delay(3000);
    results.surfaces.welcome = JSON.parse(await ev(SCAN));
    results.probes.welcome = JSON.parse(await ev(PROBE(PROBE_PAIRS)));
  }
} finally {
  writeFileSync(join(outDir, `${label}-${new Date().toISOString().slice(0, 10)}.json`), JSON.stringify(results, null, 1));
  chrome.kill('SIGTERM');
  socket.close();
}
console.log(
  JSON.stringify(
    Object.fromEntries(Object.entries(results.surfaces).map(([k, v]) => [k, v.count])),
    null,
    1,
  ),
);
process.exit(0);
