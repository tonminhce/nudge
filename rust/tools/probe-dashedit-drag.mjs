import { openSession } from './ui-parity-cdp.mjs';
import { readFileSync } from 'node:fs';

const creds = JSON.parse(readFileSync('/tmp/nudge-dashedit-creds.json', 'utf8'));
const session = await openSession({
  port: Number(process.env.CDP ?? 9383),
  width: 1440,
  height: 900,
});
const logs = [];
session.onMessage((msg) => {
  if (msg.method === 'Runtime.exceptionThrown') {
    logs.push('EXCEPTION: ' + JSON.stringify(msg.params.exceptionDetails?.exception?.description ?? msg.params.exceptionDetails?.text).slice(0, 300));
  }
});

const mouse = (type, at, buttons = 0) =>
  session.cdp('Input.dispatchMouseEvent', {
    type,
    x: Math.round(at.x),
    y: Math.round(at.y),
    button: buttons ? 'left' : 'none',
    buttons,
    clickCount: buttons ? 1 : 0,
  });

const read = (expr) => session.evaluate(`(() => { ${expr} })();`);

await session.goto(`${creds.origin}/welcome`);
await session.evaluate(`document.cookie = 'accessToken=' + ${JSON.stringify(creds.accessToken)} + '; path=/; max-age=3600';`);
await session.storage({ 'nudge.token': creds.accessToken, 'nudge.workspaceId': creds.workspaceId }).catch(() => {});
await session.goto(`${creds.origin}/object/dashboard/7a7a0000-0000-4000-8000-000000000021`);
await session.settle(9000);
await session.evaluate(`[...document.querySelectorAll('.dashboard-layout-actions button')].find((n) => n.textContent.trim() === 'Edit')?.click();`);
await session.settle(2500);

const pick = await read(`
  const items = [...document.querySelectorAll('.react-grid-item')];
  const index = items.findIndex((i) => i.querySelector('.widget .drag-handle'));
  const item = items[index];
  if (!item) return { error: 'NO_GRIP_ITEM' };
  const grip = item.querySelector('.widget .drag-handle');
  const r = grip.getBoundingClientRect();
  window.__index = index;
  window.__events = [];
  for (const type of ['pointerdown','pointermove','pointerup','pointercancel','mousedown','mousemove','mouseup']) {
    window.addEventListener(type, () => { window.__events.push(type); }, true);
  }
  return {
    index,
    count: items.length,
    id: item.querySelector('.widget')?.getAttribute('data-widget-id'),
    style: item.getAttribute('style'),
    grip: { x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height },
    hit: (() => { const h = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return h ? h.tagName + '|' + (h.getAttribute('class') || '') : null; })(),
    cardClass: item.querySelector('.widget')?.className,
    cardAttrs: item.querySelector('.widget')?.getAttributeNames(),
    handles: item.querySelectorAll('.widget-card-resize-handle').length,
    removeHost: item.querySelector('.widget-card-remove')?.parentElement?.className ?? null,
  };
`);
console.log('pick:', JSON.stringify(pick, null, 1));

const origin = pick.grip;
await mouse('mouseMoved', origin);
await session.settle(400);
await mouse('mousePressed', origin, 1);
await session.settle(300);
const downState = await read(`
  const item = document.querySelectorAll('.react-grid-item')[window.__index];
  return {
    classes: { item: item.className, card: item.querySelector('.widget')?.className },
    cardData: item.querySelector('.widget')?.getAttributeNames(),
    dragging: Boolean(document.querySelector('.react-draggable-dragging')),
    style: item.getAttribute('style'),
    events: window.__events.slice(-4),
  };
`);
for (let i = 1; i <= 15; i += 1) {
  await mouse('mouseMoved', { x: origin.x + i * 10, y: origin.y + i * 8 }, 1);
  await new Promise((r) => setTimeout(r, 20));
}
await session.settle(400);
const moved = await read(`
  const item = document.querySelectorAll('.react-grid-item')[window.__index];
  const s = getComputedStyle(item);
  return {
    style: item.getAttribute('style'),
    gridLines: [s.gridRowStart, s.gridColumnStart, s.gridRowEnd, s.gridColumnEnd].join('/'),
    dragging: Boolean(document.querySelector('.react-draggable-dragging')),
    placeholder: document.querySelector('.react-grid-placeholder')?.getAttribute('style') ?? null,
    events: window.__events.length,
  };
`);
await mouse('mouseReleased', { x: origin.x + 150, y: origin.y + 120 });
await session.settle(1200);
const released = await read(`
  const item = document.querySelectorAll('.react-grid-item')[window.__index];
  const s = getComputedStyle(item);
  return {
    style: item.getAttribute('style'),
    gridLines: [s.gridRowStart, s.gridColumnStart, s.gridRowEnd, s.gridColumnEnd].join('/'),
    dragging: Boolean(document.querySelector('.react-draggable-dragging')),
    cardAttrs: item.querySelector('.widget')?.getAttributeNames(),
    events: window.__events.filter((e) => e.startsWith('pointer')).reduce((acc, e) => (acc[e] = (acc[e] || 0) + 1, acc), {}),
  };
`);
console.log('down:', JSON.stringify(downState));
console.log('moved:', JSON.stringify(moved));
console.log('released:', JSON.stringify(released));
console.log('logs:', logs.slice(-6).join(' || '));
await session.close();
