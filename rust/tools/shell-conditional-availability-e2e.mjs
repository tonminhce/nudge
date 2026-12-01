import { mkdir, writeFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';
import { authenticate, clickSelector, clickText, pressKey } from './parity-auth.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const [flag, ...rest] = arg.replace(/^--/, '').split('=');
    return [flag, rest.join('=')];
  }),
);

const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const DIR = args.dir ?? 'rust/parity/ui';
const OUT = args.out ?? 'shell-conditional-availability';
const SIDES = {
  reference: {
    origin: args['ref-origin'] ?? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001',
    mode: 'ref',
    creds: process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json',
    panel: '[data-side-panel]',
    openers: ['Command Menu'],
    selectRow: 'input[type="checkbox"][aria-label*="ect"], [role="row"] input[type="checkbox"]',
  },
  port: {
    origin: args['port-origin'] ?? 'http://127.0.0.1:3131',
    mode: 'port',
    token: args['port-token'] ?? '/tmp/nudge-token-shell-e2e.json',
    panel: '.command-menu-panel',
    openers: ['Command Menu'],
    selectRow: 'input[type="checkbox"][aria-label*="ect"], [role="row"] input[type="checkbox"]',
  },
};

const settle = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const HOOK = `(() => {
  if (window.__cmdWireHooked) return;
  window.__cmdWireHooked = true;
  window.__cmdWire = [];
  window.__reqManifest = [];
  const record = (url, text) => {
    try {
      if (!text) return;
      if (!/commandMenuItems|conditionalAvailabilityExpression|engineComponentKey/.test(text)) return;
      const json = JSON.parse(text);
      const found = [];
      const walk = (node, path) => {
        if (!node || typeof node !== 'object' || found.length) return;
        if (Array.isArray(node.edges) && node.edges.length) {
          const nodes = node.edges.map((edge) => (edge || {}).node).filter((n) => n && typeof n === 'object');
          if (nodes.some((n) => 'conditionalAvailabilityExpression' in n || 'engineComponentKey' in n)) {
            found.push({ path, nodes: nodes.map((node2) => ({
              label: node2.label ?? null,
              engineComponentKey: node2.engineComponentKey ?? null,
              availabilityType: node2.availabilityType ?? null,
              conditionalAvailabilityExpression: node2.conditionalAvailabilityExpression ?? null,
              isActive: node2.isActive ?? null,
              isPinned: node2.isPinned ?? null,
              position: node2.position ?? null,
              hotKeys: node2.hotKeys ?? null,
              pageLayoutId: node2.pageLayoutId ?? null,
            })) });
            return;
          }
        }
        for (const [key, value] of Object.entries(node)) walk(value, path ? path + '.' + key : key);
      };
      walk(json.data ?? json, '');
      for (const hit of found) {
        window.__cmdWire.push({ url: String(url || '').slice(0, 120), root: hit.path, count: hit.nodes.length, nodes: hit.nodes });
      }
    } catch (error) {
      window.__cmdWireError = String((error && error.message) || error);
    }
  };
  const firstText = (body) => {
    if (!body) return '';
    if (typeof body === 'string') return body.slice(0, 400);
    try { return JSON.stringify(body).slice(0, 400); } catch { return String(body).slice(0, 400); }
  };
  const note = (url, body, text) => {
    try {
      const request = firstText(body);
      const mentions = /commandmenu/i.test(request) || /commandmenu/i.test(String(text || '').slice(0, 4000));
      window.__reqManifest.push({
        url: String(url || '').slice(0, 110),
        operation: ((request.match(/"operationName"\s*:\s*"([^"]+)"/) || [])[1]) ?? null,
        fields: request.match(/[a-zA-Z]*[cC]ommand[a-zA-Z]*/g)?.slice(0, 4) ?? [],
        mentionsCommandMenu: mentions,
        responseLength: String(text || '').length,
      });
      if (window.__reqManifest.length > 120) window.__reqManifest.shift();
    } catch {}
  };
  const fetchOriginal = window.fetch;
  window.fetch = async (...callArgs) => {
    const response = await fetchOriginal(...callArgs);
    try {
      const first = callArgs[0];
      const url = typeof first === 'string' ? first : (first && first.url) || String(first);
      const body = (callArgs[1] || {}).body;
      response.clone().text().then((text) => { note(url, body, text); record(url, text); }).catch(() => {});
    } catch {}
    return response;
  };
  const openOriginal = XMLHttpRequest.prototype.open;
  const sendOriginal = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function open(method, url) {
    this.__url = String(url || '');
    return openOriginal.apply(this, arguments);
  };
  XMLHttpRequest.prototype.send = function send(body) {
    this.addEventListener('load', () => {
      try { note(this.__url, body, this.responseText); record(this.__url, this.responseText); } catch {}
    });
    return sendOriginal.apply(this, arguments);
  };
  window.__wsFrames = [];
  const WebSocketOriginal = window.WebSocket;
  const looksLikeItems = (data) => /commandMenu|conditionalAvailability|engineComponentKey/i.test(data);
  window.WebSocket = function WrappedWebSocket(url, protocols) {
    const socket = protocols === undefined ? new WebSocketOriginal(url) : new WebSocketOriginal(url, protocols);
    try {
      socket.addEventListener('message', (event) => {
        const data = typeof event.data === 'string' ? event.data : '';
        try {
          window.__wsFrames.push({
            url: String(url).slice(0, 90),
            size: data.length,
            commandMenuFrame: looksLikeItems(data),
            sample: looksLikeItems(data) ? data.slice(0, 500) : null,
          });
          if (window.__wsFrames.length > 60) window.__wsFrames.shift();
          if (looksLikeItems(data)) record('ws:' + String(url).slice(0, 90), data);
        } catch {}
      });
    } catch {}
    return socket;
  };
  window.WebSocket.prototype = WebSocketOriginal.prototype;
  for (const key of ['CONNECTING', 'OPEN', 'CLOSING', 'CLOSED']) {
    try { window.WebSocket[key] = WebSocketOriginal[key]; } catch {}
  }
})();`;

const rowsExpr = (panelSel) => `(() => {
  const text = (el) => (el.textContent || '').replace(/\\s+/g, ' ').trim();
  const painted = (el) => { const r = el.getBoundingClientRect(); return r.width > 40 && r.height > 12; };
  const matches = [...document.querySelectorAll(${JSON.stringify(panelSel)})].filter(painted);
  const panel = matches[matches.length - 1];
  if (!panel) return { found: false, labels: [] };
  const roleRows = [...panel.querySelectorAll('[role="option"],[role="menuitem"],[role="menuitemradio"],li,.t-menu-item')].filter(painted);
  const nodes = roleRows.length >= 3 ? roleRows : [...panel.querySelectorAll('*')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.height >= 22 && r.height <= 52 && r.width > 120 && el.children.length <= 6 && text(el).length > 1 && text(el).length < 80;
  });
  const labels = nodes.map((el) => text(el).slice(0, 60));
  return { found: true, labels: labels.slice(0, 60), panelText: text(panel).slice(0, 400) };
})();`;

const biggestNodes = `(window.__cmdWire || []).reduce((acc, call) => ((call.nodes || []).length > acc.length ? call.nodes : acc), [])`;
const wireExpr = `JSON.stringify({ hooked: Boolean(window.__cmdWireHooked), calls: (window.__cmdWire || []).map((call) => ({ url: call.url, root: call.root ?? 'commandMenuItems', count: call.count })), error: window.__cmdWireError ?? null, nodes: ${biggestNodes}, commandRequests: (window.__reqManifest || []).filter((call) => call.mentionsCommandMenu).slice(-20), recentRequests: (window.__reqManifest || []).slice(-45).map((call) => call.url + (call.operation ? '#' + call.operation : '')), wsFrames: (window.__wsFrames || []).slice(-14), wsCommandFrames: (window.__wsFrames || []).filter((frame) => frame.commandMenuFrame).length })`;

async function openMenu(session, config) {
  const existing = await session.evaluate(rowsExpr(config.panel));
  if (existing.found && existing.labels.length) return existing;
  const clicked = await clickText(session, config.openers[0]);
  if (!clicked) await pressKey(session, 'k', 'KeyK', 75, 2);
  await settle(1800);
  return session.evaluate(rowsExpr(config.panel));
}

const closeMenu = (session) => pressKey(session, 'Escape', 'Escape', 27, 0);

const selectionStateExpr = `JSON.stringify((() => {
  const boxes = [...document.querySelectorAll('input[type="checkbox"]')].filter((el) => { const r = el.getBoundingClientRect(); return r.width > 4 && r.height > 4; });
  const text = (el) => (el.textContent || '').replace(/\\s+/g, ' ').trim();
  const marks = [...document.querySelectorAll('[data-selected="true"],[aria-selected="true"]')].length;
  const counter = [...document.querySelectorAll('div,span,p')].map(text).filter((t) => /^[0-9]+ (record|records|selected)/.test(t)).slice(0, 3);
  return { boxes: boxes.length, checked: boxes.filter((el) => el.checked).length, ariaSelectedNodes: marks, counterText: counter };
})());`;

const norm = (value) => String(value ?? '').toLowerCase().replace(/[^a-z0-9]+/g, '');

function verdictFrom(gatedNodes, renderedLabels) {
  const renderedNorm = renderedLabels.map(norm);
  return gatedNodes.map((node) => ({
    label: node.label,
    engine: node.engineComponentKey,
    availabilityType: node.availabilityType,
    isActive: node.isActive,
    expression: String(node.conditionalAvailabilityExpression).slice(0, 160),
    inDefaultMenu: renderedNorm.some((row) => row.includes(norm(node.label)) && norm(node.label).length > 2),
  }));
}

function extractCommandNodes(text) {
  let json;
  try {
    json = JSON.parse(text);
  } catch {
    return [];
  }
  const found = [];
  const walk = (node) => {
    if (!node || typeof node !== 'object' || found.length) return;
    if (Array.isArray(node.edges) && node.edges.length) {
      const nodes = node.edges.map((edge) => (edge || {}).node).filter((n) => n && typeof n === 'object');
      if (nodes.some((n) => 'conditionalAvailabilityExpression' in n || 'engineComponentKey' in n)) {
        found.push(nodes.map((entry) => ({
          label: entry.label ?? null,
          engineComponentKey: entry.engineComponentKey ?? null,
          availabilityType: entry.availabilityType ?? null,
          conditionalAvailabilityExpression: entry.conditionalAvailabilityExpression ?? null,
          isActive: entry.isActive ?? null,
          isPinned: entry.isPinned ?? null,
          position: entry.position ?? null,
          hotKeys: entry.hotKeys ?? null,
          pageLayoutId: entry.pageLayoutId ?? null,
        })));
        return;
      }
    }
    for (const value of Object.values(node)) walk(value);
  };
  walk(json.data ?? json);
  return found[0] ?? [];
}

async function run(side, config) {
  const session = await openSession({ width: WIDTH, height: HEIGHT, port: Number(args.cdp ?? 9333) + (side === 'port' ? 1 : 0) });
  const net = { calls: [], errors: [], nodes: [] };
  const watched = new Map();
  const isApi = (url) => /\/(metadata|graphql|rest)([/?#]|$)/.test(url);
  session.onMessage((message) => {
    if (message.method === 'Network.requestWillBeSent') {
      const request = message.params?.request ?? {};
      if (!isApi(request.url ?? '')) return;
      let operation = null;
      let selection = null;
      try {
        const body = JSON.parse(request.postData || '{}');
        operation = body.operationName ?? null;
        selection = String(body.query ?? body.operation ?? '').replace(/\s+/g, ' ').slice(0, 160);
      } catch {
        selection = String(request.postData ?? '').replace(/\s+/g, ' ').slice(0, 160);
      }
      watched.set(message.params.requestId, { url: String(request.url).slice(0, 110), operation, selection, nodes: 0 });
      return;
    }
    if (message.method !== 'Network.loadingFinished') return;
    const entry = watched.get(message.params.requestId);
    if (!entry) return;
    watched.delete(message.params.requestId);
    session.responseBody(message.params.requestId).then((result) => {
      const body = result.body ?? '';
      const mentions = /commandMenu|conditionalAvailability|engineComponentKey/i.test(body);
      entry.mentions = mentions;
      entry.responseLength = body.length;
      if (mentions) {
        const nodes = extractCommandNodes(body);
        entry.nodeCount = nodes.length;
        if (nodes.length > net.nodes.length) net.nodes = nodes;
      }
      net.calls.push(entry);
    }).catch((error) => net.errors.push(String(error?.message ?? error).slice(0, 90)));
  });
  await session.cdp('Page.addScriptToEvaluateOnNewDocument', { source: HOOK });
  const auth = await authenticate(session, config, '/objects/people');
  await settle(2500);

  const wireEarly = JSON.parse(await session.evaluate(wireExpr));

  const menu = await openMenu(session, config);
  const rendered = menu.labels ?? [];

  await closeMenu(session);
  await settle(1200);

  const selection = { attempted: false, before: JSON.parse(await session.evaluate(selectionStateExpr)) };
  const checkbox = await clickSelector(session, config.selectRow);
  if (checkbox !== null) {
    selection.attempted = true;
    await settle(1500);
    selection.afterClick = JSON.parse(await session.evaluate(selectionStateExpr));
    const reopened = await openMenu(session, config);
    selection.renderedAfterSelect = reopened.labels ?? [];
    selection.newLabels = selection.renderedAfterSelect.filter((label) => !rendered.includes(label));
    selection.droppedLabels = rendered.filter((label) => !(selection.renderedAfterSelect ?? []).includes(label));
    await closeMenu(session);
    await settle(900);
  }

  const wireAfterMenu = JSON.parse(await session.evaluate(wireExpr));
  const nodes = (wireAfterMenu.nodes || []).length >= net.nodes.length ? wireAfterMenu.nodes : net.nodes;
  const nodesSource = (wireAfterMenu.nodes || []).length >= net.nodes.length ? 'js-hook' : 'cdp-network';
  const gatedAfter = nodes.filter((n) => n.conditionalAvailabilityExpression);
  const expressionShapes = {};
  for (const node of gatedAfter) {
    const expr = node.conditionalAvailabilityExpression;
    const roots = [...new Set(expr.split(/[^A-Za-z_.$]+/).filter((t) => t && /^[a-zA-Z]/.test(t)).map((t) => t.split('.')[0]))];
    for (const root of roots) expressionShapes[root] = (expressionShapes[root] ?? 0) + 1;
  }
  const verdictAfter = verdictFrom(gatedAfter, rendered);
  await mkdir(DIR, { recursive: true });
  const capture = {
    side,
    capturedAt: new Date().toISOString(),
    viewport: { width: WIDTH, height: HEIGHT },
    auth,
    wire: {
      hooked: wireEarly.hooked,
      nodesSource,
      net: {
        calls: net.calls.slice(0, 60),
        callCount: net.calls.length,
        errors: net.errors,
        nodeCount: net.nodes.length,
        commandMenuQueries: net.calls
          .filter((call) => call.mentions)
          .map((call) => ({ operation: call.operation, nodeCount: call.nodeCount ?? 0, responseLength: call.responseLength, selection: call.selection })),
      },
      calls: wireAfterMenu.calls,
      parseError: wireAfterMenu.error,
      commandMenuRequests: wireAfterMenu.commandRequests,
      recentRequests: wireAfterMenu.recentRequests,
      transport: { wsFrames: wireAfterMenu.wsFrames, wsCommandFrames: wireAfterMenu.wsCommandFrames, httpRequests: (wireAfterMenu.recentRequests || []).length },
      roots: [...new Set(nodes.map((n) => n.engineComponentKey))].sort(),
      totalNodes: nodes.length,
      nodesWithoutExpression: nodes.filter((n) => !n.conditionalAvailabilityExpression).length,
      gatedCount: gatedAfter.length,
      gatedActive: gatedAfter.filter((n) => n.isActive !== false).length,
      expressionRoots: expressionShapes,
      gatedNodes: gatedAfter
        .map((n) => ({ label: n.label, engine: n.engineComponentKey, availabilityType: n.availabilityType, isActive: n.isActive, expression: n.conditionalAvailabilityExpression })),
    },
    menu: { found: menu.found, rowCount: rendered.length, labels: rendered.slice(0, 40), panelText: menu.panelText },
    verdict: verdictAfter,
    selection,
  };
  await writeFile(`${DIR}/${OUT}-${side}.json`, JSON.stringify(capture, null, 2));
  const png = await session.tab.screenshot().catch(() => null);
  if (png) await writeFile(`${DIR}/${OUT}-${side}-menu.png`, png);
  await session.close?.();
  return capture;
}

const targets = (args.side ?? 'reference,port').split(',').map((s) => s.trim()).filter(Boolean);
const results = {};
for (const side of targets) results[side] = await run(side, SIDES[side]);
const summary = Object.fromEntries(
  Object.entries(results).map(([side, c]) => [
    side,
    {
      wireNodes: c.wire.totalNodes,
      nodesSource: c.wire.nodesSource,
      netCalls: c.wire.net.callCount,
      commandMenuQueries: (c.wire.net.commandMenuQueries ?? []).map((q) => `${q.operation ?? 'anon'}=${q.nodeCount}`),
      netErrors: c.wire.net.errors.slice(0, 3),
      gated: c.wire.gatedCount,
      gatedActive: c.wire.gatedActive,
      roots: Object.keys(c.wire.expressionRoots).sort().join(','),
      menuRows: c.menu.rowCount,
      gatedVisible: c.verdict.filter((v) => v.inDefaultMenu).map((v) => v.label),
      commandMenuRequests: (c.wire.commandMenuRequests ?? []).map((call) => call.url),
      wsFrames: c.wire.transport.wsFrames.length,
      wsCommandFrames: c.wire.transport.wsCommandFrames,
      selectionChecked: `${c.selection.before?.checked ?? '?'}->${c.selection.afterClick?.checked ?? '?'}`,
      selectionToggled: c.selection.newLabels?.length ?? 0,
      selectionDropped: c.selection.droppedLabels?.length ?? 0,
    },
  ]),
);
await writeFile(`${DIR}/${OUT}-summary.json`, JSON.stringify({ capturedAt: new Date().toISOString(), summary, }, null, 2));
console.log(JSON.stringify(summary, null, 2));
