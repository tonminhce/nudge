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
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 4);
  const toggle = [...document.querySelectorAll('button')].find((el) =>
    /collapse sidebar|expand sidebar/i.test(el.getAttribute('aria-label') ?? '') && el.getBoundingClientRect().width > 0);
  const rail = toggle ? (toggle.closest('aside,nav') || toggle.parentElement) : null;
  const stack = rail ? [rail, ...rail.querySelectorAll('*')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && r.x < 48 && r.y < 48;
  }).slice(0, 8).map((el) => ({ tag: el.tagName.toLowerCase(), cls: cls(el), rect: box(el), z: getComputedStyle(el).zIndex, pos: getComputedStyle(el).position })) : [];
  let hit = null;
  if (toggle) {
    const r = toggle.getBoundingClientRect();
    const at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    hit = at ? { tag: at.tagName.toLowerCase(), cls: cls(at), label: at.getAttribute('aria-label'), isToggle: at === toggle || toggle.contains(at) } : null;
  }
  const visible = [...document.querySelectorAll('button')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.x < 260; })
    .map((el) => ({ label: el.getAttribute('aria-label') ?? el.textContent.trim().slice(0, 20), rect: box(el) }))
    .slice(0, 14);
  return JSON.stringify({
    shell: (() => { const s = document.querySelector('.workspace-shell, [class*="workspace-shell"]'); return s ? { cls: cls(s), cols: getComputedStyle(s).gridTemplateColumns } : null; })(),
    rail: rail ? { tag: rail.tagName.toLowerCase(), cls: cls(rail), rect: box(rail), cssWidth: getComputedStyle(rail).width } : null,
    railCollapsedToken: getComputedStyle(document.documentElement).getPropertyValue('--t-navigation-drawer-collapsed-width') || null,
    toggle: toggle ? { label: toggle.getAttribute('aria-label'), rect: box(toggle), disabled: toggle.disabled, pointerEvents: getComputedStyle(toggle).pointerEvents } : null,
    centreHit: hit,
    railStack: stack,
    visibleLeftControls: visible,
  });
})()`;

const TOGGLE = `([...document.querySelectorAll('button')].find((el) => /collapse sidebar|expand sidebar/i.test(el.getAttribute('aria-label') ?? '') && el.getBoundingClientRect().width > 0))`;

const session = await openSession({
  port: 9860 + (process.pid % 30),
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

  await wait(async () => await session.evaluate(`Boolean([...document.querySelectorAll('button')].find((el) => /collapse sidebar|expand sidebar/i.test(el.getAttribute('aria-label') ?? '')))`), 90000);
  await session.settle(3500);

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    expanded: JSON.parse(await session.evaluate(PROBE)),
  };
  result.clickOne = await realClick(session, TOGGLE);
  await delay(1600);
  result.collapsed = JSON.parse(await session.evaluate(PROBE));
  result.clickTwo = await realClick(session, TOGGLE);
  await delay(1600);
  result.afterSecondClick = JSON.parse(await session.evaluate(PROBE));
  writeFileSync(OUT, JSON.stringify(result, null, 2));

  for (const stage of ['expanded', 'collapsed', 'afterSecondClick']) {
    const s = result[stage];
    console.log(`${stage}: rail=${JSON.stringify(s.rail)} token=${s.railCollapsedToken} toggle=${JSON.stringify(s.toggle)} centreHit=${JSON.stringify(s.centreHit)}`);
    console.log(`    shell=${JSON.stringify(s.shell)}`);
    console.log(`    controls=${s.visibleLeftControls.map((c) => `${c.label}@${c.rect.x},${c.rect.y},${c.rect.w}x${c.rect.h}`).join(' | ')}`);
  }
  console.log('clicks:', JSON.stringify({ one: result.clickOne, two: result.clickTwo }));
} finally {
  await session.close();
}
