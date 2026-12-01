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
  const record = (url, text) => {
    try {
      if (!text || !text.includes('commandMenuItems')) return;
      const json = JSON.parse(text);
      const edges = (((json || {}).data || {}).commandMenuItems || {}).edges || [];
      if (!edges.length && !text.includes('"commandMenuItems"')) return;
      window.__cmdWire.push({
        url: String(url || '').slice(0, 120),
        count: edges.length,
        nodes: edges.map((edge) => {
          const node = (edge || {}).node || {};
          return {
            label: node.label ?? null,
            engineComponentKey: node.engineComponentKey ?? null,
            availabilityType: node.availabilityType ?? null,
            conditionalAvailabilityExpression: node.conditionalAvailabilityExpression ?? null,
            isActive: node.isActive ?? null,
            isPinned: node.isPinned ?? null,
            position: node.position ?? null,
            hotKeys: node.hotKeys ?? null,
            pageLayoutId: node.pageLayoutId ?? null,
          };
        }),
      });
    } catch (error) {
      window.__cmdWireError = String((error && error.message) || error);
    }
  };
  const fetchOriginal = window.fetch;
  window.fetch = async (...callArgs) => {
    const response = await fetchOriginal(...callArgs);
    try {
      const first = callArgs[0];
      const url = typeof first === 'string' ? first : (first && first.url) || String(first);
      response.clone().text().then((text) => record(url, text)).catch(() => {});
    } catch {}
    return response;
  };
  const openOriginal = XMLHttpRequest.prototype.open;
  const sendOriginal = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function open(method, url) {
    this.__url = String(url || '');
    return openOriginal.apply(this, arguments);
  };
  XMLHttpRequest.prototype.send = function send() {
    this.addEventListener('load', () => {
      try { record(this.__url, this.responseText); } catch {}
    });
    return sendOriginal.apply(this, arguments);
  };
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

const wireExpr = `JSON.stringify({ hooked: Boolean(window.__cmdWireHooked), calls: (window.__cmdWire || []).map((call) => ({ url: call.url, count: call.count })), error: window.__cmdWireError ?? null, nodes: (((window.__cmdWire || [])[0] || {}).nodes || []) })`;

async function openMenu(session, config) {
  const existing = await session.evaluate(rowsExpr(config.panel));
  if (existing.found && existing.labels.length) return existing;
  const clicked = await clickText(session, config.openers[0]);
  if (!clicked) await pressKey(session, 'k', 'KeyK', 75, 2);
  await settle(1800);
  return session.evaluate(rowsExpr(config.panel));
}

const closeMenu = (session) => pressKey(session, 'Escape', 'Escape', 27, 0);

async function run(side, config) {
  const session = await openSession({ width: WIDTH, height: HEIGHT, port: Number(args.cdp ?? 9333) + (side === 'port' ? 1 : 0) });
  await session.cdp('Page.addScriptToEvaluateOnNewDocument', { source: HOOK });
  const auth = await authenticate(session, config, '/objects/people');
  await settle(2500);

  const wireRaw = await session.evaluate(wireExpr);
  const wire = JSON.parse(wireRaw);
  const gated = wire.nodes.filter((node) => node.conditionalAvailabilityExpression);
  const expressionShapes = {};
  for (const node of gated) {
    const expr = node.conditionalAvailabilityExpression;
    const roots = [...new Set(expr.split(/[^A-Za-z_.$]+/).filter((t) => t && /^[a-zA-Z]/.test(t)).map((t) => t.split('.')[0]))];
    for (const root of roots) expressionShapes[root] = (expressionShapes[root] ?? 0) + 1;
  }

  const menu = await openMenu(session, config);
  const rendered = menu.labels ?? [];
  const norm = (value) => String(value ?? '').toLowerCase().replace(/[^a-z0-9]+/g, '');
  const renderedNorm = rendered.map(norm);
  const verdict = gated.map((node) => ({
    label: node.label,
    engine: node.engineComponentKey,
    availabilityType: node.availabilityType,
    isActive: node.isActive,
    expression: node.conditionalAvailabilityExpression.slice(0, 160),
    inDefaultMenu: renderedNorm.some((row) => row.includes(norm(node.label)) && norm(node.label).length > 2),
  }));

  await closeMenu(session);
  await settle(1200);

  const selection = { attempted: false };
  const checkbox = await clickSelector(session, config.selectRow);
  if (checkbox !== null) {
    selection.attempted = true;
    await settle(1500);
    const reopened = await openMenu(session, config);
    selection.renderedAfterSelect = reopened.labels ?? [];
    selection.newLabels = selection.renderedAfterSelect.filter((label) => !rendered.includes(label));
    selection.droppedLabels = rendered.filter((label) => !(selection.renderedAfterSelect ?? []).includes(label));
    await closeMenu(session);
    await settle(900);
  }

  const wireAfterMenu = JSON.parse(await session.evaluate(wireExpr));
  await mkdir(DIR, { recursive: true });
  const capture = {
    side,
    capturedAt: new Date().toISOString(),
    viewport: { width: WIDTH, height: HEIGHT },
    auth,
    wire: {
      hooked: wire.hooked,
      calls: wireAfterMenu.calls,
      parseError: wireAfterMenu.error,
      totalNodes: wireAfterMenu.nodes.length,
      nodesWithoutExpression: wireAfterMenu.nodes.filter((n) => !n.conditionalAvailabilityExpression).length,
      gatedCount: gated.length,
      gatedActive: gated.filter((n) => n.isActive !== false).length,
      expressionRoots: expressionShapes,
      gatedNodes: wireAfterMenu.nodes
        .filter((n) => n.conditionalAvailabilityExpression)
        .map((n) => ({ label: n.label, engine: n.engineComponentKey, availabilityType: n.availabilityType, isActive: n.isActive, expression: n.conditionalAvailabilityExpression })),
    },
    menu: { found: menu.found, rowCount: rendered.length, labels: rendered.slice(0, 40), panelText: menu.panelText },
    verdict,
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
      gated: c.wire.gatedCount,
      gatedActive: c.wire.gatedActive,
      roots: Object.keys(c.wire.expressionRoots).sort().join(','),
      menuRows: c.menu.rowCount,
      gatedVisible: c.verdict.filter((v) => v.inDefaultMenu).map((v) => v.label),
      selectionToggled: c.selection.newLabels?.length ?? 0,
      selectionDropped: c.selection.droppedLabels?.length ?? 0,
    },
  ]),
);
await writeFile(`${DIR}/${OUT}-summary.json`, JSON.stringify({ capturedAt: new Date().toISOString(), summary, }, null, 2));
console.log(JSON.stringify(summary, null, 2));
