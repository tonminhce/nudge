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

const PROBE = `(() => {
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const clsOf = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 5);
  const attrsOf = (el) => { const o = {}; for (const a of el.attributes) { if (a.name === 'style' || a.name === 'class') continue; o[a.name] = a.value.slice(0, 60); } return o; };
  const styleOf = (el) => { const s = getComputedStyle(el); return {
    position: s.position, zIndex: s.zIndex, opacity: s.opacity, transform: s.transform, transition: s.transition,
    background: s.backgroundColor, boxShadow: s.boxShadow, borderRadius: s.borderRadius, height: s.height,
    outline: s.outline, cursor: s.cursor, display: s.display, pointerEvents: s.pointerEvents,
  }; };
  const rows = [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"], [data-record-id], [data-selectable-id]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.height > 15 && r.height < 90; });
  const rowInfo = rows.map((el) => ({
    cls: clsOf(el),
    attrs: attrsOf(el),
    rect: box(el),
    style: styleOf(el),
    text: (el.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 30),
    handles: [...el.querySelectorAll('[class*="drag"], [data-testid*="drag"], [data-dnd-drag-handle], [draggable="true"]')]
      .map((h) => ({ cls: clsOf(h), attrs: attrsOf(h), rect: box(h), style: styleOf(h) })),
  }));
  const indicators = [...document.querySelectorAll('[class*="drop"], [class*="indicator"], [class*="seam"], [data-dnd-drop-target], [data-drop-target], [class*="drag-overlay"], [class*="ghost"]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0; })
    .map((el) => ({ cls: clsOf(el), attrs: attrsOf(el), rect: box(el), style: styleOf(el) }));
  const active = document.activeElement;
  return JSON.stringify({
    url: location.pathname + location.search,
    rowCount: rows.length,
    rows: rowInfo,
    indicators,
    active: active ? { tag: active.tagName.toLowerCase(), cls: clsOf(active), attrs: attrsOf(active), style: styleOf(active) } : null,
    bodyCursor: getComputedStyle(document.body).cursor,
  });
})()`;

const session = await openSession({
  port: 9640 + (process.pid % 60),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

const requests = [];
session.onMessage((message) => {
  if (message.method === 'Network.requestWillBeSent') {
    const request = message.params.request;
    if (request.method !== 'GET') {
      requests.push({ method: request.method, url: request.url, postData: (request.postData ?? '').slice(0, 400) });
    }
  }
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
    console.log(name.padEnd(16), 'rows=', state.rowCount, 'indicators=', state.indicators.length, 'handles=', state.rows[0]?.handles?.length ?? 0);
  };

  await record('idle');

  const handle = await session.evaluate(`(() => {
    const rows = [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"], [data-record-id], [data-selectable-id]')]
      .filter((el) => { const r = el.getBoundingClientRect(); return r.height > 15 && r.height < 90; });
    const row = rows[0];
    if (!row) return null;
    const handle = row.querySelector('[class*="drag"], [data-testid*="drag"], [data-dnd-drag-handle], [draggable="true"]');
    if (!handle) return null;
    const r = handle.getBoundingClientRect();
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height, cls: (handle.getAttribute('class') ?? '') });
  })()`);
  console.log('handle:', handle);

  if (handle) {
    const { x, y } = JSON.parse(handle);
    const rows = JSON.parse(await session.evaluate(PROBE)).rows;
    const last = rows[rows.length - 1];
    const targetY = last.rect.y + last.rect.h + 6;
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
    await delay(120);
    await record('pointerdown');
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y: Math.round(targetY), button: 'left', buttons: 1 });
    await delay(400);
    await record('dragging');
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y: Math.round(targetY), button: 'left', buttons: 1 });
    await delay(300);
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y: Math.round(targetY), button: 'left', buttons: 0, clickCount: 1 });
    await delay(1500);
    await record('after-drop');
  }

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    handle,
    steps,
    nonGetRequests: requests,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '-after.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT}`);
  console.log('non-GET requests:', JSON.stringify(requests.map((r) => `${r.method} ${r.url.replace(ORIGIN, '')} ${r.postData.slice(0, 160)}`)));
} finally {
  await session.close();
}
