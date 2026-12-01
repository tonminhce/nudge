import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const BASE = process.env.NUDGE_ES_ORIGIN ?? 'http://127.0.0.1:3031';
const CREDS_PATH = process.env.NUDGE_ES_CREDS ?? '/tmp/nudge-empty-states-creds.json';
const STATES_PATH = process.env.NUDGE_ES_STATES ?? '/tmp/nudge-empty-states-states.json';
const OUT_DIR = process.env.NUDGE_ES_OUT ?? 'parity/ui';
const SUFFIX = process.env.NUDGE_ES_SUFFIX ?? '2026-12-01';

const creds = JSON.parse(readFileSync(CREDS_PATH, 'utf8'));
const states = JSON.parse(readFileSync(STATES_PATH, 'utf8'));
mkdirSync(OUT_DIR, { recursive: true });

const session = await openSession({
  port: Number(process.env.NUDGE_ES_CDP_PORT ?? 9345),
  width: 1440,
  height: 900,
});

const clickByText = async (selector, text) => {
  const clicked = await session.evaluate(`(() => {
    const node = [...document.querySelectorAll(${JSON.stringify(selector)})]
      .find((element) => (element.textContent ?? '').trim() === ${JSON.stringify(text)});
    if (!node) return false;
    node.click();
    return true;
  })()`);
  if (!clicked) throw new Error(`MISSING_BUTTON ${selector} ${text}`);
};

const selectOption = async (selector, value) => {
  const selected = await session.evaluate(`(() => {
    const node = document.querySelector(${JSON.stringify(selector)});
    if (!node) return 'MISSING_SELECT';
    const option = [...node.options].find((item) => item.value === ${JSON.stringify(value)});
    if (!option) return 'MISSING_OPTION';
    const proto = HTMLSelectElement.prototype;
    Object.getOwnPropertyDescriptor(proto, 'value').set.call(node, option.value);
    node.dispatchEvent(new Event('change', { bubbles: true }));
    return 'OK';
  })()`);
  if (selected !== 'OK') throw new Error(`${selected} ${selector} ${value}`);
};

const submitFilters = async () => {
  await session.evaluate(`(() => {
    const form = document.querySelector('form.record-filter-bar');
    if (!form) throw new Error('MISSING_FILTER_FORM');
    form.requestSubmit();
    return true;
  })()`);
};

const openFilterBar = async () => {
  const opened = await session.evaluate(`(() => {
    const node = [...document.querySelectorAll('.record-index-toolbar-actions button')]
      .find((element) => (element.textContent ?? '').trim() === 'Filter');
    if (!node) return false;
    node.click();
    return true;
  })()`);
  if (!opened) throw new Error('MISSING_FILTER_BUTTON');
  await session.wait('Boolean(document.querySelector(\'form.record-filter-bar\'))', 10000);
};

const waitForGrid = async () => {
  const ready = await session.wait(
    'Boolean(document.querySelector(".record-index")) && !document.body.innerText.includes("Loading records...")',
    30000,
  );
  if (!ready) throw new Error('GRID_NOT_READY');
};

await session.goto(`${BASE}/`);
await session.wait('Boolean(window.localStorage)', 15000);
await session.storage({
  'nudge.token': creds.accessToken,
  'nudge.workspaceId': creds.workspaceId,
});

for (const state of states) {
  await session.goto(`${BASE}${state.path}`);
  await waitForGrid();

  if (state.search) {
    await openFilterBar();
    await session.fill('input[placeholder^="Search by"]', state.search);
    await submitFilters();
    await session.settle(1500);
  }

  if (state.filter) {
    await openFilterBar();
    await clickByText('form.record-filter-bar button', 'Add filter');
    await session.settle(300);
    await selectOption('select[aria-label="Filter field"]', state.filter.field);
    await session.settle(200);
    await selectOption('select[aria-label="Filter operator"]', state.filter.operator);
    await session.settle(200);
    await submitFilters();
    await session.settle(2000);
  }

  await waitForGrid();
  await session.settle(2500);
  const bodyText = await session.evaluate('document.body.innerText');
  const emptyText = await session.evaluate(`(() => {
    const node = document.querySelector('.record-grid-empty') ?? document.querySelector('.record-loading');
    return node ? node.innerText : '(no empty state block)';
  })()`);
  const png = await session.tab.screenshot();
  const base = `${OUT_DIR}/empty-state-nudge-${state.name}-${SUFFIX}`;
  writeFileSync(`${base}.png`, png);
  writeFileSync(
    `${base}.json`,
    JSON.stringify({ source: `nudge front at ${BASE}`, state: state.name, path: state.path, emptyText, bodyText }, null, 2),
  );
  console.log(`=== ${state.name} (${state.path}) ===`);
  console.log(emptyText);
  console.log('');
}

await session.close();
