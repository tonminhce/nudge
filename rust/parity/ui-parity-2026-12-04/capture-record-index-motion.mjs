import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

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

const PROBE = `(() => {
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const clsOf = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 4);
  const motion = (el) => {
    if (!el) return null;
    const s = getComputedStyle(el);
    return {
      cls: clsOf(el),
      rect: box(el),
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      transitionTimingFunction: s.transitionTimingFunction,
      transitionDelay: s.transitionDelay,
      animationName: s.animationName,
      animationDuration: s.animationDuration,
      animationTimingFunction: s.animationTimingFunction,
      animationIterationCount: s.animationIterationCount,
      backgroundColor: s.backgroundColor,
      color: s.color,
      opacity: s.opacity,
      cursor: s.cursor,
      outline: s.outline,
    };
  };
  const byText = (re) => {
    const found = [...document.querySelectorAll('button, [role="button"]')].find((el) => re.test((el.textContent ?? '').trim()) && el.getBoundingClientRect().width > 0);
    if (!found) return null;
    return found.tagName === 'BUTTON' ? found : (found.querySelector('button') ?? found);
  };
  const visible = (el) => el && el.getBoundingClientRect().width > 0 && el.getBoundingClientRect().height > 0;
  const headerCell = [...document.querySelectorAll('.record-header-cell, [role="columnheader"], th')].find(visible) ?? null;
  const row = [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"], [data-record-id], [data-selectable-id]')].find((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }) ?? null;
  const cell = row ? (row.querySelector('.record-table-cell, .table-cell, td, [role="cell"]') ?? null) : null;
  const skeleton = document.querySelector('.record-loading [data-empty-state], .record-skeleton, [data-skeleton], .skeleton');
  const tokens = {};
  const themed = document.querySelector('.light, .dark') ?? document.documentElement;
  const rs = getComputedStyle(themed);
  for (const key of [
    '--t-animation-duration-instant', '--t-animation-duration-fast', '--t-animation-duration-normal', '--t-animation-duration-slow',
    '--t-icon-size-sm', '--t-icon-size-md', '--t-icon-size-lg', '--t-icon-stroke-sm', '--t-icon-stroke-md', '--t-icon-stroke-lg',
    '--t-font-size-xs', '--t-font-size-sm', '--t-font-size-md', '--t-font-weight-regular', '--t-font-weight-medium', '--t-font-weight-semi-bold',
    '--t-text-line-height-md', '--t-border-radius-sm', '--t-border-radius-md', '--t-border-radius-lg',
    '--t-background-transparent-primary', '--t-background-transparent-secondary', '--t-background-transparent-medium', '--t-background-transparent-light', '--t-background-transparent-lighter',
    '--t-font-color-primary', '--t-font-color-secondary', '--t-font-color-tertiary', '--t-font-color-light',
    '--t-background-primary', '--t-background-secondary', '--t-background-tertiary',
    '--t-border-color-light', '--t-border-color-medium', '--t-blur-medium', '--t-box-shadow-strong',
    '--t-spacing-1', '--t-spacing-2', '--t-spacing-4',
  ]) {
    tokens[key] = rs.getPropertyValue(key).trim();
  }
  return JSON.stringify({
    tokens,
    filterButton: motion(byText(/^filter$/i)),
    sortButton: motion(byText(/^sort$/i)),
    optionsButton: motion(byText(/^options$/i)),
    headerCell: motion(headerCell),
    row: motion(row),
    cell: motion(cell),
    skeleton: motion(skeleton),
    rowCandidates: [...document.querySelectorAll('.record-table-row, .table-row, tr, [role=\"row\"]')].slice(0, 6).map((el) => ({ cls: clsOf(el), rect: box(el), transitionProperty: getComputedStyle(el).transitionProperty, transitionDuration: getComputedStyle(el).transitionDuration, backgroundColor: getComputedStyle(el).backgroundColor })),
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
    async () => await session.evaluate(`Boolean([...document.querySelectorAll(".record-table-row, .table-row, tr, [role=\"row\"]")].find((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }))`),
    90000,
  );
  await session.settle(9000);

  const idle = JSON.parse(await session.evaluate(PROBE));

  const hoverTarget = `([...document.querySelectorAll('button, [role="button"]')].find((el) => /^filter$/i.test((el.textContent ?? '').trim()) && el.getBoundingClientRect().width > 0))`;
  const point = await session.evaluate(`(() => {
    const el = ${hoverTarget};
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`);
  let hovered = null;
  if (point) {
    const { x, y } = JSON.parse(point);
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    await delay(400);
    hovered = JSON.parse(await session.evaluate(PROBE));
  }

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    idle,
    hovered,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT}`);
  for (const key of ['filterButton', 'sortButton', 'optionsButton', 'headerCell', 'row', 'cell', 'skeleton']) {
    const idleNode = idle[key];
    const hoverNode = hovered?.[key];
    console.log(key.padEnd(14), 'idle=', idleNode ? `${idleNode.transitionProperty} ${idleNode.transitionDuration} ${idleNode.transitionTimingFunction} bg=${idleNode.backgroundColor}` : 'none');
    if (hoverNode && idleNode && hoverNode.backgroundColor !== idleNode.backgroundColor) {
      console.log(' '.repeat(15), 'hover bg=', hoverNode.backgroundColor, 'cursor=', hoverNode.cursor);
    }
  }
} finally {
  await session.close();
}
