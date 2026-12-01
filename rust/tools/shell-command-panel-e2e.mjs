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
    searchPanel: '[data-side-panel]',
    searchInput: '[data-side-panel] input',
  },
  port: {
    origin: args['port-origin'] ?? 'http://127.0.0.1:3131',
    mode: 'port',
    token: args['port-token'] ?? '/tmp/nudge-token-shell-e2e.json',
    panel: '.command-menu-panel',
    input: '.command-menu-input',
    filterButton: '.command-menu-panel button[aria-haspopup], .command-menu-filter-trigger',
    searchPanel: '.command-menu-panel, .command-menu-filter-popup, [class*="searchResult"]',
    searchInput: '.command-menu-input',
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
  const buttons = [...panel.querySelectorAll('button,[role="button"]')]
    .map((el) => { const r = el.getBoundingClientRect(); return { text: (el.getAttribute('aria-label') || text(el)).slice(0, 40), haspopup: el.getAttribute('aria-haspopup'), painted: r.width > 4 && r.height > 4 }; })
    .filter((item) => item.painted).slice(0, 16);
  const active = document.activeElement;
  return {
    found: true,
    url: location.pathname + location.search,
    panelBox: box(panel),
    panelStyle: style(panel),
    panelText: text(panel).slice(0, 160),
    rowCount: rows.length,
    rowBasis: roleRows.length ? 'role' : 'geometry',
    rows,
    labels,
    buttons,
    inputValue: active && active.tagName === 'INPUT' ? active.value : null,
    links: [...panel.querySelectorAll('a[href]')].map((el) => el.getAttribute('href')).slice(0, 8),
    focus: { tag: active ? active.tagName : null, cls: active ? (active.getAttribute('class') || '').slice(0, 50) : null },
    background: {
      inert: document.querySelectorAll('[inert]').length,
      ariaHidden: document.querySelectorAll('[aria-hidden="true"]').length,
      bodyOverflow: getComputedStyle(document.body).overflow,
    },
  };
})()`;

const clearExpr = `(() => {
  const el = document.activeElement;
  if (!el || el.tagName !== 'INPUT') return false;
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(el, '');
  el.dispatchEvent(new Event('input', { bubbles: true }));
  el.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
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
      const initial = await session.evaluate(rowsExpr(config.panel));
      if (initial.rowCount > 0) return { via: 'already-open', rows: initial };
      const clicked = await clickSelector(session, '[aria-label="Command Menu"]');
      if (!clicked) await pressKey(session, 'k', 'KeyK', 75, 4);
      await settle(1200);
      return { via: clicked ?? 'meta+k', rows: await session.evaluate(rowsExpr(config.panel)) };
    };

    const menuOpen = await openMenu();
    out.commandMenu.openVia = menuOpen.via;
    out.commandMenu.defaultRows = menuOpen.rows;
    await writeFile(`${DIR}/${OUT}-${sideName}-command-default.png`, await session.tab.screenshot());

    for (const query of QUERIES) {
      const inputClicked = await clickSelector(session, config.input);
      if (!inputClicked) {
        out.commandMenu.queries = out.commandMenu.queries ?? {};
        out.commandMenu.queries[query] = { trigger: 'MISSING-INPUT' };
        continue;
      }
      await session.evaluate(clearExpr);
      await typeText(session, query);
      await settle(1800);
      out.commandMenu.queries = out.commandMenu.queries ?? {};
      out.commandMenu.queries[query] = await session.evaluate(rowsExpr(config.panel));
      await writeFile(`${DIR}/${OUT}-${sideName}-command-${query.replace(/[^a-z0-9]+/gi, '-')}.png`, await session.tab.screenshot());
    }

    const filterSel = `${config.panel}, [class*="filter-popup"], .command-menu-filter-popup`;
    const filterProbe = async () => {
      const opened = (await clickSelector(session, config.filterButton)) ?? await clickText(session, 'filter by object');
      await settle(1400);
      const rows = await session.evaluate(rowsExpr(filterSel));
      const toggled = await clickText(session, 'show hidden');
      await settle(1400);
      const afterShowHidden = await session.evaluate(rowsExpr(filterSel));
      await pressKey(session, 'Escape', 'Escape', 27, 0);
      await writeFile(`${DIR}/${OUT}-${sideName}-object-filter.png`, await session.tab.screenshot());
      return { trigger: opened, rows, afterShowHidden: { trigger: toggled, rows: afterShowHidden } };
    };
    out.commandMenu.objectFilter = await filterProbe();
    await pressKey(session, 'Escape', 'Escape', 27, 0);
    await settle(800);
    out.commandMenu.afterEscape = await session.evaluate(rowsExpr(config.panel));

    let searchClicked = null;
    let searchPanel = { found: false };
    for (let attempt = 0; attempt < 3; attempt += 1) {
      searchClicked = await clickSelector(session, '[aria-label="Search"]');
      await settle(1400);
      searchPanel = await session.evaluate(rowsExpr(config.searchPanel));
      if (searchPanel.found) break;
    }
    out.recordSearch = { openVia: searchClicked, opened: searchPanel };
    for (const query of QUERIES) {
      if (!(await clickSelector(session, config.searchInput))) {
        out.recordSearch.queries = out.recordSearch.queries ?? {};
        out.recordSearch.queries[query] = { trigger: 'MISSING-INPUT' };
        continue;
      }
      await session.evaluate(clearExpr);
      await typeText(session, query);
      await settle(2000);
      out.recordSearch.queries = out.recordSearch.queries ?? {};
      out.recordSearch.queries[query] = await session.evaluate(rowsExpr(config.searchPanel));
      await writeFile(
        `${DIR}/${OUT}-${sideName}-search-${query.replace(/[^a-z0-9]+/gi, '-')}.png`,
        await session.tab.screenshot(),
      );
    }
    await pressKey(session, 'Escape', 'Escape', 27, 0);
    await settle(800);
    out.recordSearch.afterEscape = await session.evaluate(rowsExpr(config.searchPanel));
    out.recordSearch.objectFilter = await filterProbe();

    await session.goto(`${config.origin}/objects/people`);
    await session.wait('document.readyState === "complete"', 40000);
    await settle(7000);
    const baseline = await session.evaluate(`(() => ({
      url: location.pathname + location.search,
      inert: document.querySelectorAll('[inert]').length,
      ariaHidden: document.querySelectorAll('[aria-hidden="true"]').length,
      bodyOverflow: getComputedStyle(document.body).overflow,
      panels: [...document.querySelectorAll('[data-side-panel], .record-side-panel-shell')].map((el) => { const r = el.getBoundingClientRect(); return Math.round(r.width) + 'x' + Math.round(r.height); }),
    }))()`);
    out.sidePanel.baseline = baseline;

    const shellSel = '[data-side-panel], .record-side-panel-shell';
    let rowClicked = await clickText(session, 'Bob Diaz');
    await settle(2500);
    let panel = await session.evaluate(rowsExpr(shellSel));
    if (!panel.found) {
      const rowBox = await session.evaluate(`(() => {
        const row = [...document.querySelectorAll('[data-record-id], tbody tr, [role="row"]')]
          .find((el) => (el.textContent || '').includes('Bob Diaz'));
        if (!row) return null;
        const r = row.getBoundingClientRect();
        return JSON.stringify({ x: r.x + 120, y: r.y + r.height / 2 });
      })()`);
      if (rowBox) {
        const { x, y } = JSON.parse(rowBox);
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
        rowClicked = 'row-coordinates';
        await settle(2500);
        panel = await session.evaluate(rowsExpr('[data-side-panel], .record-side-panel-shell'));
      }
    }
    out.sidePanel.opened = { trigger: rowClicked, panel };
    out.sidePanel.urlAfterClick = await session.evaluate('location.href');
    const uuid = '([0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12})';
    out.sidePanel.recordId = await session.evaluate(`(() => {
      const rx = new RegExp(${JSON.stringify(uuid)}, "i");
      const fromQuery = location.search.match(rx);
      if (fromQuery) return fromQuery[1];
      const fromPath = location.pathname.match(rx);
      if (fromPath) return fromPath[1];
      const row = [...document.querySelectorAll('[data-record-id]')].find((el) => (el.textContent || '').includes('Bob Diaz'));
      if (row) return row.getAttribute('data-record-id');
      const shellHref = [...document.querySelectorAll('[data-side-panel] a[href], .record-side-panel-shell a[href]')]
        .map((el) => el.getAttribute('href')).find((value) => rx.test(value || ''));
      return shellHref ? shellHref.match(rx)[1] : null;
    })()`);
    await writeFile(`${DIR}/${OUT}-${sideName}-panel-open.png`, await session.tab.screenshot());

    out.sidePanel.deepLinks = {};
    if (out.sidePanel.recordId) {
      const shapes = {
        'list-path-with-id': `/objects/people/${out.sidePanel.recordId}`,
        'show-page': `/object/person/${out.sidePanel.recordId}`,
        'panel-query-param': `/objects/people?panel=${encodeURIComponent(`/object/person/${out.sidePanel.recordId}`)}`,
      };
      for (const [name, path] of Object.entries(shapes)) {
        await session.goto(`${config.origin}${path}`);
        await session.wait('document.readyState === "complete"', 40000);
        await settle(7000);
        out.sidePanel.deepLinks[name] = {
          requestPath: path,
          url: await session.evaluate('location.href'),
          panel: await session.evaluate(rowsExpr(shellSel)),
          heading: await session.evaluate(`(() => { const el = document.querySelector('h1,h2,[class*="page-title"]'); return el ? (el.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 60) : null; })()`),
        };
        await writeFile(`${DIR}/${OUT}-${sideName}-panel-deeplink-${name}.png`, await session.tab.screenshot());
      }
    }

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

    await session.goto(`${config.origin}/objects/people`);
    await session.wait('document.readyState === "complete"', 40000);
    await session.wait('(document.body.innerText || "").includes("Bob Diaz")', 40000);
    await settle(4000);
    const rowAgain = await clickText(session, 'Bob Diaz');
    await settle(3000);
    const recordPanel = await session.evaluate(rowsExpr(shellSel));
    const menuClicked = await clickSelector(session, '[aria-label="Command Menu"]');
    if (!menuClicked) await pressKey(session, 'k', 'KeyK', 75, 4);
    await settle(1800);
    out.commandMenu.recordPageContext = {
      rowTrigger: rowAgain,
      recordPanel,
      menuTrigger: menuClicked ?? 'meta+k',
      shellAfterMenu: await session.evaluate(rowsExpr(shellSel)),
      commandPanelAfterMenu: await session.evaluate(rowsExpr(config.panel)),
    };
    await writeFile(`${DIR}/${OUT}-${sideName}-command-record-context.png`, await session.tab.screenshot());

    await mkdir(DIR, { recursive: true });
    await writeFile(`${DIR}/${OUT}-${sideName}.json`, JSON.stringify(out, null, 2));
    process.stdout.write(`[${sideName}] menu rows=${out.commandMenu.defaultRows?.rowCount ?? '-'} queries=${Object.entries(out.commandMenu.queries ?? {})
      .map(([q, m]) => `${q}:${m.rowCount ?? 'x'}`).join(' ')} | search=${Object.entries(out.recordSearch?.queries ?? {})
      .map(([q, m]) => `${q}:${m.rowCount ?? 'x'}`).join(' ')} | panel open=${out.sidePanel.opened?.panel?.rowCount ?? '-'} deep=${Object.entries(out.sidePanel.deepLinks ?? {})
      .map(([name, m]) => `${name}:${m.panel?.rowCount ?? 'x'}`).join(' ')} leftovers=${JSON.stringify(out.sidePanel.leftovers)}\n`);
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
  queryInputs: Object.fromEntries(QUERIES.map((query) => [query, {
    reference: refMenu.queries?.[query]?.inputValue ?? null,
    port: portMenu.queries?.[query]?.inputValue ?? null,
  }])),
  queryPanelText: Object.fromEntries(QUERIES.map((query) => [query, {
    reference: refMenu.queries?.[query]?.panelText ?? null,
    port: portMenu.queries?.[query]?.panelText ?? null,
  }])),
  panelButtons: {
    reference: (refMenu.defaultRows?.buttons ?? []).map((button) => button.text),
    port: (portMenu.defaultRows?.buttons ?? []).map((button) => button.text),
  },
  recordPageContext: Object.fromEntries(['reference', 'port'].map((side) => [side, {
    menuTrigger: results[side]?.commandMenu?.recordPageContext?.menuTrigger,
    recordRowsBefore: results[side]?.commandMenu?.recordPageContext?.recordPanel?.rowCount ?? null,
    shellText: results[side]?.commandMenu?.recordPageContext?.shellAfterMenu?.panelText ?? null,
    shellRows: results[side]?.commandMenu?.recordPageContext?.shellAfterMenu?.rowCount ?? null,
    commandPanelText: results[side]?.commandMenu?.recordPageContext?.commandPanelAfterMenu?.panelText ?? null,
    commandPanelRows: results[side]?.commandMenu?.recordPageContext?.commandPanelAfterMenu?.rowCount ?? null,
  }])),
  objectFilter: {
    reference: (refMenu.objectFilter?.rows?.rows ?? []).map((row) => row.text),
    port: (portMenu.objectFilter?.rows?.rows ?? []).map((row) => row.text),
    afterShowHiddenReference: (refMenu.objectFilter?.afterShowHidden?.rows?.rows ?? []).map((row) => row.text),
    afterShowHiddenPort: (portMenu.objectFilter?.afterShowHidden?.rows?.rows ?? []).map((row) => row.text),
  },
};
summary.recordSearch = {
  openVia: { reference: results.reference?.recordSearch?.openVia, port: results.port?.recordSearch?.openVia },
  panelFound: { reference: results.reference?.recordSearch?.opened?.found, port: results.port?.recordSearch?.opened?.found },
  panelBox: { reference: results.reference?.recordSearch?.opened?.panelBox, port: results.port?.recordSearch?.opened?.panelBox },
  queries: Object.fromEntries(QUERIES.map((query) => [query, {
    reference: (results.reference?.recordSearch?.queries?.[query]?.rows ?? []).map((row) => row.text).slice(0, 12),
    port: (results.port?.recordSearch?.queries?.[query]?.rows ?? []).map((row) => row.text).slice(0, 12),
    referenceInput: results.reference?.recordSearch?.queries?.[query]?.inputValue ?? null,
    portInput: results.port?.recordSearch?.queries?.[query]?.inputValue ?? null,
    referenceRowCount: results.reference?.recordSearch?.queries?.[query]?.rowCount ?? null,
    portRowCount: results.port?.recordSearch?.queries?.[query]?.rowCount ?? null,
  }])),
  objectFilter: {
    reference: {
      trigger: results.reference?.recordSearch?.objectFilter?.trigger,
      rows: (results.reference?.recordSearch?.objectFilter?.rows?.rows ?? []).map((row) => row.text).slice(0, 24),
      afterShowHiddenTrigger: results.reference?.recordSearch?.objectFilter?.afterShowHidden?.trigger,
      afterShowHiddenRows: (results.reference?.recordSearch?.objectFilter?.afterShowHidden?.rows?.rows ?? []).map((row) => row.text).slice(0, 24),
    },
    port: {
      trigger: results.port?.recordSearch?.objectFilter?.trigger,
      rows: (results.port?.recordSearch?.objectFilter?.rows?.rows ?? []).map((row) => row.text).slice(0, 24),
      afterShowHiddenTrigger: results.port?.recordSearch?.objectFilter?.afterShowHidden?.trigger,
      afterShowHiddenRows: (results.port?.recordSearch?.objectFilter?.afterShowHidden?.rows?.rows ?? []).map((row) => row.text).slice(0, 24),
    },
  },
};
summary.sidePanel = {
  baseline: {
    reference: results.reference?.sidePanel?.baseline,
    port: results.port?.sidePanel?.baseline,
  },
  openedRows: {
    reference: (results.reference?.sidePanel?.opened?.panel?.rows ?? []).map((row) => row.text),
    port: (results.port?.sidePanel?.opened?.panel?.rows ?? []).map((row) => row.text),
  },
  deepLinkRows: {
    reference: (results.reference?.sidePanel?.deepLink?.panel?.rows ?? []).map((row) => row.text),
    port: (results.port?.sidePanel?.deepLink?.panel?.rows ?? []).map((row) => row.text),
  },
  urlAfterClick: { reference: results.reference?.sidePanel?.urlAfterClick, port: results.port?.sidePanel?.urlAfterClick },
  deepLinkUrl: Object.fromEntries(['reference', 'port'].map((side) => [side, results[side]?.sidePanel?.deepLinks])),
  recordId: { reference: results.reference?.sidePanel?.recordId, port: results.port?.sidePanel?.recordId },
  afterEscape: { reference: results.reference?.sidePanel?.afterEscape?.url, port: results.port?.sidePanel?.afterEscape?.url },
  leftovers: { reference: results.reference?.sidePanel?.leftovers, port: results.port?.sidePanel?.leftovers },
};
await writeFile(`${DIR}/${OUT}-summary.json`, JSON.stringify(summary, null, 2));
process.stdout.write(`${DIR}/${OUT}-summary.json\n`);
