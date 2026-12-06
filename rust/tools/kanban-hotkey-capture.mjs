import assert from 'node:assert/strict';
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

const base = (args.base ?? 'http://127.0.0.1:3079').replace(/\/$/, '');
const outPath = args.out;
if (!outPath) throw new Error('usage: --base URL --out FILE [--object opportunities]');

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
const password = 'Passw0rd!23';
const email = `kanban-hotkeys-${Date.now()}@example.com`;

const api = async (path, { method = 'POST', token, body } = {}) => {
  const response = await fetch(base + path, {
    method,
    headers: {
      'content-type': 'application/json',
      ...(token ? { authorization: 'Bearer ' + token } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  if (!response.ok) throw new Error(path + ' -> ' + response.status + ' ' + text.slice(0, 300));
  return JSON.parse(text);
};

const metadata = async (token, document) => {
  const payload = await api('/metadata', { token, body: { query: document } });
  if (payload.errors) throw new Error(JSON.stringify(payload.errors));
  return payload.data;
};

// The dropped REST /auth/sign-up route is carried by the metadata root, which declares all six
// arguments non-null on the reference. The root names no workspace label, so the workspace keeps the
// subdomain the server derives for it.
const signed = (
  await metadata(
    null,
    `mutation { signUp(email: ${JSON.stringify(email)}, password: ${JSON.stringify(password)}, ` +
      'captchaToken: "", locale: "en", verifyEmailRedirectPath: "/verify", ' +
      'affiliatePartnerName: "") { tokens { accessOrWorkspaceAgnosticToken { token } } ' +
      'availableWorkspaces { availableWorkspacesForSignUp { id } } } }',
  )
).signUp;
const token = signed?.tokens?.accessOrWorkspaceAgnosticToken?.token;
assert.ok(token, 'sign-up returned an access token');

const objects = await metadata(
  token,
  'query { objects(paging: { first: 200 }, filter: {}) { edges { node { id nameSingular namePlural labelIdentifierFieldMetadataId fieldsList { id name type options } } } } }',
);
const objectName = args.object ?? 'opportunities';
const target = objects.objects.edges
  .map((edge) => edge.node)
  .find((entry) => entry.namePlural === objectName);
assert.ok(target, `the workspace exposes ${objectName}`);
const selectField = target.fieldsList.find((field) => field.name === 'stage');
assert.ok(selectField, 'opportunities carry a stage select field');
const optionValues = (selectField.options ?? [])
  .map((option) => option.value ?? option.name ?? option.label)
  .filter(Boolean);
assert.ok(optionValues.length >= 3, 'the stage field offers at least three options');
const columnsPlan = optionValues.slice(0, 3);
const cardCounts = [3, 2, 2];

const view = (await metadata(
  token,
  `mutation { createView(input: { objectMetadataId: "${target.id}", name: "Hotkey board ${Date.now()}", icon: "IconLayoutKanban", type: "KANBAN", isPrivate: true, mainGroupByFieldMetadataId: "${selectField.id}" }) { id name type mainGroupByFieldMetadataId } }`,
)).createView;

const recordIds = [];
for (const [columnIndex, value] of columnsPlan.entries()) {
  for (let rowIndex = 0; rowIndex < cardCounts[columnIndex]; rowIndex += 1) {
    const created = await api(`/rest/${objectName}`, {
      token,
      body: { data: { name: `Hotkey ${value} ${rowIndex}`, stage: value } },
    });
    recordIds.push({ stage: value, id: created.id ?? created.data?.id ?? null });
  }
}

const profileDir = await mkdtemp(join(tmpdir(), 'nudge-kanban-hotkey-'));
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
    `--remote-debugging-port=${9600 + (process.pid % 300)}`,
    `--user-data-dir=${profileDir}`,
    'about:blank',
  ],
  { stdio: 'ignore' },
);
const port = 9600 + (process.pid % 300);
let socket;
const pendingCalls = new Map();

try {
  const started = Date.now();
  while (Date.now() - started < 40000) {
    try {
      if ((await fetch(`http://127.0.0.1:${port}/json/version`)).ok) break;
    } catch {}
    await delay(200);
  }
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = targets.find((entry) => entry.type === 'page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolveOpen, rejectOpen) => {
    socket.onopen = resolveOpen;
    socket.onerror = rejectOpen;
  });
  let nextId = 0;
  socket.onmessage = (message) => {
    const payload = JSON.parse(message.data);
    if (payload.id && pendingCalls.has(payload.id)) {
      const { resolve: settle, reject: fail } = pendingCalls.get(payload.id);
      pendingCalls.delete(payload.id);
      if (payload.error) fail(new Error(payload.error.error?.message ?? payload.error.message));
      else settle(payload.result);
    }
  };
  const send = (method, params = {}) =>
    new Promise((settle, fail) => {
      const id = ++nextId;
      pendingCalls.set(id, { resolve: settle, reject: fail });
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
    const startedAt = Date.now();
    while (Date.now() - startedAt < timeoutMs) {
      try {
        if (await evaluate(predicate)) return true;
      } catch {}
      await delay(200);
    }
    throw new Error('Timed out waiting for ' + labelText);
  };

  const KEY_CODES = {
    Escape: { code: 'Escape', keyCode: 27 },
    Enter: { code: 'Enter', keyCode: 13 },
    ArrowDown: { code: 'ArrowDown', keyCode: 40 },
    ArrowUp: { code: 'ArrowUp', keyCode: 38 },
    ArrowLeft: { code: 'ArrowLeft', keyCode: 37 },
    ArrowRight: { code: 'ArrowRight', keyCode: 39 },
    a: { code: 'KeyA', keyCode: 65 },
    x: { code: 'KeyX', keyCode: 88 },
  };
  const pressKey = async ({ key, ctrl = false, shift = false }) => {
    const descriptor =
      KEY_CODES[key] ?? { code: 'Key' + key.toUpperCase(), keyCode: key.toUpperCase().charCodeAt(0) };
    const modifiers = (ctrl ? 2 : 0) | (shift ? 8 : 0);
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

  await send('Page.enable');
  await send('Runtime.enable');
  await send('Page.navigate', { url: base + '/objects/people' });
  await waitFor(`document.location.origin === ${JSON.stringify(base)}`, 'the app origin');
  await evaluate(`localStorage.setItem('nudge.token', ${JSON.stringify(token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(session.workspaceId)});
    localStorage.setItem('nudge.viewId.${objectName}', ${JSON.stringify(view.id)});`);
  await send('Page.navigate', { url: `${base}/objects/${objectName}` });
  await waitFor("Boolean(document.querySelector('.record-kanban-card'))", 'board cards');
  await delay(1500);

  const evidence = {
    capturedAt: new Date().toISOString(),
    base,
    view: { id: view.id, groupField: selectField.name, columns: columnsPlan },
    seeded: recordIds,
    steps: [],
  };
  const record = async (action) => {
    await delay(450);
    const result = await evaluate(`(() => {
      const cards = [...document.querySelectorAll('.record-kanban-card')];
      const focused = cards.findIndex((card) => card.dataset.focused === 'true');
      const selected = cards
        .filter((card) => card.dataset.selected === 'true')
        .map((card) => card.dataset.recordId);
      const active = document.activeElement;
      const activeCard = active?.closest?.('.record-kanban-card') ?? null;
      return JSON.stringify({
        cardCount: cards.length,
        columns: [...document.querySelectorAll('.record-kanban-column')].map(
          (column) => column.dataset.kanbanValue,
        ),
        focusedCard: focused >= 0 ? cards[focused].dataset.kanbanCard : null,
        focusedRecord: focused >= 0 ? cards[focused].dataset.recordId : null,
        selectedCount: selected.length,
        selectedRecords: selected,
        activeIsCard: Boolean(activeCard),
        activeCardPosition: activeCard ? activeCard.dataset.kanbanCard : null,
      });
    })()`);
    const parsed = JSON.parse(result);
    evidence.steps.push({ action, result: parsed });
    console.log(action.padEnd(24), JSON.stringify(parsed));
    return parsed;
  };

  await record('initial');
  await pressKey({ key: 'Escape' });
  await record('reset-escape');
  await pressKey({ key: 'ArrowDown' });
  await record('page-arrow-down-first');
  await pressKey({ key: 'ArrowDown' });
  await record('page-arrow-down-second');
  await pressKey({ key: 'ArrowRight' });
  await record('page-arrow-right-is-down');
  await pressKey({ key: 'Escape' });
  await record('escape-clears');
  await pressKey({ key: 'ArrowDown' });
  await record('refocus-first-card');
  await pressKey({ key: 'ArrowDown' });
  await record('card-arrow-down');
  await pressKey({ key: 'ArrowDown' });
  await record('card-arrow-down-clamp');
  await pressKey({ key: 'ArrowUp' });
  await record('card-arrow-up');
  await pressKey({ key: 'ArrowUp' });
  await record('card-arrow-up-clamp');
  await pressKey({ key: 'ArrowRight' });
  await record('card-arrow-right');
  await pressKey({ key: 'ArrowDown' });
  await record('card-next-column-down');
  await pressKey({ key: 'ArrowLeft' });
  await record('card-arrow-left');
  await pressKey({ key: 'x' });
  await record('card-x-select');
  await pressKey({ key: 'ArrowUp' });
  await record('card-up-before-select');
  await pressKey({ key: 'x', shift: true });
  await record('card-shift-x-extend');
  await pressKey({ key: 'x' });
  await record('card-x-toggle-off');
  await pressKey({ key: 'x' });
  await record('card-x-toggle-on');
  await pressKey({ key: 'a', ctrl: true });
  await record('ctrl-a-select-all');
  await pressKey({ key: 'a', ctrl: true });
  await record('ctrl-a-toggle-off');
  await pressKey({ key: 'ArrowDown' });
  await record('page-arrow-down-unfocused');
  await pressKey({ key: 'Escape' });
  await record('final-escape');
  await pressKey({ key: 'ArrowRight' });
  await record('page-arrow-right-while-unfocused');
  await pressKey({ key: 'ArrowDown' });
  await record('to-second-row');
  await pressKey({ key: 'ArrowRight' });
  await record('skip-into-screening');
  await pressKey({ key: 'ArrowRight' });
  await record('skip-empty-proposal-column');
  await pressKey({ key: 'ArrowDown' });
  await record('clamp-at-meeting-bottom');
  await pressKey({ key: 'ArrowUp' });
  await record('back-to-meeting-top');
  await pressKey({ key: 'ArrowRight' });
  await record('walk-off-edge-returns-first');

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
