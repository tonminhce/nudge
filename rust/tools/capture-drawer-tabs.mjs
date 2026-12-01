import { readFileSync, writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const LABEL = process.env.CAPTURE_LABEL ?? 'drawer-tabs';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const COLLAPSE = process.env.CAPTURE_COLLAPSE === '1';
const FORCE_DRAWER = process.env.CAPTURE_FORCE_DRAWER ?? '';

if (!ORIGIN || !OUT || (!CREDS && !TOKEN_FILE)) {
  throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required, plus CAPTURE_CREDS or CAPTURE_TOKEN_FILE');
}

const creds = CREDS ? JSON.parse(readFileSync(CREDS, 'utf8')) : null;
const seeded = TOKEN_FILE ? JSON.parse(readFileSync(TOKEN_FILE, 'utf8')) : null;

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const wait = async (predicate, timeoutMs = 40000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await predicate()) return true;
    await delay(300);
  }
  return false;
};

const EXTRACT = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const BUTTON_PROPS = ['display','flexDirection','alignItems','justifyContent','height','width','padding','gap','borderRadius','backgroundColor','color','fontSize','fontWeight','fontFamily','transition','transitionProperty','transitionDuration','transitionTimingFunction','cursor','border','flexShrink','minWidth','outline','outlineOffset','outlineStyle','boxSizing'];
  const GROUP_PROPS = ['display','flexDirection','alignItems','gap','height','borderBottomWidth','borderBottomStyle','borderBottomColor','boxSizing','minWidth','padding','overflow'];
  const ICONBOX_PROPS = ['display','alignItems','justifyContent','width','height','position','flexShrink','color'];
  const LABEL_PROPS = ['display','minWidth','overflow','overflowX','textOverflow','whiteSpace','width','transition','fontSize','fontWeight','color'];
  const pick = (el, props) => { const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s[p]; return o; };
  const group = document.querySelector('[role=group][aria-label="Navigation modes"]');
  const buttons = group ? [...group.querySelectorAll('button')] : [];
  const tabs = buttons.map((b) => {
    const iconBox = b.firstElementChild;
    const svg = b.querySelector('svg');
    const labelEl = iconBox ? iconBox.nextElementSibling : null;
    return {
      tag: b.tagName.toLowerCase(),
      parent: b.parentElement ? { tag: b.parentElement.tagName.toLowerCase(), cls: (b.parentElement.getAttribute('class') ?? '').split(' ').filter(Boolean).slice(0, 2).join('.'), isGroup: b.parentElement === group } : null,
      type: b.getAttribute('type'),
      ariaLabel: b.getAttribute('aria-label'),
      ariaCurrent: b.getAttribute('aria-current'),
      ariaDisabled: b.getAttribute('aria-disabled'),
      text: (b.textContent ?? '').trim(),
      rect: box(b),
      style: pick(b, BUTTON_PROPS),
      iconBox: iconBox ? { tag: iconBox.tagName.toLowerCase(), rect: box(iconBox), style: pick(iconBox, ICONBOX_PROPS) } : null,
      svg: svg ? { rect: box(svg), stroke: getComputedStyle(svg).stroke, strokeAttr: svg.getAttribute('stroke'), width: svg.getAttribute('width'), class: svg.getAttribute('class') } : null,
      label: labelEl ? { tag: labelEl.tagName.toLowerCase(), text: (labelEl.textContent ?? '').trim(), rect: box(labelEl), style: pick(labelEl, LABEL_PROPS) } : null,
    };
  });
  const groupInfo = group ? {
    tag: group.tagName.toLowerCase(),
    cls: group.className ?? null,
    rect: box(group),
    style: pick(group, GROUP_PROPS.concat(['marginLeft', 'marginRight', 'width'])),
    parentTag: group.parentElement ? group.parentElement.tagName.toLowerCase() : null,
    parentChain: (() => { const chain = []; let el = group; for (let d = 0; d < 4 && el; d += 1) { const cls = (el.getAttribute('class') ?? '').split(' ').filter(Boolean).slice(0, 3).join('.') || el.tagName.toLowerCase(); chain.push(cls); el = el.parentElement; } return chain.join(' < '); })(),
  } : null;
  const drawerRoot = group ? group.closest('aside, nav') ?? group.parentElement : document.querySelector('aside');
  const chain = [];
  if (group) { let el = group.parentElement; for (let d = 0; d < 6 && el; d += 1) { const s = getComputedStyle(el); chain.push({ tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') ?? '').split(' ').filter(Boolean).slice(0, 3).join('.'), rect: box(el), padding: s.padding, gap: s.gap, display: s.display, flexDirection: s.flexDirection }); el = el.parentElement; } }
  const afterGroup = group ? (() => { const out = []; let el = group.parentElement; while (el && out.length === 0) { el = el.parentElement; if (!el) break; const kids = [...el.children]; const gi = kids.findIndex((k) => k === group || k.contains(group)); if (gi >= 0 && kids[gi + 1]) { let sib = kids[gi + 1]; for (let d = 0; d < 14 && sib; d += 1) { const txt = (sib.textContent ?? '').trim().slice(0, 30); const r = box(sib); out.push({ tag: sib.tagName.toLowerCase(), cls: (sib.getAttribute('class') ?? '').split(' ').filter(Boolean).slice(0, 2).join('.'), text: txt, href: sib.getAttribute('href'), y: px(r.y), h: px(r.height), link: sib.matches('a, button') }); sib = sib.nextElementSibling; } } } return out; })() : [];
  const items = drawerRoot ? [...drawerRoot.querySelectorAll('a, button')].filter((el) => el !== group && (!group || !group.contains(el))).slice(0, 16).map((el) => ({ tag: el.tagName.toLowerCase(), text: (el.textContent ?? '').trim().slice(0, 30), href: el.getAttribute('href'), rect: box(el) })) : [];
  const fonts = { html: getComputedStyle(document.documentElement).fontSize, body: getComputedStyle(document.body).fontSize, buttonMd: group ? getComputedStyle(group.querySelector('button') ?? group).fontSize : null };
  const rootZoom = Number(getComputedStyle(document.documentElement).zoom) || 1;
  const drawer = group ? (() => { const el = group.closest('aside'); if (!el) return null; const s = getComputedStyle(el); return { cls: (el.getAttribute('class') ?? '').split(' ').filter(Boolean).slice(0, 3).join('.'), rect: box(el), padding: s.padding, width: s.width }; })() : null;
  const themed = document.querySelector('.light, .dark') ?? document.documentElement;
  const rs = getComputedStyle(themed);
  const tokens = {};
  for (const t of ['--t-font-color-primary','--t-font-color-tertiary','--t-font-color-light','--t-background-transparent-light','--t-background-transparent-lighter','--t-border-color-light','--t-color-blue','--t-spacing-0_5','--t-spacing-1','--t-spacing-1_5','--t-spacing-4','--t-spacing-7','--t-spacing-10','--t-between-siblings-gap','--t-border-radius-sm-round','--t-border-radius-md-round','--t-animation-duration-fast','--t-animation-duration-normal','--t-font-size-md','--t-font-weight-medium','--t-icon-size-md']) tokens[t] = rs.getPropertyValue(t).trim();
  return JSON.stringify({ href: location.href, rootZoom, group: groupInfo, tabs, items, chain, afterGroup, fonts, drawer, tokens });
})()`;

const session = await openSession({
  port: 9500 + (process.pid % 120),
  width: process.env.CAPTURE_WIDTH ? Number(process.env.CAPTURE_WIDTH) : 1440,
  height: process.env.CAPTURE_HEIGHT ? Number(process.env.CAPTURE_HEIGHT) : 900,
});

try {
  if (seeded) {
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 40000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': THEME,
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    await session.goto(`${ORIGIN}/welcome`);
    const mounted = async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)');
    if (!(await wait(mounted, 40000))) {
      throw new Error(`${LABEL}: app never mounted at ${ORIGIN}/welcome`);
    }
    const hasInput = async () => await session.evaluate('Boolean(document.querySelector("input"))');
    if (!(await hasInput())) {
      await session.evaluate(`(() => {
        const element = [...document.querySelectorAll('button, a, div, span, p')]
          .filter((node) => /^continue$/i.test((node.textContent ?? '').trim()))
          .sort((a, b) => a.children.length - b.children.length)[0];
        element?.click();
        return Boolean(element);
      })();`);
    }
    if (!(await wait(hasInput, 30000))) {
      throw new Error(`${LABEL}: sign-in form never appeared`);
    }
    await session.settle(800);
    await session.focus('input[autocomplete="email"], input[type="email"], input');
    await session.insertText(creds.email);
    await session.settle(300);
    await session.clickText('continue|sign in|log in|next');
    const hasPassword = await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 20000);
    if (hasPassword) {
      await session.focus('input[type=password]');
      await session.insertText(creds.password);
      await session.settle(300);
      await session.clickText('sign in|log in|continue');
    }
    await wait(async () => await session.evaluate('Boolean(location.pathname && !location.pathname.startsWith("/welcome"))'), 30000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  const stripReady = async () => await session.evaluate('Boolean(document.querySelector(\'[role=group][aria-label="Navigation modes"]\'))');
  const found = await wait(stripReady, COLLAPSE ? 40000 : 60000);
  await session.settle(1500);

  if (COLLAPSE) {
    await session.evaluate(`(() => {
      const button = [...document.querySelectorAll('button')].find((b) => /collapse/i.test(b.getAttribute('aria-label') ?? ''));
      button?.click();
      return Boolean(button);
    })();`);
    await session.settle(1200);
  }

  let appliedOverride = null;
  if (FORCE_DRAWER) {
    appliedOverride = await session.evaluate(`(() => {
      const style = document.createElement('style');
      style.id = 'parity-force-drawer';
      style.textContent = ${JSON.stringify(FORCE_DRAWER)};
      document.head.appendChild(style);
      return style.textContent;
    })();`);
    await session.settle(600);
  }

  const parsed = JSON.parse(await session.evaluate(EXTRACT));
  const result = { label: LABEL, origin: ORIGIN, route: ROUTE, theme: THEME, collapsed: COLLAPSE, harnessOverride: appliedOverride, switcherFound: found, ...parsed };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${LABEL} wrote ${OUT} (switcherFound=${found}, tabs=${parsed.tabs.length})`);
  console.log(JSON.stringify({ group: parsed.group, tabCount: parsed.tabs.length, tabs: parsed.tabs.map((t) => ({ ariaLabel: t.ariaLabel, ariaCurrent: t.ariaCurrent, h: t.style.height, w: t.rect.w, color: t.style.color, bg: t.style.backgroundColor, radius: t.style.borderRadius, gap: t.style.gap, padding: t.style.padding })) }, null, 2));
} finally {
  await session.close();
}
