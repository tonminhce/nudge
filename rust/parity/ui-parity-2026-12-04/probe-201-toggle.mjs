import { openSession } from '../../tools/ui-parity-cdp.mjs';

const ORIGIN = process.env.PROBE_ORIGIN ?? 'http://127.0.0.1:3089';
const TOKEN_FILE = process.env.PROBE_TOKEN ?? '/tmp/ui-parity-port-token-3089.json';
const seeded = JSON.parse((await import('node:fs')).readFileSync(TOKEN_FILE, 'utf8'));
const delay = (ms) => new Promise((r) => setTimeout(r, ms));

const session = await openSession({ port: 9780, width: 1440, height: 900 });
const at = async (expr) => {
  const pt = await session.evaluate(`(() => { const el = ${expr}; if (!el) return null;
    const r = el.getBoundingClientRect(); if (!r.width) return null;
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 }); })()`);
  return pt ? JSON.parse(pt) : null;
};
const click = async (p) => {
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: p.x, y: p.y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: p.x, y: p.y, button: 'left', clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: p.x, y: p.y, button: 'left', clickCount: 1 });
};
const STATE = `(() => {
  const aside = document.querySelector('aside');
  const btn = [...document.querySelectorAll('button')].find((b) => /collapse sidebar|expand sidebar/i.test(b.getAttribute('aria-label') ?? ''));
  const r = btn ? btn.getBoundingClientRect() : null;
  const hit = r ? document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) : null;
  return JSON.stringify({
    asideCls: aside ? aside.className : null,
    asideW: aside ? Math.round(aside.getBoundingClientRect().width) : null,
    label: btn ? btn.getAttribute('aria-label') : null,
    btnRect: r ? { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width) } : null,
    disabled: btn ? Boolean(btn.disabled) || btn.getAttribute('aria-disabled') : null,
    pointerEvents: btn ? getComputedStyle(btn).pointerEvents : null,
    hit: hit ? hit.tagName.toLowerCase() + '.' + (hit.getAttribute('class') ?? '').split(/\\s+/)[0] : null,
    hitLabel: hit && hit.closest('button') ? hit.closest('button').getAttribute('aria-label') : null,
  });
})()`;

try {
  await session.goto(`${ORIGIN}/welcome`);
  await delay(1500);
  await session.storage({
    'nudge.token': seeded.token,
    'nudge.workspaceId': seeded.workspaceId,
    'nudge.serverUrl': ORIGIN,
    'nudge.theme': 'light',
  });
  await session.goto(`${ORIGIN}/objects/people`);
  await delay(9000);
  console.log('start   ', await session.evaluate(STATE));
  let p = await at(`([...document.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') ?? '') === 'Collapse sidebar'))`);
  console.log('collapse_target', JSON.stringify(p));
  await click(p);
  await delay(2000);
  console.log('collapsed', await session.evaluate(STATE));
  p = await at(`([...document.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') ?? '') === 'Expand sidebar'))`);
  console.log('expand_target', JSON.stringify(p));
  await click(p);
  await delay(2500);
  console.log('after1  ', await session.evaluate(STATE));
  const p2 = await at(`([...document.querySelectorAll('button')].find((b) => /expand sidebar/i.test(b.getAttribute('aria-label') ?? '')))`);
  if (p2) await click(p2);
  await delay(2500);
  console.log('after2  ', await session.evaluate(STATE));
  const btn = await at(`([...document.querySelectorAll('button')].find((b) => /expand sidebar|collapse sidebar/i.test(b.getAttribute('aria-label') ?? '')))`);
  if (btn) {
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
    await delay(2500);
    console.log('afterKey', await session.evaluate(STATE));
  }
} finally {
  await session.close();
}
