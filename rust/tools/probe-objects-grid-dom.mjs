import { existsSync, readFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const origin = process.env.PROBE_ORIGIN;
const credsPath = process.env.PROBE_CREDS ?? '/tmp/nudge-ref-creds.json';
const outPath = process.env.PROBE_OUT ?? '/tmp/grid-dom-probe.json';
const width = Number(process.env.PROBE_W ?? 1440);
const height = Number(process.env.PROBE_H ?? 900);
const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
if (!origin) throw new Error('PROBE_ORIGIN required');

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((candidate) => candidate.startsWith('/') && existsSync(candidate));
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) {
  throw new Error('Refusing to spawn the production Chrome bundle; use Chrome for Testing');
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (condition, label, timeoutMs = 60000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      if (await condition()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('Timed out waiting for ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-grid-probe-'));
const port = 9400 + (process.pid % 400);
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
  await waitFor(async () => (await fetch('http://127.0.0.1:' + port + '/json/version')).ok, 'devtools');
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
  await send('Page.navigate', { url: origin + '/welcome' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
  const continueExpression = `([...document.querySelectorAll('button, a, div, span, p')].filter((element) => /^continue$/i.test((element.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
  if (await evaluate(`Boolean(${continueExpression})`)) {
    await clickElement(continueExpression);
    await delay(2500);
  }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'login form');
  await typeInto('document.querySelector(\'input[type="email"], input\')', creds.email);
  await delay(400);
  if (await evaluate('Boolean(document.querySelector("input[type=password]"))')) {
    await typeInto('document.querySelector(\'input[type="password"]\')', creds.password);
    await delay(400);
    await clickElement(`(document.querySelector('button[type="submit"]') ?? [...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`);
  } else {
    await clickElement(`(document.querySelector('button[type="submit"]') ?? [...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`);
    await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field');
    await typeInto('document.querySelector(\'input[type="password"]\')', creds.password);
    await delay(400);
    await clickElement(`(document.querySelector('button[type="submit"]') ?? [...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`);
  }
  await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app', 90000);
  await delay(3000);
  if ((await evaluate('location.pathname')) !== '/objects/people') {
    await send('Page.navigate', { url: origin + '/objects/people' });
  }
  await waitFor(async () => (await evaluate(`(document.body.innerText ?? '').includes('Bob Diaz')`)), 'grid row', 90000);
  await delay(2500);

  const report = await evaluate(`(() => {
    const describe = (element) => {
      const style = getComputedStyle(element);
      const rect = element.getBoundingClientRect();
      return {
        tag: element.tagName.toLowerCase(),
        id: element.id || null,
        cls: typeof element.className === 'string' ? element.className.slice(0, 120) : null,
        role: element.getAttribute('role'),
        text: (element.textContent ?? '').trim().slice(0, 40),
        rect: { x: +rect.x.toFixed(2), y: +rect.y.toFixed(2), w: +rect.width.toFixed(2), h: +rect.height.toFixed(2) },
        display: style.display,
        grid: style.gridTemplateColumns === 'none' ? null : style.gridTemplateColumns.slice(0, 200),
        height: style.height,
        padding: style.padding,
        borderBottom: style.borderBottomWidth + ' ' + style.borderBottomColor,
        overflowX: style.overflowX,
        minWidth: style.minWidth,
      };
    };
    const findByText = (label) => {
      const nodes = [...document.querySelectorAll('*')].filter((node) => {
        if (node.closest('script,style')) return false;
        const own = [...node.childNodes].filter((c) => c.nodeType === 3).map((c) => c.textContent.trim()).join('');
        return own === label;
      });
      return nodes.sort((a, b) => a.getBoundingClientRect().width - b.getBoundingClientRect().width)[0] ?? null;
    };
    const chain = (label, levels) => {
      const start = findByText(label);
      if (!start) return { label, found: false };
      const out = [];
      let node = start;
      for (let i = 0; i < levels && node && node !== document.documentElement; i += 1) {
        out.push(describe(node));
        node = node.parentElement;
      }
      return { label, found: true, chain: out };
    };
    const anchors = {};
    for (const label of ['Name', 'Linkedin', 'Bob Diaz', 'Add New', 'All People', 'Filter', 'Showing']) {
      const found = findByText(label);
      anchors[label] = found ? describe(found) : null;
    }
    const chains = {};
    for (const [key, [label, levels]] of Object.entries({
      headerName: ['Name', 10],
      headerLinkedin: ['Linkedin', 10],
      dataBob: ['Bob Diaz', 10],
      addNew: ['Add New', 8],
    })) chains[key] = chain(label, levels);
    const aside = document.querySelector('aside, nav, [class*="drawer" i]');
    const header = document.querySelector('header, [class*="app-header"], [class*="TopBar"]');
    return {
      url: location.href,
      viewport: { w: innerWidth, h: innerHeight, dpr: devicePixelRatio },
      anchors,
      chains,
      aside: aside ? describe(aside) : null,
      header: header ? describe(header) : null,
      columnheaderCount: document.querySelectorAll('[role=columnheader]').length,
      cellCount: document.querySelectorAll('[role=cell],[role=gridcell]').length,
      thCount: document.querySelectorAll('th').length,
    };
  })()`);

  await writeFile(outPath, JSON.stringify(report, null, 2));
  console.log('wrote', outPath);
} finally {
  try { socket?.close(); } catch {}
  chrome.kill('SIGTERM');
  await delay(400);
  await rm(profileDir, { recursive: true, force: true });
}
