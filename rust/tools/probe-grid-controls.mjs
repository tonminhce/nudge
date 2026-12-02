import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.GRID_TARGET ?? 'reference';
const ORIGIN = process.env.GRID_ORIGIN;
const CREDS = process.env.GRID_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.GRID_TOKEN_FILE;
const ROUTE = process.env.GRID_ROUTE ?? '/objects/people';
const OUT = process.env.GRID_OUT;

if (!ORIGIN || !OUT) throw new Error('GRID_ORIGIN and GRID_OUT are required');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, label, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      if (await predicate()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('Timed out waiting for ' + label);
};

const session = await openSession({ port: 9620 + (process.pid % 60), width: 1440, height: 900 });

const centerOf = async (expr) => await session.evaluate(`(() => {
  const el = ${expr};
  if (!el) return null;
  const r = el.getBoundingClientRect();
  if (r.width === 0 && r.height === 0) return null;
  return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
})()`);

const clickExpr = async (expr) => {
  const pt = await centerOf(expr);
  if (!pt) return false;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  await delay(120);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', buttons: 0, clickCount: 1 });
  return true;
};

const hoverExpr = async (expr) => {
  const pt = await centerOf(expr);
  if (!pt) return false;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  return true;
};

const openPopupCount = () => session.evaluate(`(() => {
  const cands = [...document.querySelectorAll('[role="dialog"],[role="menu"],[role="listbox"],.t-menu-root,.t-popover-content,.t-dialog-popup')];
  return cands.filter((e) => { const r = e.getBoundingClientRect(); return r.height > 40 && r.width > 40; }).length;
})()`);

const dismiss = async () => {
  for (let i = 0; i < 3; i += 1) {
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await delay(250);
    if (!(await openPopupCount())) return;
  }
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: 1420, y: 880, button: 'left', clickCount: 1, buttons: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 1420, y: 880, button: 'left', clickCount: 1, buttons: 0 });
  await delay(450);
};

const POPUP_EXPR = `(() => {
  const cands = [...document.querySelectorAll('[role="dialog"],[role="menu"],[role="listbox"],.t-menu-root,.t-popover-content,.t-dialog-popup,.record-sort-bar,.record-filter-bar')];
  const vis = cands.filter((e) => { const r = e.getBoundingClientRect(); return r.height > 40 && r.width > 40; });
  return vis[vis.length - 1] ?? null;
})()`;

const SORT_POPUP_EXPR = `(() => {
  const isSort = (e) => {
    const t = (e.innerText ?? '');
    return /Ascending|Descending|Visible fields/.test(t) && /\\bSort\\b/.test(t.slice(0, 60));
  };
  const cands = [...document.querySelectorAll('[role="dialog"],[role="menu"],.t-popover-content,.record-sort-bar')]
    .filter((e) => { const r = e.getBoundingClientRect(); return r.height > 40 && r.width > 40 && isSort(e); });
  const leaf = cands.filter((e) => !cands.some((o) => o !== e && e.contains(o)));
  return leaf[0] ?? null;
})()`;

const SORT_TRIGGER = `(() => {
  const scope = document.querySelector('.record-index-toolbar-actions') ?? document;
  return [...scope.querySelectorAll('button')].filter((b) => (b.innerText ?? '').trim() === 'Sort' && b.getBoundingClientRect().width > 0)[0] ?? null;
})()`;

const probe = (rootExpr) => session.evaluate(`(() => {
  const STYLE = ['display','position','top','left','zIndex','width','minWidth','height','minHeight','maxHeight',
    'gap','padding','margin','fontSize','fontWeight','lineHeight','fontFamily','letterSpacing','textTransform',
    'textAlign','whiteSpace','color','backgroundColor','borderBottomWidth','borderBottomColor','borderTopWidth',
    'borderLeftWidth','borderLeftColor','borderRightWidth','borderRightColor','borderRadius','boxShadow','opacity',
    'overflow','overflowY','cursor','boxSizing','transitionProperty','transitionDuration','transitionTimingFunction',
    'transform','backdropFilter','alignItems','justifyContent','flexDirection'];
  const px = (n) => Math.round(n * 100) / 100;
  const rectOf = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const styleOf = (el) => { const s = getComputedStyle(el); const out = {}; for (const k of STYLE) out[k] = s[k]; return out; };
  const describe = (el, depth) => ({
    tag: el.tagName,
    cls: (el.className && typeof el.className === 'string') ? el.className : null,
    role: el.getAttribute('role'),
    own: [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join('').slice(0, 80),
    text: (el.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, 200),
    aria: Object.fromEntries([...el.attributes].filter((a) => a.name.startsWith('aria') || a.name.startsWith('data-')).map((a) => [a.name, a.value])),
    rect: rectOf(el),
    style: styleOf(el),
    children: depth > 0 ? [...el.children].map((c) => describe(c, depth - 1)) : undefined,
  });
  const root = ${rootExpr};
  if (!root) return null;
  return describe(root, 4);
})()`);

const popupCount = () => session.evaluate(`(() => {
  const cands = [...document.querySelectorAll('[role="dialog"],[role="menu"],[role="listbox"],.t-menu-root,.t-popover-content,.t-dialog-popup')];
  return cands.filter((e) => { const r = e.getBoundingClientRect(); return r.height > 40 && r.width > 40; }).map((e) => (e.getAttribute('role') ?? e.className) + ':' + Math.round(e.getBoundingClientRect().height));
})()`);

const itemsOf = (expr = POPUP_EXPR) => session.evaluate(`(() => {
  const root = ${expr};
  if (!root) return [];
  const px = (n) => Math.round(n * 100) / 100;
  return [...root.querySelectorAll('[role="menuitem"],[role="option"],button')].filter((e) => e.getBoundingClientRect().height > 0).map((el) => {
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    const icon = el.querySelector('svg');
    const ir = icon ? icon.getBoundingClientRect() : null;
    return { tag: el.tagName, cls: typeof el.className === 'string' ? el.className : null, role: el.getAttribute('role'),
      text: (el.innerText ?? '').trim(), icon: Boolean(icon),
      iconBox: ir ? { w: px(ir.width), h: px(ir.height) } : null,
      testId: el.getAttribute('data-testid'), attrs: Object.fromEntries([...el.attributes].filter((a) => a.name.startsWith('data-') || a.name.startsWith('aria-')).map((a) => [a.name, a.value])),
      rect: { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) },
      style: (({ fontSize, fontWeight, color, backgroundColor, borderRadius, padding, gap, height }) => ({ fontSize, fontWeight, color, backgroundColor, borderRadius, padding, gap, height }))(s) };
  });
})()`);

const headingsOf = (expr = POPUP_EXPR) => session.evaluate(`(() => {
  const root = ${expr};
  if (!root) return [];
  const px = (n) => Math.round(n * 100) / 100;
  return [...root.querySelectorAll('*')].filter((e) => {
    const t = (e.innerText ?? '').trim();
    return /^(Visible fields|Hidden fields|Sort|Filter|Search fields|Add columns?|Close)$/.test(t) && e.children.length <= 1;
  }).slice(0, 12).map((e) => { const r = e.getBoundingClientRect(); return { tag: e.tagName, cls: typeof e.className === 'string' ? e.className : null,
    text: (e.innerText ?? '').trim(), rect: { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) },
    style: (({ fontSize, fontWeight, color, textTransform, padding, letterSpacing, height }) => ({ fontSize, fontWeight, color, textTransform, padding, letterSpacing, height }))(getComputedStyle(e)) }; });
})()`);

const result = { target: TARGET, origin: ORIGIN, route: ROUTE, capturedAt: new Date().toISOString(), surfaces: {} };
const SURFACE_SEL = {
  headerRow: TARGET === 'nudge' ? 'document.querySelector(".record-table-head")' : '(document.querySelector(".header-cell.record-table-column-drag-and-drop") || { parentElement: null }).parentElement',
  fieldHeaderCell: TARGET === 'nudge' ? 'document.querySelectorAll(".record-header-cell")[1]' : 'document.querySelector(".record-table-column-field-1")',
  addFieldCell: TARGET === 'nudge' ? 'document.querySelector(".header-cell.record-table-column-add-column-button")' : 'document.querySelector(".record-table-column-add-column-button")',
  lastEmptyCell: 'document.querySelector(".record-table-column-last-empty-column")',
};

try {
  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 'port shell mount', 180000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? ORIGIN,
      'nudge.theme': 'light',
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 'welcome load');
    await delay(4000);
    const gate = '([...document.querySelectorAll("button, a, div, span, p")].filter((el) => /^continue$/i.test((el.textContent ?? "").trim())).sort((a, b) => a.children.length - b.children.length)[0])';
    if (await clickExpr(gate)) await delay(2500);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 'login form');
    await clickExpr('([...document.querySelectorAll("input")].find((i) => /email/i.test(i.placeholder ?? "")) || document.querySelector("input"))');
    await session.insertText(creds.email);
    await delay(800);
    const submit = '([...document.querySelectorAll("button")].find((b) => /sign in|continue/i.test(b.textContent ?? "")))';
    await clickExpr(submit);
    await delay(2500);
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
      await clickExpr(submit);
      await delay(2500);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field');
    await clickExpr('document.querySelector("input[type=password]")');
    await session.insertText(creds.password);
    await delay(800);
    await clickExpr(submit);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app', 120000);
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  const readySel = TARGET === 'nudge' ? '.record-table-row .record-table-cell' : '.record-table-column-field-0';
  await wait(async () => await session.evaluate(`Boolean(document.querySelector(${JSON.stringify(readySel)}))`), 'grid cells', 120000);
  await session.settle(3000);

  for (const [name, expr] of Object.entries(SURFACE_SEL)) {
    result.surfaces[name] = await probe(expr);
  }
  result.surfaces.headerTriggerAttrs = await session.evaluate(`(() => {
    const cell = ${SURFACE_SEL.fieldHeaderCell};
    if (!cell) return null;
    return [...cell.querySelectorAll('*')].concat([cell]).filter((e) => e.hasAttribute('aria-haspopup') || e.getAttribute('role') === 'separator').map((e) => { const r = e.getBoundingClientRect(); return { tag: e.tagName, cls: typeof e.className === 'string' ? e.className : null, role: e.getAttribute('role'),
      attrs: Object.fromEntries([...e.attributes].filter((a) => a.name.startsWith('aria') || a.name.startsWith('data-')).map((a) => [a.name, a.value])),
      rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) } }; });
  })()`);

  await hoverExpr(SURFACE_SEL.fieldHeaderCell);
  await delay(700);
  result.surfaces.fieldHeaderCellHovered = await probe(SURFACE_SEL.fieldHeaderCell);
  result.surfaces.hoverPopups = await popupCount();

  await clickExpr(SURFACE_SEL.fieldHeaderCell);
  await delay(1000);
  result.surfaces.columnHeaderMenu = await probe(POPUP_EXPR);
  result.surfaces.columnHeaderMenuItems = await itemsOf();
  result.surfaces.columnHeaderMenuHeadings = await headingsOf();
  result.surfaces.columnHeaderMenuHtml = await session.evaluate(`(() => { const r = ${POPUP_EXPR}; return r ? r.outerHTML.slice(0, 5000) : null; })()`);
  await dismiss();
  result.surfaces.afterColumnMenuDismiss = await popupCount();

  await clickExpr('document.querySelector(\'[aria-label="Add column"]\')');
  await delay(1200);
  result.surfaces.addColumnPopupsRaw = await session.evaluate(`(() => {
    const cands = [...document.querySelectorAll('[role="dialog"],[role="menu"],[role="listbox"],body > div > div')];
    return cands.slice(0, 40).filter((e) => e.matches('[role="dialog"],[role="menu"],[role="listbox"]')).map((e) => { const r = e.getBoundingClientRect(); return { role: e.getAttribute('role'), cls: typeof e.className === 'string' ? e.className : null, visible: r.width > 0 && r.height > 0, rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }, text: (e.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, 120) }; });
  })()`);
  result.surfaces.addColumnTrigger = await session.evaluate(`(() => {
    const t = document.querySelector('[aria-label="Add column"]');
    if (!t) return null;
    const r = t.getBoundingClientRect();
    const s = getComputedStyle(t);
    const icon = t.querySelector('svg');
    const ir = icon ? icon.getBoundingClientRect() : null;
    return { tag: t.tagName, role: t.getAttribute('role'), attrs: Object.fromEntries([...t.attributes].map((a) => [a.name, a.value])),
      rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      style: (({ display, alignItems, justifyContent, cursor, color, backgroundColor, position, zIndex, width, height }) => ({ display, alignItems, justifyContent, cursor, color, backgroundColor, position, zIndex, width, height }))(s),
      iconBox: ir ? { w: Math.round(ir.width), h: Math.round(ir.height) } : null,
      iconClass: icon ? icon.getAttribute('class') : null,
      html: t.outerHTML.slice(0, 1200) };
  })()`);
  await session.evaluate(`(() => {
    const open = [...document.querySelectorAll('[role="dialog"],[role="menu"]')].some((e) => { const r = e.getBoundingClientRect(); return r.width > 40 && r.height > 40; });
    if (open) return 'already-open';
    const t = document.querySelector('[aria-label="Add column"]');
    if (!t) return 'no-trigger';
    t.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true }));
    t.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, cancelable: true }));
    t.click();
    return 'clicked';
  })()`);
  await delay(1200);
  result.surfaces.addColumnPopup = await probe(POPUP_EXPR);
  result.surfaces.addColumnPopupItems = await itemsOf();
  result.surfaces.addColumnPopupHeadings = await headingsOf();
  result.surfaces.addColumnPopupHtml = await session.evaluate(`(() => { const r = ${POPUP_EXPR}; return r ? r.outerHTML.slice(0, 6000) : null; })()`);
  result.surfaces.addColumnSearchInput = await session.evaluate(`(() => {
    const root = ${POPUP_EXPR};
    const input = root && root.querySelector('input');
    if (!input) return null;
    const r = input.getBoundingClientRect();
    return { placeholder: input.placeholder, aria: Object.fromEntries([...input.attributes].filter((a) => a.name.startsWith('aria')).map((a) => [a.name, a.value])),
      rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      style: (({ fontSize, fontWeight, color, border, backgroundColor, padding, height }) => ({ fontSize, fontWeight, color, border, backgroundColor, padding, height }))(getComputedStyle(input)) };
  })()`);
  await dismiss();
  result.surfaces.afterAddColumnDismiss = await popupCount();

  for (let attempt = 0; attempt < 3; attempt += 1) {
    await clickExpr(SORT_TRIGGER);
    await delay(900);
    if (await session.evaluate(`Boolean(${SORT_POPUP_EXPR})`)) break;
  }
  result.surfaces.sortPopup = await probe(SORT_POPUP_EXPR);
  result.surfaces.sortPopupItems = await itemsOf(SORT_POPUP_EXPR);
  result.surfaces.sortPopupHeadings = await headingsOf(SORT_POPUP_EXPR);
  result.surfaces.sortPopupHtml = await session.evaluate(`(() => { const r = ${SORT_POPUP_EXPR}; return r ? r.outerHTML.slice(0, 7000) : null; })()`);
  result.surfaces.sortTrigger = await session.evaluate(`(() => {
    const t = ${SORT_TRIGGER};
    if (!t) return null;
    const r = t.getBoundingClientRect();
    return { tag: t.tagName, cls: typeof t.className === 'string' ? t.className : null, attrs: Object.fromEntries([...t.attributes].filter((a) => a.name.startsWith('aria') || a.name.startsWith('data-')).map((a) => [a.name, a.value])),
      rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      style: (({ fontSize, fontWeight, color, backgroundColor, border, borderRadius, padding, transitionProperty, transitionDuration }) => ({ fontSize, fontWeight, color, backgroundColor, border, borderRadius, padding, transitionProperty, transitionDuration }))(getComputedStyle(t)) };
  })()`);
  await dismiss();
  result.screenshot = (await session.tab.screenshot()).toString('base64');
} finally {
  await session.close();
}

writeFileSync(OUT, JSON.stringify(result, null, 1));
console.log('wrote', OUT);
