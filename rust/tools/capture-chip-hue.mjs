import { existsSync, readFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const origin = process.env.CHIP_ORIGIN;
const credsPath = process.env.CHIP_CREDS ?? '/tmp/nudge-ref-creds.json';
const outPath = process.env.CHIP_OUT ?? '/tmp/chip-hue-out.json';
const shotPath = process.env.CHIP_SHOT;
const side = process.env.CHIP_SIDE ?? 'reference';
const width = Number(process.env.CHIP_W ?? 1440);
const height = Number(process.env.CHIP_H ?? 700);
const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
if (!origin) throw new Error('CHIP_ORIGIN required');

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

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-chip-hue-'));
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
    const chipRoot = side === 'nudge'
      ? document.querySelector('.record-table-row .t-avatar-root')
      : document.querySelector('[class*="table-cell-0-0"] a[href*="/people/"], [class*="table-cell-0-0"] [class*="avatar"], [class*="table-cell-0-0"] span[style*="--tw-avatar-background"]');
    const avatar = chipRoot ?? null;
    if (!avatar) return { url: location.href, error: 'no chip avatar found' };
    const anchor = avatar.closest('a') ?? document.querySelector('[class*="table-cell-0-0"] a[href*="/people/"]');
    const style = getComputedStyle(avatar);
    const inline = avatar.getAttribute('style') ?? '';
    const readVar = (name) => (inline.match(new RegExp(name + ':\\\\s*([^;]+)')) ?? [])[1]?.trim() ?? style.getPropertyValue(name).trim();
    const rowHost = side === 'nudge'
      ? document.querySelector('.record-table-row')
      : anchor?.closest('[class*="table-cell-0-0"]')?.parentElement ?? null;
    const head = side === 'nudge' ? document.querySelector('.record-table-head') : document.querySelector('[class*="header-cell"]')?.parentElement ?? null;
    const rectOf = (el) => {
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return { x: +r.x.toFixed(2), y: +r.y.toFixed(2), w: +r.width.toFixed(2), h: +r.height.toFixed(2) };
    };
    const headStyle = head ? getComputedStyle(head) : null;
    return {
      url: location.href,
      href: anchor?.getAttribute('href') ?? null,
      avatarText: (avatar.textContent ?? '').trim().slice(0, 4),
      avatarInlineBackground: readVar('--tw-avatar-background'),
      avatarInlineColor: readVar('--tw-avatar-color'),
      avatarComputedBackground: style.backgroundColor,
      avatarComputedColor: style.color,
      avatarRect: rectOf(avatar),
      rowRect: rectOf(rowHost),
      headRect: rectOf(head),
      headBorderBottom: headStyle?.borderBottomWidth + ' ' + headStyle?.borderBottomColor,
      bodyText: (document.body.innerText ?? '').slice(0, 400),
    };
  })()`);
  await writeFile(outPath, JSON.stringify(report, null, 2));
  if (shotPath) {
    const shot = await send('Page.captureScreenshot', { format: 'png' });
    await writeFile(shotPath, Buffer.from(shot.data, 'base64'));
  }
  console.log(JSON.stringify({ out: outPath, href: report.href, bg: report.avatarComputedBackground }));
} finally {
  socket?.close();
  chrome.kill();
  await rm(profileDir, { recursive: true, force: true });
}
