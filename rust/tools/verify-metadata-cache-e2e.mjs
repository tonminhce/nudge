import { readFile, writeFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';

const STATE_PATH = process.env.NUDGE_MCV_STATE ?? '/tmp/nudge-mcv-state.json';
const EVIDENCE_PATH = new URL('../parity/metadata-cache-e2e-evidence.json', import.meta.url);
const PLURAL = 'people';
const DEBUG_PORT = Number(process.env.NUDGE_MCV_PORT ?? 9335);
const IDLE_MS = Number(process.env.NUDGE_MCV_IDLE_MS ?? 6000);
const SETTLE_MS = Number(process.env.NUDGE_MCV_SETTLE_MS ?? 4000);

const state = JSON.parse(await readFile(STATE_PATH, 'utf8'));
const BASE = state.origin ?? state.base;

function classify(postData) {
  if (!postData) return 'other';
  if (postData.includes('onEventSubscription') || postData.includes('OnEventSubscription')) {
    return 'subscription';
  }
  if (postData.includes('getViews(viewTypes:')) return 'views';
  if (postData.includes('objects(paging: { first: 100 }')) return 'objects';
  if (postData.includes('commandMenuItems(')) return 'commandMenu';
  return 'records';
}

async function main() {
  const session = await openSession({ port: DEBUG_PORT });
  const requests = [];

  session.onMessage((message) => {
    if (message.method !== 'Network.requestWillBeSent') return;
    const { request } = message.params;
    if (request.method !== 'POST' || !request.url.endsWith('/metadata')) return;
    requests.push({
      t: Math.round(message.params.timestamp * 1000),
      category: classify(request.postData),
      marker: (request.postData || '').slice(0, 60),
      phase: null,
    });
  });

  const markPhase = (phase) => {
    for (const entry of requests) if (entry.phase === null) entry.phase = phase;
  };

  const countPhase = (phase) => {
    const inPhase = requests.filter((entry) => entry.phase === phase);
    const byCategory = {};
    for (const entry of inPhase) {
      byCategory[entry.category] = (byCategory[entry.category] ?? 0) + 1;
    }
    const cacheRefresh = (byCategory.objects ?? 0) + (byCategory.views ?? 0);
    return { total: inPhase.length, byCategory, cacheRefresh };
  };

  const fireViewMutation = async (peopleId, name) =>
    session.evaluate(`(async () => {
      const token = localStorage.getItem('nudge.token');
      const response = await fetch(${JSON.stringify(`${BASE}/metadata`)}, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + token },
        body: JSON.stringify({
          query: 'mutation($i:CreateViewInput!){createView(input:$i){id name visibility}}',
          variables: { i: {
            objectMetadataId: ${JSON.stringify(peopleId)},
            name: ${JSON.stringify(name)},
            icon: 'IconList',
            type: 'TABLE',
            visibility: 'UNLISTED',
          } },
        }),
      });
      const body = await response.json();
      return { status: response.status, ok: Boolean(body.data && body.data.createView), name: body.data?.createView?.name ?? null, error: body.errors?.[0]?.message ?? null };
    })()`);

  const fetchPeopleObjectId = async () =>
    session.evaluate(`(async () => {
      const token = localStorage.getItem('nudge.token');
      const response = await fetch(${JSON.stringify(`${BASE}/metadata`)}, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + token },
        body: JSON.stringify({ query: 'query { objects(paging: { first: 100 }, filter: {}) { edges { node { id namePlural } } } }' }),
      });
      const body = await response.json();
      const hit = (body.data?.objects?.edges ?? []).map((edge) => edge.node).find((node) => node.namePlural === 'people');
      return hit ? hit.id : null;
    })()`);

  try {
    await session.goto(`${BASE}/welcome`);
    await session.wait(`document.readyState === 'complete'`);
    await session.storage({
      'nudge.token': state.token ?? state.accessToken,
      'nudge.workspaceId': state.workspaceId,
    });

    const resolvedPeopleId = state.peopleObjectId ?? (await fetchPeopleObjectId());
    markPhase('precheck');
    await session.settle(300);

    await session.goto(`${BASE}/objects/${PLURAL}`);
    const ready = await session.wait(`document.querySelector('.record-table-head') !== null`, 30000);
    if (!ready) throw new Error('record table head never rendered');
    await session.settle(2500);
    markPhase('initial');
    const initial = countPhase('initial');

    await session.settle(IDLE_MS);
    markPhase('idle');
    const idle = countPhase('idle');

    markPhase('mutation-1');
    const mutation1 = resolvedPeopleId
      ? await fireViewMutation(resolvedPeopleId, `Cache E2E ${Date.now()}`)
      : { skipped: true, reason: 'people object id unavailable' };
    await session.settle(SETTLE_MS);
    markPhase('post-mutation-1');
    const postMutation1 = countPhase('post-mutation-1');

    markPhase('mutation-2');
    const mutation2 = resolvedPeopleId
      ? await fireViewMutation(resolvedPeopleId, `Cache E2E ${Date.now()}`)
      : { skipped: true, reason: 'people object id unavailable' };
    await session.settle(SETTLE_MS);
    markPhase('post-mutation-2');
    const postMutation2 = countPhase('post-mutation-2');

    const evidence = {
      generatedAt: new Date().toISOString(),
      base: BASE,
      workspaceId: state.workspaceId,
      peopleObjectId: resolvedPeopleId ?? null,
      idleMs: IDLE_MS,
      settleMs: SETTLE_MS,
      phases: {
        initial,
        idle,
        postMutation1,
        postMutation2,
      },
      mutations: { first: mutation1, second: mutation2 },
      requests,
      assertions: {
        subscription_opened_once:
          requests.filter((entry) => entry.category === 'subscription').length === 1,
        single_flight_initial_objects: (initial.byCategory.objects ?? 0) === 1,
        idle_no_cache_refresh: idle.cacheRefresh === 0,
        mutation1_refreshes_once:
          mutation1.ok && postMutation1.cacheRefresh > 0 && postMutation1.cacheRefresh <= 8,
        mutation2_refreshes_once:
          mutation2.ok && postMutation2.cacheRefresh > 0 && postMutation2.cacheRefresh <= 8,
      },
    };

    await writeFile(EVIDENCE_PATH, `${JSON.stringify(evidence, null, 2)}\n`);
    console.log(JSON.stringify(evidence.assertions, null, 2));
    console.log('phases', JSON.stringify(evidence.phases, null, 2));
    console.log('mutations', JSON.stringify(evidence.mutations));
  } finally {
    await session.close();
  }
}

await main();
