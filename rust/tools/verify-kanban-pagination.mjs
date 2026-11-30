import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';

const base = (process.env.NUDGE_BASE_URL ?? 'http://127.0.0.1:3045').replace(/\/$/, '');
const groupCount = Number(process.env.KANBAN_GROUP_CARDS ?? 15);
const pageSize = 10;
const password = 'Passw0rd!23';
const email = `kanban-pagination-${Date.now()}@example.com`;
const chromeCandidates = [
  process.env.CHROME_BIN,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  'google-chrome',
  'chromium',
].filter(Boolean);
let chromePath = chromeCandidates.find((path) => path.startsWith('/') && existsSync(path));
if (!chromePath) {
  const command = chromeCandidates.find((path) => !path.startsWith('/'));
  if (command) {
    try {
      chromePath = execFileSync('which', [command], { encoding: 'utf8' }).trim();
    } catch {}
  }
}
assert.ok(chromePath, 'Set CHROME_BIN or install Chrome/Chromium');

const delay = (milliseconds) => new Promise((done) => setTimeout(done, milliseconds));
const waitFor = async (condition, label, timeoutMs = 60000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    const value = await condition();
    if (value) return value;
    await delay(150);
  }
  throw new Error('Timed out waiting for ' + label);
};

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

const rest = async (token, path, body) =>
  api(path, { method: 'POST', token, body: { data: body } });

const session = await api('/auth/sign-up', {
  body: {
    email,
    password,
    workspaceDisplayName: 'Kanban Pagination',
    locale: 'en',
  },
});
const token = session.accessToken;
assert.ok(token, 'sign-up returned an access token');

const objects = await metadata(
  token,
  'query { objects(paging: { first: 200 }, filter: {}) { edges { node { id nameSingular namePlural labelIdentifierFieldMetadataId fieldsList { id name type options } } } } }',
);
const opportunity = objects.objects.edges
  .map((edge) => edge.node)
  .find((object) => object.namePlural === 'opportunities');
assert.ok(opportunity, 'the seeded workspace exposes opportunities');
const stage = opportunity.fieldsList.find((field) => field.name === 'stage');
assert.ok(stage && Array.isArray(stage.options) && stage.options.length, 'stage is a select field');
const stageValue = stage.options[0].value;

const view = (await metadata(
  token,
  `mutation { createView(input: { objectMetadataId: "${opportunity.id}", name: "Board ${Date.now()}", icon: "IconLayoutKanban", type: "KANBAN", isPrivate: false, mainGroupByFieldMetadataId: "${stage.id}" }) { id name type mainGroupByFieldMetadataId viewGroups { id viewId fieldValue position isVisible } } }`,
)).createView;
assert.equal(view.mainGroupByFieldMetadataId, stage.id, 'the board groups by stage');
if (!view.viewGroups?.length) {
  for (const [index, option] of stage.options.entries()) {
    await metadata(
      token,
      `mutation { createViewGroup(input: { viewId: "${view.id}", fieldValue: "${option.value}", position: ${index}, isVisible: true }) { id } }`,
    );
  }
}

for (let index = 0; index < groupCount; index += 1) {
  await rest(token, '/rest/opportunities', { name: `Board row ${index}`, stage: stageValue });
}
const listed = await api(`/rest/opportunities?filter=stage[eq]:${stageValue}`, { token });
assert.equal(
  listed.totalCount ?? listed.opportunities.length,
  groupCount,
  'the group holds more records than one board page',
);

const cdpPort = await new Promise((done, fail) => {
  const probe = createServer();
  probe.once('error', fail);
  probe.listen(0, '127.0.0.1', () => {
    const port = probe.address().port;
    probe.close(() => done(port));
  });
});
const profileDir = await mkdtemp(tmpdir() + '/nudge-kanban-chrome-');
const boardUrl = `${base}/objects/opportunities`;
const chrome = spawn(chromePath, [
  '--headless=new',
  '--no-sandbox',
  '--disable-gpu',
  '--disable-dev-shm-usage',
  '--disable-background-networking',
  '--disable-extensions',
  '--remote-allow-origins=*',
  '--remote-debugging-port=' + cdpPort,
  '--user-data-dir=' + profileDir,
  base + '/objects/people',
], { stdio: 'ignore' });
let socket;

try {
  await waitFor(async () => {
    try {
      return (await fetch(`http://127.0.0.1:${cdpPort}/json/version`)).ok;
    } catch {
      return false;
    }
  }, 'Chrome DevTools protocol');
  const targets = await (await fetch(`http://127.0.0.1:${cdpPort}/json/list`)).json();
  const target = targets.find((entry) => entry.type === 'page');
  assert.ok(target, 'Chrome opened a page');

  socket = new WebSocket(target.webSocketDebuggerUrl);
  let commandId = 0;
  const pending = new Map();
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (!message.id || !pending.has(message.id)) return;
    const request = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) request.reject(new Error(message.error.message));
    else request.resolve(message.result);
  };
  await new Promise((open, fail) => {
    socket.onopen = open;
    socket.onerror = fail;
  });
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++commandId;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.text);
    return result.result.value;
  };

  await send('Page.enable');
  await evaluate(`localStorage.setItem('nudge.token', ${JSON.stringify(token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(session.workspaceId)});
    localStorage.setItem('nudge.viewId.opportunities', ${JSON.stringify(view.id)});`);
  await send('Page.navigate', { url: boardUrl });
  await waitFor(
    () => evaluate("Boolean(document.querySelector('.record-kanban-column'))"),
    'the kanban board to render',
  );
  const firstColumn = `.record-kanban-column[data-kanban-value="${stageValue}"]`;
  const cardCount = () =>
    evaluate(`document.querySelectorAll(${JSON.stringify(firstColumn + ' .record-kanban-card')}).length`);
  await waitFor(() => cardCount().then((count) => count > 0), 'cards in the grouped column');

  const rendered = await evaluate(`(() => {
    const column = document.querySelector(${JSON.stringify(firstColumn)});
    return {
      cards: column.querySelectorAll('.record-kanban-card').length,
      count: column.querySelector('.record-kanban-count').textContent.trim(),
      hasMore: Boolean(column.querySelector('.record-kanban-load-more')),
      moreLabel: column.querySelector('.record-kanban-load-more')?.textContent.trim() ?? null,
    };
  })()`);
  assert.equal(rendered.cards, pageSize, 'the first board page holds one page of cards');
  assert.equal(
    Number(rendered.count),
    groupCount,
    'the column count reports every record, not the rendered page',
  );
  assert.equal(rendered.hasMore, true, 'a full page with a cursor offers Load more');
  assert.match(rendered.moreLabel, /Load more/);

  let previous = rendered.cards;
  for (let clicks = 0; clicks < 10; clicks += 1) {
    const remaining = await evaluate(`(() => {
      const column = document.querySelector(${JSON.stringify(firstColumn)});
      const button = column.querySelector('.record-kanban-load-more');
      if (!button) return false;
      button.click();
      return true;
    })()`);
    if (!remaining) break;
    await waitFor(
      () => cardCount().then((count) => count > previous),
      'the next board page of cards',
    );
    previous = await cardCount();
  }
  const afterMore = await evaluate(`(() => {
    const column = document.querySelector(${JSON.stringify(firstColumn)});
    return {
      cards: column.querySelectorAll('.record-kanban-card').length,
      hasMore: Boolean(column.querySelector('.record-kanban-load-more')),
      titles: [...column.querySelectorAll('.record-kanban-card-title')].map((title) => title.textContent),
    };
  })()`);
  assert.equal(afterMore.cards, groupCount, 'Load more appends the remaining cards');
  assert.equal(afterMore.hasMore, false, 'an exhausted column stops offering Load more');
  assert.equal(new Set(afterMore.titles).size, groupCount, 'no card is rendered twice');

  console.log(JSON.stringify({ email, view: view.id, rendered, afterMore }, null, 2));
  console.log('kanban pagination check passed');
} finally {
  socket?.close();
  chrome.kill();
  await rm(profileDir, { recursive: true, force: true });
}
