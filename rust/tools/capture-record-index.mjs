import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.INDEX_TARGET ?? 'reference';
const ORIGIN = process.env.INDEX_ORIGIN;
const CREDS = process.env.INDEX_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.INDEX_TOKEN_FILE;
const OUT = process.env.INDEX_OUT;
const ROUTE = process.env.INDEX_ROUTE ?? '/objects/people';
const THEME = process.env.INDEX_THEME ?? 'light';
const MEDIA = process.env.INDEX_MEDIA ?? 'light';
const WIDTH = Number(process.env.INDEX_W ?? 1440);
const HEIGHT = Number(process.env.INDEX_H ?? 900);
const OBJECT = process.env.INDEX_OBJECT ?? 'people';

if (!ORIGIN || !OUT) throw new Error('INDEX_ORIGIN and INDEX_OUT are required');
if (TARGET !== 'reference' && TARGET !== 'nudge') throw new Error('INDEX_TARGET must be reference or nudge');
if (TARGET === 'nudge' && !TOKEN_FILE) throw new Error('nudge captures need INDEX_TOKEN_FILE');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000, label = 'condition') => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      if (await predicate()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('Timed out waiting for ' + label);
};

const REFERENCE_RULES = {
  gridShell: '[id^="record-table-"]',
  headRow: '.header-cell.record-table-column-drag-and-drop',
  headCellDrag: '.header-cell.record-table-column-drag-and-drop',
  headCellCheckbox: '.header-cell.record-table-column-checkbox',
  headCellField: '.header-cell',
  headCellAddColumn: '.header-cell.record-table-column-add-column-button',
  headCellLastEmpty: '.header-cell.record-table-column-last-empty-column',
  rowCellDrag: '.table-cell.record-table-column-drag-and-drop',
  rowCellCheckbox: '.table-cell.record-table-column-checkbox',
  rowCellField: '.table-cell',
  rowCellField0: '.table-cell-0-0',
  cellContent: '.record-table-cell-content',
  cellDisplay: '.record-table-cell-display',
  cellInner: '.record-table-cell-display > div',
  chip: '._chip_i928o_1',
  avatarRoot: '._root_1bbob_1',
  avatarFallback: '._root_1bbob_1 > span',
  addNewRow: '[class*="s196h8oe"]',
  addNewCell: '[class*="s1q977n"]',
  addNewLabel: '[class*="s1heixcv"]',
  footerRow: '.footer-cell.record-table-column-field-0',
  footerCellField: '.footer-cell',
  toolbarRow: null,
  viewChip: null,
  titleHeading: null,
  recordCount: null,
  emptyState: null,
};

const NUDGE_RULES = {
  gridShell: '.record-table',
  headRow: '.record-table-head',
  headCellDrag: '.record-table-head .cell-drag',
  headCellCheckbox: '.record-table-head .cell-checkbox',
  headCellField: '.record-table-head .record-header-cell',
  headCellAddColumn: '.record-table-head .header-cell.record-table-column-add-column-button',
  headCellLastEmpty: '.record-table-head .header-cell.record-table-column-last-empty-column',
  rowCellDrag: '.record-table-row .cell-drag',
  rowCellCheckbox: '.record-table-row .cell-checkbox',
  rowCellField: '.record-table-row .record-table-cell',
  rowCellField0: '.record-table-row .record-table-cell',
  cellContent: '.record-table-cell',
  cellDisplay: '.record-table-cell-display',
  cellInner: '.record-table-cell-inner',
  chip: '.record-table-row .t-chip',
  avatarRoot: '.record-table-row .t-avatar-root',
  avatarFallback: '.record-table-row .t-avatar-fallback',
  addNewRow: '.record-table-add-new-row',
  addNewCell: '.record-table-add-new-cell',
  addNewLabel: '.record-table-add-new-label',
  footerRow: '.record-table-aggregates',
  footerCellField: '.record-aggregate-cell',
  toolbarRow: '.record-index-toolbar',
  toolbarActions: '.record-index-toolbar-actions',
  viewChip: '.view-picker-trigger',
  titleHeading: '.record-title h1',
  recordCount: '.view-picker-count',
  emptyState: '.record-grid-empty-placeholder, .record-table-skeleton',
};

const RULES = TARGET === 'nudge' ? NUDGE_RULES : REFERENCE_RULES;
const FIELD_COUNT = Number(process.env.INDEX_FIELDS ?? 8);
const LABEL = process.env.INDEX_LABEL ?? 'Bob Diaz';

const session = await openSession({ port: 9500 + (process.pid % 90), width: WIDTH, height: HEIGHT });

const clickAt = async (point) => {
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', clickCount: 1, buttons: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'left', clickCount: 1, buttons: 0 });
};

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
  await clickAt(pt);
  return true;
};

try {
  await session.cdp('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-color-scheme', value: MEDIA }],
  });

  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(
      async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'),
      120000,
      'port shell mount',
    );
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? ORIGIN,
      'nudge.theme': THEME,
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 40000, 'welcome load');
    await delay(4000);
    const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await clickExpr(gate)) await delay(2500);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 60000, 'login form');
    await clickExpr(`([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`);
    await session.insertText(creds.email);
    await delay(800);
    const submit = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await clickExpr(submit);
    await delay(2500);
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
      await clickExpr(submit);
      await delay(2500);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 60000, 'password field');
    await clickExpr(`document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(800);
    await clickExpr(submit);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 120000, 'authenticated app');
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  const readySel = TARGET === 'nudge' ? '.record-table-row .record-table-cell' : '.record-table-column-field-0';
  await wait(async () => await session.evaluate(`Boolean(document.querySelector(${JSON.stringify(readySel)}))`), 120000, 'grid cells');
  if (LABEL) {
    await wait(async () => await session.evaluate(`(document.body.innerText ?? '').includes(${JSON.stringify(LABEL)})`), 120000, `row label ${LABEL}`);
  }
  await session.settle(3000);

  const payload = await session.evaluate(`(() => {
    const RULES = ${JSON.stringify(RULES)};
    const FIELD_COUNT = ${FIELD_COUNT};
    const STYLE = ['display','position','top','left','zIndex','width','minWidth','height',
      'gridTemplateColumns','flexDirection','alignItems','justifyContent','gap','padding','margin',
      'fontSize','fontWeight','lineHeight','fontFamily','letterSpacing','textTransform','textAlign','whiteSpace',
      'color','backgroundColor','borderBottomWidth','borderBottomColor','borderRightWidth','borderRightColor',
      'borderTopWidth','borderRadius','boxShadow','opacity','overflow','overflowX','overflowY','cursor','boxSizing','transition'];
    const px = (n) => Math.round(n * 100) / 100;
    const styleOf = (el) => {
      const s = getComputedStyle(el);
      const out = {};
      for (const key of STYLE) out[key] = s[key];
      return out;
    };
    const boxOf = (el) => {
      const r = el.getBoundingClientRect();
      return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) };
    };
    const ownText = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.replace(/\\s+/g, ' ').trim()).join(' ').trim();
    const describe = (el, chain) => {
      if (!el) return { found: false, chain };
      const svg = el.matches('svg') ? el : el.querySelector('svg');
      const input = el.matches('input') ? el : el.querySelector('input');
      const link = el.matches('a') ? el : el.querySelector('a');
      return {
        found: true,
        chain,
        tag: el.tagName.toLowerCase(),
        cls: (String(el.getAttribute('class') ?? '')).trim().split(/\\s+/).filter(Boolean).slice(0, 4).join('.'),
        role: el.getAttribute('role'),
        aria: el.getAttribute('aria-label'),
        own: ownText(el).slice(0, 40),
        text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 40),
        href: el.getAttribute('href'),
        rect: boxOf(el),
        style: styleOf(el),
        svg: svg ? { width: svg.getAttribute('width'), stroke: getComputedStyle(svg).stroke, fill: getComputedStyle(svg).fill, rect: boxOf(svg) } : null,
        input: input ? { type: input.type, checked: input.checked, rect: boxOf(input), accentColor: getComputedStyle(input).accentColor } : null,
        link: link ? { tag: link.tagName.toLowerCase(), href: link.getAttribute('href'), cls: String(link.getAttribute('class') ?? '').slice(0, 60) } : null,
      };
    };
    const q = (sel) => (sel ? document.querySelector(sel) : null);
    const qa = (sel) => (sel ? [...document.querySelectorAll(sel)] : []);
    const isNudge = ${JSON.stringify(TARGET)} === 'nudge';
    const headCellAt = (i) => (isNudge ? qa(RULES.headCellField)[i] : document.querySelector('.header-cell.record-table-column-field-' + i));
    const rowCellAt = (i) => {
      if (isNudge) return qa(RULES.rowCellField)[i];
      if (i === 0) return document.querySelector('.table-cell-0-0');
      return document.querySelector('.table-cell.record-table-column-field-' + i);
    };
    const footerCellAt = (i) => (isNudge ? qa(RULES.footerCellField)[i] : document.querySelector('.footer-cell.record-table-column-field-' + i));
    const nodes = {};
    const put = (key, el) => { nodes[key] = describe(el ?? null, key); };
    const putRow = (key, pick) => { for (let i = 0; i < FIELD_COUNT; i += 1) put(key + i, pick(i)); };

    put('gridShell', q(RULES.gridShell));
    const headDrag = q(RULES.headCellDrag);
    const headRowEl = isNudge ? q(RULES.headRow) : headDrag?.parentElement ?? null;
    put('headRow', headRowEl);
    put('headCellDrag', headDrag);
    put('headCellCheckbox', q(RULES.headCellCheckbox));
    putRow('headCellField', headCellAt);
    put('headCellAddColumn', q(RULES.headCellAddColumn));
    put('headCellLastEmpty', q(RULES.headCellLastEmpty));

    const rowDrag = q(RULES.rowCellDrag);
    const row0 = isNudge
      ? document.querySelector('.record-table-row:not(.record-table-skeleton-row)')
      : document.querySelector('.table-cell-0-0')?.parentElement ?? null;
    put('row0', row0);
    put('rowCellDrag', rowDrag);
    put('rowCellCheckbox', q(RULES.rowCellCheckbox));
    putRow('rowCellField', rowCellAt);

    const nameCell = rowCellAt(0);
    put('nameCell', nameCell);
    put('nameCellContent', nameCell?.querySelector('[class*="record-table-cell-content"], .record-table-cell-display') ?? nameCell);
    put('nameCellInner', nameCell?.querySelector('.record-table-cell-inner, [class*="record-table-cell-display"] > div')) ;
    put('nameChip', nameCell?.querySelector('a[class*="_chip"], [class*="_chip"], .t-chip') ?? null);
    put('avatarRoot', nameCell?.querySelector('[class*="_root_1bbob"], .t-avatar-root') ?? null);
    put('avatarFallback', nameCell?.querySelector('[class*="_root_1bbob"] > span, .t-avatar-fallback') ?? null);
    put('chipLabel', nameCell?.querySelector('[class*="_label_i928o"], .t-chip-label') ?? null);
    put('rowCreatedBy0', rowCellAt(2));

    const addNewLabel = [...qa('*')].filter((n) => ownText(n) === 'Add New').sort((a, b) => a.getBoundingClientRect().width - b.getBoundingClientRect().width)[0] ?? null;
    const addNewRowEl = isNudge ? q(RULES.addNewRow) : addNewLabel?.closest('div[class]')?.parentElement ?? null;
    put('addNewRow', addNewRowEl);
    put('addNewCell', isNudge ? q(RULES.addNewCell) : addNewLabel?.closest('div[class]') ?? null);
    put('addNewIcon', addNewRowEl?.querySelector('svg') ?? null);
    put('addNewLabel', addNewLabel);

    const footerDrag = q('.footer-cell.record-table-column-drag-and-drop');
    const footerFirst = q(RULES.footerCellField);
    const footerRowEl = isNudge ? q(RULES.footerRow) : footerFirst?.parentElement ?? null;
    put('footerRow', footerRowEl);
    put('footerDrag', footerDrag);
    putRow('footerCellField', footerCellAt);
    put('footerCellText', footerCellAt(0)?.querySelector('div,span') ?? null);

    const byText = (label, tags) => [...qa(tags)].filter((n) => ownText(n) === label).sort((a, b) => a.getBoundingClientRect().width - b.getBoundingClientRect().width)[0] ?? null;
    const toolbarScope = (isNudge ? q(RULES.toolbarActions) : null) ?? document;
    const toolbarButton = (label) => {
      const shown = (n) => { const r = n.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
      const narrow = (a, b) => a.getBoundingClientRect().width - b.getBoundingClientRect().width;
      const direct = [...toolbarScope.querySelectorAll('button')].filter((n) => ownText(n) === label && shown(n)).sort(narrow)[0] ?? null;
      if (direct) return direct;
      const inner = [...toolbarScope.querySelectorAll('*')].filter((n) => ownText(n) === label && shown(n)).sort(narrow)[0] ?? null;
      return inner?.closest('button') ?? null;
    };
    const filterBtn = toolbarButton('Filter');
    put('filterButton', filterBtn);
    put('sortButton', toolbarButton('Sort'));
    put('optionsButton', toolbarButton('Options') ?? byText('Options', 'button') ?? q('[aria-label="Options"]'));
    put('headLabel0', headCellAt(0) ? [...headCellAt(0).querySelectorAll('*')].filter((n) => ownText(n) === 'Name').sort((a, b) => a.children.length - b.children.length)[0] ?? null : null);
    const viewChipEl = [...qa('button,[role=button],div,span')].filter((n) => /^All/i.test((n.textContent ?? '').replace(/\\s+/g, ' ').trim()) && (n.textContent ?? '').length < 30 && n.getBoundingClientRect().width > 0).sort((a, b) => (a.textContent ?? '').length - (b.textContent ?? '').length)[0] ?? null;
    put('viewChip', viewChipEl);
    const headingCandidates = [...qa('h1,h2,div,span')].filter((n) => ownText(n) === ${JSON.stringify(OBJECT === 'people' ? 'People' : 'Companies')} && n.getBoundingClientRect().y < 48 && n.getBoundingClientRect().x > 200);
    const headingTextEl = isNudge ? q(RULES.titleHeading) : headingCandidates[0] ?? null;
    const titleWrapEl = [headingTextEl, headingTextEl?.parentElement]
      .find((n) => n && getComputedStyle(n).display === 'flex' && n.querySelector('svg')) ?? headingTextEl;
    put('titleHeading', titleWrapEl);
    const titleIconEl = titleWrapEl?.querySelector('svg')
      ?? headingTextEl?.parentElement?.querySelector('svg')
      ?? headingTextEl?.previousElementSibling?.querySelector?.('svg')
      ?? null;
    put('titleIcon', titleIconEl);
    const actionsScope = (btn) => {
      let node = btn;
      while (node) {
        const labels = [...node.querySelectorAll('button')].map((b) => (b.textContent ?? '').trim().toLowerCase());
        if (labels.filter((l) => /filter|sort|options|column/.test(l)).length >= 2) return node;
        node = node.parentElement;
      }
      return btn?.parentElement ?? null;
    };
    put('toolbarRow', actionsScope(filterBtn) ?? (isNudge ? q(RULES.toolbarActions) : null));
    const countSpan = (host) => host
      ? [...host.querySelectorAll('span')].filter((n) => (n.textContent ?? '').trim().startsWith('·') && n.getBoundingClientRect().width > 0)
          .sort((a, b) => (a.textContent ?? '').length - (b.textContent ?? '').length)[0] ?? null
      : null;
    const countEl = countSpan(viewChipEl?.parentElement ?? (isNudge ? q('.view-picker-trigger') : null));
    put('recordCount', countEl);
    put('emptyState', isNudge ? q(RULES.emptyState) : null);

    const ruleHits = (el) => {
      if (!el) return [];
      const props = ['display', 'position', 'z-index', 'width', 'min-width', 'flex-direction', 'align-items', 'color',
        'font-weight', 'font-size', 'gap', 'margin', 'padding', 'overflow', 'background', 'right', 'top'];
      const hits = [];
      const visit = (rules, sheet, group) => {
        if (!rules) return;
        for (const rule of rules) {
          if (rule.cssRules && rule.selectorText === undefined) {
            visit(rule.cssRules, sheet, (group ? group + ' ' : '') + String(rule.conditionText || rule.name || rule.type));
            continue;
          }
          if (!rule.selectorText || !rule.style) continue;
          let matched = false;
          try {
            matched = el.matches(rule.selectorText);
          } catch {
            for (const part of rule.selectorText.split(',')) {
              try { if (el.matches(part.trim())) { matched = true; break; } } catch {}
            }
          }
          if (!matched) continue;
          const decl = {};
          for (const prop of props) {
            const value = rule.style.getPropertyValue(prop);
            if (value) decl[prop] = value;
          }
          if (Object.keys(decl).length > 0) {
            hits.push({
              sheet,
              group: group || null,
              sel: rule.selectorText.slice(0, 90),
              decl,
            });
          }
        }
      };
      for (const sheet of document.styleSheets) {
        let rules = null;
        try { rules = sheet.cssRules; } catch { continue; }
        visit(rules, String(sheet.href || 'inline').split('/').pop(), null);
      }
      return hits;
    };
    const dumpNode = (key, el) => {
      dump[key] = el
        ? {
            tag: el.tagName.toLowerCase(),
            cls: String(el.getAttribute('class') || '').slice(0, 90),
            inlineStyle: el.getAttribute('style'),
            html: el.outerHTML.slice(0, 320),
            kids: [...el.children].map((c) => {
              const r = c.getBoundingClientRect();
              return c.tagName.toLowerCase() + '.' + String(c.getAttribute('class') || '').trim().split(/\s+/).slice(0, 3).join('.') +
                ' @' + Math.round(r.x) + ',' + Math.round(r.y) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height);
            }),
            ancestors: (() => {
              const up = [];
              let node = el.parentElement;
              while (node && up.length < 6) {
                const cs = getComputedStyle(node);
                const r = node.getBoundingClientRect();
                up.push(node.tagName.toLowerCase() + '.' + String(node.getAttribute('class') || '').trim().split(/\s+/).slice(0, 3).join('.') +
                  ' @' + Math.round(r.x) + ',' + Math.round(r.y) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height) +
                  ' ov=' + cs.overflowX + '/' + cs.overflowY + ' pad=' + cs.paddingLeft + ' ' + cs.paddingRight + ' box=' + cs.boxSizing + ' w=' + cs.width);
                node = node.parentElement;
              }
              return up;
            })(),
            rules: ruleHits(el),
          }
        : { found: false };
    };
    const dump = {};
    dumpNode('gridShell', q(RULES.gridShell));
    dumpNode('headRow', headRowEl);
    dumpNode('footerRow', isNudge ? q(RULES.footerRow) : document.querySelector('.footer-cell.record-table-column-field-0')?.parentElement ?? null);
    dumpNode('filterButton', filterBtn);
    dumpNode('toolbarRow', actionsScope(filterBtn));
    dumpNode('nameChip', nameCell ? nameCell.querySelector('a[class*="_chip"], [class*="_chip"], .t-chip') : null);
    dumpNode('nameCell', nameCell);
    dumpNode('titleHeading', titleWrapEl);
    dumpNode('viewChip', viewChipEl);
    dumpNode('viewChipHost', viewChipEl?.parentElement ?? null);
    dumpNode('recordCount', countEl);
    dumpNode('titleIcon', titleIconEl);
    dumpNode('row0', row0);
    dumpNode('headCellField0', headCellAt(0));

    const tokens = {};
    const themed = document.querySelector('.light, .dark, [class*="theme"]') ?? document.documentElement;
    const rs = getComputedStyle(themed);
    for (const t of ['--t-background-primary','--t-background-secondary','--t-background-tertiary','--t-font-color-primary',
      '--t-font-color-secondary','--t-font-color-tertiary','--t-border-color-light','--t-border-color-medium',
      '--t-table-header-background-color','--t-table-cell-min-width','--t-font-size-sm','--t-font-size-md','--t-font-weight-medium']) {
      const v = rs.getPropertyValue(t).trim();
      if (v) tokens[t] = v;
    }
    return JSON.stringify({
      target: ${JSON.stringify(TARGET)},
      side: ${JSON.stringify(OBJECT)},
      origin: ${JSON.stringify(ORIGIN)},
      route: location.pathname,
      capturedAt: new Date().toISOString(),
      themeAttr: themed.className && String(themed.className).slice(0, 40),
      theme: ${JSON.stringify(THEME)},
      media: ${JSON.stringify(MEDIA)},
      viewport: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio },
      bodyBackground: getComputedStyle(document.body).backgroundColor,
      bodyColor: getComputedStyle(document.body).color,
      headSticky: (() => { const s = getComputedStyle(headRowEl ?? document.body); return { position: s.position, top: s.top, zIndex: s.zIndex }; })(),
      gridVersion: 'index',
      nodes,
      dump,
      tokens,
      bodyText: (document.body.innerText ?? '').replace(/\\s+/g, ' ').trim().slice(0, 2500),
    });
  })()`);

  const parsed = JSON.parse(payload);
  writeFileSync(OUT, JSON.stringify(parsed, null, 2));
  const clip = (process.env.INDEX_CLIP ?? '')
    .split(',')
    .map((n) => Number(n.trim()))
    .filter((n) => Number.isFinite(n));
  const shot = clip.length === 4
    ? { format: 'png', clip: { x: clip[0], y: clip[1], width: clip[2], height: clip[3], scale: 2 } }
    : { format: 'png' };
  if (clip.length === 4) {
    const { data } = await session.cdp('Page.captureScreenshot', shot);
    writeFileSync(OUT.replace(/\.json$/, '-clip.png'), Buffer.from(data, 'base64'));
  }
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  const missing = Object.entries(parsed.nodes).filter(([, v]) => !v.found).map(([k]) => k);
  console.log(`${TARGET} wrote ${OUT} nodes=${Object.keys(parsed.nodes).length} missing=${missing.length ? missing.join(',') : 'none'}`);
  console.log(`theme=${parsed.themeAttr} bodyBg=${parsed.bodyBackground} headPos=${parsed.headSticky.position}`);

  if (process.env.INDEX_PROBE) {
    const probeProps = ['display', 'width', 'min-width', 'max-width', 'align-items', 'overflow', 'margin-left', 'font-weight', 'padding-right'];
    const { root } = await session.cdp('DOM.getDocument', { depth: -1 });
    await session.cdp('CSS.enable');
    const probe = {};
    for (const sel of process.env.INDEX_PROBE.split(',')) {
      const { nodeId } = await session.cdp('DOM.querySelector', { nodeId: root.nodeId, selector: sel });
      if (!nodeId) { probe[sel] = { found: false }; continue; }
      const m = await session.cdp('CSS.getMatchedStylesForNode', { nodeId });
      const cs = await session.cdp('CSS.getComputedStyleForNode', { nodeId });
      const keep = (props) => (props ?? [])
        .filter((p) => p.name && p.value && probeProps.includes(p.name) && !p.disabled)
        .map((p) => p.name + ':' + p.value + (p.important ? ' !important' : ''));
      probe[sel] = {
        found: true,
        inline: keep(m.inlineStyle?.cssProperties),
        matched: (m.matchedCSSRules ?? []).map((r) => ({
          sel: (r.rule.selectorList?.selectors ?? []).map((s) => s.text).join(' , '),
          origin: r.rule.origin,
          sheetId: r.rule.style?.sheetId ?? null,
          media: (r.rule.media ?? []).map((md) => md.mediaText).join(' and '),
          decl: keep(r.rule.style.cssProperties),
        })).filter((r) => r.decl.length > 0),
        computed: keep(cs.computedStyle),
      };
    }
    const probePath = OUT.replace(/\.json$/, '-probe.json');
    writeFileSync(probePath, JSON.stringify(probe, null, 2));
    console.log(`cascade probe -> ${probePath} selectors=${Object.keys(probe).length}`);
  }

  if (process.env.INDEX_AGG_MENU === '1') {
    const cellSel = TARGET === 'nudge'
      ? '.record-table-aggregates .record-aggregate-cell'
      : '.footer-cell.record-table-column-field-0';
    const pt = await centerOf(`document.querySelector(${JSON.stringify(cellSel)})`);
    if (!pt) throw new Error('aggregate cell has no clickable box');
    await clickAt(pt);
    await session.settle(1500);
    const menu = await session.evaluate(`(() => {
      const box = (el) => { const r = el.getBoundingClientRect(); return { x: Math.round(r.x * 100) / 100, y: Math.round(r.y * 100) / 100, w: Math.round(r.width * 100) / 100, h: Math.round(r.height * 100) / 100 }; };
      const own = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.replace(/\\s+/g, ' ').trim()).join('').trim();
      const s = (el) => getComputedStyle(el);
      const rootSel = ${JSON.stringify(TARGET === 'nudge' ? '.record-aggregate-menu .t-menu-root, .record-aggregate-menu [role=menu], [role=menu]' : '[role=menu], [class*="menu"]')};
      const roots = [...document.querySelectorAll('*')].filter((el) => {
        const s = getComputedStyle(el);
        const r = el.getBoundingClientRect();
        if (r.height < 40 || r.width < 80) return false;
        if (s.display === 'none' || s.visibility === 'hidden' || s.opacity === '0') return false;
        if (s.position !== 'absolute' && s.position !== 'fixed') return false;
        if (el === document.body || el === document.documentElement) return false;
        return s.boxShadow !== 'none' || /menu/i.test(String(el.getAttribute('class') ?? '')) || el.getAttribute('role') === 'menu';
      });
      const root = roots.map((el) => ({ el, score: el.querySelectorAll('button,li,[role=menuitem]').length * 1000 + el.getBoundingClientRect().width })).sort((a, b) => b.score - a.score)[0]?.el ?? null;
      if (!root) return JSON.stringify({ found: false, tail: (document.body.innerText ?? '').replace(/\\s+/g, ' ').slice(-200) });
      const items = [...root.querySelectorAll('li,[role=menuitem],[class*="menu-item"],[class*="MenuItem"],[class*="_menuItem"]')].filter((el) => own(el) || el.querySelector('svg')).slice(0, 30);
      const rs = s(root);
      return JSON.stringify({
        found: true,
        anchor: box(document.querySelector(${JSON.stringify(cellSel)})),
        cls: String(root.getAttribute('class') ?? '').slice(0, 90),
        role: root.getAttribute('role'),
        rect: box(root),
        style: { position: rs.position, top: rs.top, left: rs.left, bottom: rs.bottom, width: rs.width, height: rs.height, background: rs.backgroundColor, borderRadius: rs.borderRadius, boxShadow: rs.boxShadow, border: rs.border, padding: rs.padding, zIndex: rs.zIndex, overflow: rs.overflow },
        items: items.map((el) => { const es = s(el); return { tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), text: own(el).slice(0, 28), rect: box(el), height: es.height, fontSize: es.fontSize, padding: es.padding, color: es.color, background: es.backgroundColor, hasSvg: Boolean(el.querySelector('svg')), checkGlyph: Boolean(el.querySelector('svg')) }; }),
      });
    })()`);
    const menuPath = OUT.replace(/\.json$/, '-menu.json');
    writeFileSync(menuPath, JSON.stringify(JSON.parse(menu), null, 2));
    writeFileSync(OUT.replace(/\.json$/, '-menu.png'), await session.tab.screenshot());
    console.log(`aggregate menu -> ${menuPath} found=${JSON.parse(menu).found} items=${JSON.parse(menu).items?.length ?? 0}`);
  }
} finally {
  await session.close();
}
