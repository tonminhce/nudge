import { existsSync, readFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const origin = process.env.DRAWER_ORIGIN;
const side = process.env.DRAWER_SIDE ?? 'reference';
const credsPath = process.env.DRAWER_CREDS ?? '/tmp/nudge-ref-creds.json';
const tokenPath = process.env.DRAWER_TOKEN ?? '';
const outPath = process.env.DRAWER_OUT ?? '/tmp/drawer-out.json';
const shotPath = process.env.DRAWER_SHOT ?? '';
const route = process.env.DRAWER_ROUTE ?? '/objects/people';
const width = Number(process.env.DRAWER_W ?? 1440);
const height = Number(process.env.DRAWER_H ?? 700);
const dump = process.env.DRAWER_DUMP === '1';
if (!origin) throw new Error('DRAWER_ORIGIN required');

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
]
  .filter(Boolean)
  .find((candidate) => candidate.startsWith('/') && existsSync(candidate));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) {
  throw new Error('Refusing to spawn the production Chrome bundle; use Chrome for Testing');
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (condition, label, timeoutMs = 90000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      if (await condition()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('Timed out waiting for ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-drawer-'));
const port = 9200 + (process.pid % 500);
const chrome = spawn(chromePath, [
  '--headless=new',
  '--no-sandbox',
  '--disable-gpu',
  '--disable-dev-shm-usage',
  '--remote-allow-origins=*',
  `--remote-debugging-port=${port}`,
  `--window-size=${width},${height}`,
  `--user-data-dir=${profileDir}`,
  'about:blank',
], { stdio: 'ignore' });

let socket;
const pending = new Map();
try {
  await waitFor(async () => (await fetch('http://127.0.0.1:' + port + '/json/version')).ok, 'devtools', 30000);
  const targets = await (await fetch('http://127.0.0.1:' + port + '/json/list')).json();
  const page = targets.find((target) => target.type === 'page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolveOpen, rejectOpen) => {
    socket.onopen = resolveOpen;
    socket.onerror = rejectOpen;
  });
  let nextId = 0;
  socket.onmessage = (message) => {
    const payload = JSON.parse(message.data);
    if (payload.id && pending.has(payload.id)) {
      const { resolve: settle, reject: fail } = pending.get(payload.id);
      pending.delete(payload.id);
      if (payload.error) fail(new Error(payload.error.message));
      else settle(payload.result);
    }
  };
  const send = (method, params = {}) => new Promise((settle, fail) => {
    const id = ++nextId;
    pending.set(id, { resolve: settle, reject: fail });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) {
      throw new Error('evaluate failed: ' + (result.exceptionDetails.exception?.description ?? result.exceptionDetails.text));
    }
    return result.result.value;
  };
  const centerOf = (expression) => evaluate(`(() => {
    const element = ${expression};
    if (!element) return null;
    element.scrollIntoView({ block: 'center', inline: 'center' });
    const rect = element.getBoundingClientRect();
    if (rect.width === 0 && rect.height === 0) return null;
    return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
  })()`);
  const clickAt = async (point) => {
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y });
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'left', clickCount: 1 });
  };
  const clickElement = async (expression) => {
    const point = await centerOf(expression);
    if (!point) return false;
    await clickAt(point);
    return true;
  };
  const typeInto = async (expression, text) => {
    const point = await centerOf(expression);
    if (!point) return false;
    await clickAt(point);
    await send('Input.insertText', { text });
    return true;
  };

  await send('Page.enable');
  await send('Runtime.enable');
  if (tokenPath) {
    const seeded = JSON.parse(readFileSync(tokenPath, 'utf8'));
    await send('Page.navigate', { url: `${origin}/welcome` });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
    await waitFor(
      async () => await evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'),
      'nudge mount',
      120000,
    );
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
    await evaluate(`(() => {
      localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
      localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)});
      localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
      localStorage.setItem('nudge.theme', 'light');
    })()`);
    await send('Page.navigate', { url: origin + route });
  } else {
    const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
    await send('Page.navigate', { url: `${origin}/welcome` });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
    await waitFor(async () => await evaluate('Boolean(document.querySelector("button, a, input"))'), 'welcome render');
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
    await delay(2000);
    const continueExpression = `([...document.querySelectorAll('button, a, div, span, p')].filter((element) => /^continue$/i.test((element.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await evaluate(`Boolean(${continueExpression})`)) {
      await clickElement(continueExpression);
      await delay(2500);
    }
    await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'login form');
    await typeInto('document.querySelector(\'input[type="email"], input\')', creds.email);
    await delay(400);
    const submitExpression = `(document.querySelector('button[type="submit"]') ?? [...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    if (await evaluate('Boolean(document.querySelector("input[type=password]"))')) {
      await typeInto('document.querySelector(\'input[type="password"]\')', creds.password);
      await delay(400);
      await clickElement(submitExpression);
    } else {
      await clickElement(submitExpression);
      await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field');
      await typeInto('document.querySelector(\'input[type="password"]\')', creds.password);
      await delay(400);
      await clickElement(submitExpression);
    }
    await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app', 90000);
    await delay(3000);
    if ((await evaluate('location.pathname')) !== route) {
      await send('Page.navigate', { url: origin + route });
    }
  }
  await waitFor(
    async () => await evaluate('Boolean(document.querySelector("svg") && (document.body.innerText ?? "").length > 40)'),
    'app shell',
    120000,
  );
  await delay(3000);
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await delay(600);

  if (shotPath) {
    const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    await writeFile(shotPath, Buffer.from(shot.data, 'base64'));
  }

  const report = await evaluate(`(() => {
    const side = ${JSON.stringify(side)};
    const dumpMode = ${String(dump)};
    const round = (n) => Math.round(n * 100) / 100;
    const box = (el) => { const r = el.getBoundingClientRect(); return { x: round(r.x), y: round(r.y), w: round(r.width), h: round(r.height) }; };
    const cls = (el) => {
      const raw = typeof el.className === 'string' ? el.className : (el.getAttribute('class') ?? '');
      return raw.split(/\\s+/).filter(Boolean).slice(0, 3).join('.').slice(0, 80);
    };
    const ownText = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim();
    const STYLE_KEYS = ['display','flexDirection','alignItems','justifyContent','width','height','minWidth','maxWidth','padding','margin','gap','rowGap','borderRadius','backgroundColor','color','fontSize','fontWeight','fontFamily','lineHeight','border','borderRight','borderBottom','boxSizing','position','overflow','overflowY','opacity','flexShrink','flexGrow','transition','listStyleType','textTransform','stroke','fill'];
    const styles = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of STYLE_KEYS) { const v = s[k]; if (v && v !== 'none' && v !== 'normal' && v !== 'auto' && v !== '0px' && v !== 'visible' && v !== 'static' && v !== 'rgba(0, 0, 0, 0)') o[k] = v; } return o; };
    const fullStyles = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of STYLE_KEYS) o[k] = s[k]; return o; };

    const findDrawerRoot = () => {
      if (side === 'nudge') return document.querySelector('.navigation-drawer');
      const candidates = [...document.querySelectorAll('div,nav,aside')].filter((el) => {
        const r = el.getBoundingClientRect();
        return r.x < 40 && r.width >= 120 && r.width <= 340 && r.height > innerHeight * 0.7;
      });
      return candidates.sort((a, b) => b.getBoundingClientRect().height - a.getBoundingClientRect().height)[0] ?? null;
    };
    const drawer = findDrawerRoot();
    const shell = drawer ? (drawer.closest('[class*=workspace]') ?? drawer.parentElement) : null;

    const describeNode = (el, depth) => {
      const s = fullStyles(el);
      const svg = el.tagName.toLowerCase() === 'svg' ? el : el.querySelector('svg');
      return {
        depth,
        tag: el.tagName.toLowerCase(),
        cls: cls(el),
        role: el.getAttribute('role'),
        aria: el.getAttribute('aria-label'),
        href: el.getAttribute('href'),
        text: (ownText(el) || (el.children.length === 0 ? (el.textContent ?? '').trim() : '')).slice(0, 40),
        rect: box(el),
        padding: s.padding,
        margin: s.margin,
        gap: s.gap,
        display: s.display,
        flexDirection: s.flexDirection,
        alignItems: s.alignItems,
        height: s.height,
        borderRadius: s.borderRadius,
        background: s.backgroundColor,
        color: s.color,
        font: s.fontFamily.split(',')[0] + ' ' + s.fontSize + '/' + s.lineHeight + ' ' + s.fontWeight,
        border: [s.borderTopWidth, s.borderRightWidth, s.borderBottomWidth, s.borderLeftWidth].join('/'),
        borderColor: s.borderRightColor,
        overflow: s.overflow,
        position: s.position,
        zoom: s.zoom,
        icon: svg ? { rect: box(svg), width: svg.getAttribute('width'), height: svg.getAttribute('height'), stroke: getComputedStyle(svg).stroke, viewBox: svg.getAttribute('viewBox') } : null,
        children: el.children.length,
      };
    };

    const tree = [];
    if (dumpMode && drawer) {
      const walk = (el, depth) => {
        if (depth > 12 || tree.length > 400) return;
        for (const child of el.children) {
          const r = child.getBoundingClientRect();
          if (r.width === 0 && r.height === 0) continue;
          tree.push(describeNode(child, depth));
          if (child.children.length) walk(child, depth + 1);
        }
      };
      walk(drawer, 0);
    }

    const root = drawer ? describeNode(drawer, -1) : null;
    const rootStyles = drawer ? styles(drawer) : null;
    const rootVars = (() => {
      if (!drawer) return null;
      const s = getComputedStyle(drawer);
      const names = ['--t-font-size-md','--t-font-size-xs','--t-spacing-1','--t-spacing-1_5','--t-spacing-2','--t-spacing-3','--t-spacing-4','--t-spacing-6','--t-spacing-7','--t-spacing-8','--t-spacing-10','--t-spacing-12','--t-between-siblings-gap','--t-border-radius-md-round','--t-border-radius-sm-round','--t-border-radius-xl','--t-animation-duration-fast','--t-font-color-primary','--t-font-color-secondary','--t-font-color-tertiary','--t-font-color-light','--t-background-primary','--t-background-secondary','--t-background-tertiary','--t-background-transparent-light','--t-background-transparent-lighter','--t-border-color-light','--t-border-color-medium','--t-icon-size-md','--t-icon-size-lg','--nav-bar-width','--bar-height'];
      const out = {};
      for (const n of names) { const v = s.getPropertyValue(n).trim(); if (v) out[n] = v; }
      return out;
    })();

    const clickables = drawer ? [...drawer.querySelectorAll('a,button,[role=button]')].map((el) => {
      const svg = el.querySelector('svg');
      return {
        tag: el.tagName.toLowerCase(),
        cls: cls(el),
        aria: el.getAttribute('aria-label'),
        href: el.getAttribute('href'),
        text: (el.textContent ?? '').trim().slice(0, 28),
        rect: box(el),
        style: fullStyles(el),
        icon: svg ? { rect: box(svg), stroke: getComputedStyle(svg).stroke } : null,
        ancestors: (() => { const chain = []; let node = el.parentElement; for (let d = 0; d < 5 && node && node !== drawer; d += 1) { chain.push(cls(node) || node.tagName.toLowerCase()); node = node.parentElement; } return chain.join(' < '); })(),
      };
    }) : [];

    const texts = drawer ? [...drawer.querySelectorAll('*')].filter((el) => {
      const t = ownText(el);
      if (!t) return false;
      const r = el.getBoundingClientRect();
      return r.width > 0;
    }).map((el) => ({ text: ownText(el).slice(0, 34), tag: el.tagName.toLowerCase(), cls: cls(el), rect: box(el), font: (() => { const s = getComputedStyle(el); return s.fontSize + ' ' + s.fontWeight + ' ' + s.color + ' ' + s.textTransform; })() })).slice(0, 60) : [];

    const groups = [...document.querySelectorAll('[role=group]')].map((el) => ({ role: 'group', aria: el.getAttribute('aria-label'), cls: cls(el), rect: box(el), style: fullStyles(el) }));

    const appBar = (() => {
      const el = side === 'nudge' ? document.querySelector('.app-header') : [...document.querySelectorAll('div,header')].filter((n) => { const r = n.getBoundingClientRect(); return r.y < 8 && r.height >= 32 && r.height <= 70 && r.width > 400; })[0];
      return el ? describeNode(el, -1) : null;
    })();
    const appBarChildren = (() => {
      const el = side === 'nudge' ? document.querySelector('.app-header') : appBar ? [...document.querySelectorAll('div,header')].filter((n) => n.getBoundingClientRect().y < 8 && n.getBoundingClientRect().height >= 32 && n.getBoundingClientRect().height <= 70 && n.getBoundingClientRect().width > 400)[0] : null;
      if (!el) return [];
      return [...el.querySelectorAll('*')].filter((n) => { const r = n.getBoundingClientRect(); return r.width > 0 && r.y < 70; }).map((n) => describeNode(n, 0)).slice(0, 45);
    })();

    const rowSelector = side === 'nudge'
      ? '.drawer-item, .drawer-section-label, .drawer-section, .drawer-header, .drawer-header-actions, .drawer-bottom, .drawer-tab-switcher, .workspace-switcher'
      : '.navigation-drawer-item, .section-title-container, [role=group]';
    const parentOf = (el) => {
      const p = el.parentElement;
      if (!p) return null;
      const s = fullStyles(p);
      return { cls: cls(p), rect: box(p), display: s.display, flexDirection: s.flexDirection, gap: s.gap, padding: s.padding, width: s.width };
    };
    const navRows = [...document.querySelectorAll(rowSelector)].map((el) => {
      const svg = el.querySelector('svg');
      const label = [...el.querySelectorAll('span, div')].filter((n) => ownText(n)).sort((a, b) => (a.textContent ?? '').length - (b.textContent ?? '').length)[0] ?? null;
      return {
        tag: el.tagName.toLowerCase(),
        cls: cls(el),
        text: (el.textContent ?? '').trim().slice(0, 24),
        href: el.getAttribute('href'),
        aria: el.getAttribute('aria-label'),
        rect: box(el),
        style: fullStyles(el),
        parent: parentOf(el),
        grandparent: el.parentElement ? parentOf(el.parentElement) : null,
        icon: svg ? { rect: box(svg), stroke: getComputedStyle(svg).stroke } : null,
        labelEl: label ? { rect: box(label), font: (() => { const s = getComputedStyle(label); return s.fontSize + ' ' + s.fontWeight + ' ' + s.color; })() } : null,
      };
    });

    return {
      url: location.href,
      side,
      viewport: { w: innerWidth, h: innerHeight, dpr: devicePixelRatio },
      rootZoom: Number(getComputedStyle(document.documentElement).zoom) || 1,
      drawerRootFound: Boolean(drawer),
      drawer: root,
      drawerStyles: rootStyles,
      drawerVars: rootVars,
      drawerParent: shell ? describeNode(shell, -2) : null,
      clickables,
      groups,
      navRows,
      texts,
      appBar,
      appBarChildren,
      tree,
      bodyText: (document.body.innerText ?? '').slice(0, 1500),
    };
  })()`);

  await writeFile(outPath, JSON.stringify(report, null, 2));
  console.log('wrote', outPath, 'drawer:', report.drawerRootFound, 'clickables:', report.clickables.length, 'tree:', report.tree.length);
} finally {
  try { socket?.close(); } catch {}
  chrome.kill('SIGTERM');
  await delay(400);
  await rm(profileDir, { recursive: true, force: true });
}
