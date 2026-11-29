import { readFile, writeFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';

const STATE_PATH = process.env.NUDGE_UIV_STATE ?? '/tmp/nudge-uiv-state.json';
const EVIDENCE_PATH = new URL('../parity/ui/create-view-flow-evidence.json', import.meta.url);
const VIEW_NAME = process.env.NUDGE_UIV_VIEW_NAME ?? 'Browser Verified View';
const PLURAL = 'people';

const state = JSON.parse(await readFile(STATE_PATH, 'utf8'));
const BASE = state.base;

async function metadata(query, variables = {}) {
  const response = await fetch(`${BASE}/metadata`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${state.accessToken}`,
    },
    body: JSON.stringify({ query, variables }),
  });
  const body = await response.json();
  if (body.errors) throw new Error(JSON.stringify(body.errors));
  return body.data;
}

const OBJECT_QUERY = `query { objects(paging: { first: 100 }, filter: {}) { edges { node { id namePlural fieldsList { id name label } } } } }`;
const VIEWS_QUERY = `query { views(paging: { first: 200 }, filter: {}) { edges { node { id name key type icon visibility position objectMetadataId } } } }`;
const VIEW_FIELDS_QUERY = `query { viewFields(paging: { first: 2000 }, filter: {}) { edges { node { id fieldMetadataId viewId isVisible position size isActive } } } }`;

const objects = (await metadata(OBJECT_QUERY)).objects.edges.map((edge) => edge.node);
const people = objects.find((object) => object.namePlural === PLURAL);
if (!people) throw new Error('people object missing');

const labelByFieldId = new Map(people.fieldsList.map((field) => [field.id, field.label]));

async function seedSourceFilterAndSort() {
  const views = (await metadata(VIEWS_QUERY)).views.edges.map((edge) => edge.node);
  const indexView = views.find(
    (view) => view.objectMetadataId === people.id && view.key === 'INDEX',
  );
  if (!indexView) throw new Error('INDEX view missing');

  const filters = (await metadata(
    `query { viewFilters(paging: { first: 500 }, filter: {}) { edges { node { id viewId } } } }`,
  )).viewFilters.edges.map((edge) => edge.node);
  const already = filters.some((filter) => filter.viewId === indexView.id);

  const sorts = (await metadata(
    `query { viewSorts(paging: { first: 500 }, filter: {}) { edges { node { id viewId } } } }`,
  )).viewSorts.edges.map((edge) => edge.node);
  const sortAlready = sorts.some((sort) => sort.viewId === indexView.id);

  const created = { filter: null, sort: null };
  if (!already) {
    const nameField = people.fieldsList.find((field) => field.name === 'name');
    const filterResult = await metadata(
      `mutation CreateViewFilter($input: CreateViewFilterInput!) { createViewFilter(input: $input) { id viewId fieldMetadataId operand value } }`,
      {
        input: {
          viewId: indexView.id,
          fieldMetadataId: nameField.id,
          operand: 'CONTAINS',
          value: 'a',
        },
      },
    );
    created.filter = filterResult.createViewFilter;
  }

  if (!sortAlready) {
    const sortResult = await metadata(
      `mutation CreateViewSort($input: CreateViewSortInput!) { createViewSort(input: $input) { id viewId fieldMetadataId direction } }`,
      {
        input: {
          viewId: indexView.id,
          fieldMetadataId: people.fieldsList.find((field) => field.name === 'name').id,
          direction: 'ASC',
        },
      },
    );
    created.sort = sortResult.createViewSort;
  }
  return { indexView, created };
}

function readState(session) {
  return session.evaluate(`(() => ({
    token: localStorage.getItem('nudge.token') ? 'present' : 'missing',
    viewId: localStorage.getItem('nudge.viewId.${PLURAL}'),
    viewKind: localStorage.getItem('nudge.view.${PLURAL}'),
  }))()`);
}

function tableSnapshot(session) {
  return session.evaluate(`(() => {
    const head = document.querySelector('.record-table-head');
    const trigger = document.querySelector('.view-picker-trigger');
    const label = trigger ? trigger.querySelector('span') : null;
    const rect = trigger ? trigger.getBoundingClientRect() : null;
    const style = trigger ? getComputedStyle(trigger) : null;
    return {
      columns: head ? [...head.children].map((node) => node.textContent.trim()).filter(Boolean) : [],
      columnRects: head ? [...head.children].map((node) => {
        const box = node.getBoundingClientRect();
        return { text: node.textContent.trim(), x: box.x, y: box.y, width: box.width, height: box.height };
      }) : [],
      triggerLabel: label ? label.textContent.trim() : null,
      triggerRect: rect ? { x: rect.x, y: rect.y, width: rect.width, height: rect.height } : null,
      triggerStyle: style ? {
        display: style.display,
        position: style.position,
        fontSize: style.fontSize,
        fontWeight: style.fontWeight,
        color: style.color,
        backgroundColor: style.backgroundColor,
        borderRadius: style.borderRadius,
        height: style.height,
        padding: style.padding,
      } : null,
      rowCount: document.querySelectorAll('.record-table-row').length,
      recordCount: document.querySelector('.record-count')?.textContent?.trim() ?? null,
    };
  })()`);
}

function menuSnapshot(session) {
  return session.evaluate(`(() => {
    const root = document.querySelector('.t-menu-root');
    if (!root) return { open: false, items: [] };
    const items = [...root.querySelectorAll('.t-menu-item')];
    return {
      open: true,
      role: root.getAttribute('role'),
      items: items.map((node) => {
        const box = node.getBoundingClientRect();
        const style = getComputedStyle(node);
        return {
          label: node.textContent.replace(/\\s+/g, ' ').trim(),
          selected: node.getAttribute('aria-selected') === 'true'
            || node.getAttribute('data-selected') === 'true',
          x: box.x,
          y: box.y,
          width: box.width,
          height: box.height,
          display: style.display,
          color: style.color,
          fontSize: style.fontSize,
        };
      }),
    };
  })()`);
}

async function main() {
  const seeded = await seedSourceFilterAndSort();
  const session = await openSession({ port: 9334 });
  const page = session.tab;
  const mutations = [];
  const pendingBodies = new Map();

  session.onMessage(async (message) => {
    if (message.method === 'Network.requestWillBeSent') {
      const { requestId, request } = message.params;
      if (request.method === 'POST' && request.url.includes('/metadata')) {
        pendingBodies.set(requestId, {
          postData: request.postData ?? '',
          status: null,
          mimeType: null,
        });
      }
    }
    if (message.method === 'Network.responseReceived') {
      const { requestId, response } = message.params;
      const entry = pendingBodies.get(requestId);
      if (entry) {
        entry.status = response.status;
        entry.mimeType = response.mimeType;
      }
    }
    if (message.method === 'Network.loadingFinished') {
      const { requestId } = message.params;
      const entry = pendingBodies.get(requestId);
      if (!entry) return;
      pendingBodies.delete(requestId);
      let responseBody = null;
      try {
        responseBody = await session.responseBody(requestId);
      } catch {}
      mutations.push({
        requestId,
        postData: entry.postData,
        status: entry.status,
        responseBody,
      });
    }
  });

  const evidence = {
    generatedAt: new Date().toISOString(),
    base: BASE,
    workspaceId: state.workspaceId,
    viewName: VIEW_NAME,
    sourceIndexView: {
      id: seeded.indexView.id,
      name: seeded.indexView.name,
      key: seeded.indexView.key,
    },
    seededSource: {
      filter: seeded.created.filter,
      sort: seeded.created.sort,
    },
    steps: [],
  };

  const run = async () => {
    await session.goto(`${BASE}/welcome`);
    await session.wait(`document.readyState === 'complete'`);
    await session.storage({
      'nudge.token': state.accessToken,
      'nudge.workspaceId': state.workspaceId,
    });

    await session.goto(`${BASE}/objects/${PLURAL}`);
    const ready = await session.wait(
      `document.querySelector('.record-table-head') !== null`,
      30000,
    );
    if (!ready) throw new Error('record table head never rendered');

    const before = await tableSnapshot(session);
    evidence.steps.push({ step: 'before-create', snapshot: before });

    await session.click('.view-picker-trigger');
    const menuOpen = await session.wait(
      `document.querySelector('.t-menu-root') !== null`,
      5000,
    );
    if (!menuOpen) throw new Error('view picker menu never opened');
    const menuBefore = await menuSnapshot(session);
    evidence.steps.push({ step: 'menu-open', snapshot: menuBefore });

    const createItem = await session.evaluate(`(() => {
      const nodes = [...document.querySelectorAll('.t-menu-item')];
      const node = nodes.find((item) => (item.textContent || '').trim() === 'Create view');
      if (!node) return null;
      node.click();
      return node.textContent.trim();
    })()`);
    if (!createItem) throw new Error('Create view item missing');

    const formOpen = await session.wait(
      `document.querySelector('.record-create-view') !== null`,
      5000,
    );
    if (!formOpen) throw new Error('create view form never opened');
    evidence.steps.push({ step: 'create-form-open' });

    await session.fill('[aria-label="New view name"]', VIEW_NAME);
    await session.evaluate(`(() => {
      const select = document.querySelector('[aria-label="New view type"]');
      select.value = 'TABLE';
      select.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);

    const formSnapshot = await session.evaluate(`(() => {
      const form = document.querySelector('.record-create-view');
      const box = form.getBoundingClientRect();
      const style = getComputedStyle(form);
      const name = document.querySelector('[aria-label="New view name"]');
      const kind = document.querySelector('[aria-label="New view type"]');
      return {
        rect: { x: box.x, y: box.y, width: box.width, height: box.height },
        style: {
          display: style.display,
          position: style.position,
          backgroundColor: style.backgroundColor,
          borderRadius: style.borderRadius,
          padding: style.padding,
        },
        nameValue: name.value,
        nameRect: (() => { const b = name.getBoundingClientRect(); return { x: b.x, y: b.y, width: b.width, height: b.height }; })(),
        typeValue: kind.value,
        submitLabel: form.querySelector('button[type="submit"]')?.textContent?.trim() ?? null,
        submitDisabled: form.querySelector('button[type="submit"]')?.disabled ?? null,
      };
    })()`);
    evidence.steps.push({ step: 'create-form-filled', snapshot: formSnapshot });

    const submit = await session.evaluate(`(() => {
      const form = document.querySelector('.record-create-view');
      const button = form.querySelector('button[type="submit"]');
      button.click();
      return { disabled: button.disabled, label: button.textContent.trim() };
    })()`);
    evidence.steps.push({ step: 'submitted', snapshot: submit });

    const selected = await session.wait(
      `document.querySelector('.view-picker-trigger span')?.textContent?.trim() === ${JSON.stringify(VIEW_NAME)}`,
      30000,
    );
    if (!selected) {
      const failure = await session.evaluate(`(() => ({
        trigger: document.querySelector('.view-picker-trigger span')?.textContent?.trim() ?? null,
        error: document.querySelector('.record-error')?.textContent?.trim() ?? null,
      }))()`);
      throw new Error(`view was not selected: ${JSON.stringify(failure)}`);
    }

    await session.settle(1200);
    const after = await tableSnapshot(session);
    evidence.steps.push({ step: 'after-create', snapshot: after });

    await session.click('.view-picker-trigger');
    await session.wait(`document.querySelector('.t-menu-root') !== null`, 5000);
    const menuAfter = await menuSnapshot(session);
    evidence.steps.push({ step: 'menu-after-create', snapshot: menuAfter });

    await session.evaluate(`(() => {
      document.querySelector('.view-picker-trigger').click();
    })()`);

    const storedAfterCreate = await readState(session);
    evidence.steps.push({ step: 'storage-after-create', snapshot: storedAfterCreate });

    const views = (await metadata(VIEWS_QUERY)).views.edges.map((edge) => edge.node);
    const created = views.find((view) => view.name === VIEW_NAME);
    if (!created) throw new Error('created view not found through the metadata API');
    const viewFields = (await metadata(VIEW_FIELDS_QUERY)).viewFields.edges
      .map((edge) => edge.node)
      .filter((field) => field.viewId === created.id)
      .sort((left, right) => left.position - right.position);
    const expectedColumns = viewFields
      .filter((field) => field.isVisible)
      .map((field) => labelByFieldId.get(field.fieldMetadataId) ?? field.fieldMetadataId);

    await session.goto(`${BASE}/objects/${PLURAL}`);
    await session.wait(`document.querySelector('.record-table-head') !== null`, 30000);
    await session.settle(1500);
    const afterReload = await tableSnapshot(session);
    const storedAfterReload = await readState(session);
    evidence.steps.push({ step: 'after-reload', snapshot: afterReload });
    evidence.steps.push({ step: 'storage-after-reload', snapshot: storedAfterReload });

    evidence.createdView = {
      id: created.id,
      name: created.name,
      key: created.key,
      type: created.type,
      icon: created.icon,
      visibility: created.visibility,
      position: created.position,
    };
    evidence.createdViewFields = viewFields;
    evidence.expectedColumns = expectedColumns;
    evidence.mutations = mutations
      .map((mutation) => {
        let parsed = null;
        try {
          parsed = JSON.parse(mutation.postData);
        } catch {}
        let response = null;
        try {
          response = JSON.parse(mutation.responseBody);
        } catch {}
        return {
          operation: parsed?.operationName ?? null,
          status: mutation.status,
          variables: parsed?.variables ?? null,
          request: parsed?.query ?? mutation.postData,
          response,
        };
      })
      .filter((mutation) => mutation.operation?.startsWith('Create'));

    evidence.assertions = {
      view_created: Boolean(created),
      view_listed_in_menu: menuAfter.items.some((item) => item.label === VIEW_NAME),
      trigger_label_shows_name: after.triggerLabel === VIEW_NAME,
      columns_match_view_fields:
        JSON.stringify(after.columns) === JSON.stringify(expectedColumns),
      storage_points_at_created_view: storedAfterCreate.viewId === created.id,
      reload_restores_view:
        afterReload.triggerLabel === VIEW_NAME &&
        storedAfterReload.viewId === created.id,
      reload_keeps_columns:
        JSON.stringify(afterReload.columns) === JSON.stringify(expectedColumns),
      four_mutations_captured:
        new Set(
          evidence.mutations.map((mutation) => mutation.operation),
        ).size === 4,
    };

    await writeFile(EVIDENCE_PATH, `${JSON.stringify(evidence, null, 2)}\n`);
    console.log(JSON.stringify(evidence.assertions, null, 2));
    console.log('mutations', evidence.mutations.map((m) => m.operation).join(','));
    console.log('columns', JSON.stringify(after.columns));
    console.log('expected', JSON.stringify(expectedColumns));
  };

  try {
    await run();
  } catch (error) {
    evidence.failure = { message: error.message };
    try {
      evidence.failure.snapshot = await session.evaluate(`(() => ({
        url: location.href,
        trigger: document.querySelector('.view-picker-trigger span')?.textContent?.trim() ?? null,
        error: document.querySelector('.record-error')?.textContent?.trim() ?? null,
        formOpen: document.querySelector('.record-create-view') !== null,
        nameValue: document.querySelector('[aria-label="New view name"]')?.value ?? null,
        storage: {
          viewId: localStorage.getItem('nudge.viewId.${PLURAL}'),
          view: localStorage.getItem('nudge.view.${PLURAL}'),
        },
        bodyText: document.body.innerText.slice(0, 1200),
      }))()`);
    } catch {}
    evidence.mutations = mutations.map((mutation) => {
      let parsed = null;
      try {
        parsed = JSON.parse(mutation.postData);
      } catch {}
      return { operation: parsed?.operationName ?? null, status: mutation.status, raw: mutation.postData };
    });
    await writeFile(EVIDENCE_PATH, `${JSON.stringify(evidence, null, 2)}\n`);
    throw error;
  } finally {
    await session.close();
  }
}

await main();
