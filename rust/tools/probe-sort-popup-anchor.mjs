import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.ANCHOR_ORIGIN;
const TOKEN_FILE = process.env.ANCHOR_TOKEN_FILE;
const ROUTE = process.env.ANCHOR_ROUTE ?? '/objects/people';
const OUT = process.env.ANCHOR_OUT;

if (!ORIGIN || !TOKEN_FILE || !OUT) throw new Error('ANCHOR_ORIGIN, ANCHOR_TOKEN_FILE and ANCHOR_OUT are required');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const session = await openSession({ port: 9880 + (process.pid % 40), width: 1440, height: 900 });

const SNAP = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const trigger = [...document.querySelectorAll('.record-index-toolbar-actions button')]
    .find((b) => (b.innerText ?? '').trim() === 'Sort');
  const popup = document.querySelector('.t-popover-content.record-sort-popover');
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), right: px(r.right), bottom: px(r.bottom), w: px(r.width), h: px(r.height) }; };
  return {
    trigger: trigger ? { ...box(trigger), state: trigger.getAttribute('data-state'), expanded: trigger.getAttribute('aria-expanded') } : null,
    popup: popup ? { ...box(popup), side: popup.getAttribute('data-side'), align: popup.getAttribute('data-align'), inline: popup.getAttribute('style') } : null,
  };
})()`;

const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
try {
  await session.goto(`${ORIGIN}/welcome`);
  await session.storage({
    'nudge.token': seeded.token,
    'nudge.workspaceId': seeded.workspaceId,
    'nudge.serverUrl': seeded.origin ?? ORIGIN,
    'nudge.theme': 'light',
  });
  await session.goto(`${ORIGIN}${ROUTE}`);
  await session.settle(6000);
  const center = await session.evaluate(`(() => {
    const t = [...document.querySelectorAll('.record-index-toolbar-actions button')].find((b) => (b.innerText ?? '').trim() === 'Sort');
    const r = t.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: center.x, y: center.y });
  await delay(150);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: center.x, y: center.y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: center.x, y: center.y, button: 'left', buttons: 0, clickCount: 1 });
  await delay(900);
  const onOpen = await session.evaluate(SNAP);
  await session.evaluate(`window.dispatchEvent(new Event('resize')); true`);
  await delay(400);
  const afterReposition = await session.evaluate(SNAP);
  const expectedRightAlign = onOpen.trigger ? Math.round((onOpen.trigger.right - onOpen.popup.w) * 100) / 100 : null;
  writeFileSync(OUT, JSON.stringify({ origin: ORIGIN, route: ROUTE, capturedAt: new Date().toISOString(), onOpen, afterReposition, expectedRightAlign }, null, 1));
  console.log('wrote', OUT);
  console.log('onOpen popup x', onOpen.popup?.x, 'right', onOpen.popup?.right, 'align', onOpen.popup?.align, 'trigger right', onOpen.trigger?.right);
  console.log('afterReposition popup x', afterReposition.popup?.x, 'right', afterReposition.popup?.right, 'expected', expectedRightAlign);
} finally {
  await session.close();
}
