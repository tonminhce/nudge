// Field-renderer parity: column-picker (add-column) census, both sides, read-only.
//
// Usage:
//   node rust/tools/field-renderer-parity-addcol.mjs --side ref  --routes people,companies
//   node rust/tools/field-renderer-parity-addcol.mjs --side port --routes people,companies
//
// Opening the picker and typing in its search input are the only interactions; the script never
// clicks an option, so no viewField is written on either side.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { openSession } from './ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (!token.startsWith('--')) return pairs;
    const eq = token.indexOf('=');
    if (eq >= 0) pairs.push([token.slice(2, eq), token.slice(eq + 1)]);
    else {
      const next = list[index + 1];
      pairs.push([token.slice(2), next && !next.startsWith('--') ? next : 'true']);
    }
    return pairs;
  }, []),
);

const SIDE = args.side;
if (SIDE !== 'ref' && SIDE !== 'port') throw new Error('--side must be ref or port');
const OUT = args.out ?? 'rust/parity/field-renderers/_capture/addcol';
const THEME = args.theme ?? 'light';
const CREDS = args.creds ?? '/tmp/nudge-ref-creds.json';
const PORT_TOKEN = args.token ?? '/tmp/fr-port-token.json';
const ROUTES = (args.routes ?? 'people,companies').split(',').filter(Boolean);
const TERMS = (args.terms ?? 'Position,Search vector,Rating,Percent,Number').split(',').filter(Boolean);
const CDP_PORT = Number(args.port ?? 9740 + (process.pid % 40));
const MAX_OPTIONS = Number(args.maxOptions ?? 400);
const MAX_ROWS = Number(args.rows ?? 3);
const DO_MENU = args.menu != '0';
const SETTLE = Number(args.settle ?? 4500);

const STYLE_PROPS = [
  'font-family', 'font-size', 'font-weight', 'color', 'text-align', 'white-space', 'text-overflow',
  'overflow', 'display', 'align-items', 'padding', 'height', 'line-height', 'justify-content', 'gap',
];

const delay = (ms) => new Promise((r) => setTimeout(r, ms));

const PAGE_HELPERS = `
window.__FRA = {
  attrs(el) { const o = {}; for (const a of el.attributes) o[a.name] = a.value; return o; },
  text(el) { return (el.innerText ?? el.textContent ?? '').toString().replace(/\\s+/g, ' ').trim(); },
  box(el) { const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2, w: Math.round(r.width), h: Math.round(r.height), top: Math.round(r.top) }; },
  optionCounts() {
    const q = (s) => document.querySelectorAll(s).length;
    return {
      dialog: q('[role="dialog"],[role="alertdialog"],[aria-modal="true"]'),
      menu: q('[role="menu"],[role="listbox"],[role="tree"]'),
      option: q('[role="menuitem"],[role="option"],[role="treeitem"]'),
      menuItemClass: q('[class*="MenuItem"],[class*="menu-item"],[class*="menuItem"]'),
      checkbox: q('input[type="checkbox"],[role="checkbox"]'),
      search: q('input[type="text"],input[type="search"],input:not([type])'),
    };
  },
};
(() => { try { localStorage.setItem('themeMode', ${JSON.stringify(THEME === 'dark' ? 'DARK' : 'LIGHT')}); localStorage.setItem('nudge.theme', ${JSON.stringify(THEME)}); } catch (e) {} })();
`;

const HEADER_RECON = `(() => {
  const h = window.__FRA;
  const cells = [...document.querySelectorAll('[role="columnheader"],th,[class*="header-cell"],[class*="HeaderCell"],[data-testid*="header"]')];
  const triggers = [...document.querySelectorAll('[class*="add-column"],[class*="AddColumn"],[data-testid*="add-column"]')]
    .filter((el) => el.offsetWidth > 0 && el.offsetHeight > 0);
  const labelled = cells.filter((el) => h.text(el) !== '' && !/add-column|last-empty|column-checkbox|drag-and-drop/i.test(String(el.getAttribute('class') || '')));
  return JSON.stringify({
    path: location.pathname,
    headerCells: cells.length,
    labelledHeaders: labelled.map((el) => h.text(el).slice(0, 60)),
    labelledHeaderCount: labelled.length,
    triggerCount: triggers.length,
    triggers: triggers.slice(0, 6).map((el) => ({ tag: el.tagName.toLowerCase(), attrs: h.attrs(el), text: h.text(el).slice(0, 60), box: h.box(el) })),
    emptyHeaderCells: cells.filter((el) => h.text(el) === '').length,
    counts: h.optionCounts(),
  });
})()`;

const CLICK_TRIGGER = `(() => {
  const h = window.__FRA;
  const cand = [...document.querySelectorAll('[class*="add-column"],[class*="AddColumn"],[data-testid*="add-column"]')]
    .filter((el) => el.offsetWidth > 0 && el.offsetHeight > 0);
  const pool = cand.length ? cand : [...document.querySelectorAll('[role="columnheader"],th,[class*="header-cell"],[class*="HeaderCell"]')]
    .filter((el) => h.text(el) === '' && el.querySelector('svg,button,[role="button"],path'));
  const el = pool.sort((a, b) => {
    const as = a.querySelectorAll('*').length, bs = b.querySelectorAll('*').length;
    return (as === 0 ? 99 : as) - (bs === 0 ? 99 : bs) || a.getBoundingClientRect().right - b.getBoundingClientRect().right;
  })[0] ?? null;
  if (!el) return JSON.stringify({ error: 'no-add-column-trigger', headerCount: document.querySelectorAll('[role="columnheader"],th').length });
  el.scrollIntoView({ block: 'center', inline: 'nearest' });
  const box = h.box(el);
  return JSON.stringify({
    box,
    kind: cand.length ? 'class-match' : 'empty-header-with-icon',
    attrs: h.attrs(el),
    innerHtml: (el.innerHTML || '').slice(0, 400),
    headerCountBefore: document.querySelectorAll('[role="columnheader"],th').length,
  });
})()`;

const MENU_CAPTURE = `((maxOptions) => {
  const h = window.__FRA;
  const ROOT = '[role="dialog"],[role="alertdialog"],[aria-modal="true"],[data-dropdown-content],[role="menu"],[role="listbox"]';
  const roots = [...document.querySelectorAll(ROOT)].filter((el) => el.offsetWidth > 0 && el.offsetHeight > 0);
  const rowSel = 'button,[role="menuitem"],[role="option"],[role="menuitemcheckbox"],[role="treeitem"],li';
  roots.sort((a, b) => b.querySelectorAll(rowSel).length - a.querySelectorAll(rowSel).length);
  const root = roots[0] ?? null;
  const scope = root ?? document;
  const groups = [...scope.querySelectorAll('[role="group"]')];
  const flat = (nodes) => [...nodes].map((el) => h.text(el).slice(0, 90)).filter((t) => t !== '');
  const rowEls = [...scope.querySelectorAll(rowSel)].filter((el) => h.text(el) !== '' && h.text(el).length <= 90);
  const seen = new Set();
  const uniq = rowEls.filter((el) => { const t = h.text(el); if (seen.has(t)) return false; seen.add(t); return true; });
  const scroller = [...scope.querySelectorAll('*')].filter((el) => el.scrollHeight > el.clientHeight + 8 && el.clientHeight > 40)
    .sort((a, b) => b.scrollHeight - a.scrollHeight)[0] ?? null;
  const search = [...scope.querySelectorAll('input')].filter((i) => i.offsetWidth > 0 && i.offsetHeight > 0)[0] ?? null;
  return JSON.stringify({
    path: location.pathname,
    rootAttrs: root ? h.attrs(root) : null,
    rootBox: root ? h.box(root) : null,
    rowCount: uniq.length,
    rows: uniq.slice(0, maxOptions).map((el) => ({ text: h.text(el).slice(0, 90), tag: el.tagName.toLowerCase(), attrs: h.attrs(el), box: h.box(el) })),
    groupCount: groups.length,
    groupRows: groups.map((g) => ({ attrs: h.attrs(g), childTags: [...g.children].map((c) => c.tagName.toLowerCase()).slice(0, 30), texts: flat(g.querySelectorAll('button,[role="menuitem"],li')).slice(0, maxOptions) })),
    scroller: scroller ? { cls: String(scroller.getAttribute('class') || '').split(/\\s+/).slice(0, 2).join('.'), scrollHeight: scroller.scrollHeight, clientHeight: scroller.clientHeight } : null,
    hasSearch: Boolean(search),
    searchAttrs: search ? h.attrs(search) : null,
    rootText: h.text(root ?? document.body).slice(0, 3000),
    footerText: flat(scope.querySelectorAll('[role="separator"] ~ *, [data-testid*="footer"], [class*="footer"]')).slice(0, 10),
  });
})(${MAX_OPTIONS})`;

const MENU_SCROLL = `((fraction) => {
  const ROOT = '[role="dialog"],[role="alertdialog"],[aria-modal="true"],[data-dropdown-content]';
  const root = [...document.querySelectorAll(ROOT)].filter((el) => el.offsetWidth > 0 && el.offsetHeight > 0)
    .sort((a, b) => b.querySelectorAll('button').length - a.querySelectorAll('button').length)[0];
  if (!root) return JSON.stringify({ moved: false, reason: 'no-dialog-root' });
  const scroller = [...root.querySelectorAll('*')].filter((el) => el.scrollHeight > el.clientHeight + 8 && el.clientHeight > 40)
    .sort((a, b) => b.scrollHeight - a.scrollHeight)[0] ?? root;
  const before = scroller.scrollTop;
  scroller.scrollTop = before + Math.round(scroller.clientHeight * fraction);
  scroller.dispatchEvent(new Event('scroll', { bubbles: true }));
  return JSON.stringify({ moved: scroller.scrollTop !== before, before, after: scroller.scrollTop, scrollHeight: scroller.scrollHeight, clientHeight: scroller.clientHeight });
})`;

const TYPE_SEARCH = `((term) => {
  const h = window.__FRA;
  const dialogInput = [...document.querySelectorAll('[role="dialog"] input,[role="menu"] input,[role="listbox"] input,[data-dropdown-content] input')]
    .filter((i) => i.offsetWidth > 0 && i.offsetHeight > 0 && i.type !== 'checkbox')[0] ?? null;
  const el = dialogInput ?? [...document.querySelectorAll('input')].filter((i) => i.offsetWidth > 0 && i.offsetHeight > 0
    && /search|filter|find|add/i.test((i.placeholder || '') + ' ' + (i.getAttribute('aria-label') || '') + ' ' + (i.className || '')))[0] ?? null;
  if (!el) return JSON.stringify({ error: 'no-search-input', liveInputs: document.querySelectorAll('input').length });
  el.focus();
  const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
  if (setter) setter.call(el, term); else el.value = term;
  el.dispatchEvent(new Event('input', { bubbles: true }));
  el.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: term.slice(-1) }));
  return JSON.stringify({ used: true, scoped: dialogInput ? 'dialog' : 'document', placeholder: el.placeholder ?? null, valueAfter: el.value });
})`;

const CLEAR_SEARCH = `(() => {
  const el = [...document.querySelectorAll('[role="dialog"] input,[role="menu"] input,[data-dropdown-content] input')]
    .filter((i) => i.offsetWidth > 0 && i.value !== '')[0]
    ?? [...document.querySelectorAll('input')].find((i) => i.offsetWidth > 0 && i.value !== '' && /search|filter|find|add/i.test((i.placeholder || '') + ' ' + (i.className || '')));
  if (!el) return JSON.stringify({ cleared: false });
  const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
  if (setter) setter.call(el, ''); else el.value = '';
  el.dispatchEvent(new Event('input', { bubbles: true }));
  return JSON.stringify({ cleared: true, valueAfter: el.value });
})()`;

const CLOSE_MENU = `(() => {
  const h = window.__FRA;
  const headerSel = '[role="columnheader"],th,[class*="header-cell"]';
  const before = document.querySelectorAll('[role="dialog"],[role="menu"],[role="listbox"],[data-dropdown-content]').length;
  const cells = [...document.querySelectorAll(headerSel)];
  const labelled = cells.filter((el) => h.text(el) !== '' && !/add-column|last-empty|column-checkbox|drag-and-drop/i.test(String(el.getAttribute('class') || ''))).map((el) => h.text(el).slice(0, 60));
  return JSON.stringify({ overlayCountAfter: before, headerCountAfter: cells.length, labelledCountAfter: labelled.length, labelledAfter: labelled });
})()`;

const DRAG_GEOMETRY = `((props, maxRows) => {
  const h = window.__FRA;
  const rowSel = '[data-testid^="row-id-"],[role="row"],tbody tr,[class*="record-table-row"]';
  const rows = [...document.querySelectorAll(rowSel)].filter((el) => h.text(el) !== '' || el.querySelector('[class*="cell"]')).slice(0, maxRows);
  const headerSel = '[role="columnheader"],th,[class*="header-cell"]';
  const headers = [...document.querySelectorAll(headerSel)].map((el) => ({ text: h.text(el).slice(0, 50), box: h.box(el), attrs: h.attrs(el), style: window.getComputedStyle(el) && { 'text-align': getComputedStyle(el).getPropertyValue('text-align'), width: getComputedStyle(el).getPropertyValue('width') } }));
  const cellStyle = (el) => { const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s.getPropertyValue(p); return o; };
  const draggable = [...document.querySelectorAll('[draggable="true"],[class*="drag"],[data-dnd*="drag"],[aria-label*="rag" i],[role="button"][class*="handle"]')]
    .filter((el) => el.offsetWidth > 0 && el.offsetHeight > 0);
  return JSON.stringify({
    path: location.pathname,
    rowCount: rows.length,
    rows: rows.map((row) => {
      const cells = [...row.querySelectorAll('[role="gridcell"],td,[class*="record-table-cell"],[data-testid="editable-cell-display-mode"]')];
      return {
        attrs: h.attrs(row), box: h.box(row),
        handle: (() => {
          const cand = [...row.querySelectorAll('[draggable="true"],[class*="drag"],[aria-label*="rag" i],[class*="handle"]')].filter((el) => el.offsetWidth > 0);
          return cand.slice(0, 3).map((el) => ({ tag: el.tagName.toLowerCase(), attrs: h.attrs(el), box: h.box(el), cursor: getComputedStyle(el).getPropertyValue('cursor') }));
        })(),
        cells: cells.map((c) => ({ text: h.text(c).slice(0, 70), box: h.box(c), style: cellStyle(c), html: (c.innerHTML || '').slice(0, 260) })),
      };
    }),
    headers: headers.slice(0, 30),
    headerCount: headers.length,
    resizers: [...document.querySelectorAll('[role="separator"]')].filter((el) => el.offsetWidth > 0).length,
    dragElements: { count: draggable.length, sample: draggable.slice(0, 8).map((el) => ({ tag: el.tagName.toLowerCase(), cls: String(el.getAttribute('class') || '').split(/\\s+/).slice(0, 3).join('.'), draggable: el.getAttribute('draggable'), aria: el.getAttribute('aria-label'), box: h.box(el) })) },
    panel: (() => {
      const p = document.querySelector('[data-side-panel],aside');
      if (!p) return null;
      const t = h.text(p);
      return { attrs: h.attrs(p), textLen: t.length, text: t.slice(0, 900), hasPosition: /\\bposition\\b/i.test(t), hasSearchVector: /search vector/i.test(t) };
    })(),
  });
})(${JSON.stringify(STYLE_PROPS)}, ${MAX_ROWS})`;

async function main() {
  mkdirSync(OUT, { recursive: true });
  const stepFile = `/tmp/fr-addcol-step-${SIDE}.txt`;
  const mark = (name) => {
    try { writeFileSync(stepFile, `${new Date().toISOString()} ${name}\n`); } catch { /* heartbeat only */ }
  };
  mark('openSession');
  const session = await openSession({ port: CDP_PORT, width: 1440, height: 900 });
  const rawCdp = session.cdp;
  session.cdp = (method, params) => {
    mark(`cdp:${method} ${JSON.stringify(params)?.slice(0, 70) ?? ''}`);
    const pending = rawCdp(method, params);
    pending.catch((e) => mark(`cdp-reject:${method} ${String(e).slice(0, 90)}`));
    return pending;
  };
  const rawEvaluate = session.evaluate;
  session.evaluate = (expr) => {
    mark(`eval:${String(expr).replace(/\s+/g, ' ').slice(0, 70)}`);
    return rawEvaluate(expr);
  };
  const ev = async (expr) => {
    try {
      return JSON.parse(await session.evaluate(expr));
    } catch (e) {
      const dump = `/tmp/fr-addcol-ev-${SIDE}-${Date.now()}.js`;
      try { writeFileSync(dump, expr); } catch { /* keep the verdict in the console */ }
      return { evaluateError: String(e).slice(0, 200), dump };
    }
  };
  const waitFor = async (pred, ms = 45000) => {
    const deadline = Date.now() + ms;
    while (Date.now() < deadline) {
      try { if (await session.evaluate(pred)) return true; } catch { /* not ready */ }
      await delay(500);
    }
    return false;
  };
  const click = async (box) => {
    const x = Math.round(Number(box?.x));
    const y = Math.round(Number(box?.y));
    if (!Number.isFinite(x) || !Number.isFinite(y)) {
      mark(`click-unusable-box ${JSON.stringify(box)}`);
      return { used: 'none', reason: 'non-finite-point' };
    }
    try {
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none' });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
      return { used: 'cdp', x, y };
    } catch (e) {
      const fallback = await rawEvaluate(`(() => {
        const el = document.elementFromPoint(${x}, ${y});
        if (!el) return JSON.stringify({ ok: false, reason: 'no-element-at-point' });
        const type = el.tagName.toLowerCase();
        for (const kind of ['pointerdown','mousedown','pointerup','mouseup','click']) {
          const Ctor = kind.startsWith('pointer') ? window.PointerEvent : window.MouseEvent;
          el.dispatchEvent(new Ctor(kind, { bubbles: true, cancelable: true, clientX: ${x}, clientY: ${y}, button: 0 }));
        }
        return JSON.stringify({ ok: true, tag: type, cls: String(el.getAttribute('class') || '').slice(0, 80) });
      })()`);
      return { used: 'dom-dispatch', cdpError: String(e).slice(0, 90), fallback };
    }
  };
  const pressEscape = async () => {
    try {
      await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
      await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
      return 'cdp';
    } catch (e) {
      await rawEvaluate(`(() => {
        for (const type of ['keydown','keyup']) {
          document.dispatchEvent(new KeyboardEvent(type, { bubbles: true, key: 'Escape', code: 'Escape', keyCode: 27 }));
        }
        return 'dom';
      })()`);
      return 'dom-fallback';
    }
  };

  let origin;
  let auth;
  if (SIDE === 'port') {
    const seeded = JSON.parse(readFileSync(PORT_TOKEN, 'utf8'));
    origin = (args.origin ?? seeded.origin).replace(/\/$/, '');
    await session.goto(`${origin}/welcome`);
    await waitFor('document.readyState === "complete"', 40000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? origin,
      'nudge.theme': THEME,
    });
    auth = { method: 'localstorage-seed', workspaceId: seeded.workspaceId };
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    if (!creds.email || !creds.password) {
      throw new Error(`${CREDS} has no email/password keys - the reference DOM session signs in with the credentials file; the minted token file is for GraphQL only`);
    }
    origin = (args.origin ?? creds.origin).replace(/\/$/, '');
    await session.goto(`${origin}/welcome`);
    await waitFor('document.readyState === "complete"', 40000);
    await session.evaluate(PAGE_HELPERS);
    const clickSel = async (target) => {
      const pt = await ev(`(() => { const el = ${target}; if(!el) return JSON.stringify({}); el.scrollIntoView({block:'center'}); const r = el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`);
      if (!pt.x) return false;
      await click(pt);
      return true;
    };
    const gate = '([...document.querySelectorAll("button,a,div,span,p,input")].filter((e)=>/^continue$/i.test((e.textContent||"").trim())).sort((a,b)=>a.children.length-b.children.length)[0])';
    if (await session.evaluate(`Boolean(${gate})`)) await clickSel(gate);
    await delay(1800);
    await waitFor('Boolean(document.querySelector("input"))', 40000);
    await clickSel('([...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||i.type||""))||document.querySelector("input"))');
    await session.insertText(creds.email);
    await delay(700);
    await session.evaluate('(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()');
    await waitFor('Boolean(document.querySelector(\'input[type="password"]\'))', 60000);
    await clickSel('document.querySelector(\'input[type="password"]\')');
    await session.insertText(creds.password);
    await delay(700);
    await session.evaluate('(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()');
    const ok = await waitFor('!location.pathname.startsWith("/welcome")', 90000);
    await delay(3000);
    auth = { method: 'ui-sign-in', loginOk: ok };
  }

  const summary = [];  for (const plural of ROUTES) {
    await session.goto(`${origin}/objects/${plural}`);
    await waitFor('Boolean(document.querySelector(\'[role="grid"],table,[class*="record-table"]\'))', 60000);
    await delay(SETTLE);
    await session.evaluate(PAGE_HELPERS);
    const dir = join(OUT, SIDE, plural);
    mkdirSync(dir, { recursive: true });
    const meta = { side: SIDE, origin, route: plural, measuredAt: new Date().toISOString(), auth, terms: TERMS, credsFile: SIDE === "ref" ? CREDS : PORT_TOKEN };
    const recon = await ev(HEADER_RECON);
    const trigger = await ev(CLICK_TRIGGER);
    let menu = DO_MENU ? { skipped: 'no-trigger' } : { skipped: 'menu-pass-disabled' };
    let scrollPasses = [];
    let typed = [];
    if (DO_MENU && trigger?.box) {
      await click(trigger.box);
      await delay(2500);
      menu = await ev(MENU_CAPTURE);
      // The picker list can be virtualized, so a single read is not an inventory: scroll the list and
      // merge until the row set stops growing (bounded), then treat the merged set as the offerable list.
      const merged = new Set((menu?.rows ?? []).map((r) => r.text));
      for (let pass = 0; pass < Number(args.scrollPasses ?? 14); pass += 1) {
        const moved = await ev(`(${MENU_SCROLL})(0.9)`);
        if (!moved?.moved) { scrollPasses.push({ pass, ...moved }); break; }
        await delay(700);
        const more = await ev(MENU_CAPTURE);
        const added = (more?.rows ?? []).filter((r) => !merged.has(r.text)).map((r) => r.text);
        added.forEach((t) => merged.add(t));
        scrollPasses.push({ pass, scrollTop: moved.after, scrollHeight: moved.scrollHeight, added });
        if (added.length === 0 && pass > 2) break;
      }
      menu.mergedRowCount = merged.size;
      menu.mergedRows = [...merged];
      if (menu?.hasSearch) {
        for (const term of TERMS) {
          const res = await ev(`(${TYPE_SEARCH})(${JSON.stringify(term)})`);
          await delay(1600);
          const filtered = await ev(MENU_CAPTURE);
          typed.push({ term, scoped: res?.scoped ?? null, res, rowCount: filtered?.rowCount ?? 0, rows: (filtered?.rows ?? []).slice(0, 40).map((r) => r.text), rootText: (filtered?.rootText ?? '').slice(0, 400) });
          await ev(CLEAR_SEARCH);
          await delay(1000);
        }
      }
      await pressEscape();
      await delay(1200);
    }
    const after = await ev(CLOSE_MENU);
    const geometry = await ev(DRAG_GEOMETRY);
    writeFileSync(join(dir, 'addcol.json'), JSON.stringify({ ...meta, recon, trigger, menu, scrollPasses, typed, after, geometry }, null, 1));
    let shot = null;
    try {
      shot = await session.cdp('Page.captureScreenshot', { format: 'png' });
    } catch (e) {
      mark(`screenshot-failed ${String(e).slice(0, 80)}`);
    }
    if (shot?.data) writeFileSync(join(dir, 'addcol.png'), Buffer.from(shot.data, 'base64'));
    summary.push({
      route: plural,
      labelled: (recon?.labelledHeaders ?? []).length,
      triggerKind: trigger?.kind ?? null,
      rowCount: menu?.rowCount ?? null,
      mergedRowCount: menu?.mergedRowCount ?? null,
      hasSearch: menu?.hasSearch ?? false,
      targetRows: (menu?.mergedRows ?? []).filter((t) => /position|search vector|rating|number|percent|vector/i.test(t)),
      typed: typed.map((t) => `${t.term}=${t.rowCount}${t.rows.length ? ' [' + t.rows.slice(0, 4).join('/') + ']' : ''}`),
      headerAfter: after?.headerCountAfter ?? null,
      labelledAfter: after?.labelledCountAfter ?? null,
    });
  }
  console.log(JSON.stringify({ side: SIDE, origin, authOk: auth?.method === 'ui-sign-in' ? auth?.loginOk : true, summary }, null, 1));
  await session.close();
}

await main();
