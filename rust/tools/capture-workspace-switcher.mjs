import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { basename } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS;
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const LABEL = process.env.CAPTURE_LABEL ?? 'workspace-switcher';
const CHIP = process.env.CAPTURE_CHIP ?? '';

if (!ORIGIN || !OUT || (!CREDS && !TOKEN_FILE)) {
  throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required, plus CAPTURE_CREDS or CAPTURE_TOKEN_FILE');
}

mkdirSync(dirname(OUT), { recursive: true });

const PROBE_DONE = Symbol('probe-done');

const creds = CREDS ? JSON.parse(readFileSync(CREDS, 'utf8')) : null;
const seeded = TOKEN_FILE ? JSON.parse(readFileSync(TOKEN_FILE, 'utf8')) : null;

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const wait = async (predicate, timeoutMs = 40000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      if (await predicate()) return true;
    } catch {}
    await delay(300);
  }
  return false;
};

const jsonEval = async (expression) => JSON.parse(await session.evaluate(expression));

const CHIP_EXPR = CHIP || `(() => {
  const scope = document;
  const candidates = [...scope.querySelectorAll('button, [role=button], a')].filter((el) => {
    const text = (el.textContent ?? '').trim();
    if (!text) return false;
    const r = el.getBoundingClientRect();
    return r.top >= 0 && r.top < 60 && r.left >= 0 && r.left < 360 && r.height >= 18 && r.height <= 56 && r.width >= 32;
  });
  const score = (el) => {
    const r = el.getBoundingClientRect();
    return (
      (el.getAttribute('aria-haspopup') ? 8 : 0) +
      (el.querySelector('img') ? 4 : 0) +
      (el.querySelector('svg') ? 2 : 0) +
      (r.width < 260 ? 1 : 0)
    );
  };
  const ranked = candidates.sort((a, b) => score(b) - score(a) || a.getBoundingClientRect().top - b.getBoundingClientRect().top);
  return ranked[0] ?? null;
})()`;

const CANDIDATES_EXPR = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  return JSON.stringify([...document.querySelectorAll('a, button, [role=button], [tabindex]')].filter((el) => { const r = el.getBoundingClientRect(); return r.top < 60 && r.left < 400 && r.width > 0; }).slice(0, 30).map((el) => {
    const r = el.getBoundingClientRect();
    return {
      tag: el.tagName.toLowerCase(),
      cls: (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 3).join('.'),
      role: el.getAttribute('role'),
      haspopup: el.getAttribute('aria-haspopup'),
      expanded: el.getAttribute('aria-expanded'),
      label: el.getAttribute('aria-label'),
      text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 60),
      imgs: el.querySelectorAll('img').length,
      svgs: el.querySelectorAll('svg').length,
      top: px(r.top),
      h: px(r.height),
      w: px(r.width),
    };
  }));
})()`;

const STYLE_PROPS = [
  'display', 'flexDirection', 'alignItems', 'gap', 'height', 'width', 'minWidth', 'maxWidth',
  'padding', 'margin', 'borderRadius', 'border', 'borderWidth', 'borderStyle', 'borderColor',
  'backgroundColor', 'color', 'fontSize', 'fontWeight', 'fontFamily', 'lineHeight', 'textAlign',
  'cursor', 'boxSizing', 'overflow', 'textOverflow', 'whiteSpace', 'boxShadow', 'opacity',
  'position', 'top', 'left', 'right', 'bottom', 'zIndex', 'transition', 'transitionProperty',
  'transitionDuration', 'transitionTimingFunction', 'transform', 'outline', 'flexShrink',
];

const EXTRACT = `(() => {
  const STYLE_PROPS = ${JSON.stringify(STYLE_PROPS)};
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const pick = (el, props) => { const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s[p]; return o; };
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 4).join('.');
  const attrs = (el) => { const o = {}; for (const a of el.attributes) o[a.name] = a.value.slice(0, 80); return o; };
  const ownText = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim();
  const tree = (el, depth) => {
    if (!el || depth > 4) return null;
    const r = el.getBoundingClientRect();
    return {
      tag: el.tagName.toLowerCase(),
      cls: cls(el),
      attrs: attrs(el),
      ownText: ownText(el).slice(0, 60),
      text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 80),
      rect: { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) },
      style: pick(el, STYLE_PROPS),
      children: [...el.children].slice(0, 12).map((c) => tree(c, depth + 1)).filter(Boolean),
    };
  };
  const chip = ${CHIP_EXPR};
  const chipInfo = chip ? { ...tree(chip, 0), outerStart: chip.outerHTML.slice(0, 1600) } : null;
  const header = chip ? chip.parentElement : null;
  const headerInfo = header ? tree(header, 0) : null;
  return JSON.stringify({
    href: location.href,
    chipFound: Boolean(chip),
    chip: chipInfo,
    drawerHeader: headerInfo,
    headerChain: (() => { const out = []; let el = chip; for (let d = 0; d < 6 && el; d += 1) { const r = el.getBoundingClientRect(); out.push({ tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') ?? '').split(/\s+/).filter(Boolean).slice(0, 3).join('.'), rect: box(el) }); el = el.parentElement; } return out; })(),
    bodyBefore: [...document.body.children].map((el) => ({ tag: el.tagName.toLowerCase(), cls: cls(el), id: el.id ?? null })),
  });
})()`;

const POPOVER_EXTRACT = `(() => {
  const STYLE_PROPS = ${JSON.stringify(STYLE_PROPS)};
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const pick = (el, props) => { const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s[p]; return o; };
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 4).join('.');
  const attrs = (el) => { const o = {}; for (const a of el.attributes) o[a.name] = a.value.slice(0, 80); return o; };
  const ownText = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim();
  const tree = (el, depth) => {
    if (!el || depth > 5) return null;
    const r = el.getBoundingClientRect();
    return {
      tag: el.tagName.toLowerCase(),
      cls: cls(el),
      attrs: attrs(el),
      ownText: ownText(el).slice(0, 60),
      text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 80),
      rect: { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) },
      style: pick(el, STYLE_PROPS),
      children: [...el.children].slice(0, 14).map((c) => tree(c, depth + 1)).filter(Boolean),
    };
  };
  const roles = ['menu', 'listbox', 'dialog', 'presentation'];
  const allChips = [...document.querySelectorAll('[role=menuitem], [role=menuitemradio], [role=option]')];
  const roleRoots = [...document.querySelectorAll('[role=menu], [role=listbox], [role=dialog]')];
  let root = roleRoots.sort((a, b) => {
    const ra = a.getBoundingClientRect(); const rb = b.getBoundingClientRect();
    return rb.width * rb.height - ra.width * ra.height;
  })[0] ?? null;
  if (!root && allChips.length) root = allChips[0].closest('[class]') ?? allChips[0].parentElement;
  const chips = root ? allChips.filter((el) => root.contains(el)) : allChips;
  const active = document.activeElement;
  return JSON.stringify({
    popoverFound: Boolean(root),
    roleRoots: roleRoots.map((el) => ({ tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), cls: cls(el), attrs: attrs(el), rect: box(el) })),
    rootChain: (() => { const out = []; let el = root; for (let d = 0; d < 5 && el; d += 1) { out.push(el.tagName.toLowerCase() + (cls(el) ? '.' + cls(el) : '')); el = el.parentElement; } return out; })(),
    tree: root ? { ...tree(root, 0), outerStart: root.outerHTML.slice(0, 4000) } : null,
    items: chips.map((el) => {
      const r = el.getBoundingClientRect();
      const svg = el.querySelector('svg');
      const img = el.querySelector('img');
      return {
        tag: el.tagName.toLowerCase(),
        role: el.getAttribute('role'),
        cls: cls(el),
        attrs: attrs(el),
        text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 70),
        ownText: ownText(el).slice(0, 60),
        rect: { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) },
        style: pick(el, STYLE_PROPS),
        avatar: img ? { src: img.getAttribute('src'), rect: box(img), style: pick(img, ['width', 'height', 'borderRadius', 'objectFit']) } : null,
        avatarEl: el.querySelector('[class]') && !img ? (() => { const c = el.firstElementChild; return c ? { tag: c.tagName.toLowerCase(), cls: cls(c), text: (c.textContent ?? '').trim().slice(0, 10), rect: box(c), style: pick(c, ['width', 'height', 'borderRadius', 'backgroundColor', 'color', 'fontSize']) } : null; })() : null,
        checkIcon: svg ? { cls: cls(svg), rect: box(svg), html: svg.outerHTML.slice(0, 200) } : null,
        childCount: el.children.length,
        children: [...el.children].slice(0, 6).map((c) => ({ tag: c.tagName.toLowerCase(), cls: cls(c), text: (c.textContent ?? '').trim().slice(0, 40) })),
      };
    }),
    focusedBefore: active ? { tag: active.tagName.toLowerCase(), cls: cls(active), text: (active.textContent ?? '').trim().slice(0, 40) } : null,
    separators: root ? [...root.querySelectorAll('[role=separator]')].map((el) => ({ rect: box(el), style: pick(el, ['height', 'backgroundColor', 'margin', 'borderTop']) })) : [],
    bodyAfter: [...document.body.children].map((el) => ({ tag: el.tagName.toLowerCase(), cls: cls(el), id: el.id ?? null })),
  });
})()`;

const session = await openSession({
  port: 9500 + (process.pid % 120),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

const requests = [];
session.onMessage((message) => {
  if (message.method !== 'Network.requestWillBeSent') return;
  const url = message.params.request?.url ?? '';
  if (!/graphql|metadata|rest|auth|login/i.test(url)) return;
  requests.push({
    method: message.params.request.method,
    url,
    body: (message.params.request.postData ?? '').slice(0, 700),
  });
});

const clickExpr = async (expr) => {
  const point = await session.evaluate(`(() => {
    const el = ${expr};
    if (!el) return null;
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    if (!r.width && !r.height) return null;
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`);
  if (!point) return false;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'left', clickCount: 1 });
  return true;
};

const pressKey = async (key, code, keyCode) => {
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode });
};

const markExisting = () => session.evaluate(`(() => {
  document.querySelectorAll('[role=menu], [role=listbox], [role=dialog]').forEach((el) => el.setAttribute('data-parity-pre', ''));
  return true;
})()`);

const openPopover = async () => {
  await markExisting();
  const clicked = await clickExpr(CHIP_EXPR);
  const found = await wait(async () => JSON.parse(await session.evaluate(POPOVER_EXTRACT)).popoverFound, 8000);
  return { clicked, found };
};

try {
  await session.goto(`${ORIGIN}/welcome`);
  const mounted = async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)');
  if (seeded) {
    await wait(mounted, 40000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': THEME,
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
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
    if (await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 20000)) {
      await session.focus('input[type=password]');
      await session.insertText(creds.password);
      await session.settle(300);
      await session.clickText('sign in|log in|continue');
    }
    await wait(async () => await session.evaluate('Boolean(location.pathname && !location.pathname.startsWith("/welcome"))'), 30000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  const ready = async () => await session.evaluate(`Boolean(${CHIP_EXPR})`);
  const chipReady = await wait(ready, 60000);
  await session.settle(1500);

  const before = JSON.parse(await session.evaluate(EXTRACT));
  const candidates = JSON.parse(await session.evaluate(CANDIDATES_EXPR));
  const firstScreenshot = await session.tab.screenshot();

  if (process.env.CAPTURE_PROBE_ONLY === '1') {
    writeFileSync(OUT, JSON.stringify({ label: LABEL, origin: ORIGIN, href: before.href, chipFound: before.chipFound, chip: before.chip, candidates }, null, 2));
    writeFileSync(`${OUT.replace(/\.json$/, '')}-closed.png`, firstScreenshot);
    console.log(JSON.stringify({ href: before.href, chipFound: before.chipFound, headerChain: before.headerChain, chip: before.chip ? { tag: before.chip.tag, attrs: before.chip.attrs, text: before.chip.text, h: before.chip.rect.h } : null, candidates }, null, 2));
    throw PROBE_DONE;
  }

  const opened = await openPopover();
  await session.settle(900);
  const popover = opened.found ? JSON.parse(await session.evaluate(POPOVER_EXTRACT)) : { popoverFound: false };
  const openScreenshot = await session.tab.screenshot();
  const focusInPopover = popover.popoverFound
    ? JSON.parse(await session.evaluate(`(() => {
        const a = document.activeElement;
        if (!a) return JSON.stringify({ inside: false });
        const root = [...document.querySelectorAll('[role=menu], [role=listbox], [role=dialog]')].filter((el) => !el.hasAttribute('data-parity-pre') && el.getBoundingClientRect().width > 0)[0];
        return JSON.stringify({ inside: Boolean(root && root.contains(a)), tag: a.tagName.toLowerCase(), cls: (a.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0,3).join('.'), text: (a.textContent ?? '').trim().slice(0, 40) });
      })()`))
    : { inside: false };

  await pressKey('Escape', 'Escape', 27);
  await session.settle(700);
  const afterEscape = JSON.parse(await session.evaluate(`(() => {
    const root = [...document.querySelectorAll('[role=menu], [role=listbox], [role=dialog]')].filter((el) => !el.hasAttribute('data-parity-pre') && el.getBoundingClientRect().width > 0)[0];
    const a = document.activeElement;
    return JSON.stringify({
      stillOpen: Boolean(root && root.getBoundingClientRect().width > 0),
      focusedTag: a ? a.tagName.toLowerCase() : null,
      focusedCls: a ? (a.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0,3).join('.') : null,
      focusedText: a ? (a.textContent ?? '').trim().slice(0, 40) : null,
      isChip: Boolean(a && a === ${CHIP_EXPR}),
    });
  })()`));

  const reopened = await openPopover();
  await session.settle(700);
  const outsidePoint = await session.evaluate('JSON.stringify({ x: Math.round(window.innerWidth * 0.7), y: Math.round(window.innerHeight * 0.75) })');
  const outside = JSON.parse(outsidePoint);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: outside.x, y: outside.y, button: 'left', clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: outside.x, y: outside.y, button: 'left', clickCount: 1 });
  await session.settle(700);
  const afterOutside = JSON.parse(await session.evaluate(`(() => {
    const root = [...document.querySelectorAll('[role=menu], [role=listbox], [role=dialog]')].filter((el) => !el.hasAttribute('data-parity-pre') && el.getBoundingClientRect().width > 0)[0];
    return JSON.stringify({ stillOpen: Boolean(root) });
  })()`));

  const keyboard = { reopened: reopened.found };
  if (reopened.found) {
    await openPopover();
    await session.settle(600);
    await pressKey('ArrowDown', 'ArrowDown', 40);
    await session.settle(400);
    keyboard.afterArrowDown = JSON.parse(await session.evaluate(`(() => {
      const a = document.activeElement;
      return JSON.stringify({ tag: a?.tagName.toLowerCase(), role: a?.getAttribute?.('role'), text: (a?.textContent ?? '').trim().slice(0, 40) });
    })()`));
    await pressKey('Escape', 'Escape', 27);
    await session.settle(400);
  }

  const selection = { attempted: false };
  const reopenForSelection = await openPopover();
  if (reopenForSelection.found) {
    await session.settle(600);
    const target = await session.evaluate(`(() => {
      const root = [...document.querySelectorAll('[role=menu], [role=listbox], [role=dialog]')].filter((el) => !el.hasAttribute('data-parity-pre') && el.getBoundingClientRect().width > 0)[0];
      if (!root) return JSON.stringify({ found: false, count: 0 });
      const items = [...root.querySelectorAll('[role=menuitem], [role=menuitemradio], [role=option]')];
      const current = items.find((el) => el.getAttribute('aria-checked') === 'true' || el.getAttribute('data-selected') !== null);
      const other = items.find((el) => el !== current && !el.disabled);
      const pickEl = other ?? current ?? items[0];
      if (!pickEl) return JSON.stringify({ found: false, count: items.length });
      const r = pickEl.getBoundingClientRect();
      return JSON.stringify({ found: true, count: items.length, text: (pickEl.textContent ?? '').trim().slice(0, 60), isCurrent: pickEl === current, x: r.x + r.width / 2, y: r.y + r.height / 2 });
    })()`);
    const picked = JSON.parse(target);
    if (picked.found) {
      selection.attempted = true;
      selection.picked = picked;
      const beforeRequests = requests.length;
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: picked.x, y: picked.y });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: picked.x, y: picked.y, button: 'left', clickCount: 1 });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: picked.x, y: picked.y, button: 'left', clickCount: 1 });
      await session.settle(4000);
      selection.newRequests = requests.slice(beforeRequests);
      selection.after = JSON.parse(await session.evaluate(`(() => {
        const chip = ${CHIP_EXPR};
        return JSON.stringify({
          href: location.href,
          chipText: chip ? (chip.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 60) : null,
          storage: Object.keys(localStorage).map((k) => k + '=' + String(localStorage.getItem(k)).slice(0, 12)),
        });
      })()`));
    }
  }

  const pages = {};
  if (process.env.CAPTURE_PAGES === '1') {
    await pressKey('Escape', 'Escape', 27);
    await session.settle(600);
    const navigate = (kind, value) => `(() => {
      const byLabel = ${JSON.stringify(kind === 'label')};
      const roots = [...document.querySelectorAll('[role=menu], [role=listbox], [role=dialog]')].filter((el) => !el.hasAttribute('data-parity-pre') && el.getBoundingClientRect().width > 0);
      const root = roots.sort((a, b) => {
        const ra = a.getBoundingClientRect();
        const rb = b.getBoundingClientRect();
        return rb.width * rb.height - ra.width * ra.height;
      })[0];
      if (!root) return JSON.stringify({ found: false, reason: 'no-root' });
      const wanted = ${JSON.stringify(String(value).toLowerCase())};
      const list = byLabel
        ? [...root.querySelectorAll('button[aria-label]')]
        : [...root.querySelectorAll('[role=menuitem], [role=menuitemradio]')];
      const match = byLabel
        ? list.find((el) => (el.getAttribute('aria-label') ?? '').trim().toLowerCase() === wanted)
        : list.find((el) => (el.textContent ?? '').trim().toLowerCase().startsWith(wanted));
      if (!match) return JSON.stringify({ found: false, reason: 'no-match', options: list.map((el) => (el.textContent ?? el.getAttribute('aria-label') ?? '').trim().slice(0, 40)) });
      const r = match.getBoundingClientRect();
      match.click();
      return JSON.stringify({ found: true, tag: match.tagName.toLowerCase(), text: (match.textContent ?? match.getAttribute('aria-label') ?? '').trim().slice(0, 60), rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) } });
    })()`;
    const steps = [
      ['themes', 'text', 'theme'],
      ['openIn', 'text', 'open in'],
      ['more', 'label', 'More options'],
    ];
    for (const [name, kind, value] of steps) {
      const reopenedPage = await openPopover();
      if (!reopenedPage.found) {
        pages[name] = { opened: false };
        continue;
      }
      await session.settle(500);
      const step = JSON.parse(await session.evaluate(navigate(kind, value)));
      await session.settle(900);
      const pagePopover = step.found ? JSON.parse(await session.evaluate(POPOVER_EXTRACT)) : { popoverFound: false };
      const pageFocus = JSON.parse(await session.evaluate(`(() => {
        const a = document.activeElement;
        return JSON.stringify({ tag: a?.tagName.toLowerCase(), role: a?.getAttribute?.('role') ?? null, cls: a ? (a.getAttribute('class') ?? '').split(' ').filter(Boolean).slice(0, 3).join('.') : null, text: (a?.textContent ?? '').trim().slice(0, 40) });
      })()`));
      pages[name] = { opened: reopenedPage.found, navigate: step, focus: pageFocus, popover: pagePopover };
      await pressKey('Escape', 'Escape', 27);
      await session.settle(600);
    }
  }

  const result = {
    label: LABEL,
    href: before.href,
    origin: ORIGIN,
    route: ROUTE,
    theme: THEME,
    chipSelector: CHIP_EXPR,
    href: before.href,
    chipFound: before.chipFound && chipReady,
    candidates,
    chip: before.chip,
    drawerHeader: before.drawerHeader,
    headerChain: before.headerChain,
    bodyBefore: before.bodyBefore,
    popover: { ...popover, focusInPopover },
    afterEscape,
    afterOutside,
    keyboard,
    selection,
    pages,
    requests: requests.slice(0, 40),
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(`${OUT.replace(/\.json$/, '')}-closed.png`, firstScreenshot);
  writeFileSync(`${OUT.replace(/\.json$/, '')}-open.png`, openScreenshot);
  console.log(`${LABEL} wrote ${basename(OUT)} chip=${result.chipFound} popover=${popover.popoverFound} items=${popover.items?.length ?? 0}`);
  console.log(JSON.stringify({
    chip: before.chip ? { tag: before.chip.tag, attrs: before.chip.attrs, text: before.chip.text, h: before.chip.rect.h, style: { h: before.chip.style.height, pad: before.chip.style.padding, gap: before.chip.style.gap, radius: before.chip.style.borderRadius, bg: before.chip.style.backgroundColor, fs: before.chip.style.fontSize, color: before.chip.style.color } } : null,
    itemCount: popover.items?.length ?? 0,
    items: (popover.items ?? []).map((i) => ({ role: i.role, text: i.text, aria: i.attrs['aria-checked'] ?? null, h: i.rect.h, fs: i.style.fontSize, pad: i.style.padding })),
    afterEscape,
    afterOutside,
    selection: { attempted: selection.attempted, picked: selection.picked?.text ?? null, newRequests: (selection.newRequests ?? []).map((r) => r.method + ' ' + r.url.slice(0, 70)), after: selection.after ?? null },
    pages: Object.entries(pages).map(([name, page]) => ({ name, navigated: page.navigate?.found ?? false, to: page.navigate?.text ?? null, items: (page.popover?.items ?? []).map((i) => ({ t: i.text, role: i.role, h: i.rect.h, ti: i.attrs.tabindex ?? null })) })),
  }, null, 2));
} catch (error) {
  if (error === PROBE_DONE) {
    const shot = await session.tab.screenshot().catch(() => null);
    if (shot) writeFileSync(`${OUT.replace(/\.json$/, '')}-closed.png`, shot);
    console.log(`${LABEL} probe-only wrote ${basename(OUT)}`);
  } else {
  console.error(`${LABEL} FAILED: ${error?.message ?? error}`);
  const diag = await session.evaluate(`(() => ({ href: location.href, text: (document.body?.innerText ?? '').slice(0, 200), buttons: [...document.querySelectorAll('button')].map((b) => (b.textContent ?? '').trim()).slice(0, 10) }))()`).catch(() => null);
  console.error('DIAG ' + JSON.stringify(diag));
  process.exitCode = 1;
  }
} finally {
  await Promise.race([session.close(), delay(4000)]);
}
