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
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 5);
  const hidden = (el) => {
    let cur = el;
    for (let i = 0; i < 6 && cur; i += 1) {
      if (cur.getAttribute && cur.getAttribute('aria-hidden') === 'true') {
        return { at: cur.tagName.toLowerCase(), cls: cls(cur), depth: i };
      }
      cur = cur.parentElement;
    }
    return null;
  };
  const named = (label) => {
    const btn = [...document.querySelectorAll('button')].find((el) => {
      const own = el.getAttribute('aria-label') ?? '';
      return own.toLowerCase() === label.toLowerCase() && box(el).w > 0;
    });
    if (!btn) return { present: false, label };
    const svg = btn.querySelector('svg');
    const wrapper = svg ? svg.parentElement : null;
    const cs = svg ? getComputedStyle(svg) : null;
    return {
      present: true, label,
      buttonCls: cls(btn), buttonRect: box(btn),
      wrapper: wrapper && wrapper.tagName.toLowerCase() === 'span'
        ? { cls: cls(wrapper), ariaHidden: wrapper.getAttribute('aria-hidden'), rect: box(wrapper) }
        : null,
      svg: svg
        ? {
            cls: cls(svg), rect: box(svg), viewBox: svg.getAttribute('viewBox'),
            strokeAttr: svg.getAttribute('stroke'), strokeWidth: svg.getAttribute('stroke-width'),
            ariaHidden: svg.getAttribute('aria-hidden'),
            paths: svg.querySelectorAll('path').length,
            computedStroke: cs ? cs.stroke : null,
            hiddenBy: hidden(svg),
            inner: svg.innerHTML.replace(/\\s+/g, ' ').slice(0, 220),
          }
        : null,
    };
  };
  const all = [...document.querySelectorAll('svg')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0;
  }).map((svg) => {
    const btn = svg.closest('button');
    return {
      cls: cls(svg)[0] ?? '', rect: box(svg), paths: svg.querySelectorAll('path').length,
      ariaHidden: svg.getAttribute('aria-hidden'),
      hiddenBy: hidden(svg),
      inButton: btn ? (btn.getAttribute('aria-label') ?? cls(btn)[0] ?? 'button') : null,
    };
  });
  const drawer = document.querySelector('aside[class*=navigation-drawer], [class*=navigation-drawer]');
  return JSON.stringify({
    url: location.pathname + location.search,
    drawerCls: drawer ? cls(drawer) : [],
    drawerRect: drawer ? box(drawer) : null,
    controls: ['Search', 'Collapse sidebar', 'Expand sidebar', 'Edit navigation'].map(named),
    census: { laid: all.length, hidden: all.filter((s) => s.hiddenBy || s.ariaHidden === 'true').length, svgs: all },
  });
})()`;

const TOGGLE = `([...document.querySelectorAll('button')].find((el) => /collapse sidebar|expand sidebar/i.test(el.getAttribute('aria-label') ?? '') && el.getBoundingClientRect().width > 0))`;

const session = await openSession({
  port: 9740 + (process.pid % 40),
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

  const trail = {};
  trail.expanded = JSON.parse(await session.evaluate(PROBE));
  trail.clicked = await realClick(session, TOGGLE);
  await delay(1600);
  trail.collapsed = JSON.parse(await session.evaluate(PROBE));
  trail.clickedBack = await realClick(session, TOGGLE);
  await delay(1600);
  trail.restored = JSON.parse(await session.evaluate(PROBE));

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    ...trail,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());

  const line = (stage) => {
    const s = result[stage];
    if (!s) return `${stage.padEnd(10)} MISSING`;
    const glyphs = s.controls
      .map((c) => `${c.label}=${c.present ? `${(c.svg?.cls ?? []).join('.') || 'no-svg'} paths=${c.svg?.paths} hidden=${c.svg?.hiddenBy ? 'yes' : 'no'} wrapper=${c.wrapper ? `${c.wrapper.cls.join(',')}[${c.wrapper.ariaHidden}]` : 'none'} rect=${JSON.stringify(c.svg?.rect)}` : 'absent'}`)
      .join(' | ');
    return `${stage.padEnd(10)} drawer=${JSON.stringify(s.drawerRect)} census=${s.census.hidden}/${s.census.laid} hidden\\n    ${glyphs}`;
  };
  for (const stage of ['expanded', 'collapsed', 'restored']) console.log(line(stage));
  console.log('clicks:', JSON.stringify({ clicked: result.clicked, clickedBack: result.clickedBack }));
} finally {
  await session.close();
}
