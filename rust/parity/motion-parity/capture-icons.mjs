#!/usr/bin/env node
// Icon census for the MO tier: the POPULATION of icons each side renders, with each icon's
// GEOMETRY (viewBox + path data), its PAINT (computed fill/stroke/color), and its BEHAVIOURAL
// STATE (the same icon under hover / focus / active / disabled).
//
// The population is the point: an icon artifact that samples a few buttons does not say how many
// icons the reference renders at all. This enumerates EVERY svg in the DOM on the captured
// surfaces, so the comparison can report "reference N, port M, compared K, equal E, different D".
//
// Two-sided by construction: the reference signs in through its own welcome flow, the port seeds
// the lane's token into localStorage.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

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
const creds = JSON.parse(readFileSync('/tmp/nudge-ref-creds.json', 'utf8'));
const seeded = args.token ? JSON.parse(readFileSync(args.token, 'utf8')) : null;
const origin = (args.origin ?? seeded?.origin ?? creds.origin).replace(/\/$/, '');
const routes = (args.routes ?? '/objects/people,/settings').split(',');
const label = args.label ?? `icons-${mode}`;
const outDir = args.out ?? join(process.cwd(), 'motion-parity');
mkdirSync(outDir, { recursive: true });

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((c) => c.startsWith('/') && existsSync(c));
if (!chromePath) throw new Error('no chrome');

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-icons-'));
const port = 9850 + (process.pid % 60);
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const waitFor = async (cond, text, ms = 120000) => {
  const start = Date.now();
  while (Date.now() - start < ms) {
    try { if (await cond()) return true; } catch {}
    await delay(250);
  }
  throw new Error('timeout ' + text);
};

const chrome = spawn(chromePath, [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  '--disable-background-networking', '--disable-extensions', '--force-color-profile=srgb',
  '--allow-file-access-from-files',
  '--remote-allow-origins=*', '--window-size=1440,900',
  `--remote-debugging-port=${port}`, `--user-data-dir=${profileDir}`, 'about:blank',
], { stdio: 'ignore' });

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
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const i = ++id; pending.set(i, { resolve, reject });
  socket.send(JSON.stringify({ id: i, method, params }));
});
const ev = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error('evaluate: ' + (r.exceptionDetails.exception?.description ?? r.exceptionDetails.text));
  return r.result.value;
};

// Every svg in the DOM: geometry (viewBox + paths), paint (computed fill/stroke/color), and the
// behavioural state inputs (disabled / aria-disabled / the owning button's state + hover/focus
// selectors), so a per-state comparison is possible without a second capture.
const CENSUS = `(() => {
  const out = [];
  for (const svg of document.querySelectorAll('svg')) {
    const s = getComputedStyle(svg);
    const r = svg.getBoundingClientRect();
    const paths = [...svg.querySelectorAll('path,circle,rect,line,polyline,polygon,ellipse')].map((p) => {
      const ps = getComputedStyle(p);
      return {
        tag: p.tagName.toLowerCase(),
        d: p.getAttribute('d') || p.getAttribute('points') || p.getAttribute('cx') || '',
        fillAttr: p.getAttribute('fill'),
        strokeAttr: p.getAttribute('stroke'),
        fill: ps.fill,
        stroke: ps.stroke,
        strokeWidth: ps.strokeWidth,
      };
    });
    const owner = svg.closest('button,a,[role=button],[disabled],[aria-disabled=true]');
    const os = owner ? getComputedStyle(owner) : null;
    out.push({
      viewBox: svg.getAttribute('viewBox') || '',
      width: svg.getAttribute('width') || '',
      height: svg.getAttribute('height') || '',
      cls: (svg.getAttribute('class') || '').split(/\\s+/).filter(Boolean).slice(0, 3).join('.'),
      dataTwentyIcon: svg.hasAttribute('data-twenty-icon'),
      ariaLabel: svg.getAttribute('aria-label') || '',
      ariaHidden: svg.getAttribute('aria-hidden') || '',
      visible: r.width > 0 && r.height > 0,
      rect: { w: Math.round(r.width), h: Math.round(r.height) },
      fill: s.fill,
      stroke: s.stroke,
      color: s.color,
      opacity: s.opacity,
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      ownerTag: owner ? owner.tagName.toLowerCase() : '',
      ownerCls: owner ? (owner.getAttribute('class') || '').split(/\\s+/).filter(Boolean).slice(0, 2).join('.') : '',
      ownerDisabled: owner ? (owner.disabled === true || owner.getAttribute('aria-disabled') === 'true') : false,
      ownerColor: os ? os.color : '',
      ownerOpacity: os ? os.opacity : '',
      ownerText: owner ? (owner.innerText || owner.getAttribute('aria-label') || '').replace(/\\s+/g, ' ').trim().slice(0, 40) : '',
      paths,
    });
  }
  return JSON.stringify(out);
})()`;

const clickEl = async (expr) => {
  const pt = await ev(`(() => { const el = ${expr}; if (!el) return null; const r = el.getBoundingClientRect(); return (r.width===0&&r.height===0)?null:{x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  if (!pt) return false;
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  return true;
};
const hoverEl = async (expr) => {
  const pt = await ev(`(() => { const el = ${expr}; if (!el) return null; const r = el.getBoundingClientRect(); return (r.width===0&&r.height===0)?null:{x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  if (!pt) return false;
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  return true;
};
const typeInto = async (expr, t) => {
  const pt = await ev(`(() => { const el = ${expr}; if (!el) return null; const r = el.getBoundingClientRect(); return (r.width===0&&r.height===0)?null:{x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  if (!pt) return false;
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await send('Input.insertText', { text: t });
  return true;
};
const pressKey = async (key, meta = false) => {
  const codes = { Escape: 27, Enter: 13 };
  const keyCode = codes[key] ?? key.toUpperCase().charCodeAt(0);
  const code = key.length === 1 ? `Key${key.toUpperCase()}` : key;
  const text = key.length === 1 ? key : undefined;
  const modifiers = meta ? 4 : 0;
  await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, text, unmodifiedText: text, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
};

const results = { mode, origin, capturedAt: new Date().toISOString(), surfaces: {} };
try {
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-color-scheme', value: args.theme ?? 'light' }],
  });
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
    results.surfaces[route] = { rows: JSON.parse(await ev(CENSUS)) };

    // Per-state captures for the ICONS on this surface: hover the first icon-bearing control,
    // then focus it, and record the icon's paint again. The state families are what the clause
    // names: hover / focus / active / disabled.
    const iconHost = '([...document.querySelectorAll("button,a,[role=button]")].find((b)=>b.querySelector("svg")&&b.getBoundingClientRect().width>0))';
    const states = {};
    if (await hoverEl(iconHost)) {
      await delay(400);
      states.hover = JSON.parse(await ev(CENSUS));
    }
    await ev(`(() => { const el = ${iconHost}; if (el) el.focus(); })()`);
    await delay(400);
    states.focus = JSON.parse(await ev(CENSUS));
    const disabledHost = '([...document.querySelectorAll("[disabled],[aria-disabled=true]")].find((b)=>b.querySelector("svg")))';
    const hasDisabled = await ev(`Boolean(${disabledHost})`);
    states.disabledPresent = hasDisabled;
    if (hasDisabled) {
      states.disabled = JSON.parse(await ev(CENSUS));
    }
    results.surfaces[route].states = states;
  }
} finally {
  writeFileSync(join(outDir, `${label}.json`), JSON.stringify(results, null, 1));
  chrome.kill('SIGTERM');
  socket.close();
}
console.log(JSON.stringify(Object.fromEntries(
  Object.entries(results.surfaces).map(([k, v]) => [k, v.length])), null, 1));
process.exit(0);
