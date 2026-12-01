import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const credsPath = process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json';
const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
const origin = creds.origin;
const outputPath = process.env.NUDGE_REF_WIRE_OUT ?? '/tmp/ref-wire-capture.json';
const viewName = process.env.NUDGE_REF_VIEW ?? 'Reference Probe View';
const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].filter(Boolean).find((candidate) => candidate.startsWith('/') && existsSync(candidate));

if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) {
  throw new Error('Refusing to spawn the production Chrome bundle; use Chrome for Testing');
}
if (!origin) throw new Error('creds file has no origin');

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (condition, label, timeoutMs = 60000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      if (await condition()) return true;
    } catch {}
    await delay(200);
  }
  throw new Error('Timed out waiting for ' + label);
};

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-ref-capture-'));
const port = 9400 + (process.pid % 400);
const chrome = spawn(chromePath, [
  '--headless=new',
  '--no-sandbox',
  '--disable-gpu',
  '--disable-dev-shm-usage',
  '--disable-background-networking',
  '--disable-extensions',
  '--remote-allow-origins=*',
  '--remote-debugging-port=' + port,
  '--user-data-dir=' + profileDir,
  'about:blank',
], { stdio: 'ignore' });

let socket;
const pending = new Map();
const captured = [];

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
      return;
    }
    if (payload.method === 'Network.requestWillBeSent') {
      const request = payload.params.request;
      const url = request.url ?? '';
      if (!url.includes('/metadata') && !url.includes('/rest/') && !url.includes('/graphql')) return;
      captured.push({
        at: Date.now(),
        method: request.method,
        url,
        resourceType: payload.params.type,
        postData: request.postData ?? null,
      });
    }
  };

  const send = (method, params = {}) => new Promise((settle, fail) => {
    const id = ++nextId;
    pending.set(id, { resolve: settle, reject: fail });
    socket.send(JSON.stringify({ id, method, params }));
  });

  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) {
      const detail = result.exceptionDetails.exception?.description ?? result.exceptionDetails.text;
      throw new Error('evaluate failed: ' + detail);
    }
    return result.result.value;
  };

  const centerOf = async (expression) => await evaluate(`(() => {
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

  const diagnose = async () => await evaluate(`(() => ({
    url: location.href,
    inputs: [...document.querySelectorAll('input')].map((input) => ({ type: input.type, placeholder: input.placeholder, value: input.value.length })),
    buttons: [...document.querySelectorAll('button')].map((button) => (button.textContent ?? '').trim()).slice(0, 12),
    text: (document.body.innerText ?? '').slice(0, 300),
  }))()`);

  await send('Network.enable');
  await send('Page.enable');
  await send('Runtime.enable');
  await send('Page.navigate', { url: origin + '/welcome' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
  if (creds.serverUrl) {
    await evaluate(`(() => { localStorage.setItem('nudge.serverUrl', ${JSON.stringify(creds.serverUrl)}); return true; })()`);
  }
  if (creds.token) {
    await evaluate(`(() => { localStorage.setItem('nudge.token', ${JSON.stringify(creds.token)}); localStorage.setItem('nudge.workspaceId', ${JSON.stringify(creds.workspaceId ?? '')}); return true; })()`);
    if (creds.cookieToken) {
      await evaluate(`(() => { document.cookie = 'accessToken=${creds.cookieToken}; path=/'; ${creds.cookieRefresh ? `document.cookie = 'refreshToken=${creds.cookieRefresh}; path=/';` : ''} return true; })()`);
    }
    await send('Page.navigate', { url: origin + '/welcome' });
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome reload');
    await delay(1500);
    const continueExpression = `([...document.querySelectorAll('button, a, div, span, p')].filter((element) => /^continue$/i.test((element.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await evaluate(`Boolean(${continueExpression})`)) {
      await clickElement(continueExpression);
      await delay(3000);
    }
  } else {
  const hasInput = async () => await evaluate('Boolean(document.querySelector("input"))');
  if (!(await hasInput())) {
    const gateExpression = `([...document.querySelectorAll('button, a, div, span, p')].filter((element) => /^continue$/i.test((element.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await evaluate(`Boolean(${gateExpression})`)) {
      await clickElement(gateExpression);
      await delay(2000);
    }
  }
  await waitFor(hasInput, 'login form');

  const emailExpression = `([...document.querySelectorAll('input')].find((input) => /email/i.test(input.placeholder ?? '')) || document.querySelector('input'))`;
  const passwordExpression = `document.querySelector('input[type=password]')`;
  const submitExpression = `([...document.querySelectorAll('button')].find((button) => /sign in|continue/i.test(button.textContent ?? '')))`;

  await typeInto(emailExpression, creds.email);
  await delay(400);
  if (await evaluate('Boolean(document.querySelector("input[type=password]"))')) {
    await typeInto(passwordExpression, creds.password);
    await delay(400);
    await clickElement(submitExpression);
  } else {
    await clickElement(submitExpression);
    try {
    await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field');
  } catch {
    throw new Error('password field never appeared: ' + JSON.stringify(await diagnose()));
  }
    await typeInto(passwordExpression, creds.password);
    await delay(400);
    await clickElement(submitExpression);
  }

  try {
    await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app', 60000);
  } catch {
    throw new Error('login did not leave /welcome: ' + JSON.stringify(await diagnose()));
  }
  }
  await delay(4000);

  const profileInputs = await evaluate(`(() => {
    const labels = [...document.querySelectorAll('label, span, p, div')]
      .map((node) => (node.textContent ?? '').trim())
      .filter((text) => /first name|last name|job title/i.test(text) && text.length < 40);
    return labels.slice(0, 6);
  })()`);
  if (profileInputs.length > 0) {
    const filled = await evaluate(`(() => {
      const setValue = (element, value) => {
        const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
        setter.call(element, value);
        element.dispatchEvent(new Event('input', { bubbles: true }));
        element.dispatchEvent(new Event('change', { bubbles: true }));
      };
      const inputs = [...document.querySelectorAll('input')].filter((input) => input.type !== 'file');
      if (inputs.length === 0) return false;
      setValue(inputs[0], 'Parity');
      if (inputs[1]) setValue(inputs[1], 'Probe');
      if (inputs[2]) setValue(inputs[2], 'Parity Probe');
      return true;
    })()`);
    if (filled) {
      await delay(300);
      await clickElement(`([...document.querySelectorAll('button')].find((button) => /continue|next|create/i.test(button.textContent ?? '')))`);
      await delay(4000);
    }
  }

  const objectPath = process.env.NUDGE_REF_OBJECT_PATH ?? '/objects/people';
  await send('Page.navigate', { url: origin + objectPath });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'object page', 60000);
  await delay(6000);

  const beforeView = captured.length;
  const clicked = await clickElement(`([...document.querySelectorAll('button, [role=tab], a')].find((element) => (element.textContent ?? '').trim() === ${JSON.stringify(viewName)}))`);
  await delay(6000);

  const table = await evaluate(`(() => {
    const styleOf = (element) => {
      if (!element) return null;
      const style = getComputedStyle(element);
      const rect = element.getBoundingClientRect();
      return {
        tag: element.tagName.toLowerCase(),
        role: element.getAttribute('role'),
        className: typeof element.className === 'string' ? element.className : '',
        text: (element.textContent ?? '').trim().slice(0, 60),
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        style: {
          display: style.display,
          position: style.position,
          backgroundColor: style.backgroundColor,
          color: style.color,
          fontSize: style.fontSize,
          fontWeight: style.fontWeight,
          borderBottom: style.borderBottom,
          borderRadius: style.borderRadius,
          padding: style.padding,
          gap: style.gap,
          transition: style.transition,
          animation: style.animation,
          zIndex: style.zIndex,
        },
      };
    };
    const headers = [...document.querySelectorAll('th, [role=columnheader]')].map(styleOf);
    const rows = [...document.querySelectorAll('tbody tr, [role=row]')].slice(0, 3).map((row) => ({
      ...styleOf(row),
      cells: [...row.querySelectorAll('td, [role=cell], [role=gridcell]')].map(styleOf),
    }));
    const buttons = [...document.querySelectorAll('button')]
      .map((button) => (button.textContent ?? '').trim())
      .filter((text) => text.length > 0 && text.length < 40)
      .slice(0, 24);
    return { headers, rows, buttons };
  })()`);

  const screenshotPath = process.env.NUDGE_REF_SHOT;
  let screenshot = null;
  if (screenshotPath) {
    const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    await writeFile(screenshotPath, Buffer.from(shot.data, 'base64'));
    screenshot = screenshotPath;
  }

  const panel = await evaluate(`(() => {
    const icons = [...document.querySelectorAll('[data-twenty-icon]')].map((node) => node.getAttribute('data-twenty-icon'));
    const describe = (element) => {
      if (!element) return null;
      const style = getComputedStyle(element);
      const rect = element.getBoundingClientRect();
      return {
        tag: element.tagName.toLowerCase(),
        className: typeof element.className === 'string' ? element.className : '',
        role: element.getAttribute('role'),
        ariaLabel: element.getAttribute('aria-label'),
        text: (element.textContent ?? '').trim().slice(0, 80),
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        style: {
          display: style.display,
          position: style.position,
          backgroundColor: style.backgroundColor,
          color: style.color,
          fontSize: style.fontSize,
          fontWeight: style.fontWeight,
          borderRadius: style.borderRadius,
          padding: style.padding,
          gap: style.gap,
          transition: style.transition,
          animation: style.animation,
          zIndex: style.zIndex,
        },
      };
    };
    const panels = [...document.querySelectorAll('[role=dialog], [role=tabpanel], [class*=panel], [class*=sidebar]')].slice(0, 12).map(describe);
    return {
      url: location.href,
      viewport: { width: innerWidth, height: innerHeight, devicePixelRatio },
      title: document.title,
      icons: [...new Set(icons)].slice(0, 40),
      panels,
      bodyText: (document.body.innerText ?? '').slice(0, 1200),
    };
  })()`);

  const parse = (entry) => {
    if (!entry.postData) return { ...entry, operation: null, variables: null };
    try {
      const body = JSON.parse(entry.postData);
      const query = body.query ?? '';
      const matched = /^\s*(query|mutation)\s+([A-Za-z0-9_]+)?/.exec(query);
      return {
        ...entry,
        operationName: body.operationName ?? null,
        operation: matched ? (matched[2] ?? null) : null,
        variables: body.variables ?? null,
        selectionSet: query.slice(0, 4000),
      };
    } catch {
      return { ...entry, operation: null, variables: null };
    }
  };

  const report = {
    referenceVersion: '2.61.0',
    capturedAt: new Date().toISOString(),
    source: 'live reference front at ' + origin,
    browser: 'Chrome for Testing',
    action: clicked ? 'opened view ' + viewName : 'view label not found',
    viewport: panel.viewport,
    requests: captured.map(parse),
    requestsAfterViewOpen: captured.slice(beforeView).map(parse),
    dom: panel,
    table,
    screenshot,
  };

  await writeFile(outputPath, JSON.stringify(report, null, 2));
  console.log('requests_total', report.requests.length);
  console.log('operations', [...new Set(report.requests.map((entry) => entry.operationName ?? entry.operation).filter(Boolean))].slice(0, 25));
  console.log('after_view', [...new Set(report.requestsAfterViewOpen.map((entry) => entry.operationName ?? entry.operation).filter(Boolean))]);
  console.log('output', outputPath);
} finally {
  try { socket?.close(); } catch {}
  chrome.kill('SIGTERM');
  await delay(500);
  await rm(profileDir, { recursive: true, force: true });
}
