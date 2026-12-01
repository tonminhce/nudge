import { openSession } from './ui-parity-cdp.mjs';
import { readFileSync } from 'node:fs';

const creds = JSON.parse(readFileSync('/tmp/nudge-dashedit-creds.json', 'utf8'));
const session = await openSession({ port: Number(process.env.CDP ?? 9397), width: 1440, height: 900 });
await session.goto(`${creds.origin}/welcome`);
await session.evaluate(`document.cookie = 'accessToken=' + ${JSON.stringify(creds.accessToken)} + '; path=/; max-age=3600';`);
await session.storage({ 'nudge.token': creds.accessToken, 'nudge.workspaceId': creds.workspaceId }).catch(() => {});
await session.goto(`${creds.origin}/object/dashboard/7a7a0000-0000-4000-8000-000000000021`);
await session.settle(9000);
await session.evaluate(`[...document.querySelectorAll('.dashboard-layout-actions button')].find((n) => n.textContent.trim() === 'Edit')?.click();`);
await session.settle(2500);

const report = await session.evaluate(`(() => {
  const item = document.querySelector('.react-grid-item:has(.widget .drag-handle)');
  const card = item.querySelector('.widget');
  const handle = item.querySelector('.widget-card-resize-handle[data-axis="se"]');
  const surface = item.querySelector('.widget-card-content') ?? card;
  const grip = card.querySelector('.drag-handle');
  const cs = (n) => { const s = getComputedStyle(n); return [s.position, s.zIndex || 'auto', s.overflow].join('/'); };
  const center = (n) => { const r = n.getBoundingClientRect(); return { x: +(r.x + r.width / 2).toFixed(1), y: +(r.y + r.height / 2).toFixed(1), r }; };
  const c = center(handle);
  const inner = { x: +(c.r.right - 4).toFixed(1), y: +(c.r.bottom - 4).toFixed(1) };
  const desc = (el) => el ? el.tagName + '|' + (el.getAttribute('class') || '') : 'none';
  return {
    item: cs(item), card: cs(card), handle: cs(handle),
    handleBox: [Math.round(c.r.x), Math.round(c.r.y), Math.round(c.r.width), Math.round(c.r.height)],
    handleAtCenter: desc(document.elementFromPoint(c.x, c.y)),
    handleAtCorner: desc(document.elementFromPoint(inner.x, inner.y)),
    surfaceClass: desc(surface),
    surface: cs(surface),
    surfaceAtHandle: desc(surface.querySelector('canvas, svg')),
    grip: cs(grip),
    surfaceStack: [...item.querySelectorAll('*')].filter((n) => { const s = getComputedStyle(n); return s.position !== 'static' && (s.zIndex !== 'auto' || s.position === 'absolute'); }).slice(0, 14).map((n) => desc(n) + ' ' + getComputedStyle(n).position + '/' + getComputedStyle(n).zIndex),
  };
})();`);
console.log(JSON.stringify(report, null, 1));
await session.close();
