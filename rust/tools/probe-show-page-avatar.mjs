import { readFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'nudge';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const ROW = process.env.CAPTURE_ROW ?? 'Bob Diaz';

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try { if (await predicate()) return true; } catch {}
    await delay(250);
  }
  return false;
};

const session = await openSession({ port: 9612 + (process.pid % 7), width: 1440, height: 900 });

const centerOf = async (expr) => await session.evaluate(`(() => {
  const el = ${expr};
  if (!el) return null;
  el.scrollIntoView({ block: 'center', inline: 'center' });
  const r = el.getBoundingClientRect();
  if (r.width === 0 && r.height === 0) return null;
  return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
})()`);

const clickAt = async (pt) => await session.evaluate(`(() => {
  const target = document.elementFromPoint(${pt.x}, ${pt.y});
  if (!target) return false;
  const opts = { bubbles: true, cancelable: true, view: window, clientX: ${pt.x}, clientY: ${pt.y}, button: 0 };
  target.dispatchEvent(new PointerEvent('pointerover', opts));
  target.dispatchEvent(new MouseEvent('mouseover', opts));
  target.dispatchEvent(new PointerEvent('pointerdown', opts));
  target.dispatchEvent(new MouseEvent('mousedown', opts));
  target.dispatchEvent(new PointerEvent('pointerup', opts));
  target.dispatchEvent(new MouseEvent('mouseup', opts));
  target.dispatchEvent(new MouseEvent('click', opts));
  target.click?.();
  return true;
})()`);

const clickExpr = async (expr) => {
  const raw = await centerOf(expr);
  if (!raw) return false;
  return await clickAt(JSON.parse(raw));
};

const ROW_EXPR = `(() => {
  const wanted = ${JSON.stringify(ROW)};
  const nodes = [...document.querySelectorAll('a[href], [role=row], tr, td, th, span, div, p')];
  return nodes
    .map((el) => ({ el, text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim() }))
    .filter(({ text }) => text === wanted)
    .sort((a, b) => a.el.children.length - b.el.children.length)[0]?.el ?? null;
})()`;

const AVATAR_EXPR = `(() => {
  const panel = document.querySelector('[data-side-panel]');
  if (!panel) return JSON.stringify({ panel: false });
  const el = panel.querySelector('.t-avatar-root, [class*="root_1bbob"]');
  if (!el) return JSON.stringify({ panel: true, avatar: false });
  const fb = el.querySelector('[class*="fallback"]');
  const rect = (n) => { const r = n.getBoundingClientRect(); return { w: Math.round(r.width), h: Math.round(r.height), x: Math.round(r.x), y: Math.round(r.y) }; };
  const s = getComputedStyle(el);
  return JSON.stringify({
    panel: true,
    avatar: true,
    tag: el.tagName.toLowerCase(),
    cls: String(el.getAttribute('class') ?? '').slice(0, 70),
    aria: el.getAttribute('aria-label'),
    style: (el.getAttribute('style') ?? '').replace(/\\s+/g, ' '),
    fontWeight: s.fontWeight,
    rect: rect(el),
    fallbackCls: fb ? String(fb.getAttribute('class') ?? '').slice(0, 70) : null,
    fallbackText: fb ? (fb.textContent ?? '').trim() : null,
    fallbackStyle: fb ? (fb.getAttribute('style') ?? '').replace(/\\s+/g, ' ') : null,
    fallbackRect: fb ? rect(fb) : null,
  });
})()`;

try {
  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync('/tmp/nudge-token-3010.json', 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 60000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': 'light',
    });
    await session.goto(`${ORIGIN}/objects/people`);
  } else {
    const creds = JSON.parse(readFileSync('/tmp/nudge-ref-creds.json', 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 30000);
    await delay(3500);
    const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await clickExpr(gate)) await delay(2500);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 40000);
    await clickExpr(`([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`);
    await session.insertText(creds.email);
    await delay(700);
    const submit = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await clickExpr(submit);
    await delay(2000);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000);
    await clickExpr(`document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(700);
    await clickExpr(submit);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 60000);
    await delay(2500);
    await session.goto(`${ORIGIN}/objects/people`);
  }

  await wait(async () => await session.evaluate(`Boolean(${ROW_EXPR})`), 90000);
  await session.settle(1200);
  await clickExpr(ROW_EXPR);
  await wait(async () => await session.evaluate('Boolean(document.querySelector("[data-side-panel]"))'), 9000);
  await delay(3000);
  console.log(TARGET, await session.evaluate(AVATAR_EXPR));
} finally {
  await session.close();
}
