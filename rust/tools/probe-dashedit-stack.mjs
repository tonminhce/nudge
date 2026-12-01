import { openSession } from './ui-parity-cdp.mjs';
import { readFileSync } from 'node:fs';

const creds = JSON.parse(readFileSync('/tmp/nudge-dashedit-creds.json', 'utf8'));
const session = await openSession({ port: Number(process.env.CDP ?? 9387), width: 1440, height: 900 });
const read = (expr) => session.evaluate(`(() => { ${expr} })();`);
const at = (x, y) => read(`
  const h = document.elementFromPoint(${x}, ${y});
  return h ? [h.tagName, h.getAttribute('class') || '', (h.closest('.react-grid-item') ? 'in-item' : 'not-in-item'), (h.closest('.page-layout-grid-cell') ? 'in-cell' : 'not-in-cell')].join('|') : 'none';
`);

await session.goto(`${creds.origin}/welcome`);
await session.evaluate(`document.cookie = 'accessToken=' + ${JSON.stringify(creds.accessToken)} + '; path=/; max-age=3600';`);
await session.storage({ 'nudge.token': creds.accessToken, 'nudge.workspaceId': creds.workspaceId }).catch(() => {});
await session.goto(`${creds.origin}/object/dashboard/7a7a0000-0000-4000-8000-000000000021`);
await session.settle(9000);
await session.evaluate(`[...document.querySelectorAll('.dashboard-layout-actions button')].find((n) => n.textContent.trim() === 'Edit')?.click();`);
await session.settle(2500);

const geo = await read(`
  const item = document.querySelector('.react-grid-item:has(.widget .drag-handle)');
  const card = item.querySelector('.widget');
  const grip = card.querySelector('.drag-handle');
  const rect = (n) => { const r = n.getBoundingClientRect(); return { x: +(r.x + r.width / 2).toFixed(1), y: +(r.y + r.height / 2).toFixed(1), w: r.width, h: r.height }; };
  const cs = (n) => { const s = getComputedStyle(n); return { position: s.position, z: s.zIndex, pe: s.pointerEvents }; };
  const cr = card.getBoundingClientRect();
  const title = card.querySelector('.widget-card-header');
  const overlay = document.querySelector('.page-layout-grid-overlay');
  const grid = document.querySelector('.page-layout-grid');
  return JSON.stringify({
    item: cs(item), card: cs(card), overlay: cs(overlay), grid: cs(grid),
    cardCenter: rect(card),
    cardLeft: { x: +(cr.x + 12).toFixed(1), y: +(cr.y + cr.height / 2).toFixed(1) },
    headerCenter: title ? rect(title) : null,
    grip: rect(grip),
    handles: [...item.querySelectorAll('.widget-card-resize-handle')].map((h) => h.getAttribute('data-axis') + ':' + JSON.stringify((() => { const r = h.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; })()) + ':' + getComputedStyle(h).display),
    remove: (() => { const n = item.querySelector('.widget-card-remove'); return n ? [n.getAttribute('data-visible'), getComputedStyle(n).width, getComputedStyle(n).opacity].join('/') : null; })(),
  });
`);
const g = JSON.parse(geo);
console.log('computed:', JSON.stringify(g, null, 1));
console.log('hit cardCenter:', await at(g.cardCenter.x, g.cardCenter.y));
console.log('hit cardLeft:', await at(g.cardLeft.x, g.cardLeft.y));
console.log('hit header:', g.headerCenter ? await at(g.headerCenter.x, g.headerCenter.y) : 'no header');
console.log('hit grip:', await at(g.grip.x, g.grip.y));

await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: g.cardCenter.x, y: g.cardCenter.y, button: 'none', buttons: 0, clickCount: 0 });
await session.settle(700);
console.log('after real hover at cardCenter:', JSON.stringify(await read(`
  const item = document.querySelector('.react-grid-item:has(.widget .drag-handle)');
  return {
    hovered: [...document.querySelectorAll('.widget-card-remove')].map((n) => n.getAttribute('data-visible')).join(','),
    handleDisplay: getComputedStyle(item.querySelector('.widget-card-resize-handle[data-axis="se"]')).display,
    handleBox: (() => { const r = item.querySelector('.widget-card-resize-handle[data-axis="se"]').getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; })(),
    removeBox: (() => { const r = item.querySelector('.widget-card-remove').getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; })(),
  };
`)));
await session.close();
