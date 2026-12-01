import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';

if (!ORIGIN || !OUT) throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try { if (await predicate()) return true; } catch {}
    await delay(250);
  }
  return false;
};

const realClick = async (session, expr) => {
  const pt = await session.evaluate(`(() => {
    const el = ${expr};
    if (!el) return null;
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) return null;
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`);
  if (!pt) return false;
  const { x, y } = JSON.parse(pt);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  return true;
};

const buttonExpr = (label) =>
  `([...document.querySelectorAll('button')].find((b) => /^${label}$/i.test((b.textContent ?? '').trim())))`;

const session = await openSession({
  port: 9640 + (process.pid % 60),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

const WALKER = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const PROPS = ['display','position','flexDirection','alignItems','justifyContent','gap','padding','margin','height','minHeight','width','fontSize','fontWeight','lineHeight','fontFamily','color','backgroundColor','borderTopWidth','borderTopStyle','borderTopColor','borderBottomWidth','borderBottomStyle','borderBottomColor','borderLeftWidth','borderRadius','boxShadow','textTransform','letterSpacing','opacity','overflow','cursor','boxSizing','textAlign','whiteSpace','zIndex','transform','transition'];
  const styleOf = (el) => { const s = getComputedStyle(el); const o = {}; for (const p of PROPS) o[p] = s[p]; return o; };
  const walk = (el, depth, chain, nodes) => {
    if (depth > 16 || nodes.length > 700) return;
    const s = getComputedStyle(el);
    if (s.display === 'none' || s.visibility === 'hidden') return;
    const direct = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.replace(/\\s+/g, ' ').trim()).join(' ').trim();
    const r = box(el);
    if (r.w === 0 && r.h === 0 && !direct) return;
    const svg = el.querySelector ? el.querySelector('svg') : null;
    nodes.push({
      chain, depth,
      tag: el.tagName.toLowerCase(),
      cls: (String(el.getAttribute('class') ?? '')).split(/\\s+/).filter(Boolean).slice(0, 3).join('.'),
      role: el.getAttribute('role'),
      aria: el.getAttribute('aria-label'),
      testid: el.getAttribute('data-testid'),
      text: direct.slice(0, 80),
      rect: r,
      style: styleOf(el),
      icon: svg ? { stroke: getComputedStyle(svg).stroke, fill: getComputedStyle(svg).fill } : null,
    });
    [...el.children].forEach((kid, i) => walk(kid, depth + 1, chain + '.' + i, nodes));
  };
  return { walk, styleOf, box };
})()`;

const stamp = () => session.evaluate(`(() => { let n = 0; document.querySelectorAll('*').forEach((e) => e.setAttribute('data-stamp', n++)); return n; })()`);
const clearStamps = () => session.evaluate(`document.querySelectorAll('[data-stamp]').forEach((e) => e.removeAttribute('data-stamp'));`);

const capturePopover = async (label, revealField) => {
  await stamp();
  const opened = await realClick(session, buttonExpr(label));
  await delay(900);
  const panel = await session.evaluate(`(() => {
    const w = ${WALKER};
    const fresh = [...document.querySelectorAll('body *:not([data-stamp])')];
    const visible = fresh.filter((e) => { const r = e.getBoundingClientRect(); return r.width >= 120 && r.height >= 80; });
    const root = visible.sort((a, b) => (b.getBoundingClientRect().width * b.getBoundingClientRect().height) - (a.getBoundingClientRect().width * a.getBoundingClientRect().height))[0]
      || fresh.sort((a, b) => b.querySelectorAll('*').length - a.querySelectorAll('*').length)[0]
      || null;
    if (!root) return JSON.stringify({ opened: ${opened}, found: false });
    const nodes = [];
    w.walk(root, 0, 'p', nodes);
    const texts = nodes.map((n) => n.text).filter(Boolean);
    const fieldList = nodes.filter((n) => ['li','[role=menuitem]','button','div'].includes(n.tag) && n.text && n.text.length <= 30).map((n) => n.text);
    return JSON.stringify({ opened: ${opened}, found: true, rootTag: root.tagName.toLowerCase(), rootCls: String(root.getAttribute('class') ?? '').slice(0, 80), rootRect: w.box(root), rootStyle: w.styleOf(root), nodes, texts, fieldList: [...new Set(fieldList)] });
  })()`);
  const parsed = JSON.parse(panel);
  parsed.triggerActive = JSON.parse(await session.evaluate(`(() => {
    const w = ${WALKER};
    const btn = ${buttonExpr(label)};
    if (!btn) return null;
    return JSON.stringify({ text: (btn.textContent ?? '').trim(), ariaExpanded: btn.getAttribute('aria-expanded'), active: btn.getAttribute('data-active'), style: w.styleOf(btn) });
  })()`));
  parsed.keyboard = await captureKeyboard(label);
  if (revealField && parsed.found) {
    const fieldRow = `(() => {
      const fresh = [...document.querySelectorAll('body *:not([data-stamp])')];
      const rows = fresh.filter((e) => { const r = e.getBoundingClientRect(); return r.width >= 120 && r.height >= 24 && r.height <= 60; });
      const named = rows.filter((e) => /^[A-Z]/.test((e.textContent ?? '').trim()) && (e.textContent ?? '').trim().length <= 24);
      return named[named.length - 1] ?? null;
    })()`;
    const clicked = await realClick(session, fieldRow);
    await delay(800);
    const operators = await session.evaluate(`(() => {
      const w = ${WALKER};
      const fresh = [...document.querySelectorAll('body *:not([data-stamp])')];
      const visible = fresh.filter((e) => { const r = e.getBoundingClientRect(); return r.width >= 120 && r.height >= 80; });
      const root = visible.sort((a, b) => (b.getBoundingClientRect().width * b.getBoundingClientRect().height) - (a.getBoundingClientRect().width * a.getBoundingClientRect().height))[0] || null;
      if (!root) return JSON.stringify({ clicked: ${clicked}, found: false });
      const nodes = []; w.walk(root, 0, 'p', nodes);
      const labels = [...new Set(nodes.map((n) => n.text).filter((t) => t && t.length <= 24))];
      return JSON.stringify({ clicked: ${clicked}, found: true, labels, nodes: nodes.length });
    })()`);
    parsed.operatorStage = JSON.parse(operators);
  }
  await clearStamps();
  await realClick(session, buttonExpr(label));
  await delay(500);
  await clearStamps();
  return parsed;
};

const captureKeyboard = async (label) => {
  await stamp();
  await realClick(session, buttonExpr(label));
  await delay(700);
  const focusable = await session.evaluate(`(() => {
    const fresh = [...document.querySelectorAll('body *:not([data-stamp]) input, body *:not([data-stamp]) [tabindex], body *:not([data-stamp]) button')];
    const el = fresh.find((e) => { const r = e.getBoundingClientRect(); return r.width && r.height; });
    if (el) { el.focus(); return JSON.stringify({ tag: el.tagName.toLowerCase(), focused: document.activeElement === el }); }
    return JSON.stringify({ tag: null });
  })()`);
  const before = JSON.parse(focusable);
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await delay(400);
  const afterArrow = await session.evaluate(`JSON.stringify({ active: document.activeElement ? document.activeElement.tagName.toLowerCase() : null, text: document.activeElement ? (document.activeElement.textContent ?? '').trim().slice(0, 30) : null })`);
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await delay(500);
  const afterEscape = await session.evaluate(`(() => {
    const fresh = [...document.querySelectorAll('body *:not([data-stamp])')].filter((e) => { const r = e.getBoundingClientRect(); return r.width >= 120 && r.height >= 80; });
    return JSON.stringify({ popoverStillOpen: fresh.length > 0 });
  })()`);
  await clearStamps();
  return { focusable: before, afterArrowDown: JSON.parse(afterArrow), afterEscape: JSON.parse(afterEscape) };
};

const captureTrigger = async (label) => {
  return await session.evaluate(`(() => {
    const w = ${WALKER};
    const btn = ${buttonExpr(label)};
    if (!btn) return null;
    return JSON.stringify({ text: (btn.textContent ?? '').trim(), rect: w.box(btn), style: w.styleOf(btn), ariaExpanded: btn.getAttribute('aria-expanded'), active: btn.getAttribute('data-active') });
  })()`);
};

try {
  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 60000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': THEME,
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 30000);
    await delay(4000);
    await realClick(session, `([...document.querySelectorAll('button,a,div,span,p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`);
    await delay(2500);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 40000);
    await realClick(session, `([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`);
    await session.insertText(creds.email);
    await delay(700);
    const submit = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await realClick(session, submit);
    await delay(2000);
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) { await realClick(session, submit); await delay(2000); }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000);
    await realClick(session, `document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(700);
    await realClick(session, submit);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 60000);
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  await wait(async () => await session.evaluate(`Boolean(${buttonExpr('Filter')}) && Boolean(${buttonExpr('Sort')})`), 90000);
  await session.settle(2000);

  const tokens = await session.evaluate(`(() => {
    const themed = document.querySelector('.light, .dark') ?? document.documentElement;
    const rs = getComputedStyle(themed);
    const keys = ['--t-font-size-sm','--t-font-size-md','--t-font-weight-medium','--t-font-weight-regular','--t-font-color-primary','--t-font-color-secondary','--t-font-color-tertiary','--t-background-secondary','--t-background-tertiary','--t-border-color-medium','--t-border-color-light','--t-color-accent-primary','--t-border-radius-md','--t-spacing-2','--t-spacing-4'];
    const out = {}; for (const k of keys) out[k] = rs.getPropertyValue(k).trim(); return JSON.stringify(out);
  })()`);

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    tokens: JSON.parse(tokens),
    triggers: {
      filterClosed: JSON.parse(await captureTrigger('Filter')),
      sortClosed: JSON.parse(await captureTrigger('Sort')),
    },
    filter: await capturePopover('Filter', true),
    sort: await capturePopover('Sort', false),
  };
  result.triggers.filterOpen = result.filter.triggerActive;
  result.triggers.sortOpen = result.sort.triggerActive;

  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT} filter.found=${result.filter.found} filter.nodes=${result.filter.nodes?.length ?? 0} sort.found=${result.sort.found} sort.nodes=${result.sort.nodes?.length ?? 0}`);
  console.log('filter fieldList:', JSON.stringify(result.filter.fieldList));
  console.log('sort fieldList:', JSON.stringify(result.sort.fieldList));
  console.log('filter operator labels:', JSON.stringify(result.filter.operatorStage?.labels));
} finally {
  await session.close();
}
