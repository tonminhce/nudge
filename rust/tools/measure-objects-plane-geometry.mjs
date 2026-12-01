import { existsSync, readFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const origin = process.env.GEOMETRY_ORIGIN;
const credsPath = process.env.GEOMETRY_CREDS ?? '/tmp/nudge-ref-creds.json';
const outPath = process.env.GEOMETRY_OUT ?? '/tmp/geometry-out.json';
const shotPath = process.env.GEOMETRY_SHOT;
const width = Number(process.env.GEOMETRY_W ?? 1440);
const height = Number(process.env.GEOMETRY_H ?? 900);
const side = process.env.GEOMETRY_SIDE ?? 'reference';
const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
if (!origin) throw new Error('GEOMETRY_ORIGIN required');

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((candidate) => candidate.startsWith('/') && existsSync(candidate));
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

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-geometry-'));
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
  if ((await evaluate('location.pathname')) !== '/objects/people') {
    await send('Page.navigate', { url: origin + '/objects/people' });
  }
  await waitFor(async () => (await evaluate(`(document.body.innerText ?? '').includes('Bob Diaz')`)), 'grid row', 90000);
  await delay(2500);

  const report = await evaluate(`(() => {
    const side = ${JSON.stringify(side)};
    const describe = (element) => {
      const style = getComputedStyle(element);
      const rect = element.getBoundingClientRect();
      return {
        tag: element.tagName.toLowerCase(),
        cls: typeof element.className === 'string' ? element.className.slice(0, 90) : null,
        role: element.getAttribute('role'),
        text: (element.textContent ?? '').trim().slice(0, 30),
        x: +rect.x.toFixed(2), y: +rect.y.toFixed(2), w: +rect.width.toFixed(2), h: +rect.height.toFixed(2),
        display: style.display,
        grid: style.gridTemplateColumns === 'none' ? null : style.gridTemplateColumns.slice(0, 260),
        minWidth: style.minWidth,
        padding: style.padding,
        borderBottom: style.borderBottomWidth,
        borderRight: style.borderRightWidth,
        position: style.position,
      };
    };
    const headerSel = side === 'nudge' ? '.record-table-head [role=columnheader]' : '[class*="header-cell"]';
    const rowSel = side === 'nudge' ? '.record-table-row' : '[class*="table-cell-0-0"]';
    const headCells = [...document.querySelectorAll(headerSel)].map((c) => describe(c));
    const firstRow = side === 'nudge'
      ? document.querySelector('.record-table-row')
      : document.querySelector('[class*="table-cell-0-0"]')?.parentElement ?? null;
    const rowCells = firstRow ? [...firstRow.querySelectorAll('[role=cell],[class*="table-cell-0-"]')].map((c) => describe(c)) : [];
    const findByText = (label) => [...document.querySelectorAll('*')].filter((node) => {
      if (node.closest('script,style')) return false;
      const own = [...node.childNodes].filter((c) => c.nodeType === 3).map((c) => c.textContent.trim()).join('');
      return own === label;
    }).sort((a, b) => a.getBoundingClientRect().width - b.getBoundingClientRect().width)[0] ?? null;
    const drawer = (() => {
      if (side === 'nudge') {
        const el = document.querySelector('.navigation-drawer');
        return el ? describe(el) : null;
      }
      const item = document.querySelector('[class*="navigation-drawer-item"]');
      let node = item;
      let best = null;
      while (node && node !== document.body) {
        const rect = node.getBoundingClientRect();
        if (rect.height > innerHeight * 0.7 && rect.width > 120 && rect.width < 340) best = node;
        node = node.parentElement;
      }
      return best ? describe(best) : null;
    })();
    const appHeader = (() => {
      if (side === 'nudge') {
        const el = document.querySelector('.app-header');
        return el ? describe(el) : null;
      }
      const title = findByText('All People');
      let node = title;
      while (node && node !== document.body) {
        const rect = node.getBoundingClientRect();
        if (rect.y <= 60 && rect.height >= 40 && rect.width > 600) return describe(node);
        node = node.parentElement;
      }
      return title ? describe(title.parentElement) : null;
    })();
    const toolbar = (() => {
      const filter = findByText('Filter');
      if (!filter) return null;
      let node = filter;
      while (node && node !== document.body) {
        const rect = node.getBoundingClientRect();
        if (rect.width > 400 && rect.height >= 30) return describe(node);
        node = node.parentElement;
      }
      return describe(filter.parentElement);
    })();
    const addNew = findByText('Add New');
    const addNewRow = addNew ? describe(addNew.closest('[class*="add-new"], .record-table-add-new-row') ?? addNew.parentElement) : null;
    const aggregates = side === 'nudge'
      ? (document.querySelector('.record-table-aggregates') ? describe(document.querySelector('.record-table-aggregates')) : null)
      : (() => {
          const cell = document.querySelector('[class*="footer-cell"]');
          return cell ? describe(cell.parentElement) : null;
        })();
    const tableWrap = (() => {
      if (side === 'nudge') {
        const el = document.querySelector('.record-table');
        return el ? describe(el) : null;
      }
      const el = document.querySelector('[class*="scroll-wrapper-x"]');
      return el ? describe(el) : null;
    })();
    const headEl = document.querySelector(headerSel)?.parentElement ?? null;
    const headRow = headEl ? describe(headEl) : null;
    const variables = (() => {
      const el = document.querySelector(side === 'nudge' ? '.record-table' : '[class*="scroll-wrapper-x"]');
      if (!el) return null;
      const style = getComputedStyle(el);
      const names = ['--record-columns', '--record-min-width', '--record-field-widths-rest', '--record-fields-sum',
        '--record-table-column-field-0', '--record-table-column-field-1', '--record-table-column-field-7',
        '--record-table-checkbox-width', '--record-table-drag-drop-width', '--record-table-first-column-left'];
      const out = {};
      for (const name of names) {
        const value = style.getPropertyValue(name).trim();
        if (value) out[name] = value;
      }
      return out;
    })();
    return {
      url: location.href,
      viewport: { w: innerWidth, h: innerHeight, dpr: devicePixelRatio },
      dom: { bodyText: (document.body.innerText ?? '').slice(0, 4000) },
      drawer,
      appHeader,
      toolbar,
      headRow,
      headCells,
      rowCells,
      addNewRow,
      aggregates,
      tableWrap,
      variables,
    };
  })()`);

  if (shotPath) {
    const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    await writeFile(shotPath, Buffer.from(shot.data, 'base64'));
    report.screenshot = shotPath;
  }
  await writeFile(outPath, JSON.stringify(report, null, 2));
  console.log('wrote', outPath, 'headCells', report.headCells.length, 'rowCells', report.rowCells.length);
} finally {
  try { socket?.close(); } catch {}
  chrome.kill('SIGTERM');
  await delay(400);
  await rm(profileDir, { recursive: true, force: true });
}
