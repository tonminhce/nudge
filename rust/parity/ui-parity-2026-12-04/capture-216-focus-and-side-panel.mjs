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

const FOCUS_PROBE = `(() => {
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const clsOf = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 4);
  const active = document.activeElement;
  const items = [...document.querySelectorAll('[data-dropdown-item], [data-dropdown-option-item], [role="option"], .record-column-add-option')];
  return JSON.stringify({
    url: location.pathname + location.search,
    focus: active ? { tag: active.tagName.toLowerCase(), cls: clsOf(active), ariaLabel: active.getAttribute('aria-label'), role: active.getAttribute('role'), tabindex: active.getAttribute('tabindex'), placeholder: active.getAttribute('placeholder'), rect: box(active) } : null,
    items: items.slice(0, 12).map((el) => ({ tag: el.tagName.toLowerCase(), cls: clsOf(el), tabindex: el.getAttribute('tabindex'), ariaLabel: el.getAttribute('aria-label'), text: (el.textContent ?? '').trim().slice(0, 24) })),
    itemTabindexTally: {
      zero: items.filter((el) => el.getAttribute('tabindex') === '0').length,
      minus1: items.filter((el) => el.getAttribute('tabindex') === '-1').length,
    },
    overlay: (() => {
      const panel = document.querySelector('[data-side-panel]');
      if (!panel) return null;
      const s = getComputedStyle(panel);
      return { cls: clsOf(panel), position: s.position, inset: s.inset, zIndex: s.zIndex, width: s.width, height: s.height, rect: box(panel) };
    })(),
    sidePanelPresent: Boolean(document.querySelector('[data-side-panel]')),
  });
})()`;

const ADD_COLUMN_TRIGGER = `([...document.querySelectorAll('[aria-label], button, [role="button"]')]
  .find((el) => (/add column/i.test(el.getAttribute('aria-label') ?? '') || /^add column$/i.test((el.textContent ?? '').trim()))
    && el.getBoundingClientRect().width > 0))`;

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
    async () => await session.evaluate(`Boolean([...document.querySelectorAll(".record-table-row, .table-row, tr, [role=\\"row\\"]")].find((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }))`),
    90000,
  );
  await session.settle(4000);

  const idle = JSON.parse(await session.evaluate(FOCUS_PROBE));

  const opened = await realClick(session, ADD_COLUMN_TRIGGER);
  await delay(1200);
  const addColumnOpen = JSON.parse(await session.evaluate(FOCUS_PROBE));

  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await delay(400);
  const afterArrowDown = JSON.parse(await session.evaluate(FOCUS_PROBE));

  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await delay(600);

  const recordLinkClicked = await realClick(
    session,
    `(() => { const row = [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"], [data-record-id], [data-selectable-id]')].find((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }); if (!row) return null; const link = row.querySelector('a'); return link ?? row; })()`,
  );
  await delay(1500);
  const sidePanel = JSON.parse(await session.evaluate(FOCUS_PROBE));

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    opened,
    idle,
    addColumnOpen,
    afterArrowDown,
    recordLinkClicked,
    sidePanel,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT}`);
  console.log('idle focus     :', JSON.stringify(idle.focus));
  console.log('addcol opened  :', JSON.stringify(addColumnOpen.focus));
  console.log('after ArrowDown:', JSON.stringify(afterArrowDown.focus));
  console.log('item tabindex  :', JSON.stringify(afterArrowDown.itemTabindexTally));
  console.log('url after open :', afterArrowDown.url);
  console.log('side panel     :', JSON.stringify(sidePanel.overlay), 'url=', sidePanel.url, 'clicked=', recordLinkClicked);
} finally {
  await session.close();
}
