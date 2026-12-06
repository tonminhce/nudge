// Two-sided row-drag + focus census, written for CC-11 and CC-13.
//
// Both census rows were scored from artifacts that could not support the claim: the motion tier's saved
// `*-rows.json` truncates every class attribute at 40 characters, so the only drag name it can show is
// "react-dnd-han…", and the focus pair matched a different element per side (its `out.row` key exists only in
// the port artifact). This probe names what it reads: for each route it lists every drag/handle element with
// its FULL class string and its aria/tabindex attributes, tallies the drag class tokens, and counts the
// tabbable set. Same expression, both surfaces, so a difference is a shape difference and not a selector
// difference.
//
//   node .../probe-drag-and-focus.mjs --creds /tmp/nudge-ref-creds.json --out ref.json --port 9551
//   node .../probe-drag-and-focus.mjs --creds /tmp/nudge-parity-creds.json --out port.json --port 9552
//
// Sign-in follows capture-createdby-cell.mjs so the two lanes' instruments stay identical. No credential
// value is printed; only the email's presence is used to log in.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

const credsPath = args.creds;
const origin = args.origin ?? (credsPath ? JSON.parse(readFileSync(credsPath, 'utf8')).origin : null);
const out = args.out;
if (!origin || !out) throw new Error('--origin (or --creds with an origin) and --out are required');
mkdirSync(dirname(out), { recursive: true });

const ROUTES = (args.routes ?? '/objects/people,/settings').split(',');
const DRAG_SELECTOR = '[class*="drag"], [class*="handle"], [data-dnd-sortable-handle], [aria-roledescription]';
// The CC-11/CC-13 recount: one named selector per row, counted over the whole document, with the matched
// nodes' FULL class strings. The census rows this replaces were read out of artifacts that clipped every
// class attribute (40 characters) and sampled the drag list, which is how "5 vs 14 handles" survived a round
// in which both sides had three.
const FOCUSABLE_SELECTOR =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const SELECTOR_MAP = {
  cellDrag: '.cell-drag',
  anyDragClass: '[class*="drag"]',
  anyHandleClass: '[class*="handle"]',
  sortableHandleAttr: '[data-dnd-sortable-handle]',
  draggableAttr: '[draggable]',
  gripRoledescription: '[aria-roledescription="draggable"]',
  columnDragDropClass: '.record-table-column-drag-and-drop',
  gaterAny: '[class*="gater"]',
  gaterDragSelect: '[class*="gater-for-drag-select"]',
  gaterDragScroll: '[class*="gater-for-drag-scroll"]',
  recordHeaderCell: '.record-header-cell',
  anyHeaderCell: '[class*="header-cell"]',
  anyTableCell: '[class*="table-cell"]',
  thElement: 'th',
  roleRow: '[role="row"]',
  roleSeparator: '[role="separator"]',
  recordTitleKebab: '.record-title-kebab',
  searchControls: '[class*="global-search"], [class*="drawer-header-button"], [class*="mobile-nav-button"]',
  toastViewport: '[class*="toast-viewport"], [class*="snack-bar"], [class*="toast"]',
  focusables: FOCUSABLE_SELECTOR,
  anyTabindex: '[tabindex]',
  negativeTabindex: '[tabindex="-1"]',
  zeroTabindex: '[tabindex="0"]',
};

const SHAPE = `(() => {
  const cls = (node) => {
    const raw = node.getAttribute && node.getAttribute('class');
    return String(raw ?? '').replace(/\\s+/g, ' ').trim();
  };
  const dragNodes = [...document.querySelectorAll(${JSON.stringify(DRAG_SELECTOR)})];
  const drag = dragNodes.slice(0, 90).map((node) => ({
    tag: node.tagName.toLowerCase(),
    cls: cls(node).slice(0, 170),
    role: node.getAttribute('role'),
    tabindex: node.getAttribute('tabindex'),
    roledescription: node.getAttribute('aria-roledescription'),
    pressed: node.getAttribute('aria-pressed'),
    grabbed: node.getAttribute('aria-grabbed'),
    disabled: node.getAttribute('aria-disabled'),
    testid: node.getAttribute('data-testid'),
    sortable: node.getAttribute('data-dnd-sortable-handle'),
    children: node.children.length,
    depth: (() => {
      let hops = 0;
      let cursor = node.parentElement;
      while (cursor && hops < 24) { cursor = cursor.parentElement; hops += 1; }
      return hops;
    })(),
  }));
  const byToken = {};
  for (const entry of drag) {
    for (const token of entry.cls.split(' ')) {
      if (/drag|handle|grip/i.test(token)) byToken[token] = (byToken[token] ?? 0) + 1;
    }
    if (entry.roledescription) byToken['aria-roledescription=' + entry.roledescription] = (byToken['aria-roledescription=' + entry.roledescription] ?? 0) + 1;
  }
  const focusables = [...document.querySelectorAll(
    'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
  )];
  const explicitTabindex = [...document.querySelectorAll('[tabindex]')].slice(0, 60).map((node) => ({
    tag: node.tagName.toLowerCase(),
    cls: cls(node).slice(0, 90),
    tabindex: node.getAttribute('tabindex'),
    role: node.getAttribute('role'),
  }));
  const tokenTally = {};
  // Tallied over EVERY [tabindex] node, not the 60-node sample below: the sample exists to name nodes, and a
  // tally built from it silently stops at 60 — the port has 61 negative tabindex nodes, so a sampled tally
  // would have under-counted the exact number the CC-13 row turns on.
  const allTabindex = [...document.querySelectorAll('[tabindex]')];
  for (const node of allTabindex) {
    const key = node.tagName.toLowerCase() + '[tabindex=' + (node.getAttribute('tabindex') ?? '') + ']'
      + (node.getAttribute('role') ? '[role=' + node.getAttribute('role') + ']' : '');
    tokenTally[key] = (tokenTally[key] ?? 0) + 1;
  }
  // CC-13 asks whether the port's eagerly-mounted menu nodes are reachable, and a raw count cannot answer
  // that: querySelectorAll matches a node inside a [hidden] or [inert] subtree, so "more tab stops" and
  // "more dead DOM" produce the same number. The same filter runs on both surfaces, so anything that
  // survives it is behaviour rather than an artifact of the selector.
  const unreach = (node) => {
    const gate = node.closest('[hidden],[inert]');
    if (gate) {
      return gate.tagName.toLowerCase()
        + (gate.getAttribute('role') ? '[role=' + gate.getAttribute('role') + ']' : '')
        + (gate.hasAttribute('hidden') ? '[hidden]' : '')
        + (gate.hasAttribute('inert') ? '[inert]' : '');
    }
    if (typeof node.checkVisibility === 'function'
      && !node.checkVisibility({ opacityProperty: false, visibilityProperty: true, contentVisibilityAuto: true })) {
      return 'css-invisible';
    }
    return null;
  };
  const reachableTally = {};
  const unreachableTally = {};
  const gateTally = {};
  let negReachable = 0;
  for (const node of allTabindex) {
    const key = node.tagName.toLowerCase() + '[tabindex=' + (node.getAttribute('tabindex') ?? '') + ']'
      + (node.getAttribute('role') ? '[role=' + node.getAttribute('role') + ']' : '');
    const blocked = unreach(node);
    if (blocked) {
      unreachableTally[key] = (unreachableTally[key] ?? 0) + 1;
      gateTally[blocked] = (gateTally[blocked] ?? 0) + 1;
    } else {
      reachableTally[key] = (reachableTally[key] ?? 0) + 1;
      if (node.getAttribute('tabindex') === '-1') negReachable += 1;
    }
  }
  const focusablesReachable = focusables.filter((node) => !unreach(node));
  // gateTally above only walks nodes carrying an explicit tabindex, so it cannot account for the
  // blocked native tabbables. This walks every focusable, which is what the counted split between
  // ancestor hidden/inert versus css-invisible actually requires.
  const focusGateTally = {};
  const focusBlockedSample = [];
  for (const node of focusables) {
    const blocked = unreach(node);
    if (!blocked) continue;
    focusGateTally[blocked] = (focusGateTally[blocked] ?? 0) + 1;
    if (focusBlockedSample.length < 14) {
      focusBlockedSample.push({
        tag: node.tagName.toLowerCase(),
        role: node.getAttribute('role'),
        cls: cls(node).slice(0, 60),
        gate: blocked,
      });
    }
  }
  const menuNodes = [...document.querySelectorAll(
    '[role="menu"], [role="menuitem"], [role="menuitemradio"], [role="listbox"], [role="option"]',
  )];
  const menuReachable = menuNodes.filter((node) => !unreach(node));
  const searchButtons = [...document.querySelectorAll('button, [role="button"]')]
    .filter((node) => /search|command/i.test(node.getAttribute('aria-label') ?? '')
      || /search|command/i.test(cls(node)))
    .slice(0, 8)
    .map((node) => ({
      tag: node.tagName.toLowerCase(),
      aria: node.getAttribute('aria-label'),
      cls: cls(node).slice(0, 90),
      tabindex: node.getAttribute('tabindex'),
      cursor: getComputedStyle(node).cursor,
    }));
  const motionNodes = [...document.querySelectorAll(
    '.record-header-cell, [class*="header-cell"], th, [class*="column-title"]',
  )].slice(0, 8).map((node) => {
    const style = getComputedStyle(node);
    return {
      tag: node.tagName.toLowerCase(),
      cls: cls(node).slice(0, 120),
      sortable: node.getAttribute('data-dnd-sortable-handle'),
      transition: style.transition,
      transitionDuration: style.transitionDuration,
      transitionProperty: style.transitionProperty,
      cursor: style.cursor,
    };
  });
  const gaterNode = document.querySelector('[class*="gater-for-drag-select"], [class*="gater-for-drag-scroll"]');
  const toastNode = document.querySelector('.t-toast-viewport, [class*="toast-viewport"]');
  const toastStyle = toastNode
    ? (({ zIndex, position, bottom, right, top, pointerEvents }) =>
        ({ zIndex, position, bottom, right, top, pointerEvents }))(getComputedStyle(toastNode))
    : null;
  const gaterStyle = gaterNode
    ? (({ userSelect, cursor, position, overflow, touchAction, pointerEvents }) =>
        ({ userSelect, cursor, position, overflow, touchAction, pointerEvents }))(getComputedStyle(gaterNode))
    : null;
  const rowTestids = [...document.querySelectorAll('[data-testid]')]
    .map((node) => node.getAttribute('data-testid'))
    .filter((id) => /^row-id-/.test(id ?? ''));
  const selectorCounts = {};
  const selectorClasses = {};
  for (const [label, selector] of Object.entries(${JSON.stringify(SELECTOR_MAP)})) {
    const found = [...document.querySelectorAll(selector)];
    selectorCounts[label] = found.length;
    selectorClasses[label] = found.slice(0, 14).map((node) => String(node.getAttribute('class') ?? ''));
  }
  const attrDump = (node) => [...node.attributes]
    .map((attr) => attr.name + '="' + attr.value + '"')
    .join(' ');
  const gaterDump = [...document.querySelectorAll('[class*="gater"]')].slice(0, 4).map((node) => {
    const style = getComputedStyle(node);
    return {
      tag: node.tagName.toLowerCase(),
      attrs: attrDump(node),
      parentTag: node.parentElement ? node.parentElement.tagName.toLowerCase() : null,
      parentCls: String((node.parentElement && node.parentElement.getAttribute('class')) ?? ''),
      children: node.children.length,
      userSelect: style.userSelect,
      cursor: style.cursor,
      position: style.position,
      overflow: style.overflow,
      touchAction: style.touchAction,
      pointerEvents: style.pointerEvents,
      zIndex: style.zIndex,
    };
  });
  const toastDump = [...document.querySelectorAll('[class*="toast"], [class*="snack-bar"]')].slice(0, 4).map((node) => {
    const style = getComputedStyle(node);
    return {
      tag: node.tagName.toLowerCase(),
      cls: String(node.getAttribute('class') ?? ''),
      zIndex: style.zIndex,
      position: style.position,
      parentChain: (() => {
        const chain = [];
        let cursor = node;
        while (cursor && chain.length < 6) {
          chain.push(cursor.tagName.toLowerCase() + '.' + String((cursor.getAttribute && cursor.getAttribute('class')) ?? '').split(' ')[0]);
          cursor = cursor.parentElement;
        }
        return chain.join(' < ');
      })(),
    };
  });
  // CC-11/CC-13 additions. Two questions the earlier artifact could not answer:
  //   (a) CC-11 counted "cell-drag" as a CLASS token, and the reference's affordance rides on the
  //       "draggable" attribute. An attribute count and the IDL property are different facts - a node can
  //       carry draggable="false" (present, not draggable) or be made draggable imperatively. Both are named
  //       per node here so a divergence can be attributed to one of them.
  //   (b) CC-13: "52 vs 32 reachable tab stops" is not comparable until the nodes are placed in regions and
  //       divided by the grid shape each page rendered (columns, rows, cells), which differ between surfaces.
  const REGION_RULES = [
    ['toast', '[class*="toast"], [class*="snack"]'],
    ['dialog', '[role="dialog"], [class*="modal"], [class*="overlay"], [class*="drawer-panel"]'],
    ['menu', '[role="menu"], [role="menuitem"], [role="menuitemradio"], [role="listbox"], [role="option"], [class*="menu-content"], [class*="dropdown"]'],
    ['search', '[class*="global-search"], [class*="search-result"], [class*="command-menu"]'],
    ['table-header', 'thead, [role="rowheader"], [class*="header-table"], [class*="table-header"], [class*="header-cell"], th'],
    ['table-footer', 'tfoot, [class*="index-footer"], [class*="pagination"]'],
    ['table-body', 'tbody, tr, [class*="table-body"], [class*="record-table"], [class*="table-cell"], [role="row"]'],
    ['settings-content', '[class*="settings-content"], [class*="settings-page"], [class*="settings-container"], [class*="settings"]'],
    // The reference's nav entries are "navigation-drawer-item" on an anchor inside a styled div, not a nav
    // element, so a nav/aside-only rule put 13 identical nodes in document-other on one side and nav-rail on
    // the other - that reads as a divergence and is only a classifier gap.
    ['nav-rail', 'nav, aside, [class*="sidebar"], [class*="side-bar"], [class*="nav-drawer"], [class*="menu-drawer"], [class*="navigation-drawer"], [class*="drawer-item"]'],
    ['page-header', 'header, [class*="page-header"], [class*="index-layout__header"], [class*="header-"]'],
  ];
  const regionOf = (node) => {
    for (const rule of REGION_RULES) {
      if (node.closest(rule[1])) return rule[0];
    }
    return node.closest('main') ? 'main-other' : 'document-other';
  };
  const DRAG_PROP_SELECTOR = '[draggable], [cell-drag], [class*="cell-drag"], [aria-roledescription], [data-dnd-sortable-handle]';
  const dragPropNodes = [...document.querySelectorAll(DRAG_PROP_SELECTOR)];
  const dragProps = dragPropNodes.slice(0, 70).map((node) => {
    const style = getComputedStyle(node);
    return {
      tag: node.tagName.toLowerCase(),
      cls: cls(node).slice(0, 140),
      region: regionOf(node),
      draggableProp: String(node.draggable),
      draggableAttr: node.getAttribute('draggable'),
      hasDraggableAttr: node.hasAttribute('draggable'),
      cellDragAttr: node.getAttribute('cell-drag'),
      hasCellDragAttr: node.hasAttribute('cell-drag'),
      role: node.getAttribute('role'),
      roledescription: node.getAttribute('aria-roledescription'),
      tabindex: node.getAttribute('tabindex'),
      reachable: unreach(node) ? 0 : 1,
      cursor: style.cursor,
      userSelect: style.userSelect,
      attrNames: [...node.attributes].map((attr) => attr.name).sort().join(','),
    };
  });
  const dragPropsTally = {
    propTrue: dragPropNodes.filter((node) => node.draggable === true).length,
    attrTrue: dragPropNodes.filter((node) => node.getAttribute('draggable') === 'true').length,
    attrPresent: dragPropNodes.filter((node) => node.hasAttribute('draggable')).length,
    propTrueNoAttr: dragPropNodes.filter((node) => node.draggable === true && !node.hasAttribute('draggable')).length,
    cellDragAttrNodes: document.querySelectorAll('[cell-drag]').length,
    cellDragClassNodes: document.querySelectorAll('[class~="cell-drag"]').length,
    roleButtons: document.querySelectorAll('[role="button"]').length,
    roleButtonsDraggable: [...document.querySelectorAll('[role="button"]')].filter((node) => node.draggable === true).length,
    roleButtonsTabbable: [...document.querySelectorAll('[role="button"]')].filter((node) => !unreach(node) && node.tabIndex >= 0).length,
    dndHandles: document.querySelectorAll('[data-dnd-sortable-handle]').length,
    dndHandlesDraggable: [...document.querySelectorAll('[data-dnd-sortable-handle]')].filter((node) => node.draggable === true).length,
  };
  const shape = {
    headerCells: document.querySelectorAll('[class*="header-cell"], th, [role="columnheader"]').length,
    rows: document.querySelectorAll('[class*="table-row"], [role="row"], tr').length,
    cells: document.querySelectorAll('[class*="table-cell"], td').length,
    // The reference's row element carries a hashed class, so shape.rows is a port-only reading. These two
    // anchors are the row count on each side: one name chip per record row on the reference, one row-reorder
    // grip per row on the port.
    nameAnchors: document.querySelectorAll('a[class*="_chip"], a[class*="name-"], [data-testid*="name-cell"] a').length,
    rowGrips: document.querySelectorAll('[class*="row-grip"]').length,
    columnTitles: [...document.querySelectorAll('[class*="column-title"], [class*="header-cell"], th, [role="columnheader"]')]
      .map((node) => (node.textContent ?? '').trim().slice(0, 24))
      .filter(Boolean)
      .slice(0, 24),
  };
  const regionFocus = {};
  const regionFocusReachable = {};
  const regionTabindex = {};
  const regionTabindexReachable = {};
  const regionDrag = {};
  const bump = (bag, key) => { bag[key] = (bag[key] ?? 0) + 1; };
  for (const node of focusables) {
    const region = regionOf(node);
    bump(regionFocus, region);
    if (!unreach(node)) bump(regionFocusReachable, region);
  }
  for (const node of allTabindex) {
    const region = regionOf(node);
    bump(regionTabindex, region);
    if (!unreach(node)) bump(regionTabindexReachable, region);
  }
  for (const node of dragPropNodes) bump(regionDrag, regionOf(node));
  // A region table alone cannot be audited: "document-other 13" says nothing about whether those 13 nodes
  // are the other side's nav-rail 13. Seven named nodes per region travel with the counts.
  const regionSample = {};
  for (const node of focusables) {
    const region = regionOf(node);
    const bag = regionSample[region] ?? (regionSample[region] = []);
    if (bag.length < 7) {
      bag.push(node.tagName.toLowerCase() + '|' + cls(node).slice(0, 44) + '|'
        + (node.getAttribute('role') ?? '') + '|ti=' + (node.getAttribute('tabindex') ?? '')
        + (unreach(node) ? '|blocked' : '|reach'));
    }
  }
  const rootStyle = getComputedStyle(document.documentElement);
  const cssTokens = {
    lastLayerZ: rootStyle.getPropertyValue('--t-last-layer-z-index').trim() || null,
    maxZ: rootStyle.getPropertyValue('--t-max-z-index').trim() || null,
    styleElements: [...document.querySelectorAll('style')].reduce((sum, node) => sum + (node.textContent || '').length, 0),
    lastLayerInStyleTags: [...document.querySelectorAll('style')]
      .map((node) => (node.textContent || '').match(/--t-last-layer-z-index:\\s*[^;}]+/g) || [])
      .flat()
      .slice(0, 4),
    toastZFromStyleTags: [...document.querySelectorAll('style')]
      .map((node) => (node.textContent || '').match(/[^{}]*(?:toast|snack)[^{}]*\\{[^}]*z-index:[^}]*\\}/gi) || [])
      .flat()
      .slice(0, 4),
  };
  return JSON.stringify({
    cssTokens,
    path: location.pathname + location.search,
    counts: {
      dragSelectorHits: dragNodes.length,
      grips: document.querySelectorAll('[aria-roledescription="draggable"]').length,
      rowTestids: rowTestids.length,
      recordTableRowClass: document.querySelectorAll('.record-table-row').length,
      roleRows: document.querySelectorAll('[role=row]').length,
      tableCells: document.querySelectorAll('[class*="table-cell"]').length,
      focusables: focusables.length,
      focusablesReachable: focusablesReachable.length,
      explicitTabindex: document.querySelectorAll('[tabindex]').length,
      negativeTabindex: document.querySelectorAll('[tabindex="-1"]').length,
      negativeTabindexReachable: negReachable,
      menuNodes: menuNodes.length,
      menuNodesReachable: menuReachable.length,
      menuInert: document.querySelectorAll('[role="menu"][inert]').length,
      dialogInert: document.querySelectorAll('[role="dialog"][inert]').length,
    },
    dragTokens: byToken,
    tabindexTally: tokenTally,
    reachableTabindexTally: reachableTally,
    unreachableTabindexTally: unreachableTally,
    gateTally: gateTally,
    focusGateTally: focusGateTally,
    focusBlockedCount: focusables.length - focusablesReachable.length,
    focusBlockedSample: focusBlockedSample,
    searchButtons,
    motion: motionNodes,
    toast: toastNode
      ? { tag: toastNode.tagName.toLowerCase(), cls: cls(toastNode).slice(0, 120), children: toastNode.children.length, style: toastStyle }
      : null,
    gater: gaterNode
      ? { cls: cls(gaterNode).slice(0, 160), tag: gaterNode.tagName.toLowerCase(), children: gaterNode.children.length, style: gaterStyle }
      : null,
    selectorCounts,
    selectorClasses,
    gaterDump,
    toastDump,
    dragPropsTally,
    shape,
    regionFocus,
    regionFocusReachable,
    regionTabindex,
    regionTabindexReachable,
    regionDrag,
    regionSample,
    dragProps,
    firstDrag: drag.slice(0, 6),
    dragSample: drag.slice(0, 40),
    focusSample: focusables.slice(0, 40).map((node) => node.tagName.toLowerCase() + '|' + cls(node).slice(0, 60) + '|' + (node.getAttribute('tabindex') ?? '')),
  });
})();`;

// SHAPE is built inside a template literal, so a single backslash in an injected regex arrives here already
// stripped and a `??` next to `&&` is a parse error. Both of those cost a whole two-sided round (the surfaces
// looked empty rather than broken), so the emitted expression is parsed before any browser is opened.
try {
  new Function('return ' + SHAPE);
  console.log('SHAPE_PARSE=ok');
} catch (err) {
  console.log(`SHAPE_PARSE=FAIL ${err.message}`);
  process.exit(2);
}

const session = await openSession({ port: Number(args.port ?? 9551), width: 1440, height: 900 });const wait = (cond, ms = 30000) => session.wait(cond, ms);

if (args.token) {
  const seeded = JSON.parse(readFileSync(args.token, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await session.settle(1500);
  await session.evaluate(`(() => {
    localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)});
    localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
    localStorage.setItem('nudge.theme', 'light');
    return true;
  })();`);
} else {
  const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await wait('Boolean(document.querySelector("input"))');
  await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('Boolean(document.querySelector("input[type=\\"password\\"]"))');
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('!location.pathname.startsWith("/welcome")');
}

const surfaces = {};
for (const route of ROUTES) {
  await session.goto(`${origin}${route}`);
  // The old predicate matched "[class*=settings]" on every route, so a record index counted as ready while
  // its body was still empty - which is how a 39-cell port grid was captured as a 0-cell one. A record
  // route now waits for the grid itself, or for the empty state, and gets a longer settle.
  const readyExpr = route.startsWith('/objects')
    ? 'Boolean(document.querySelector(\'[class*="table-cell"]\') || document.querySelector(\'[class*="empty-state"], [class*="no-records"], [class*="index-empty"]\'))'
    : 'Boolean(document.querySelector(\'[class*="table-cell"], .settings-content, [class*="settings"]\'))';
  const ready = await wait(readyExpr, 30000).catch(() => false);
  await session.settle(route.startsWith('/objects') ? 3200 : 1800);
  surfaces[route.replace(/^\//, '').replace(/\//g, '-')] = {
    ready,
    ...JSON.parse(await session.evaluate(SHAPE)),
  };
  const seen = surfaces[route.replace(/^\//, '').replace(/\//g, '-')];
  console.log(
    `${route.padEnd(18)} ready=${ready} path=${seen.path} dragHits=${seen.counts.dragSelectorHits} grips=${seen.counts.grips} ` +
      `rows(testid/class/role)=${seen.counts.rowTestids}/${seen.counts.recordTableRowClass}/${seen.counts.roleRows} ` +
      `focusables=${seen.counts.focusables} tabindex=${seen.counts.explicitTabindex} neg=${seen.counts.negativeTabindex}`,
  );
  console.log(`  dragTokens=${JSON.stringify(seen.dragTokens)}`);
  console.log(`  tabindexTally=${JSON.stringify(seen.tabindexTally)}`);
  console.log(`  selectorCounts=${JSON.stringify(seen.selectorCounts)}`);
  console.log(`  cellDragClasses=${JSON.stringify(seen.selectorClasses.cellDrag)}`);
  console.log(`  gaterDump=${JSON.stringify(seen.gaterDump)}`);
  console.log(`  toastDump=${JSON.stringify(seen.toastDump)}`);
  console.log(`  cssTokens=${JSON.stringify(seen.cssTokens)}`);
  console.log(`  dragPropsTally=${JSON.stringify(seen.dragPropsTally)}`);
  console.log(`  shape=${JSON.stringify(seen.shape)}`);
  console.log(`  regionFocus=${JSON.stringify(seen.regionFocus)}`);
  console.log(`  regionFocusReachable=${JSON.stringify(seen.regionFocusReachable)}`);
  console.log(`  regionTabindexReachable=${JSON.stringify(seen.regionTabindexReachable)}`);
  console.log(`  regionDrag=${JSON.stringify(seen.regionDrag)}`);
  console.log(`  regionSample=${JSON.stringify(seen.regionSample)}`);
  console.log(`  menuInert=${seen.counts.menuInert} dialogInert=${seen.counts.dialogInert}`);
}

writeFileSync(
  out,
  JSON.stringify({ origin, capturedAt: new Date().toISOString(), selector: DRAG_SELECTOR, surfaces }, null, 2),
);
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
await session.close();
process.exit(0);
