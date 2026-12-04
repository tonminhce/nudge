import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';

if (!ORIGIN || !OUT) throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      if (await predicate()) return true;
    } catch {}
    await delay(250);
  }
  return false;
};

const realClick = async (session, expr) => {
  const pt = await session.evaluate(`(() => {
    const el = ${expr};
    if (!el) return null;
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

const STYLE_KEYS = [
  'display', 'position', 'top', 'left', 'right', 'bottom', 'inset', 'zIndex', 'width', 'height',
  'minWidth', 'maxWidth', 'maxHeight', 'padding', 'margin', 'gap', 'flexDirection', 'alignItems',
  'justifyContent', 'flex', 'boxSizing', 'overflow', 'borderRadius', 'border', 'borderTopWidth',
  'borderTopColor', 'backgroundColor', 'color', 'fontFamily', 'fontSize', 'fontWeight', 'lineHeight',
  'textAlign', 'opacity', 'boxShadow', 'backdropFilter', 'outline', 'cursor', 'whiteSpace',
  'transition', 'transitionProperty', 'transitionDuration', 'transitionTimingFunction',
  'animationName', 'animationDuration', 'animationTimingFunction', 'pointerEvents', 'visibility',
];

const PROBE = `(() => {
  const STYLE_KEYS = ${JSON.stringify(STYLE_KEYS)};
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const clsOf = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 5);
  const attrsOf = (el) => { const o = {}; for (const a of el.attributes) { if (a.name === 'style' || a.name === 'class') continue; o[a.name] = a.value.slice(0, 70); } return o; };
  const styleOf = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of STYLE_KEYS) o[k] = s[k]; return o; };
  const iconsOf = (el) => [...el.querySelectorAll('svg')].map((svg) => {
    const s = getComputedStyle(svg);
    return { cls: clsOf(svg), w: px(svg.getBoundingClientRect().width), h: px(svg.getBoundingClientRect().height), stroke: s.stroke, fill: s.fill, strokeWidth: s.strokeWidth };
  });
  const tree = (el, depth) => {
    if (!el || depth < 0) return null;
    return {
      tag: el.tagName.toLowerCase(),
      cls: clsOf(el),
      attrs: attrsOf(el),
      rect: box(el),
      style: styleOf(el),
      text: (el.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 80),
      icons: iconsOf(el),
      children: [...el.children].slice(0, 16).map((child) => tree(child, depth - 1)),
    };
  };
  const dialogs = [...document.querySelectorAll('[role="dialog"], [data-shortcuts-dialog], [class*="shortcut"]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0; });
  const active = document.activeElement;
  const rows = [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"], [data-record-id], [data-selectable-id]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.height > 15 && r.height < 90; });
  return JSON.stringify({
    url: location.pathname + location.search,
    dialogCount: dialogs.length,
    dialogs: dialogs.map((el) => tree(el, 4)),
    active: active ? { tag: active.tagName.toLowerCase(), cls: clsOf(active), attrs: attrsOf(active), style: styleOf(active) } : null,
    rowFocus: rows.slice(0, 4).map((row) => ({
      cls: clsOf(row),
      attrs: attrsOf(row),
      rect: box(row),
      style: styleOf(row),
      focusedRow: row.getAttribute('data-focused'),
      activeRow: row.getAttribute('data-active'),
    })),
  });
})()`;

const session = await openSession({
  port: 9640 + (process.pid % 60),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

try {
  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 60000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': 'light',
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
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
      await realClick(session, submit);
      await delay(2000);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000);
    await realClick(session, `document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(700);
    await realClick(session, submit);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 60000);
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  await wait(async () => await session.evaluate('Boolean(document.querySelector("button"))'), 90000);
  await wait(
    async () => await session.evaluate(`Boolean([...document.querySelectorAll(".record-table-row, .table-row, tr, [role=\\"row\\"], [data-selectable-id]")].find((el) => { const r = el.getBoundingClientRect(); return r.height > 15 && r.height < 90; }))`),
    90000,
  );
  await session.settle(3000);

  const steps = [];
  const record = async (name) => {
    const state = JSON.parse(await session.evaluate(PROBE));
    steps.push({ name, state });
    console.log(name.padEnd(18), 'dialogs=', state.dialogCount, 'active=', JSON.stringify(state.active?.cls));
  };

  await record('idle');

  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: '?', code: 'Slash', windowsVirtualKeyCode: 191, modifiers: 8 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: '?', code: 'Slash', windowsVirtualKeyCode: 191, modifiers: 8 });
  await delay(900);
  await record('shift-slash');
  await writeFileSync(OUT.replace(/\.json$/, '-dialog.png'), await session.tab.screenshot());

  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await delay(800);
  await record('after-escape');

  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await delay(600);
  await record('arrow-down');

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    steps,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  console.log(`${TARGET} wrote ${OUT}`);
} finally {
  await session.close();
}
