import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';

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

const SURFACE = process.env.CAPTURE_SURFACE ?? 'filter';

const TRIGGER_EXPR = `([...document.querySelectorAll('button, [role="button"]')]
  .find((el) => new RegExp('^${SURFACE}$', 'i').test((el.textContent ?? '').trim())
    && el.getBoundingClientRect().width > 0
    && el.getBoundingClientRect().height > 0))`;

const STYLE_KEYS = [
  'display', 'position', 'top', 'right', 'bottom', 'left', 'inset', 'transform', 'zIndex',
  'width', 'height', 'minWidth', 'minHeight', 'maxWidth', 'maxHeight', 'padding', 'margin', 'gap',
  'flexDirection', 'alignItems', 'justifyContent', 'flex', 'boxSizing', 'overflow', 'overflowY',
  'borderRadius', 'borderTopWidth', 'borderTopColor', 'borderBottomWidth', 'borderBottomColor',
  'backgroundColor', 'color', 'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'opacity',
  'boxShadow', 'backdropFilter', 'outline', 'cursor', 'whiteSpace', 'textAlign', 'transition',
  'transitionProperty', 'transitionDuration', 'transitionTimingFunction', 'animation',
];

const PROBE = `(() => {
  const STYLE_KEYS = ${JSON.stringify(STYLE_KEYS)};
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const styleOf = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of STYLE_KEYS) o[k] = s[k]; return o; };
  const attrsOf = (el) => { const o = {}; for (const a of el.attributes) { if (a.name === 'style' || a.name === 'class') continue; o[a.name] = a.value.slice(0, 80); } return o; };
  const clsOf = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 6);
  const iconsOf = (el) => [...el.querySelectorAll('svg')].map((svg) => {
    const s = getComputedStyle(svg);
    return { cls: clsOf(svg), w: px(svg.getBoundingClientRect().width), h: px(svg.getBoundingClientRect().height), stroke: s.stroke, fill: s.fill, strokeWidth: s.strokeWidth };
  });
  const describe = (el) => el ? { tag: el.tagName.toLowerCase(), cls: clsOf(el), attrs: attrsOf(el), rect: box(el), style: styleOf(el), icons: iconsOf(el) } : null;

  const trigger = ${TRIGGER_EXPR};
  const triggerWrapper = trigger ? (trigger.closest('[aria-haspopup]') ?? trigger) : null;
  const triggerButton = trigger
    ? (trigger.tagName === 'BUTTON' ? trigger : (trigger.querySelector('button') ?? trigger))
    : null;
  const content = [...document.querySelectorAll('[data-dropdown-content], [role="listbox"], [role="dialog"], [role="menu"]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 200 && r.height > 60; })
    .sort((a, b) => b.getBoundingClientRect().width - a.getBoundingClientRect().width)[0] ?? null;
  const visual = content ? ([content, ...content.querySelectorAll('*')].find((el) => {
    const s = getComputedStyle(el);
    return s.backgroundColor !== 'rgba(0, 0, 0, 0)' || (s.boxShadow && s.boxShadow !== 'none');
  }) ?? content) : null;
  const positioner = content ? (content.parentElement ?? null) : null;
  const header = content ? ([...content.querySelectorAll('*')].find((el) => {
    const r = el.getBoundingClientRect();
    return r.height >= 28 && r.height <= 40 && r.width > 200 && el.querySelector('button, svg');
  }) ?? null) : null;
  const active = document.activeElement;
  const animations = [];
  const transitions = [];
  for (const el of content ? [content, ...content.querySelectorAll('*')] : []) {
    const s = getComputedStyle(el);
    if (s.transitionProperty && s.transitionProperty !== 'all' && s.transitionDuration && s.transitionDuration !== '0s') {
      transitions.push({ cls: clsOf(el), transitionProperty: s.transitionProperty, transitionDuration: s.transitionDuration, transitionTimingFunction: s.transitionTimingFunction, opacity: s.opacity });
    }
    for (const a of el.getAnimations ? el.getAnimations() : []) {
      const timing = a.effect?.getComputedTiming?.() ?? a.effect?.getTiming?.() ?? {};
      animations.push({ cls: clsOf(el), kind: a.constructor.name, duration: timing.duration, easing: timing.easing, delay: timing.delay });
    }
  }
  return JSON.stringify({
    trigger: describe(trigger),
    triggerWrapper: describe(triggerWrapper),
    triggerButton: describe(triggerButton),
    content: describe(content),
    visual: describe(visual),
    positioner: describe(positioner),
    header: describe(header),
    headerIcons: header ? iconsOf(header) : [],
    focus: active ? { tag: active.tagName.toLowerCase(), cls: clsOf(active), attrs: attrsOf(active), text: (active.textContent ?? '').trim().slice(0, 30) } : null,
    animations,
    transitions,
  });
})()`;

const session = await openSession({
  port: 9640 + (process.pid % 60),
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
      'nudge.theme': THEME,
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

  await wait(async () => await session.evaluate(`Boolean(${TRIGGER_EXPR})`), 90000);
  await session.settle(2000);

  const closed = JSON.parse(await session.evaluate(PROBE));

  const opened = await realClick(session, TRIGGER_EXPR);
  await delay(40);
  const openingAnimations = JSON.parse(await session.evaluate(PROBE)).animations;
  await delay(960);
  const openState = JSON.parse(await session.evaluate(PROBE));
  await writeFileSync(OUT.replace(/\.json$/, '-open.png'), await session.tab.screenshot());

  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await delay(700);
  const afterEscape = JSON.parse(await session.evaluate(PROBE));

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    surface: SURFACE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    opened,
    closed,
    openState,
    openingAnimations,
    afterEscape,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  console.log(`${TARGET} wrote ${OUT}`);
  console.log('closed trigger:', JSON.stringify(closed.trigger?.rect), 'content:', closed.content?.rect);
  console.log('open trigger:', JSON.stringify(openState.trigger?.rect), 'content:', JSON.stringify(openState.content?.rect));
  console.log('open visual style:', JSON.stringify({ bg: openState.visual?.style.backgroundColor, radius: openState.visual?.style.borderRadius, shadow: openState.visual?.style.boxShadow, blur: openState.visual?.style.backdropFilter, transition: openState.visual?.style.transition }));
  console.log('open animations:', JSON.stringify(openState.animations));
  console.log('opening animations:', JSON.stringify(openingAnimations));
  console.log('open focus:', JSON.stringify(openState.focus));
  console.log('afterEscape content:', JSON.stringify(afterEscape.content?.rect), 'focus:', JSON.stringify(afterEscape.focus));
} finally {
  await session.close();
}
