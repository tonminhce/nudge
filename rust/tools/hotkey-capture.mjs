import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) {
      pairs.push([token.slice(2), list[index + 1]?.startsWith('--') ? 'true' : list[index + 1]]);
    }
    return pairs;
  }, []),
);

const mode = args.mode ?? 'nudge';
const origin = args.origin;
const credsPath = args.creds;
const outPath = args.out;
const label = args.label ?? mode;
const route = args.route ?? '/objects/people';

if (!origin || !credsPath || !outPath) {
  throw new Error('usage: --mode nudge|reference --origin URL --creds FILE --out FILE [--route PATH]');
}

const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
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
const profileDir = await mkdtemp(join(tmpdir(), 'nudge-hotkey-'));
const port = 9500 + (process.pid % 400);
const chrome = spawn(
  chromePath,
  [
    '--headless=new',
    '--no-sandbox',
    '--disable-gpu',
    '--disable-dev-shm-usage',
    '--disable-background-networking',
    '--disable-extensions',
    '--remote-allow-origins=*',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${profileDir}`,
    'about:blank',
  ],
  { stdio: 'ignore' },
);

let socket;
const pending = new Map();
try {
  const started = Date.now();
  while (Date.now() - started < 40000) {
    try {
      if ((await fetch(`http://127.0.0.1:${port}/json/version`)).ok) break;
    } catch {}
    await delay(200);
  }
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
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
      if (payload.error) fail(new Error(payload.error.error?.message ?? payload.error.message));
      else settle(payload.result);
    }
  };
  const send = (method, params = {}) =>
    new Promise((settle, fail) => {
      const id = ++nextId;
      pending.set(id, { resolve: settle, reject: fail });
      socket.send(JSON.stringify({ id, method, params }));
    });

  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    }
    return result.result.value;
  };

  const waitFor = async (predicate, labelText, timeoutMs = 60000) => {
    const started = Date.now();
    while (Date.now() - started < timeoutMs) {
      try {
        if (await evaluate(predicate)) return true;
      } catch {}
      await delay(200);
    }
    throw new Error('Timed out waiting for ' + labelText);
  };

  const KEY_CODES = {
    x: { code: 'KeyX', keyCode: 88 },
    a: { code: 'KeyA', keyCode: 65 },
    j: { code: 'KeyJ', keyCode: 74 },
    k: { code: 'KeyK', keyCode: 75 },
    Escape: { code: 'Escape', keyCode: 27 },
    Enter: { code: 'Enter', keyCode: 13 },
    ArrowDown: { code: 'ArrowDown', keyCode: 40 },
    ArrowUp: { code: 'ArrowUp', keyCode: 38 },
  };

  const pressKey = async ({ key, ctrl = false, meta = false, shift = false }) => {
    const descriptor = KEY_CODES[key] ?? { code: 'Key' + key.toUpperCase(), keyCode: key.toUpperCase().charCodeAt(0) };
    const modifiers = (ctrl ? 2 : 0) | (meta ? 4 : 0) | (shift ? 8 : 0);
    const text = key.length === 1 ? (shift ? key.toUpperCase() : key) : undefined;
    await send('Input.dispatchKeyEvent', {
      type: 'keyDown',
      key: text ?? key,
      code: descriptor.code,
      text,
      unmodifiedText: text,
      windowsVirtualKeyCode: descriptor.keyCode,
      nativeVirtualKeyCode: descriptor.keyCode,
      modifiers,
    });
    await send('Input.dispatchKeyEvent', {
      type: 'keyUp',
      key: text ?? key,
      code: descriptor.code,
      windowsVirtualKeyCode: descriptor.keyCode,
      nativeVirtualKeyCode: descriptor.keyCode,
      modifiers,
    });
  };

  const clickExpression = async (expression) => {
    const point = await evaluate(`(() => {
      const element = ${expression};
      if (!element) return null;
      element.scrollIntoView({ block: 'center', inline: 'center' });
      const rect = element.getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) return null;
      return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
    })()`);
    if (!point) return false;
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y });
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'left', clickCount: 1 });
    return true;
  };

  const stateExpression = () => `(() => {
    const reference = ${JSON.stringify(mode === 'reference')};
    const rows = reference
      ? [...document.querySelectorAll('[data-selectable-id]')]
      : [...document.querySelectorAll('.record-table-row')];
    const checked = rows.filter((row) => {
      const box = row.querySelector('input[type="checkbox"]');
      return box ? box.checked : false;
    }).length;
    const pageChecked = document.querySelectorAll('input[type="checkbox"]:checked').length;
    const focusedRowIndex = reference
      ? rows.findIndex((row) => row.dataset.focused === 'true')
      : rows.findIndex((row) => row.contains(document.activeElement) || row === document.activeElement);
    const active = document.activeElement;
    const bodyText = document.body?.innerText ?? '';
    const selectedMatch = bodyText.match(/([0-9]+)[^0-9a-zA-Z]+selected/i);
    return JSON.stringify({
      selectedLabel: selectedMatch ? Number(selectedMatch[1]) : 0,
      rowCount: rows.length,
      checked,
      pageChecked,
      focusedRowIndex,
      activeTag: active ? active.tagName : null,
      activeText: active ? (active.innerText ?? '').slice(0, 40) : null,
      bodyHead: bodyText.slice(0, 160),
    });
  })()`;

  const signIn = async () => {
    await send('Page.enable');
    await send('Runtime.enable');
    await send('Page.navigate', { url: origin + '/welcome' });
    await waitFor("document.readyState === 'complete'", 'welcome load');
    const continueExpression = `([...document.querySelectorAll('button, a, div, span, p')].filter((element) => /^continue$/i.test((element.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (!(await evaluate('Boolean(document.querySelector("input"))'))) {
      await clickExpression(continueExpression);
      await delay(2000);
    }
    await waitFor('Boolean(document.querySelector("input"))', 'login form');
    const setValue = async (expression, value) => {
      await evaluate(`(() => {
        const element = ${expression};
        if (!element) return false;
        const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
        setter.call(element, ${JSON.stringify(value)});
        element.dispatchEvent(new Event('input', { bubbles: true }));
        element.dispatchEvent(new Event('change', { bubbles: true }));
        return true;
      })()`);
    };
    const emailExpression = `([...document.querySelectorAll('input')].find((input) => /email/i.test(input.placeholder ?? '')) || document.querySelector('input'))`;
    await setValue(emailExpression, creds.email);
    await delay(300);
    const submitExpression = `([...document.querySelectorAll('button')].find((button) => /sign in|continue/i.test(button.textContent ?? '')))`;
    if (await evaluate('Boolean(document.querySelector("input[type=password]"))')) {
      await setValue('document.querySelector("input[type=password]")', creds.password);
      await delay(300);
      await clickExpression(submitExpression);
    } else {
      await clickExpression(submitExpression);
      await waitFor('Boolean(document.querySelector("input[type=password]"))', 'password field');
      await setValue('document.querySelector("input[type=password]")', creds.password);
      await delay(300);
      await clickExpression(submitExpression);
    }
    await waitFor("!location.pathname.startsWith('/welcome')", 'authenticated app');
    await delay(3000);
  };

  const evidence = {
    label,
    mode,
    origin,
    route,
    capturedAt: new Date().toISOString(),
    steps: [],
  };

  await signIn();
  await send('Page.navigate', { url: origin + route });
  await waitFor(
    mode === 'reference'
      ? "(document.body?.innerText ?? '').includes('Bob Diaz')"
      : 'document.querySelectorAll(".record-table-row").length > 0',
    'grid rows',
  );
  await delay(2500);

  const record = async (action) => {
    await delay(500);
    const result = JSON.parse(await evaluate(stateExpression()));
    result.branch = await evaluate('document.documentElement?.dataset?.hotkeyBranch ?? "none"');
    result.seen = await evaluate('document.documentElement?.dataset?.hotkeySeen ?? "no"');
    result.registered = await evaluate('document.documentElement?.dataset?.hotkeyRegistered ?? "no"');
    result.htmlAttrs = await evaluate(`(() => (document.documentElement?.getAttributeNames() ?? []).join(','))()`);
    result.loadedWasm = await evaluate(`(() => {
      const names = performance.getEntriesByType('resource').map((entry) => entry.name).filter((name) => name.endsWith('.wasm'));
      return names.join(',');
    })()`);
    result.path = await evaluate('(window.__keyPath ?? []).slice(-6).join(" > ")');
    result.debug = await evaluate('document.documentElement?.dataset?.hotkeyDebug ?? "none"');
    result.lastKey = await evaluate(`(() => {
      const log = window.__keyLog ?? [];
      const last = log[log.length - 1];
      if (!last) return 'none';
      return [last.key, last.ctrl ? '+ctrl' : '', last.shift ? '+shift' : '', last.meta ? '+meta' : ''].join('');
    })()`);
    evidence.steps.push({ action, result });
    console.log(action.padEnd(22), JSON.stringify(result));
    return result;
  };

  await evaluate(`(() => {
    window.__keyLog = [];
    window.__keyPath = [];
    const record = (level) => (event) => {
      window.__keyPath.push(level + ':' + event.key);
    };
    document.addEventListener('keydown', (event) => {
      window.__keyLog.push({ key: event.key, ctrl: event.ctrlKey, shift: event.shiftKey, meta: event.metaKey });
      window.__keyPath.push('doc-capture:' + event.key);
    }, true);
    document.addEventListener('keydown', record('doc-bubble'));
    document.body?.addEventListener('keydown', record('body-bubble'));
    window.addEventListener('keydown', record('win-bubble'));
    return true;
  })()`);
  await record('initial');

  if (mode === 'reference') {
    await record('page-focus-ready');
  } else {
    await evaluate(`(() => {
      const row = document.querySelector('.record-table-row');
      if (row) row.focus();
      return true;
    })()`);
    await delay(300);
    await record('after-row-focus');
  }

  await pressKey({ key: 'j' });
  await record('press-j');
  await pressKey({ key: 'x' });
  await record('press-x');
  await pressKey({ key: 'x', shift: true });
  await record('press-shift-x');
  await pressKey({ key: 'a', ctrl: true });
  await record('press-ctrl-a');
  await pressKey({ key: 'Escape' });
  await record('press-escape');
  await pressKey({ key: 'ArrowDown' });
  await record('press-arrow-down');
  await pressKey({ key: 'ArrowUp' });
  await record('press-arrow-up');
  await pressKey({ key: 'k' });
  await record('press-k');
  await pressKey({ key: 'x' });
  await record('press-x-again');

  await writeFile(outPath, JSON.stringify(evidence, null, 2));
  console.log(JSON.stringify({ ok: true, out: outPath, steps: evidence.steps.length }));
} catch (error) {
  console.error('CAPTURE_FAILED', error && error.message ? error.message : String(error));
  process.exitCode = 1;
} finally {
  try {
    socket?.close();
  } catch {}
  chrome.kill('SIGKILL');
  await rm(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
