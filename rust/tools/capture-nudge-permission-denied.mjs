import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const BASE = process.env.NUDGE_ES_ORIGIN ?? 'http://127.0.0.1:3057';
const CREDS_PATH = process.env.NUDGE_ES_CREDS ?? '/tmp/nudge-empty-states-creds.json';
const OUT_DIR = process.env.NUDGE_ES_OUT ?? 'parity/ui';
const SUFFIX = process.env.NUDGE_ES_SUFFIX ?? '2026-12-01';
const OBJECT_PATH = process.env.NUDGE_ES_OBJECT_PATH ?? '/objects/opportunities';

const chromePath = [
  process.env.CHROME_BIN,
  `${process.env.HOME}/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`,
].find(Boolean);
if (!chromePath) throw new Error('Set CHROME_BIN to a Chrome for Testing binary');
if (chromePath.includes('Google Chrome.app')) {
  throw new Error('Refusing to spawn the production Chrome bundle; use Chrome for Testing');
}

const creds = JSON.parse(readFileSync(CREDS_PATH, 'utf8'));
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-empty-states-'));
const port = 9500 + (process.pid % 300);
const chrome = spawn(chromePath, [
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
], { stdio: 'ignore' });

const pending = new Map();
let nextId = 1;
let socket;

try {
  const started = Date.now();
  while (Date.now() - started < 30000) {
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
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++;
      pending.set(id, { resolve, reject });
      socket.send(JSON.stringify({ id, method, params }));
    });

  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
    return result.result?.value;
  };

  const patchEnabled = process.env.NUDGE_ES_NO_PATCH !== '1';
  const patchCreatePermission = (body, base64) => {
    if (!patchEnabled) return null;
    const text = base64 ? Buffer.from(body, 'base64').toString('utf8') : body;
    const payload = JSON.parse(text);
    const permissions = payload?.data?.currentUser?.currentUserWorkspace?.objectRecordsPermissions;
    if (!Array.isArray(permissions)) return null;
    for (const permission of permissions) {
      permission.canCreateAllRecords = false;
    }
    return JSON.stringify(payload);
  };

  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      message.error ? reject(new Error(message.error.message)) : resolve(message.result);
      return;
    }
    if (message.method === 'Fetch.requestPaused') {
      handlePaused(message.params).catch((error) => {
        console.log('PATCH_FAILED', String(error).slice(0, 160));
      });
    }
  };

  const handlePaused = async (params) => {
    const response = await send('Fetch.getResponseBody', { requestId: params.requestId });
    let patched = null;
    try {
      patched = patchCreatePermission(response.body, response.base64Encoded);
    } catch (error) {
      console.log('PATCH_PARSE_FAILED', params.request.url, String(error).slice(0, 120));
    }
    if (!patched) {
      console.log('PATCH_SKIPPED', params.request.url);
      await send('Fetch.continueRequest', { requestId: params.requestId });
      return;
    }
    console.log('PATCH_APPLIED', params.request.url);
    console.log('PATCH_QUERY', (params.request.postData ?? '').slice(0, 160));
    console.log('PATCH_ORIG_LEN', response.body.length, 'PATCH_NEW_LEN', patched.length);
    await send('Fetch.fulfillRequest', {
      requestId: params.requestId,
      responseCode: 200,
      responseHeaders: [{ name: 'content-type', value: 'application/json' }],
      body: Buffer.from(patched).toString('base64'),
    });
  };

  await send('Page.enable');
  await send('Runtime.enable');
  await send('Network.enable');
  await send('Fetch.enable', {
    patterns: [{ urlPattern: '*/metadata*', requestStage: 'Response' }],
  });

  await send('Page.navigate', { url: `${BASE}/` });
  await delay(1500);
  await evaluate(`(() => {
    localStorage.setItem('nudge.token', ${JSON.stringify(creds.accessToken)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(creds.workspaceId)});
    return true;
  })()`);

  await send('Page.navigate', { url: `${BASE}${OBJECT_PATH}` });

  const ready = await (async () => {
    const deadline = Date.now() + 30000;
    while (Date.now() < deadline) {
      const text = await evaluate(`(() => {
        const node = document.querySelector('.record-grid-empty');
        return node ? node.innerText : '';
      })()`);
      if (text && text.includes('not allowed')) return text;
      await delay(250);
    }
    return null;
  })();

  if (!ready) {
    const pageText = await evaluate('document.body.innerText.slice(0, 600)');
    const emptyNode = await evaluate(`(() => {
      const node = document.querySelector('.record-loading') ?? document.querySelector('.record-table');
      return node ? node.innerText.slice(0, 300) : '(none)';
    })()`);
    console.log('DIAG_PAGE:', pageText);
    console.log('DIAG_EMPTY:', emptyNode);
    throw new Error('PERMISSION_EMPTY_STATE_NOT_REACHED');
  }
  await delay(1200);
  const emptyText = await evaluate(`(() => {
    const node = document.querySelector('.record-grid-empty');
    return node ? node.innerText : '(no empty state)';
  })()`);
  const { data } = await send('Page.captureScreenshot', { format: 'png' });
  const base = `${OUT_DIR}/empty-state-nudge-permission-denied-${SUFFIX}`;
  writeFileSync(`${base}.png`, Buffer.from(data, 'base64'));
  writeFileSync(
    `${base}.json`,
    JSON.stringify(
      {
        source: `nudge front at ${BASE}`,
        state: 'permission-denied',
        path: OBJECT_PATH,
        note: 'currentUser objectRecordsPermissions.canCreateAllRecords forced to false in the browser response to emulate a create-denied role',
        emptyText,
      },
      null,
      2,
    ),
  );
  console.log('=== permission-denied ===');
  console.log(emptyText);
} finally {
  socket?.close();
  chrome.kill('SIGTERM');
  await rm(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }).catch(() => {});
}
