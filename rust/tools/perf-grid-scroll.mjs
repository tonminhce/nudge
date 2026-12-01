#!/usr/bin/env node
// Measures record-grid scroll cost in a real browser: frame intervals, long
// tasks, DOM mutation volume per scroll step, and GraphQL round trips.
//
// Usage:
//   node rust/tools/perf-grid-scroll.mjs --port 9411 --origin http://127.0.0.1:3199 \
//     --state /tmp/nudge-token-perf.json --path /objects/people --label port \
//     --out rust/parity/performance/grid-people-port.json
//
// --state is a JSON file with {token, workspaceId} (the port app reads
// nudge.token/nudge.workspaceId/nudge.serverUrl from localStorage). For the
// reference, pass --reference to use its own storage keys and skip seeding.
// Requires a Chrome DevTools endpoint already listening on --port.

import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';

const args = {};
for (let index = 2; index < process.argv.length; index += 2) {
  args[process.argv[index].replace(/^--/, '')] = process.argv[index + 1];
}
const port = Number(args.port ?? 9222);
const origin = args.origin;
const statePath = args.state;
const path = args.path ?? '/objects/people';
const label = args.label ?? 'subject';
const outPath = args.out;
const steps = Number(args.steps ?? 24);
const stepPixels = Number(args.stepPixels ?? 120);
const reference = args.reference === 'true';

if (!origin) throw new Error('--origin is required');

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (condition, what, timeout = 90000) => {
  const started = Date.now();
  while (Date.now() - started < timeout) {
    try {
      if (await condition()) return;
    } catch {}
    await delay(250);
  }
  throw new Error('timed out waiting for ' + what);
};

const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page = targets.find((target) => target.type === 'page' && !target.url.startsWith('devtools'));
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((settle, fail) => {
  socket.onopen = settle;
  socket.onerror = fail;
});

let nextId = 0;
const pending = new Map();
const requests = [];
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
    if (!/\/(graphql|metadata)$/.test(url)) return;
    let operationName = null;
    let roots = [];
    try {
      const body = JSON.parse(request.postData ?? '{}');
      operationName = body.operationName ?? null;
      roots = [...String(body.query ?? '').matchAll(/(?:^|\{\s*)([a-zA-Z]\w+)\s*[({]/g)].map((m) => m[1]);
    } catch {}
    requests.push({ at: Date.now(), method: request.method, url, operationName, roots });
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
    throw new Error('evaluate failed: ' + (result.exceptionDetails.exception?.description ?? result.exceptionDetails.text));
  }
  return result.result.value;
};

await send('Network.enable');
await send('Page.enable');
await send('Runtime.enable');
const throttle = Number(args.throttle ?? 1);
await send('Network.setCacheDisabled', { cacheDisabled: true });
if (throttle > 1) {
  await send('Emulation.setCPUThrottlingRate', { rate: throttle });
}

if (!reference && statePath) {
  const state = JSON.parse(await readFile(resolve(statePath), 'utf8'));
  await send('Page.navigate', { url: origin + '/welcome' });
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'app shell');
  await evaluate(`(() => {
    localStorage.setItem('nudge.token', ${JSON.stringify(state.token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(state.workspaceId ?? '')});
    localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
    return true;
  })()`);
}

requests.length = 0;
const navigationAt = Date.now();
await send('Page.navigate', { url: origin + path });
await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'grid page');
await waitFor(
  async () => (await evaluate('document.querySelectorAll(\'[role="row"]\').length')) > 2,
  'grid rows',
  120000,
);

const rowTimeline = [];
for (let sample = 0; sample < 50; sample += 1) {
  rowTimeline.push(
    await evaluate(
      'JSON.stringify([Date.now() - ' +
        navigationAt +
        ', document.querySelectorAll(\'[role="row"]\').length, document.querySelectorAll(\'.record-table-skeleton-row\').length])',
    ),
  );
  await delay(50);
}
const timeline = rowTimeline.map((entry) => JSON.parse(entry));
const firstDataRowAtMs = timeline.find(([, rows, skeleton]) => rows - skeleton > 5)?.[0] ?? null;
const skeletonDips = timeline
  .map(([, rows, skeleton]) => skeleton)
  .filter((skeleton, index, all) => index > 0 && skeleton > 0 && all[index - 1] === 0).length;

const loadRequests = requests.length;
const loadOperations = requests.map((request) => ({
  operation: request.operationName ?? request.roots[0] ?? 'anon',
  offsetMs: request.at - navigationAt,
}));

await evaluate(`(() => {
  window.__perf = { frames: [], longTasks: [], mutations: 0, texts: 0, nodes: [] };
  let last = performance.now();
  const tick = (now) => {
    window.__perf.frames.push(now - last);
    last = now;
    if (!window.__perfDone) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  try {
    const observer = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) window.__perf.longTasks.push(Math.round(entry.duration));
    });
    observer.observe({ entryTypes: ['longtask'] });
  } catch {}
  const grid = document.scrollingElement || document.documentElement;
  window.__perf.pickScrollHost = () => {
    const marked = document.querySelector('.record-table-body');
    if (marked && marked.scrollHeight > marked.clientHeight) return marked;
    const candidates = [grid, ...document.querySelectorAll('*')].filter((element) => {
      const style = getComputedStyle(element);
      return element.scrollHeight > element.clientHeight + 200
        && /(auto|scroll)/.test(style.overflowY);
    });
    return candidates.sort((a, b) => b.scrollHeight - a.scrollHeight)[0] ?? null;
  };
  window.__perf.scrollHost = window.__perf.pickScrollHost();
  window.__perf.scrollEvents = 0;
  const target = window.__perf.scrollHost;
  if (target) {
    target.addEventListener('scroll', () => {
      window.__perf.scrollEvents += 1;
    });
    const mo = new MutationObserver((records) => {
      for (const record of records) {
        window.__perf.mutations += 1;
        window.__perf.addedNodes += record.addedNodes.length;
        for (const node of record.addedNodes) {
          if (node.nodeType === 1) window.__perf.nodes.push(node.tagName.toLowerCase());
        }
      }
    });
    mo.observe(document.body, { childList: true, subtree: true, characterData: true });
    window.__perf.mutationObserver = mo;
  }
  window.__perf.addedNodes = 0;
  window.__perf.stepMutations = [];
  window.__perf.scrollTop = target ? target.scrollTop : 0;
  return true;
})()`);

const stepStats = [];
for (let step = 0; step < steps; step += 1) {
  const before = await evaluate(`(() => {
    if (!window.__perf.scrollHost || window.__perf.scrollHost.clientHeight === 0) {
      window.__perf.scrollHost = window.__perf.pickScrollHost();
    }
    const target = window.__perf.scrollHost;
    return JSON.stringify([
      __perf.mutations,
      __perf.addedNodes,
      document.querySelectorAll('[role="row"]').length,
      target ? target.scrollTop : -1,
      __perf.scrollEvents,
    ]);
  })()`);
  const [beforeMutations, beforeNodes, beforeRows, beforeTop, beforeEvents] = JSON.parse(before);
  await evaluate(`(() => {
    const target = window.__perf.scrollHost;
    if (target) target.scrollTop += ${stepPixels};
    return true;
  })()`);
  await delay(120);
  const after = await evaluate(`(() => {
    const target = window.__perf.scrollHost;
    return JSON.stringify([
      __perf.mutations,
      __perf.addedNodes,
      document.querySelectorAll('[role="row"]').length,
      target ? target.scrollTop : -1,
      __perf.scrollEvents,
    ]);
  })()`);
  const [afterMutations, afterNodes, afterRows, afterTop, afterEvents] = JSON.parse(after);
  stepStats.push({
    step,
    mutations: afterMutations - beforeMutations,
    addedNodes: afterNodes - beforeNodes,
    rows: afterRows,
    scrollTop: afterTop,
    scrollEvents: afterEvents - beforeEvents,
  });
}

await delay(400);
const collected = await evaluate(`(() => {
  window.__perfDone = true;
  window.__perf.mutationObserver?.disconnect();
  const frames = window.__perf.frames.slice(1);
  const sorted = [...frames].sort((a, b) => a - b);
  const pick = (fraction) => (sorted.length ? Math.round(sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * fraction))] * 100) / 100 : null);
  return {
    frames: frames.length,
    meanFrameMs: frames.length ? Math.round((frames.reduce((sum, value) => sum + value, 0) / frames.length) * 100) / 100 : null,
    p50FrameMs: pick(0.5),
    p95FrameMs: pick(0.95),
    maxFrameMs: sorted.length ? Math.round(sorted[sorted.length - 1] * 100) / 100 : null,
    framesOver20Ms: frames.filter((value) => value > 20).length,
    longTasks: window.__perf.longTasks,
    mutations: window.__perf.mutations,
    addedNodes: window.__perf.addedNodes,
    topCreatedTags: Object.entries(window.__perf.nodes.reduce((acc, tag) => ({ ...acc, [tag]: (acc[tag] ?? 0) + 1 }), {})).sort((a, b) => b[1] - a[1]).slice(0, 8),
    scrollTop: window.__perf.scrollHost ? window.__perf.scrollHost.scrollTop : null,
    scrollEvents: window.__perf.scrollEvents,
    scrollHost: window.__perf.scrollHost
      ? {
          className: window.__perf.scrollHost.className,
          scrollHeight: window.__perf.scrollHost.scrollHeight,
          clientHeight: window.__perf.scrollHost.clientHeight,
        }
      : null,
    skeletonRows: document.querySelectorAll('.record-table-skeleton-row').length,
    rowElements: document.querySelectorAll('[role="row"]').length,
    cellElements: document.querySelectorAll('[role="cell"], [role="gridcell"]').length,
  };
})()`);

const scrollRequests = requests.length - loadRequests;
const report = {
  measuredAt: new Date().toISOString(),
  label,
  origin,
  path,
  cpuThrottleRate: throttle,
  viewport: await evaluate('JSON.stringify([innerWidth, innerHeight, devicePixelRatio])').then(JSON.parse),
  initialLoad: {
    requests: loadRequests,
    operations: loadOperations,
    firstDataRowAtMs,
    skeletonReappearances: skeletonDips,
    maxRows: Math.max(...timeline.map(([, rows]) => rows)),
  },
  scroll: { steps, stepPixels, requestsDuringScroll: scrollRequests, steps: stepStats },
  frameTiming: collected,
};

if (outPath) {
  await mkdir(dirname(resolve(outPath)), { recursive: true });
  await writeFile(resolve(outPath), JSON.stringify(report, null, 1));
}
console.log(JSON.stringify(report, null, 1));
socket.close();
