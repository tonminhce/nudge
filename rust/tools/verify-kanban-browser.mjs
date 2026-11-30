import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';

const statePath = process.env.NUDGE_KANBAN_BROWSER_STATE;
if (!statePath) throw new Error('NUDGE_KANBAN_BROWSER_STATE must name an authenticated test session');
const state = JSON.parse(await readFile(statePath, 'utf8'));
const base = state.base;
const token = state.accessToken;
const workspaceId = state.workspaceId;
if (!base || !token || !workspaceId) throw new Error('The browser test session is missing base, accessToken, or workspaceId');

async function queryMetadata(query) {
  const response = await fetch(`${base}/metadata`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${token}`,
    },
    body: JSON.stringify({ query }),
  });
  if (!response.ok) throw new Error(`Metadata query returned ${response.status}`);
  const result = await response.json();
  if (result.errors) throw new Error(JSON.stringify(result.errors));
  return result.data;
}

const metadata = await queryMetadata(`query {
  objects(paging: { first: 100 }, filter: {}) {
    edges { node { id namePlural fieldsList { id name label type isActive options } } }
  }
  views(paging: { first: 200 }, filter: {}) {
    edges { node { id type objectMetadataId visibility mainGroupByFieldMetadataId viewGroups { id fieldValue position isVisible } } }
  }
}`);
const objects = metadata.objects.edges.map((edge) => edge.node);
const views = metadata.views.edges.map((edge) => edge.node);
const namedKanban = views.find((view) => view.type === 'KANBAN' && view.viewGroups.length > 0);
const targetObject = namedKanban
  ? objects.find((object) => object.id === namedKanban.objectMetadataId)
  : objects.find((object) => object.fieldsList.some((field) => field.type === 'SELECT' && field.isActive));
if (!targetObject) throw new Error('The test workspace has no object with a Kanban grouping field');

const plural = targetObject.namePlural;
const visibleConfiguredGroups = namedKanban
  ? namedKanban.viewGroups
      .filter((group) => group.isVisible)
      .sort((left, right) => left.position - right.position)
      .map((group) => group.fieldValue)
  : null;
const session = await openSession({ port: Number(process.env.NUDGE_KANBAN_BROWSER_CDP_PORT ?? 9342) });
const browserMutations = [];

session.onMessage((message) => {
  if (message.method !== 'Network.requestWillBeSent') return;
  const request = message.params.request;
  if (request.method === 'POST' && request.postData?.includes('mutation')) {
    browserMutations.push(request.postData);
  }
});

try {
  await session.goto(`${base}/welcome`);
  const ready = await session.wait('document.readyState === "complete"', 20000);
  if (!ready) throw new Error('The browser app did not finish loading');
  await session.storage({
    'nudge.token': token,
    'nudge.workspaceId': workspaceId,
    'nudge.serverUrl': base,
    [`nudge.view.${plural}`]: 'kanban',
    ...(namedKanban ? { [`nudge.viewId.${plural}`]: namedKanban.id } : {}),
  });
  if (!namedKanban) {
    await session.evaluate(`localStorage.removeItem(${JSON.stringify(`nudge.viewId.${plural}`)});`);
  }

  await session.goto(`${base}/objects/${plural}`);
  const boardReady = await session.wait('document.querySelector(".record-kanban") !== null', 30000);
  if (!boardReady) throw new Error('The Kanban board did not render');
  await session.settle(500);

  const board = await session.evaluate(`(() => {
    const columns = [...document.querySelectorAll('.record-kanban-column')];
    const cards = [...document.querySelectorAll('.record-kanban-card')];
    return {
      role: document.querySelector('.record-kanban')?.getAttribute('role') ?? null,
      label: document.querySelector('.record-kanban')?.getAttribute('aria-label') ?? null,
      columns: columns.map((column) => ({
        value: column.getAttribute('data-kanban-value') ?? '',
        title: column.querySelector('.record-kanban-header-option')?.textContent?.trim() ?? '',
        count: column.querySelector('.record-kanban-count')?.textContent?.trim() ?? '',
        cards: column.querySelectorAll('.record-kanban-card').length,
        loadMore: Boolean(column.querySelector('.record-kanban-load-more')),
      })),
      cards: cards.map((card) => ({
        tabIndex: card.tabIndex,
        keyShortcuts: card.getAttribute('aria-keyshortcuts'),
        draggable: card.draggable,
        grabbed: card.getAttribute('aria-grabbed'),
      })),
      status: document.querySelector('.record-kanban [role=status]')?.textContent?.trim() ?? '',
    };
  })()`);

  assert.equal(board.role, 'region');
  assert.equal(board.label, 'Kanban board');
  assert.ok(board.columns.length > 0, 'Visible Kanban columns rendered, including empty groups');
  for (const card of board.cards) {
    assert.equal(card.tabIndex, 0);
    assert.equal(card.keyShortcuts, 'Space ArrowLeft ArrowRight Enter Escape');
  }
  if (visibleConfiguredGroups) {
    assert.deepEqual(board.columns.map((column) => column.value), visibleConfiguredGroups);
  }

  let keyboardResult = 'no-cards';
  if (board.cards.length > 0) {
    await session.focus('.record-kanban-card');
    await session.pressKey(' ', 'Space', 32);
    const movable = board.cards[0].draggable;
    if (movable) {
      const pickedUp = await session.wait(
        'document.querySelector(".record-kanban-card[aria-grabbed=\"true\"]") !== null',
        3000,
      );
      assert.ok(pickedUp, 'Space picks up an editable card');
      await session.pressKey('Escape', 'Escape', 27);
      const cancelled = await session.wait(
        'document.querySelector(".record-kanban-card[aria-grabbed=\"false\"]") !== null && document.querySelector(".record-kanban-sr-only")?.textContent?.toLowerCase().includes("cancelled")',
        3000,
      );
      assert.ok(cancelled, 'Escape cancels keyboard movement and announces cancellation');
      keyboardResult = 'picked-up-and-cancelled';
    } else {
      const staysReadOnly = await session.evaluate(
        'document.querySelector(".record-kanban-card")?.getAttribute("aria-grabbed") === "false"',
      );
      assert.ok(staysReadOnly, 'Space does not activate a card without write permission');
      keyboardResult = 'read-only-card-stayed-inactive';
    }
  }

  assert.equal(browserMutations.length, 0, 'The read-only browser check made no mutations');
  console.log(JSON.stringify({
    base,
    object: plural,
    viewId: namedKanban?.id ?? null,
    board,
    keyboardResult,
    mutationRequests: browserMutations.length,
  }, null, 2));
} finally {
  await session.close();
}
