// Field-renderer parity instrument: per-field-type DOM capture, both sides.
//
// Reference = Twenty 2.61.0 (read-only: this script only navigates, reads DOM/styles and
// screenshots; it never submits a form, never types into an editor, never clicks a save
// control). Port = the lane's own nudge-server on its assigned port.
//
// Usage:
//   node rust/tools/field-renderer-parity.mjs --side ref  --out rust/parity/field-renderers/_capture --recon
//   node rust/tools/field-renderer-parity.mjs --side port --out rust/parity/field-renderers/_capture
//
// Metadata (label -> field type) comes from a TSV produced by the read-only DB dump, so the
// instrument does not depend on a GraphQL token.
import { mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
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
const OUT = args.out ?? 'rust/parity/field-renderers/_capture';
const THEME = args.theme ?? 'light';
const RECON = args.recon === 'true';
const MAX_ROWS = Number(args.rows ?? 3);
const META = args.meta ?? (SIDE === 'ref' ? '/tmp/fr/ref-meta.tsv' : '/tmp/fr/port-meta.tsv');
const CREDS = args.creds ?? '/tmp/nudge-ref-creds.json';
const PORT_TOKEN = args.token ?? '/tmp/fr-port-token.json';
const ROUTES = (args.routes ?? '').split(',').filter(Boolean);
const CDP_PORT = Number(args.port ?? 9710 + (process.pid % 60));

const STYLE_PROPS = [
  'font-family', 'font-size', 'font-weight', 'color', 'text-align', 'white-space',
  'text-overflow', 'overflow', 'display', 'align-items', 'padding', 'height', 'line-height',
  'background-color', 'border-radius', 'opacity', 'text-transform', 'letter-spacing', 'gap',
];

function loadMeta() {
  if (!existsSync(META)) return {};
  const byObject = {};
  for (const line of readFileSync(META, 'utf8').split('\n')) {
    if (!line.includes('|')) continue;
    const parts = line.split('|');
    if (parts.length < 5) continue;
    const [singular, plural, name, label, type] = parts;
    if (!/^[a-z]/.test(singular) || !/^[A-Z][A-Z_]+$/.test(type)) continue;
    byObject[plural] = byObject[plural] ?? { singular, fields: [] };
    byObject[plural].fields.push({
      name,
      label,
      type,
      options: parts[5] ?? '',
      settings: parts[6] ?? '',
    });
  }
  return byObject;
}

const META_MAP = loadMeta();

function typeOfLabel(label) {
  if (!label || !currentRouteFields) return null;
  const hit = currentRouteFields.find((f) => f.label === label || f.name === label);
  return hit ? hit.type : null;
}
let currentRouteFields = null;

const HEADER_CANDIDATES = [
  '[role="columnheader"]',
  'th',
  '[data-testid="record-table-header-cell"]',
  '[class*="header-cell"]',
  '[class*="HeaderCell"]',
];

const CELL_CANDIDATES = [
  '[data-testid="editable-cell-display-mode"]',
  '[role="gridcell"]',
  '.record-table-cell',
  'td',
];
const ROW_CANDIDATES = ['[data-testid^="row-id-"]', '[role="row"]', 'tbody tr', '.record-table-row'];
const PANEL_CANDIDATES = ['[data-side-panel]', '[role="complementary"]', 'aside'];

// ---- page-side helpers (serialized into the page) ---------------------------------
const HELPERS = `
window.__FR = {
  style(el, props) {
    if (!el) return null;
    const s = getComputedStyle(el);
    const out = {};
    for (const p of props) out[p] = s.getPropertyValue(p);
    return out;
  },
  attrs(el) {
    const out = {};
    for (const a of el.attributes) out[a.name] = a.value;
    return out;
  },
  html(el, cap) {
    const raw = el.outerHTML;
    return raw.length > cap ? { value: raw.slice(0, cap), truncated: true, fullLength: raw.length } : { value: raw, truncated: false, fullLength: raw.length };
  },
  first(selector) {
    const cands = Array.isArray(selector) ? selector : [selector];
    for (const sel of cands) { const el = document.querySelector(sel); if (el) return { el, sel }; }
    return { el: null, sel: null };
  },
};
(() => { try { localStorage.setItem('themeMode', ${JSON.stringify(THEME === 'dark' ? 'DARK' : 'LIGHT')}); localStorage.setItem('nudge.theme', ${JSON.stringify(THEME)}); } catch (e) {} })();
`;

const GRID_RECON = `(() => {
  const q = (sel) => document.querySelectorAll(sel).length;
  const table = window.__FR.first(['[role="grid"]','table','[class*="record-table"]']);
  return JSON.stringify({
    path: location.pathname,
    ready: document.readyState,
    counts: {
      grid: q('[role="grid"]'), table: q('table'), rowAny: q('[role="row"],tbody tr,[data-testid^="row-id-"]'),
      cellAny: q('[role="gridcell"],td,[data-testid="editable-cell-display-mode"],.record-table-cell'),
      header: q('[role="columnheader"],th,[data-testid*="header"],[class*="header-cell"],[class*=HeaderCell]'), aside: q('aside,[data-side-panel]'),
    },
    cellCandidateCounts: ${JSON.stringify(CELL_CANDIDATES)}.map((s) => [s, q(s)]),
    rowCandidateCounts: ${JSON.stringify(ROW_CANDIDATES)}.map((s) => [s, q(s)]),
    panelCandidateCounts: ${JSON.stringify(PANEL_CANDIDATES)}.map((s) => [s, q(s)]),
    headerCandidateCounts: ${JSON.stringify(HEADER_CANDIDATES)}.map((s) => [s, q(s)]),
    tableTag: table.el ? table.el.tagName.toLowerCase() : null,
    tableSel: table.sel,
    structure: (() => {
      const out = [];
      const walk = (el, depth) => {
        if (depth > 4 || out.length > 90) return;
        for (const c of el.children) {
          out.push('  '.repeat(depth) + c.tagName.toLowerCase() + '.' + String(c.getAttribute('class') || '').split(/\\s+/).filter(Boolean).slice(0, 2).join('.') + (c.getAttribute('data-testid') ? '#' + c.getAttribute('data-testid') : '') + (c.getAttribute('role') ? '[' + c.getAttribute('role') + ']' : ''));
          walk(c, depth + 1);
        }
      };
      const root = table.el || document.body;
      walk(root, 0);
      return out;
    })(),
    bodyText: (document.body.innerText || '').slice(0, 300).replace(/\\s+/g, ' '),
  });
})()`;

const GRID_CAPTURE = `((props, maxRows, cellSels, rowSels, headerSels) => {
  const fr = window.__FR;
  const cellHit = fr.first(cellSels);
  const rowHit = fr.first(rowSels);
  const tableHit = fr.first(['[role="grid"]', 'table', '[class*="record-table"]']);
  const headerHit = fr.first(headerSels);
  if (!tableHit.el) return JSON.stringify({ error: 'no-table-root', path: location.pathname });
  const root = headerHit.el ? headerHit.el.parentElement : tableHit.el;
  const headerSelUsed = headerHit.sel;
  const headerCells = headerHit.el ? [...root.querySelectorAll(headerHit.sel)] : [];
  const headers = headerCells.map((el, i) => ({
    i,
    text: (el.innerText || '').trim(),
    fieldKey: el.dataset.fieldName || (String(el.getAttribute('class') || '').match(/record-table-column-field-([a-zA-Z0-9_-]+)/) || [])[1]
      || (String(el.getAttribute('style') || '').match(/--record-field-width-([a-zA-Z0-9_]+)/) || [])[1] || null,
    attrs: fr.attrs(el),
    html: fr.html(el, 1200),
  }));
  // Chrome columns (drag handle, row checkbox, add-column, trailing filler) carry no label, so the
  // display cells line up with the labelled headers only - joining headers[c] to cell[c] shifts by two.
  const fieldHeaders = headers.filter((h) => {
    const cls = String(h.attrs?.class || '');
    return h.text !== '' && !/add-column-button|last-empty-column|column-checkbox|column-drag-and-drop/.test(cls);
  });
  const rows = [...(rowHit.el ? rowHit.el.parentElement.children : [])].slice(0, maxRows);
  const captured = rows.map((row, r) => {
    const cells = cellHit.sel ? [...row.querySelectorAll(cellHit.sel)] : [];
    return cells.map((cell, c) => {
      const textEl = [...cell.querySelectorAll('*')].find((e) => (e.innerText || '').trim().length > 0) || cell;
      const widthVar = String(cell.getAttribute('style') || '').match(/--record-field-width-([a-zA-Z0-9_]+)/);
      const fh = fieldHeaders[c] || null;
      return {
        c,
        header: fh ? fh.text : null,
        headerColIndex: fh ? fh.i : null,
        fieldKey: cell.dataset.fieldName || (widthVar ? widthVar[1] : null) || (fh ? fh.fieldKey : null) || null,
        text: (cell.innerText ?? '').toString(),
        isEmpty: (cell.innerText ?? '').toString().trim() === '',
        truncated: cell.scrollWidth > cell.clientWidth + 1,
        scrollWidth: cell.scrollWidth,
        clientWidth: cell.clientWidth,
        attrs: fr.attrs(cell),
        childTags: [...cell.children].map((e) => e.tagName.toLowerCase() + (e.getAttribute('class') ? '.' + String(e.getAttribute('class')).split(/\\s+/)[0] : '')),
        style: fr.style(cell, props),
        textStyle: fr.style(textEl, props),
        html: fr.html(cell, 4000),
      };
    });
  });
  return JSON.stringify({
    path: location.pathname,
    rootSel: tableHit.sel,
    headerSel: headerSelUsed,
    cellSel: cellHit.sel,
    rowSel: rowHit.sel,
    headerCount: headers.length,
    fieldHeaderCount: fieldHeaders.length,
    cellCount: captured[0] ? captured[0].length : 0,
    aligned: Boolean(captured[0]) && fieldHeaders.length === captured[0].length,
    fieldHeaders: fieldHeaders.map((h) => ({ i: h.i, text: h.text, fieldKey: h.fieldKey })),
    rowCount: rows.length,
    headerAttrs: headerCells.length ? fr.attrs(headerCells[0]) : null,
    headers,
    rows: captured,
  });
})(${JSON.stringify(STYLE_PROPS)}, ${MAX_ROWS}, ${JSON.stringify(CELL_CANDIDATES)}, ${JSON.stringify(ROW_CANDIDATES)}, ${JSON.stringify(HEADER_CANDIDATES)})`;

const PANEL_CAPTURE = `((props) => {
  const fr = window.__FR;
  const panel = fr.first(['[data-side-panel]','aside','[role="complementary"]']);
  if (!panel.el) return JSON.stringify({ error: 'no-panel', path: location.pathname });
  const rows = [...panel.el.querySelectorAll('button,[role="button"],input,select,textarea,[contenteditable],[data-testid]')]
    .filter((el) => el.closest('aside,[data-side-panel],[role="complementary"]') === panel.el || true)
    .slice(0, 400);
  const controls = rows.map((el) => ({
    tag: el.tagName.toLowerCase(),
    type: el.getAttribute('type') ?? '',
    role: el.getAttribute('role') ?? '',
    testid: el.getAttribute('data-testid') ?? '',
    cls: String(el.getAttribute('class') ?? '').split(/\\s+/).slice(0, 2).join(' '),
    placeholder: el.getAttribute('placeholder') ?? '',
    aria: Object.fromEntries([...el.attributes].filter((a) => a.name.startsWith('aria-')).map((a) => [a.name, a.value])),
    text: (el.innerText ?? '').toString().slice(0, 120),
    html: fr.html(el, 900),
    style: fr.style(el, props),
    rect: (() => { const r = el.getBoundingClientRect(); return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }; })(),
  }));
  return JSON.stringify({
    path: location.pathname,
    panelSel: panel.sel,
    panelAttrs: fr.attrs(panel.el),
    panelHtml: fr.html(panel.el, 20000),
    controlCount: controls.length,
    controls,
    panelText: (panel.el.innerText ?? '').toString(),
  });
})(${JSON.stringify(STYLE_PROPS)})`;

// Clicks one display cell and reads whatever editor the page mounts, then Escape.
const CELL_EDIT = `((cellSel, idx, props) => {
  const fr = window.__FR;
  const cells = [...document.querySelectorAll(cellSel)];
  const cell = cells[idx];
  if (!cell) return JSON.stringify({ error: 'no-cell-at-index', idx, total: cells.length });
  const before = { text: (cell.innerText ?? '').toString(), html: cell.outerHTML.slice(0, 800) };
  const r = cell.getBoundingClientRect();
  return JSON.stringify({
    idx,
    header: null,
    before,
    point: { x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2) },
    style: fr.style(cell, props),
  });
})(${JSON.stringify('[data-testid="editable-cell-display-mode"]')}, __IDX__, ${JSON.stringify(STYLE_PROPS)})`;

const EDITOR_AFTER_CLICK = `((props, cellSel, idx) => {
  const fr = window.__FR;
  const describe = (el) => ({
    tag: el.tagName.toLowerCase(),
    type: el.getAttribute('type') ?? '',
    role: el.getAttribute('role') ?? '',
    placeholder: el.getAttribute('placeholder') ?? '',
    testid: el.getAttribute('data-testid') ?? '',
    ariaLabel: el.getAttribute('aria-label') ?? '',
    value: (el.value ?? el.innerText ?? '').toString(),
    attrs: fr.attrs(el),
    html: fr.html(el, 600),
    style: fr.style(el, props),
  });
  const cell = [...document.querySelectorAll(cellSel)][idx] ?? null;
  const inCell = cell ? [...cell.querySelectorAll('input,textarea,select,[contenteditable="true"],[role="combobox"],[role="button"],[role="option"]')].map(describe) : [];
  const popovers = [...document.querySelectorAll('[role="dialog"],[data-radix-popper-content-wrapper],[class*="MenuContent"],[class*="popover-content"],[class*="editor-popover"]')];
  const inPopover = popovers.flatMap((p) => [...p.querySelectorAll('input,textarea,select,[contenteditable="true"],[role="option"]')].slice(0, 30).map((el) => ({
    popoverAttrs: fr.attrs(p), ...describe(el),
  })));
  const active = document.activeElement;
  return JSON.stringify({
    cellExists: Boolean(cell),
    cellText: cell ? (cell.innerText ?? '').toString() : null,
    cellHtml: cell ? fr.html(cell, 3000) : null,
    cellControlCount: inCell.length,
    cellControls: inCell,
    popoverCount: popovers.length,
    popoverControls: inPopover.slice(0, 24),
    activeTag: active ? active.tagName.toLowerCase() : null,
    activeAttrs: active ? fr.attrs(active) : null,
    activeChain: (() => {
      const out = [];
      let el = active;
      for (let i = 0; i < 8 && el && el !== document.body; i += 1) {
        out.push({ depth: i, tag: el.tagName.toLowerCase(), attrs: fr.attrs(el) });
        el = el.parentElement;
      }
      return out;
    })(),
    editorHost: (() => {
      if (!active || active === document.body) return null;
      let el = active.parentElement;
      for (let i = 0; i < 6 && el && el !== document.body; i += 1) {
        const inside = el.querySelectorAll('input,textarea,select,[contenteditable="true"]').length;
        if (inside >= 1 && (el.innerText || '').trim().length < 400) {
          const parent = el.parentElement;
          if (!parent || parent === document.body) break;
          if (parent.querySelectorAll('input,textarea,select,[contenteditable="true"]').length > inside) { el = parent; continue; }
          break;
        }
        if (!el.parentElement) break;
        el = el.parentElement;
      }
      if (!el || el === active || el === document.body) return null;
      return {
        depth: 6,
        attrs: fr.attrs(el),
        html: fr.html(el, 5000),
        style: fr.style(el, props),
        controls: [...el.querySelectorAll('input,textarea,select,[contenteditable="true"],[role="option"],[role="button"]')].slice(0, 30).map(describe),
      };
    })(),
  });
})(${JSON.stringify(STYLE_PROPS)}, ${JSON.stringify('[data-testid="editable-cell-display-mode"]')}, __IDX__)`;
const PANEL_PASS = `((props) => {
  const fr = window.__FR;
  const panel = fr.first(['[data-side-panel]','aside','[role="complementary"]']);
  if (!panel.el) return JSON.stringify({ error: 'no-panel', path: location.pathname });
  const fields = [...panel.el.querySelectorAll('[data-field-name],[data-testid*="field"],[class*="field-row"],[class*="RecordField"]')]
    .slice(0, 80)
    .map((el) => ({
      testid: el.getAttribute('data-testid') ?? '',
      fieldName: el.getAttribute('data-field-name') ?? '',
      cls: String(el.getAttribute('class') ?? '').split(/\\s+/).slice(0, 3).join(' '),
      label: (el.querySelector('label,[class*="label"]')?.innerText ?? '').toString().trim(),
      value: (el.innerText ?? '').toString().trim(),
      controls: [...el.querySelectorAll('input,textarea,select,[contenteditable],[role="combobox"],[role="button"]')].map((c) => ({
        tag: c.tagName.toLowerCase(), type: c.getAttribute('type') ?? '', role: c.getAttribute('role') ?? '',
        placeholder: c.getAttribute('placeholder') ?? '', testid: c.getAttribute('data-testid') ?? '',
      })),
      html: fr.html(el, 1200),
      style: fr.style(el, props),
    }));
  const controlSummary = {};
  for (const el of panel.el.querySelectorAll('input,textarea,select,[contenteditable="true"],[role="combobox"]')) {
    const key = el.tagName.toLowerCase() + (el.getAttribute('type') ? ':' + el.getAttribute('type') : '') + (el.getAttribute('contenteditable') ? ':editable' : '') + (el.getAttribute('role') ? '[' + el.getAttribute('role') + ']' : '');
    controlSummary[key] = (controlSummary[key] ?? 0) + 1;
  }
  const candidates = ['[data-side-panel]','aside','[role="dialog"]','[class*="side-panel"]','[data-click-outside-id="side-panel"]','[class*="record-show"]','[class*="RecordShow"]']
    .map((sel) => {
      const els = [...document.querySelectorAll(sel)];
      return { sel, count: els.length, textLens: els.map((e) => (e.innerText ?? '').toString().trim().length).slice(0, 4), firstText: els.length ? (els[0].innerText ?? '').toString().trim().slice(0, 120) : '' };
    });
  return JSON.stringify({
    candidates,
    panelSel: panel.sel,
    panelAttrs: fr.attrs(panel.el),
    fieldRowCount: fields.length,
    fields,
    controlSummary,
    panelText: (panel.el.innerText ?? '').toString(),
    panelHtml: fr.html(panel.el, 40000),
  });
})(${JSON.stringify(STYLE_PROPS)})`;

// Selector-free discovery: the record-detail container is the tightest ancestor that holds the
// record's own label text plus several editable controls. Guessed panel selectors proved empty on
// the reference, so the container is found structurally instead.
const PANEL_DISCOVER = `((props, hintText, minControls) => {
  const fr = window.__FR;
  const CONTROL = 'input,textarea,select,[contenteditable="true"]';
  const all = [...document.querySelectorAll(CONTROL)];
  const describe = (el) => ({
    tag: el.tagName.toLowerCase(),
    type: el.getAttribute('type') ?? '',
    role: el.getAttribute('role') ?? '',
    placeholder: el.getAttribute('placeholder') ?? '',
    testid: el.getAttribute('data-testid') ?? '',
    ariaLabel: el.getAttribute('aria-label') ?? '',
    value: (el.value ?? '').toString(),
    text: (el.innerText ?? '').toString().trim().slice(0, 120),
    attrs: fr.attrs(el),
    style: fr.style(el, props),
  });
  const hosts = [];
  const seen = new Set();
  for (const ctl of all) {
    let el = ctl.parentElement;
    for (let depth = 0; depth < 12 && el && el !== document.body; depth += 1) {
      const count = el.querySelectorAll(CONTROL).length;
      const text = (el.innerText ?? '').toString();
      if (count >= minControls && (!hintText || text.includes(hintText)) && text.trim().length < 9000) {
        if (!seen.has(el)) {
          seen.add(el);
          const rect = el.getBoundingClientRect();
          hosts.push({ el, depth, count, textLen: text.trim().length, area: Math.max(1, rect.width * rect.height),
            sig: el.tagName.toLowerCase() + '|' + String(el.getAttribute('class') ?? '') });
        }
        break;
      }
      el = el.parentElement;
    }
  }
  hosts.sort((a, b) => a.count - b.count || a.textLen - b.textLen || a.area - b.area);
  const chosen = hosts[0] ?? null;
  const fieldRows = chosen ? [...chosen.el.querySelectorAll(CONTROL)].map((ctl) => {
    let labelEl = ctl.parentElement;
    let label = '';
    for (let depth = 0; depth < 5 && labelEl && labelEl !== chosen.el; depth += 1) {
      const c = labelEl.querySelectorAll(CONTROL).length;
      const t = (labelEl.innerText ?? '').toString().trim();
      if (c === 1 && t.length > 0 && t.length < 140) { label = t; break; }
      labelEl = labelEl.parentElement;
    }
    return { label, control: describe(ctl), rowHtml: fr.html(ctl.closest('label,[class*="field"],[class*="Field"]') ?? ctl.parentElement, 900) };
  }) : [];
  return JSON.stringify({
    path: location.pathname,
    documentControls: all.length,
    hostCount: hosts.length,
    hostCandidates: hosts.slice(0, 10).map((h) => ({
      tag: h.el.tagName.toLowerCase(), cls: h.sig.split('|')[1].split(/\\s+/).slice(0, 3).join(' '),
      depth: h.depth, controls: h.count, textLen: h.textLen, area: Math.round(h.area),
    })),
    chosen: chosen ? {
      attrs: fr.attrs(chosen.el), controls: chosen.count, textLen: chosen.textLen, depth: chosen.depth,
      text: (chosen.el.innerText ?? '').toString(), html: fr.html(chosen.el, 45000), style: fr.style(chosen.el, props),
    } : null,
    fieldRowCount: fieldRows.length,
    fieldRows,
  });
})(${JSON.stringify(STYLE_PROPS)}, __HINT__, __MIN__);`;

// ---- driver ----------------------------------------------------------------------
const delay = (ms) => new Promise((r) => setTimeout(r, ms));

function parse(evJson) {
  try {
    return JSON.parse(evJson);
  } catch (e) {
    return { parseError: String(e).slice(0, 120), raw: String(evJson).slice(0, 400) };
  }
}

async function main() {
  mkdirSync(OUT, { recursive: true });
  const session = await openSession({ port: CDP_PORT, width: 1440, height: 900 });
  const ev = async (expr) => {
    try {
      return await session.evaluate(expr);
    } catch (e) {
      const dump = `/tmp/fr-ev-fail-${SIDE}-${Date.now()}.js`;
      try { writeFileSync(dump, expr); } catch { /* the digest still helps */ }
      throw new Error(`eval: ${String(e).slice(0, 200)} | exprLen=${expr.length} head=${JSON.stringify(expr.slice(0, 60))} dump=${dump}`);
    }
  };
  const waitFor = async (pred, ms = 45000) => {
    const deadline = Date.now() + ms;
    while (Date.now() < deadline) {
      try {
        if (await ev(pred)) return true;
      } catch (e) {}
      await delay(500);
    }
    return false;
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
    auth = { method: 'localstorage-seed', workspaceId: seeded.workspaceId, pathAfter: await ev('location.pathname') };
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    origin = (args.origin ?? creds.origin).replace(/\/$/, '');
    await session.goto(`${origin}/welcome`);
    await waitFor('document.readyState === "complete"', 40000);
    await ev(HELPERS);
    const clickSel = async (target) => {
      const expr = target.trim().startsWith("(") ? target : `document.querySelector(${JSON.stringify(target)})`;
      const pt = await ev(`(() => { const el = ${expr}; if(!el) return null; el.scrollIntoView({block:'center'}); const r = el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`);
      if (!pt) return false;
      const { x, y } = JSON.parse(pt);
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left' });
      return true;
    };
    const gate = '([...document.querySelectorAll("button,a,div,span,p,input")].filter((e)=>/^continue$/i.test((e.textContent||"").trim())).sort((a,b)=>a.children.length-b.children.length)[0])';
    if (await ev(`Boolean(${gate})`)) await clickSel(gate);
    await delay(1800);
    await waitFor('Boolean(document.querySelector("input"))', 40000);
    const emailSel = '([...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||i.type||""))||document.querySelector("input"))';
    await clickSel(emailSel);
    await session.insertText(creds.email);
    await delay(700);
    await ev('(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()');
    await waitFor('Boolean(document.querySelector(\'input[type="password\']\'))', 60000);
    await clickSel('input[type="password"]');
    await session.insertText(creds.password);
    await delay(700);
    await ev('(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()');
    const ok = await waitFor('!location.pathname.startsWith("/welcome")', 90000);
    await delay(3000);
    auth = { method: 'ui-sign-in', loginOk: ok, pathAfter: await ev('location.pathname') };
  }

  const routes = ROUTES.length
    ? ROUTES
    : Object.keys(META_MAP);
  const summary = [];

  for (const plural of routes) {
    const url = `${origin}/objects/${plural}`;
    await session.goto(url);
    await waitFor('Boolean(document.querySelector("table,[role=grid],[class*=record-table]"))', 60000);
    await delay(RECON ? 1500 : 3500);
    await ev(HELPERS);
    const dir = join(OUT, SIDE, plural);
    mkdirSync(dir, { recursive: true });
    const meta = { side: SIDE, origin, route: plural, measuredAt: new Date().toISOString(), auth };
    currentRouteFields = META_MAP[plural]?.fields ?? null;
    if (RECON) {
      const recon = parse(await ev(GRID_RECON));
      writeFileSync(join(dir, 'recon.json'), JSON.stringify({ ...meta, recon }, null, 1));
      summary.push({ route: plural, counts: recon.counts, rootSel: recon.tableSel, body: (recon.bodyText || '').slice(0, 90) });
      continue;
    }
    const grid = parse(await ev(GRID_CAPTURE));
    writeFileSync(join(dir, 'grid.json'), JSON.stringify({ ...meta, grid }, null, 1));
    const shot = await session.cdp('Page.captureScreenshot', { format: 'png' });
    if (shot?.data) writeFileSync(join(dir, 'grid.png'), Buffer.from(shot.data, 'base64'));

    const clickPoint = async (x, y) => {
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left' });
    };
    const pressEscape = async () => {
      await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
      await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
    };

    const cellSelUsed = grid.cellSel ?? '[data-testid="editable-cell-display-mode"]';
    const cellCountExpr = `document.querySelectorAll(${JSON.stringify(cellSelUsed)}).length`;
    // A row can still be the skeleton shimmer when the grid root first mounts, and clicking a shimmer
    // cell says nothing about the editor, so wait (bounded) for real content in the first cells.
    const settled = await waitFor(
      `(() => { const cells = [...document.querySelectorAll(${JSON.stringify(cellSelUsed)})].slice(0, 4);
        return cells.length > 0 && cells.some((c) => ((c.innerText || '').trim().length > 0) || c.querySelectorAll('svg,img,span').length > 1); })()`,
      15000,
    );
    const dblClickPoint = async (x, y) => {
      for (let n = 1; n <= 2; n += 1) {
        await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: n });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: n });
      }
    };
    const edits = [];
    const firstRow = (grid.rows ?? [])[0] ?? [];
    for (let idx = 0; idx < Math.min(firstRow.length, Number(args.maxCells ?? 14)); idx += 1) {
      const probe = parse(await ev(CELL_EDIT.replace('__IDX__', String(idx))));
      if (probe.error || !probe.point) { edits.push({ idx, ...probe }); continue; }
      const readEditor = async () => parse(await ev(EDITOR_AFTER_CLICK.replace('__IDX__', String(idx))));
      const mounted = (a) => Boolean(a) && ((a.activeTag && a.activeTag !== 'body') || (a.popoverCount ?? 0) > 0 || (a.cellControls ?? []).length > 0);
      let after = null;
      let openedVia = 'none';
      await clickPoint(probe.point.x, probe.point.y);
      for (const wait of [700, 1200, 1800]) {
        await delay(wait);
        after = await readEditor();
        if (mounted(after)) { openedVia = 'click'; break; }
      }
      if (!mounted(after)) {
        await dblClickPoint(probe.point.x, probe.point.y);
        await delay(1500);
        const dbl = await readEditor();
        if (mounted(dbl)) { after = dbl; openedVia = 'dblclick'; }
      }
      edits.push({
        idx,
        header: firstRow[idx]?.header ?? null,
        type: typeOfLabel(firstRow[idx]?.header),
        before: probe.before,
        cellStyle: probe.style,
        openedVia,
        afterClick: after,
        cellControls: (after.cellControls ?? []).length,
      });
      await pressEscape();
      await delay(500);
    }
    mkdirSync(join(dir, 'edit'), { recursive: true });
    writeFileSync(join(dir, 'edit', 'cells.json'), JSON.stringify({ ...meta, cellSel: cellSelUsed, settled, gridAligned: grid.aligned ?? null, fieldHeaderCount: grid.fieldHeaderCount ?? null, edits }, null, 1));

    const discover = async (hint, min) => parse(
      await ev(PANEL_DISCOVER.replace('__HINT__', JSON.stringify(hint ?? '')).replace('__MIN__', String(min ?? 4))),
    );

    await session.goto(`${origin}/objects/${plural}`);
    await waitFor('Boolean(document.querySelector("table,[role=grid],[class*=record-table]"))', 40000);
    await delay(2500);
    await ev(HELPERS);
    let panel = null;
    let panelVia = null;
    const attempts = [];
    const rowProbe = parse(await ev(`(() => {
      const el = document.querySelector('[data-testid^="row-id-"],[role="row"],tbody tr,.record-table-row');
      if(!el) return JSON.stringify({error:'no-row'});
      const cell = el.querySelector('[data-testid="editable-cell-display-mode"]');
      const target = cell || el;
      const r = target.getBoundingClientRect();
      const rowAttrs = {}; for (const a of el.attributes) rowAttrs[a.name] = a.value;
      return JSON.stringify({x:Math.round(r.x+r.width/2),y:Math.round(r.y+r.height/2),rowAttrs,
        hint:((cell?.innerText)||'').toString().trim().split('\\n').slice(-1)[0] || null});
    })()`));
    const hint = rowProbe.hint || null;
    const singular = META_MAP[plural]?.singular ?? plural.replace(/s$/, '');
    const rowId = (rowProbe.rowAttrs?.['data-testid'] || '').replace('row-id-', '') || null;
    if (rowProbe.x != null) {
      await clickPoint(rowProbe.x, rowProbe.y);
      const opened = await waitFor(
        `(() => { const c=[...document.querySelectorAll('input,textarea,select,[contenteditable="true"]')];
           return c.length >= ${4 + ((grid.rows?.[0] ?? []).length || 0)}; })()`,
        12000,
      );
      await delay(1200);
      panel = await discover(hint, 4);
      panelVia = 'row-cell-click';
      attempts.push({ via: panelVia, settled: opened, controls: panel?.documentControls ?? null, hostCount: panel?.hostCount ?? null, fieldRows: panel?.fieldRowCount ?? 0 });
      if (!panel?.fieldRowCount && rowId) {
        await session.goto(`${origin}/objects/${plural}?panel=${encodeURIComponent(`/object/${singular}/${rowId}`)}`);
        const deep = await waitFor(`(() => { const c=[...document.querySelectorAll('input,textarea,select,[contenteditable="true"]')]; return c.length >= 4; })()`, 30000);
        await delay(2500);
        await ev(HELPERS);
        const viaParam = await discover(hint, 4);
        attempts.push({ via: 'panel-query-param', settled: deep, controls: viaParam?.documentControls ?? null, hostCount: viaParam?.hostCount ?? null, fieldRows: viaParam?.fieldRowCount ?? 0 });
        if (viaParam?.fieldRowCount) { panel = viaParam; panelVia = 'panel-query-param'; panel.rowId = rowId; }
      }
      if (!panel?.fieldRowCount && rowId) {
        await session.goto(`${origin}/object/${singular}/${rowId}`);
        const show = await waitFor(`(() => { const c=[...document.querySelectorAll('input,textarea,select,[contenteditable="true"]')]; return c.length >= 4; })()`, 30000);
        await delay(2500);
        await ev(HELPERS);
        const viaShow = await discover(hint, 4);
        attempts.push({ via: 'record-show-route', settled: show, controls: viaShow?.documentControls ?? null, hostCount: viaShow?.hostCount ?? null, fieldRows: viaShow?.fieldRowCount ?? 0 });
        panelVia = 'record-show-route';
        panel = viaShow;
        panel.rowId = rowId;
      }
      const pshot = await session.cdp('Page.captureScreenshot', { format: 'png' });
      if (pshot?.data) writeFileSync(join(dir, 'panel.png'), Buffer.from(pshot.data, 'base64'));
    }
    writeFileSync(join(dir, 'panel.json'), JSON.stringify({ ...meta, rowProbe, panelVia, attempts, panel }, null, 1));

    summary.push({
      route: plural,
      error: grid.error ?? null,
      headerCount: grid.headerCount ?? 0,
      rowCount: grid.rowCount ?? 0,
      cellSel: grid.cellSel ?? null,
      rowSel: grid.rowSel ?? null,
      headerSel: grid.headerSel ?? null,
      editorsCaptured: edits.length,
      panelError: panel?.error ?? (panel ? null : 'no-row'),
      panelFields: panel?.fieldRowCount ?? 0,
    });
  }

  writeFileSync(join(OUT, SIDE, `summary-${new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-')}.json`), JSON.stringify(summary, null, 1));
  console.log(JSON.stringify({ side: SIDE, routes: summary.length, summary }, null, 1).slice(0, 4000));
  await session.cdp('Browser.close').catch(() => {});
  process.exit(0);
}

main().catch((e) => {
  console.error('FAILED', String(e && e.stack ? e.stack : e).slice(0, 800));
  process.exit(1);
});
