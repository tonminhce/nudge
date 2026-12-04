import { spawn } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import {
  captureSurface,
  diffSurfaces,
  formatDiff,
  saveCapture,
  saveDiff,
} from './ui-parity-harness.mjs';

function resolveChromeBinary() {
  const candidates = [];
  if (process.env.CHROME_BIN) candidates.push(process.env.CHROME_BIN);
  const cacheRoot = join(process.env.HOME ?? '', '.cache', 'puppeteer', 'chrome');
  if (existsSync(cacheRoot)) {
    for (const entry of readdirSync(cacheRoot)) {
      for (const arch of ['chrome-mac-arm64', 'chrome-mac-x64', 'chrome-mac_arm64', 'chrome-mac_x64']) {
        candidates.push(join(
          cacheRoot,
          entry,
          arch,
          'Google Chrome for Testing.app',
          'Contents',
          'MacOS',
          'Google Chrome for Testing',
        ));
      }
    }
  }
  const found = candidates.find((candidate) => candidate.startsWith('/') && existsSync(candidate));
  if (!found) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
  if (found.includes('Google Chrome.app')) {
    throw new Error('Refusing to spawn the production Chrome bundle; use Chrome for Testing');
  }
  return found;
}

async function portInUse(port) {
  try {
    const response = await fetch(`http://127.0.0.1:${port}/json/version`);
    return response.ok;
  } catch {
    return false;
  }
}

async function allocatePort() {
  const server = createServer();
  await new Promise((resolveListen, rejectListen) => {
    server.once('error', rejectListen);
    server.listen(0, '127.0.0.1', resolveListen);
  });
  const { port } = server.address();
  await new Promise((resolveClose) => server.close(resolveClose));
  return port;
}

async function resolvePort(preferred) {
  if (!(await portInUse(preferred))) return preferred;
  return allocatePort();
}

async function waitForDebugger(port, timeoutMs = 40000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/version`);
      if (response.ok) return response.json();
    } catch {}
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error('CDP_UNAVAILABLE');
}

export async function openSession(options = {}) {
  const port = await resolvePort(options.port ?? 9333);
  const width = options.width ?? 1440;
  const height = options.height ?? 900;
  const profile = await mkdtemp(join(tmpdir(), 'nudge-ui-parity-'));
  const proc = spawn(resolveChromeBinary(), [
    '--headless=new',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${profile}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-gpu',
    `--window-size=${width},${height}`,
    'about:blank',
  ], { stdio: 'ignore' });

  const version = await waitForDebugger(port);
  const socket = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });

  let nextId = 1;
  const pending = new Map();
  const listeners = new Set();
  let closed = false;
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      message.error ? reject(new Error(message.error.message)) : resolve(message.result);
      return;
    }
    for (const listener of listeners) listener(message);
  });
  const browserSend = (method, params = {}, session) => new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params, ...(session ? { sessionId: session } : {}) }));
  });

  const { targetId } = await browserSend('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await browserSend('Target.attachToTarget', { targetId, flatten: true });
  const send = (method, params = {}) => browserSend(method, params, sessionId);
  await send('Page.enable');
  await send('Runtime.enable');
  await send('Network.enable');
  await send('Emulation.setDeviceMetricsOverride', {
    width,
    height,
    deviceScaleFactor: 2,
    mobile: false,
  });
  if (options.colorScheme) {
    await send('Emulation.setEmulatedMedia', {
      features: [{ name: 'prefers-color-scheme', value: options.colorScheme }],
    });
  }

  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) {
      throw new Error(
        result.exceptionDetails.exception?.description ?? result.exceptionDetails.text,
      );
    }
    return result.result.value;
  };

  const tab = {
    automation: { evaluateScript: (source) => evaluate(`(() => { ${source}; return extractSurface(); })();`) },
    screenshot: async () => {
      const { data } = await send('Page.captureScreenshot', { format: 'png' });
      return Buffer.from(data, 'base64');
    },
  };

  return {
    tab,
    cdp: send,
    width,
    height,
    onMessage: (listener) => listeners.add(listener),
    goto: (url) => send('Page.navigate', { url }),
    evaluate,
    setCookie: (name, value, url) => send('Network.setCookie', { name, value, url }),
    responseBody: async (requestId) => {
      const result = await send('Network.getResponseBody', { requestId });
      return result.base64Encoded ? Buffer.from(result.body, 'base64').toString('utf8') : result.body;
    },
    reload: (ignoreCache = true) => send('Page.reload', { ignoreCache }),
    storage: async (entries) => {
      const documentState = `(() => {
        try {
          return {
            url: location.href,
            navigated: location.protocol === 'http:' || location.protocol === 'https:',
            readyState: document.readyState,
            mounted: Boolean(document.querySelector('[data-leptos], body > *')),
          };
        } catch (error) {
          return { url: 'unknown', navigated: false, readyState: 'unknown', mounted: false, error: error.message };
        }
      })();`;
      const describe = (state) =>
        `${state.url} readyState=${state.readyState} mounted=${state.mounted}${state.error ? ' error=' + state.error : ''}`;
      let lastError = null;
      for (let attempt = 0; attempt < 8; attempt += 1) {
        const state = await evaluate(documentState).catch(
          (error) => ({ url: 'unknown', navigated: false, readyState: 'unknown', mounted: false, error: error.message }),
        );
        if (state.navigated) {
          try {
            for (const [key, value] of Object.entries(entries)) {
              await evaluate(`localStorage.setItem(${JSON.stringify(key)}, ${JSON.stringify(value)});`);
            }
            return;
          } catch (error) {
            lastError = error;
          }
        } else {
          lastError = new Error(describe(state));
        }
        await new Promise((resolve) => setTimeout(resolve, 400));
      }
      throw new Error(`localStorage unavailable after retries at ${lastError?.message ?? 'unknown'}`);
    },
    fill: (selector, value) => evaluate(`(() => {
      const node = document.querySelector(${JSON.stringify(selector)});
      if (!node) throw new Error('MISSING_INPUT ' + ${JSON.stringify(selector)});
      const proto = node.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement;
      Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(node, ${JSON.stringify(value)});
      node.dispatchEvent(new Event('input', { bubbles: true }));
      node.dispatchEvent(new Event('change', { bubbles: true }));
    })();`),
    click: (selector) => evaluate(`(() => {
      const node = document.querySelector(${JSON.stringify(selector)});
      if (!node) throw new Error('MISSING_BUTTON ' + ${JSON.stringify(selector)});
      node.click();
    })();`),
    wait: async (predicate, timeoutMs = 20000) => {
      const deadline = Date.now() + timeoutMs;
      while (Date.now() < deadline) {
        if (await evaluate(`Boolean(${predicate})`)) return true;
        await new Promise((resolve) => setTimeout(resolve, 250));
      }
      return false;
    },
    settle: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
    focus: (selector) => evaluate(`(() => {
      const node = document.querySelector(${JSON.stringify(selector)});
      if (!node) throw new Error('MISSING_INPUT ' + ${JSON.stringify(selector)});
      node.focus();
    })();`),
    insertText: (value) => send('Input.insertText', { text: value }),
    pressEnter: () => {
      const key = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13 };
      return Promise.all([
        send('Input.dispatchKeyEvent', { type: 'keyDown', text: '\r', ...key }),
        send('Input.dispatchKeyEvent', { type: 'keyUp', ...key }).then(() => true),
      ]);
    },
    clickText: (matcher) => evaluate(`(() => {
      const pattern = new RegExp(${JSON.stringify(matcher)}, 'i');
      const node = [...document.querySelectorAll('button')].find(b => pattern.test(b.textContent || ''));
      if (!node) throw new Error('MISSING_BUTTON ' + ${JSON.stringify(matcher)});
      const rect = node.getBoundingClientRect();
      return JSON.stringify({ x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 });
    })();`).then(async (point) => {
      const { x, y } = JSON.parse(point);
      const buttons = 1;
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons, clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
    }),
    close: async () => {
      if (closed) return;
      closed = true;
      try {
        await browserSend('Browser.close');
      } catch {}
      try {
        socket.close();
      } catch {}
      await new Promise((resolve) => {
        const timer = setTimeout(() => {
          try {
            proc.kill('SIGKILL');
          } catch {}
          resolve();
        }, 5000);
        timer.unref?.();
        proc.once('exit', () => {
          clearTimeout(timer);
          resolve();
        });
        try {
          proc.kill('SIGTERM');
        } catch {
          resolve();
        }
      });
      await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
        .catch((error) => {
          console.warn('failed to remove Chrome profile ' + profile + ': ' + error.message);
        });
    },
  };
}

export { captureSurface, diffSurfaces, formatDiff, saveCapture, saveDiff, writeFile };
