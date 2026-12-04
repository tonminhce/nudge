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
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 3);
  const chain = (el, limit) => {
    const out = [];
    let cur = el;
    while (cur && cur !== document.documentElement && out.length < limit) {
      const cs = getComputedStyle(cur);
      out.push({
        tag: cur.tagName.toLowerCase(),
        cls: cls(cur),
        rect: box(cur),
        cssWidth: cs.width,
        pos: cs.position,
        display: cs.display,
        cols: cs.display === 'grid' ? cs.gridTemplateColumns : null,
        overflow: cs.overflow,
        zIndex: cs.zIndex,
      });
      cur = cur.parentElement;
    }
    return out;
  };
  const labelled = (re) => [...document.querySelectorAll('button')].find((el) =>
    re.test(el.getAttribute('aria-label') ?? '') && el.getBoundingClientRect().width > 0);
  const home = labelled(/^home$/i);
  const toggle = labelled(/collapse sidebar|expand sidebar/i);
  const switcher = document.querySelector('[class*="workspace-switcher"], .t-avatar-fallback');
  const row = (el, name) => el ? { name, rect: box(el), css: { display: getComputedStyle(el).display, visibility: getComputedStyle(el).visibility, opacity: getComputedStyle(el).opacity } } : null;
  const toggleHit = toggle ? (() => {
    const r = toggle.getBoundingClientRect();
    const at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    return at ? { tag: at.tagName.toLowerCase(), cls: cls(at), isToggle: at === toggle || toggle.contains(at) || at.contains(toggle) } : null;
  })() : null;
  return JSON.stringify({
    toggleLabel: toggle ? toggle.getAttribute('aria-label') : null,
    homeRow: row(home, 'Home'),
    searchRow: row(labelled(/^search$/i), 'Search'),
    settingsRow: row(labelled(/^settings$/i), 'Settings'),
    editNavRow: row(labelled(/edit navigation/i), 'Edit navigation'),
    switcherRow: switcher ? { name: 'switcher', rect: box(switcher), cls: cls(switcher) } : null,
    toggleChain: chain(toggle, 7),
    homeChain: chain(home, 7),
    toggleCentreHit: toggleHit,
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
      'nudge.serverUrl': seeded.serverUrl ?? ORIGIN,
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

  await wait(async () => await session.evaluate(`Boolean(${TOGGLE})`), 90000);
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
  await delay(1800);
  result.collapsed = JSON.parse(await session.evaluate(PROBE));
  result.clickTwo = await realClick(session, TOGGLE);
  await delay(1800);
  result.afterSecondClick = JSON.parse(await session.evaluate(PROBE));
  writeFileSync(OUT, JSON.stringify(result, null, 2));

  const line = (s) => [
    s.toggleLabel,
    `home=${s.homeRow ? `${s.homeRow.rect.x},${s.homeRow.rect.y},${s.homeRow.rect.w}x${s.homeRow.rect.h}` : 'none'}`,
    `search=${s.searchRow ? `${s.searchRow.rect.x},${s.searchRow.rect.y},${s.searchRow.rect.w}` : 'none'}`,
    `switcher=${s.switcherRow ? `${s.switcherRow.rect.x},${s.switcherRow.rect.y},${s.switcherRow.rect.w}` : 'none'}`,
    `centreHit=${s.toggleCentreHit ? `${s.toggleCentreHit.tag}.${s.toggleCentreHit.cls.join('.')}(isToggle=${s.toggleCentreHit.isToggle})` : 'null'}`,
  ].join(' ');
  const widths = (s) => (s.homeChain ?? []).map((n) => `${n.tag}.${n.cls[0] ?? ''}=${n.rect.w}`).join(' ');
  for (const stage of ['expanded', 'collapsed', 'afterSecondClick']) {
    const s = result[stage];
    console.log(`${stage}: ${line(s)}`);
    console.log(`    homeChain ${widths(s)}`);
    console.log(`    toggleChain ${(s.toggleChain ?? []).map((n) => `${n.tag}.${n.cls[0] ?? ''}@${n.rect.x},${n.rect.y}=${n.rect.w}`).join(' ')}`);
  }
  console.log('clicks:', JSON.stringify({ one: result.clickOne, two: result.clickTwo }));
} finally {
  await session.close();
}
