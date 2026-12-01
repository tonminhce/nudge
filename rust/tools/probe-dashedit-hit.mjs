import { openSession } from './ui-parity-cdp.mjs';
import { readFileSync } from 'node:fs';

const creds = JSON.parse(readFileSync('/tmp/nudge-dashedit-creds.json', 'utf8'));
const session = await openSession({
  port: Number(process.env.CDP ?? 9381),
  width: 1440,
  height: 900,
});
const logs = [];
session.onMessage((msg) => {
  if (msg.method === 'Runtime.exceptionThrown') {
    logs.push('EXCEPTION: ' + JSON.stringify(msg.params.exceptionDetails?.exception?.description ?? msg.params.exceptionDetails?.text).slice(0, 300));
  }
});

const point = async (sel) =>
  session.evaluate(`(() => {
    const n = document.querySelector(${JSON.stringify(sel)});
    if (!n) return null;
    const r = n.getBoundingClientRect();
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height });
  })();`).then((raw) => (raw ? JSON.parse(raw) : null));

const mouse = (type, at, buttons = 0) =>
  session.cdp('Input.dispatchMouseEvent', {
    type,
    x: at?.x ?? 0,
    y: at?.y ?? 0,
    button: buttons ? 'left' : 'none',
    buttons,
    clickCount: buttons ? 1 : 0,
  });

await session.goto(`${creds.origin}/welcome`);
await session.evaluate(`document.cookie = 'accessToken=' + ${JSON.stringify(creds.accessToken)} + '; path=/; max-age=3600';`);
await session.storage({ 'nudge.token': creds.accessToken, 'nudge.workspaceId': creds.workspaceId }).catch(() => {});
await session.goto(`${creds.origin}/object/dashboard/7a7a0000-0000-4000-8000-000000000021`);
await session.settle(9000);
await session.evaluate(`[...document.querySelectorAll('.dashboard-layout-actions button')].find((n) => n.textContent.trim() === 'Edit')?.click();`);
await session.settle(2500);

const structure = await session.evaluate(`(() => {
  const item = document.querySelector('.react-grid-item');
  const card = item?.querySelector('.widget');
  const grip = card?.querySelector('.drag-handle');
  const rects = (n) => { if (!n) return null; const r = n.getBoundingClientRect(); return [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)]; };
  const gripRect = rects(grip);
  const hit = gripRect ? document.elementFromPoint(gripRect[0] + gripRect[2] / 2, gripRect[1] + gripRect[3] / 2) : null;
  return {
    itemClass: item?.className ?? null,
    itemStyle: item?.getAttribute('style') ?? null,
    itemParentClass: item?.parentElement?.className ?? null,
    cardClass: card?.className ?? null,
    grip: gripRect,
    gripState: grip?.getAttribute('data-state') ?? null,
    gripPointerEvents: grip ? getComputedStyle(grip).pointerEvents : null,
    hitTag: hit ? hit.tagName + '.' + hit.className : null,
    handleHost: document.querySelector('.widget-card-resize-handle')?.parentElement?.className ?? null,
    removeHost: document.querySelector('.widget-card-remove')?.parentElement?.className ?? null,
    overlayPointerEvents: getComputedStyle(document.querySelector('.page-layout-grid-overlay')).pointerEvents,
    overlayZ: getComputedStyle(document.querySelector('.page-layout-grid-overlay')).zIndex,
    gridZ: getComputedStyle(document.querySelector('.page-layout-grid')).zIndex,
  };
})();`);
console.log('structure:', JSON.stringify(structure, null, 1));

const gripCenter = await point('.react-grid-item .widget .drag-handle');
await mouse('mouseMoved', gripCenter);
await session.settle(500);
const hovered = await session.evaluate(`(() => {
  const n = document.querySelector('.react-grid-item .widget');
  const hit = document.elementFromPoint(${gripCenter.x}, ${gripCenter.y});
  return {
    cardClass: n?.className ?? null,
    dragging: [...document.querySelectorAll('.react-grid-item')].map((i) => i.className).slice(0, 3),
    hit: hit ? hit.tagName + '.' + hit.className : null,
    gripState: document.querySelector('.react-grid-item .widget .drag-handle')?.getAttribute('data-state'),
  };
})();`);
console.log('hovered:', JSON.stringify(hovered));

const startStyle = await session.evaluate(`document.querySelector('.react-grid-item')?.getAttribute('style')`);
await mouse('mousePressed', gripCenter, 1);
await session.settle(200);
const midPress = await session.evaluate(`(() => ({
  dragging: [...document.querySelectorAll('.react-draggable-dragging')].length,
  dataDragging: [...document.querySelectorAll('[data-dragging]')].map((n) => n.className + '=' + n.getAttribute('data-dragging')),
}))();`);
for (let i = 1; i <= 12; i += 1) {
  await mouse('mouseMoved', { x: gripCenter.x + i * 12, y: gripCenter.y + i * 10 }, 1);
}
await session.settle(400);
const during = await session.evaluate(`(() => ({
  dragging: [...document.querySelectorAll('.react-draggable-dragging')].length,
  firstStyle: document.querySelector('.react-grid-item')?.getAttribute('style'),
  dataDragging: [...document.querySelectorAll('[data-dragging]')].map((n) => n.getAttribute('data-dragging')),
}))();`);
await mouse('mouseReleased', { x: gripCenter.x + 144, y: gripCenter.y + 120 });
await session.settle(900);
const after = await session.evaluate(`(() => ({
  firstStyle: document.querySelector('.react-grid-item')?.getAttribute('style'),
  dragging: [...document.querySelectorAll('.react-draggable-dragging')].length,
  gridLines: (() => { const s = getComputedStyle(document.querySelector('.react-grid-item')); return [s.gridRowStart, s.gridColumnStart, s.gridRowEnd, s.gridColumnEnd].join('/'); })(),
}))();`);
console.log('midPress:', JSON.stringify(midPress));
console.log('during:', JSON.stringify(during));
console.log('after:', JSON.stringify(after), 'startStyle:', startStyle);
console.log('logs:', logs.slice(-6).join(' || '));
await session.close();
