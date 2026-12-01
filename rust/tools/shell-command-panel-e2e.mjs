import { mkdir, writeFile } from 'node:fs/promises';

import { openSession } from './ui-parity-cdp.mjs';
import { authenticate, clickSelector, clickText, pressKey, typeText } from './parity-auth.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const [flag, ...rest] = arg.replace(/^--/, '').split('=');
    return [flag, rest.join('=')];
  }),
);

const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const DIR = args.dir ?? 'rust/parity/ui';
const OUT = args.out ?? 'shell-command-panel';
const QUERIES = (args.queries ?? 'compan,peopl,Bob,page layout').split(',');
const SIDES = {
  reference: {
    origin: args['ref-origin'] ?? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001',
    mode: 'ref',
    creds: process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json',
    panel: '[data-side-panel]',
    input: '[data-side-panel] input',
    filterButton: '[data-side-panel] [aria-haspopup], [data-side-panel] button[class*="filter"]',
  },
  port: {
    origin: args['port-origin'] ?? 'http://127.0.0.1:3131',
    mode: 'port',
    token: args['port-token'] ?? '/tmp/nudge-token-shell-e2e.json',
    panel: '.command-menu-panel',
    input: '.command-menu-input',
    filterButton: '.command-menu-panel button[aria-haspopup], .command-menu-filter-trigger',
  },
};

const settle = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const rowsExpr = (panelSel) => `(() => {
  const PX = (n) => Math.round(n * 100) / 100;
  const matches = [...document.querySelectorAll(${JSON.stringify(panelSel)})]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 40 && r.height > 40; });
  const panel = matches[matches.length - 1];
  if (!panel) return { found: false, selector: ${JSON.stringify(panelSel)} };
  const style = (el) => {
    const s = getComputedStyle(el);
    return { fontSize: s.fontSize, fontWeight: s.fontWeight, color: s.color, padding: s.padding, gap: s.gap, radius: s.borderRadius, height: s.height };
  };
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: PX(r.x), y: PX(r.y), w: PX(r.width), h: PX(r.height) }; };
  const text = (el) => (el.textContent || '').replace(/\\s+/g, ' ').trim();
  const roleRows = [...panel.querySelectorAll('[role="option"],[role="menuitem"],[role="menuitemradio"],li,.t-menu-item')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 40 && r.height > 12; });
  const geometryRows = roleRows.length >= 3 ? [] : [...panel.querySelectorAll('*')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 120 && r.height >= 22 && r.height <= 52 && el.children.length <= 6 && text(el).length > 1 && text(el).length < 80;
  });
  const rows = (roleRows.length ? roleRows : geometryRows).slice(0, 40).map((el) => ({
    role: el.getAttribute('role'),
    tag: el.tagName,
    cls: (el.getAttribute('class') || '').split(/\\s+/).slice(0, 3).join(' '),
    text: text(el).slice(0, 70),
    aria: el.getAttribute('aria-label'),
    selected: el.getAttribute('aria-selected'),
    active: el.getAttribute('data-active') || el.matches('[data-selected="true"],[aria-current]'),
    box: box(el),
    style: style(el),
    icons: [...el.querySelectorAll('svg')].map((svg) => svg.getAttribute('class') || '').slice(0, 3),
  }));
  const labels = [...panel.querySelectorAll('[role="group"] > [class*="label"], [class*="section-label"], [class*="groupLabel"]')]
    .map((el) => ({ text: text(el).slice(0, 40), style: style(el), box: box(el) })).slice(0, 12);
  const active = document.activeElement;
  return {
    found: true,
    url: location.pathname + location.search,
    panelBox: box(panel),
    panelStyle: style(panel),
    rowCount: rows.length,
    rowBasis: roleRows.length ? 'role' : 'geometry',
    rows,
    labels,
    inputValue: active && active.tagName === 'INPUT' ? active.value : null,
    focus: { tag: active ? active.tagName : null, cls: active ? (active.getAttribute('class') || '').slice(0, 50) : null },
    background: {
      inert: document.querySelectorAll('[inert]').length,
      ariaHidden: document.querySelectorAll('[aria-hidden="true"]').length,
      bodyOverflow: getComputedStyle(document.body).overflow,
    },
  };
})()`;

async function runSide(sideName, config) {
  const session = await openSession({ width: WIDTH, height: HEIGHT, port: Number(args.port ?? 9560) });
  const out = {
    side: sideName,
    origin: config.origin,
    viewport: { width: WIDTH, height: HEIGHT },
    capturedAt: new Date().toISOString(),
    commandMenu: {},
    sidePanel: {},
  };
  try {
    await mkdir(DIR, { recursive: true });
    const auth = await authenticate(session, config);
    out.auth = auth;

    const openMenu = async () => {
      const clicked = await clickSelector(session, '[aria-label="Command Menu"]');
      if (!clicked) await pressKey(session, 'k', 'KeyK', 75, 4);
      await settle(1200);
      return clicked ?? 'meta+k';
    };

    out.commandMenu.openVia = await openMenu();
    out.commandMenu.defaultRows = await session.evaluate(rowsExpr(config.panel));
    await writeFile(`${DIR}/${OUT}-${sideName}-command-default.png`, await session.tab.screenshot());

    for (const query of QUERIES) {
      const inputClicked = await clickSelector(session, config.input);
      if (!inputClicked) {
        out.commandMenu.queries = out.commandMenu.queries ?? {};
        out.commandMenu.queries[query] = { trigger: 'MISSING-INPUT' };
        continue;
      }
      await pressKey(session, 'a', 'KeyA', 65, 4);
      await pressKey(session, 'Backspace', 'Backspace', 8, 0);
      await typeText(session, query);
      await settle(1800);
      out.commandMenu.queries = out.commandMenu.queries ?? {};
      out.commandMenu.queries[query] = await session.evaluate(rowsExpr(config.panel));
      await writeFile(`${DIR}/${OUT}-${sideName}-command-${query.replace(/[^a-z0-9]+/gi, '-')}.png`, await session.tab.screenshot());
    }

    const filterOpened = await clickSelector(session, config.filterButton);
    await settle(1200);
    out.commandMenu.objectFilter = {
      trigger: filterOpened,
      rows: await session.evaluate(rowsExpr(`${config.panel}, [class*="filter-popup"], .command-menu-filter-popup`)),
    };
    const toggled = await clickText(session, 'show hidden');
    await settle(1200);
    out.commandMenu.objectFilter.afterShowHidden = { trigger: toggled, rows: await session.evaluate(rowsExpr(`${config.panel}, [class*="filter-popup"], .command-menu-filter-popup`)) };
    await pressKey(session, 'Escape', 'Escape', 27, 0);
    await pressKey(session, 'Escape', 'Escape', 27, 0);
    await settle(800);
    out.commandMenu.afterEscape = await session.evaluate(rowsExpr(config.panel));

    const baseline = await session.evaluate(`(() => ({
      url: location.pathname + location.search,
      inert: document.querySelectorAll('[inert]').length,
      ariaHidden: document.querySelectorAll('[aria-hidden="true"]').length,
      bodyOverflow: getComputedStyle(document.body).overflow,
    }))()`);
    out.sidePanel.baseline = baseline;

    const rowClicked = await clickText(session, 'Bob Diaz');
    await settle(2500);
    out.sidePanel.opened = {
      trigger: rowClicked,
      panel: await session.evaluate(rowsExpr('[data-side-panel], .record-side-panel-shell')),
    };
    out.sidePanel.urlAfterClick = await session.evaluate('location.href');
    out.sidePanel.recordId = (await session.evaluate('location.pathname')).split('/').filter(Boolean).pop();
    await writeFile(`${DIR}/${OUT}-${sideName}-panel-open.png`, await session.tab.screenshot());

    const deepLink = out.sidePanel.urlAfterClick;
    await session.goto(deepLink);
    await session.wait('document.readyState === "complete"', 40000);
    await settle(6000);
    out.sidePanel.deepLink = {
      url: await session.evaluate('location.href'),
      panel: await session.evaluate(rowsExpr('[data-side-panel], .record-side-panel-shell')),
    };
    await writeFile(`${DIR}/${OUT}-${sideName}-panel-deeplink.png`, await session.tab.screenshot());

    await pressKey(session, 'Escape', 'Escape', 27, 0);
    await settle(1500);
    out.sidePanel.afterEscape = {
      url: await session.evaluate('location.href'),
      panelVisible: await session.evaluate(`(() => {
        const nodes = [...document.querySelectorAll('[data-side-panel], .record-side-panel-shell')];
        return nodes.map((el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el);
          return { cls: (el.getAttribute('class') || '').slice(0, 40), w: Math.round(r.width), h: Math.round(r.height), display: s.display, visibility: s.visibility, opacity: s.opacity }; });
      })()`),
      background: await session.evaluate(`(() => ({
        inert: document.querySelectorAll('[inert]').length,
        ariaHidden: document.querySelectorAll('[aria-hidden="true"]').length,
        bodyOverflow: getComputedStyle(document.body).overflow,
      }))()`),
    };
    out.sidePanel.leftovers = {
      inertDelta: out.sidePanel.afterEscape.background.inert - baseline.inert,
      ariaHiddenDelta: out.sidePanel.afterEscape.background.ariaHidden - baseline.ariaHidden,
      bodyOverflow: out.sidePanel.afterEscape.background.bodyOverflow === baseline.bodyOverflow ? 'restored' : 'stuck',
    };

    await mkdir(DIR, { recursive: true });
    await writeFile(`${DIR}/${OUT}-${sideName}.json`, JSON.stringify(out, null, 2));
    process.stdout.write(`[${sideName}] menu rows=${out.commandMenu.defaultRows?.rowCount ?? '-'} queries=${Object.entries(out.commandMenu.queries ?? {})
      .map(([q, m]) => `${q}:${m.rowCount ?? 'x'}`).join(' ')} | panel open=${out.sidePanel.opened?.panel?.rowCount ?? '-'} deep=${out.sidePanel.deepLink?.panel?.rowCount ?? '-'} leftovers=${JSON.stringify(out.sidePanel.leftovers)}\n`);
  } finally {
    await session.close();
  }
  return out;
}

const sides = (args.sides ?? 'reference,port').split(',');
const results = {};
for (const side of sides) {
  results[side] = await runSide(side, SIDES[side]);
}

const summary = { capturedAt: new Date().toISOString(), surfaces: {} };
const refMenu = results.reference?.commandMenu ?? {};
const portMenu = results.port?.commandMenu ?? {};
summary.commandMenu = {
  defaultRows: {
    reference: (refMenu.defaultRows?.rows ?? []).map((row) => row.text),
    port: (portMenu.defaultRows?.rows ?? []).map((row) => row.text),
  },
  queries: Object.fromEntries(QUERIES.map((query) => [query, {
    reference: (refMenu.queries?.[query]?.rows ?? []).map((row) => row.text),
    port: (portMenu.queries?.[query]?.rows ?? []).map((row) => row.text),
  }])),
  objectFilter: {
    reference: (refMenu.objectFilter?.rows?.rows ?? []).map((row) => row.text),
    port: (portMenu.objectFilter?.rows?.rows ?? []).map((row) => row.text),
    afterShowHiddenReference: (refMenu.objectFilter?.afterShowHidden?.rows?.rows ?? []).map((row) => row.text),
    afterShowHiddenPort: (portMenu.objectFilter?.afterShowHidden?.rows?.rows ?? []).map((row) => row.text),
  },
};
summary.sidePanel = {
  openedRows: {
    reference: (results.reference?.sidePanel?.opened?.panel?.rows ?? []).map((row) => row.text),
    port: (results.port?.sidePanel?.opened?.panel?.rows ?? []).map((row) => row.text),
  },
  deepLinkRows: {
    reference: (results.reference?.sidePanel?.deepLink?.panel?.rows ?? []).map((row) => row.text),
    port: (results.port?.sidePanel?.deepLink?.panel?.rows ?? []).map((row) => row.text),
  },
  urlAfterClick: { reference: results.reference?.sidePanel?.urlAfterClick, port: results.port?.sidePanel?.urlAfterClick },
  afterEscape: { reference: results.reference?.sidePanel?.afterEscape?.url, port: results.port?.sidePanel?.afterEscape?.url },
  leftovers: { reference: results.reference?.sidePanel?.leftovers, port: results.port?.sidePanel?.leftovers },
};
await writeFile(`${DIR}/${OUT}-summary.json`, JSON.stringify(summary, null, 2));
process.stdout.write(`${DIR}/${OUT}-summary.json\n`);
