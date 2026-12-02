import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { parseArgs } from 'node:util';

import { openSession } from './ui-parity-cdp.mjs';

const { values: options } = parseArgs({
  options: {
    origin: { type: 'string' },
    creds: { type: 'string' },
    token: { type: 'string' },
    out: { type: 'string' },
    route: { type: 'string', default: '/objects/people' },
    theme: { type: 'string', default: 'system' },
    scheme: { type: 'string', default: 'light' },
    label: { type: 'string' },
    triggers: { type: 'string' },
    width: { type: 'string', default: '1440' },
    height: { type: 'string', default: '900' },
  },
});

if (!options.origin || !options.out || (!options.creds && !options.token)) {
  throw new Error('usage: --origin --out --creds|--token [--route --theme --scheme --label --triggers]');
}

const SURFACES = JSON.parse(
  options.triggers ?? `[
    {"name":"workspace-chip","role":"menu","find":"drawer"},
    {"name":"column-header","role":"menu","find":"columnHeader"},
    {"name":"add-column","role":"menu","find":"addColumn"},
    {"name":"filter","role":"dialog","find":"filter"},
    {"name":"sort","role":"dialog","find":"sort"}
  ]`,
);

const STYLE_KEYS = [
  'display', 'position', 'top', 'right', 'bottom', 'left', 'inset', 'transform', 'zIndex',
  'width', 'height', 'minWidth', 'maxWidth', 'padding', 'margin', 'gap', 'flexDirection',
  'alignItems', 'justifyContent', 'flex', 'flexShrink', 'boxSizing', 'overflow', 'borderRadius',
  'cornerShape', 'border', 'borderWidth', 'borderStyle', 'borderColor', 'backgroundColor',
  'color', 'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'opacity',
  'boxShadow', 'backdropFilter', 'outline', 'outlineWidth', 'outlineColor', 'outlineStyle',
  'cursor', 'whiteSpace', 'textOverflow', 'transitionProperty', 'transitionDuration',
  'transitionTimingFunction', 'transitionDelay', 'willChange', 'contain', 'pointerEvents',
  'visibility', 'userSelect', 'textAlign', 'verticalAlign',
];

const EXTRACTOR = `(() => {
  const STYLE_KEYS = ${JSON.stringify(STYLE_KEYS)};
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const facet = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of STYLE_KEYS) o[k] = s[k]; return o; };
  const attrs = (el) => { const o = {}; for (const a of el.attributes) { if (a.name === 'class' || a.name === 'style' || /^data-base-ui/.test(a.name) || /^_r_/.test(a.name)) continue; o[a.name] = a.value.slice(0, 60); } return o; };
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean);
  const named = (el) => cls(el).filter((name) => !/^s[0-9a-z]{5,}$/.test(name) && !/^_[a-zA-Z]/.test(name));
  const FINDERS = {
    drawer: () => document.querySelector('[data-testid="workspace-dropdown"]') ?? [...document.querySelectorAll('[role=button], button')].find((el) => { const r = el.getBoundingClientRect(); return r.top < 60 && r.left < 360 && r.width > 40 && el.querySelector('svg,img'); }),
    columnHeader: () => [...document.querySelectorAll('[role=columnheader]')].map((el) => (el.getAttribute('aria-haspopup') ? el : el.querySelector('[aria-haspopup]'))).find((el) => el && el.getBoundingClientRect().width > 0),
    addColumn: () => document.querySelector('[aria-label="Add column"]'),
    filter: () => [...document.querySelectorAll('button, [role=button]')].find((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.width < 200 && /^filter$/i.test((el.textContent ?? '').trim()); }),
    sort: () => [...document.querySelectorAll('button, [role=button]')].find((el) => el.getBoundingClientRect().width > 0 && /^sort/i.test((el.textContent ?? '').trim())),
  };
  const chain = (el, maxDepth) => {
    const out = [];
    let node = el;
    for (let depth = 0; depth < maxDepth && node && node.tagName !== 'HTML'; depth += 1) {
      out.push({ tag: node.tagName.toLowerCase(), cls: cls(node).slice(0, 4), named: named(node), attrs: attrs(node), rect: box(node), style: facet(node) });
      node = node.parentElement;
    }
    return out;
  };
  const rootSelector = '[role=menu], [role=listbox], [role=dialog], [role=tree]';
  const freshRoots = () => [...document.querySelectorAll(rootSelector)].filter((el) => !el.hasAttribute('data-parity-pre') && el.getBoundingClientRect().width > 0);
  const triggerOf = (name) => {
    const finder = FINDERS[name];
    return finder ? finder() ?? null : null;
  };
  window.__parityFacets = {
    triggerOf,
    triggerAttrs: (name) => {
      const el = triggerOf(name);
      if (!el) return null;
      const s = getComputedStyle(el);
      const linkage = el.closest('[aria-expanded]') ?? (el.querySelector('[aria-expanded]') ?? null);
      return {
        tag: el.tagName.toLowerCase(),
        attrs: attrs(el),
        linkage: linkage
          ? {
              tag: linkage.tagName.toLowerCase(),
              attrs: attrs(linkage),
              rect: box(linkage),
              style: {
                display: getComputedStyle(linkage).display,
                width: getComputedStyle(linkage).width,
                cursor: getComputedStyle(linkage).cursor,
                userSelect: getComputedStyle(linkage).userSelect,
              },
            }
          : null,
        style: {
          display: s.display,
          position: s.position,
          width: s.width,
          height: s.height,
          cursor: s.cursor,
          userSelect: s.userSelect,
          backgroundColor: s.backgroundColor,
          borderColor: s.borderColor,
          fontWeight: s.fontWeight,
        },
      };
    },
    openPopups: () => freshRoots().length,
    markExisting: () => { document.querySelectorAll(rootSelector).forEach((el) => el.setAttribute('data-parity-pre', '')); return true; },
    closed: () => freshRoots().length === 0,
    surface: (name) => {
      const trigger = triggerOf(name);
      if (!trigger) return { found: false, name };
      const roots = freshRoots();
      const own = roots.find((root) => trigger.contains(root)) ?? roots.sort((a, b) => { const ra = a.getBoundingClientRect(); const rb = b.getBoundingClientRect(); return rb.width * rb.height - ra.width * ra.height; })[0] ?? null;
      const items = own ? [...own.querySelectorAll('[role=menuitem], [role=menuitemradio], [role=menuitemcheckbox], [role=option], [role=separator]')] : [];
      const active = document.activeElement;
      const animations = own ? own.getAnimations({ subtree: true }).map((a) => ({
        state: a.playState,
        duration: a.effect?.getTiming?.().duration ?? null,
        easing: a.effect?.getTiming?.().easing ?? null,
        property: a.transitionProperty ?? a.animationName ?? null,
      })) : [];
      return {
        found: Boolean(own),
        name,
        trigger: { tag: trigger.tagName.toLowerCase(), cls: cls(trigger).slice(0, 4), named: named(trigger), attrs: attrs(trigger), rect: box(trigger), style: facet(trigger), chain: chain(trigger.parentElement, 3) },
        popup: own ? { tag: own.tagName.toLowerCase(), role: own.getAttribute('role'), cls: cls(own).slice(0, 4), named: named(own), attrs: attrs(own), rect: box(own), style: facet(own), chain: chain(own, 6), childTags: [...own.children].map((c) => c.tagName.toLowerCase() + (named(c).length ? '.' + named(c).join('.') : '')) } : null,
        items: items.map((item) => {
          const svg = item.querySelector('svg');
          return {
            tag: item.tagName.toLowerCase(),
            role: item.getAttribute('role'),
            cls: cls(item).slice(0, 3),
            named: named(item),
            attrs: attrs(item),
            text: (item.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 60),
            rect: box(item),
            style: facet(item),
            svg: svg ? { rect: box(svg), attrs: attrs(svg) } : null,
          };
        }),
        focus: active ? { tag: active.tagName.toLowerCase(), role: active.getAttribute('role'), text: (active.textContent ?? '').trim().slice(0, 40), inside: Boolean(own && own.contains(active)) } : null,
        animations,
        portalChildren: [...document.body.children].map((el) => el.tagName.toLowerCase() + (named(el).length ? '.' + named(el).join('.') : '')),
      };
    },
  };
  return true;
})()`;

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const session = await openSession({
  port: 9600 + (process.pid % 60),
  width: Number(options.width),
  height: Number(options.height),
});

await session.cdp('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-color-scheme', value: options.scheme }],
});

const evaluate = (expression) => session.evaluate(`(${expression})()`);
const facetCall = async (name, ...args) =>
  await session.evaluate(`window.__parityFacets.${name}(${args.map((a) => JSON.stringify(a)).join(',')})`);

async function gotoApp(path) {
  await session.goto(`${options.origin}${path}`);
  const mounted = await session.wait('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)', 60000);
  if (!mounted) throw new Error(`app never mounted at ${options.origin}${path}`);
}

async function signInWithForm() {
  const creds = JSON.parse(readFileSync(options.creds, 'utf8'));
  await gotoApp('/welcome');
  await session.wait('Boolean(document.querySelector("input"))', 40000);
  await session.settle(600);
  await session.focus('input[autocomplete="email"], input[type="email"], input');
  await session.insertText(creds.email);
  await session.settle(400);
  await session.clickText('continue|sign in|log in|next');
  if (await session.wait('Boolean(document.querySelector("input[type=password]"))', 25000)) {
    await session.focus('input[type=password]');
    await session.insertText(creds.password);
    await session.settle(400);
    await session.clickText('sign in|log in|continue');
  }
  await session.wait('Boolean(location.pathname && !location.pathname.startsWith("/welcome"))', 40000);
}

try {
  if (options.token) {
    const seeded = JSON.parse(readFileSync(options.token, 'utf8'));
    await gotoApp('/welcome');
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': options.origin,
      'nudge.theme': options.theme,
    });
    await gotoApp(options.route);
  } else {
    await signInWithForm();
    await gotoApp(options.route);
  }
  await session.settle(2000);
  await session.evaluate(EXTRACTOR);
  const themeClass = await session.evaluate('document.documentElement.className');

  const surfaces = [];
  for (const surface of SURFACES) {
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await session.settle(500);
    await evaluate(`() => window.__parityFacets.markExisting()`);
    const finder = surface.find ?? surface.name;
    const closedBefore = await facetCall('triggerAttrs', finder);
    const popupsBefore = await facetCall('openPopups');
    const trigger = JSON.parse(await session.evaluate(`(() => { const el = window.__parityFacets.triggerOf(${JSON.stringify(surface.find ?? surface.name)}); if (!el) return 'null'; const r = el.getBoundingClientRect(); return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 }); })()`));
    if (!trigger) {
      surfaces.push({ name: surface.name, found: false, reason: 'trigger-missing' });
      continue;
    }
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: trigger.x, y: trigger.y });
    await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: trigger.x, y: trigger.y, button: 'left', clickCount: 1 });
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: trigger.x, y: trigger.y, button: 'left', clickCount: 1 });
    await session.settle(120);
    const during = await facetCall('surface', surface.find ?? surface.name);
    await session.settle(700);
    const settled = await facetCall('surface', surface.find ?? surface.name);
    await session.cdp('Page.captureScreenshot', { format: 'png' }).then(async (shot) => {
      writeFileSync(`${options.out.replace(/\.json$/, '')}-${settled.name}.png`, Buffer.from(shot.data, 'base64'));
    }).catch(() => {});
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await session.settle(600);
    const afterEscape = JSON.parse(await evaluate(`() => JSON.stringify({ closed: window.__parityFacets.closed(), focusTag: document.activeElement ? document.activeElement.tagName.toLowerCase() : null, focusRole: document.activeElement ? document.activeElement.getAttribute('role') : null, focusCls: document.activeElement ? (document.activeElement.getAttribute('class') ?? '').split(/\\s+/).slice(0,3).join('.') : null })`));
    const closedAfter = await facetCall('triggerAttrs', finder);
    const popupsAfter = await facetCall('openPopups');
    await evaluate(`() => { const el = window.__parityFacets.triggerOf(${JSON.stringify(finder)}); if (el) { el.setAttribute('data-parity-focus', ''); el.focus(); } return Boolean(el); }`);
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13 });
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13 });
    await session.settle(700);
    const keyboardOpen = await facetCall('triggerAttrs', finder);
    const keyboardPopup = await facetCall('surface', finder);
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
    await session.settle(500);
    surfaces.push({
      ...settled,
      name: surface.name,
      expectedRole: surface.role,
      during,
      afterEscape,
      triggerStates: {
        closedBefore,
        popupsBefore,
        pointerOpen: settled.trigger ? settled.trigger.attrs : null,
        closedAfter,
        popupsAfter,
        keyboardOpen,
        keyboardPopupAttrs: keyboardPopup && keyboardPopup.popup ? keyboardPopup.popup.attrs : null,
        keyboardFocusTag: keyboardPopup ? keyboardPopup.focus : null,
      },
    });
  }

  const result = {
    label: options.label ?? 'popover-facets',
    origin: options.origin,
    route: options.route,
    theme: options.theme,
    prefersColorScheme: options.scheme,
    resolvedThemeClass: themeClass,
    viewport: { width: Number(options.width), height: Number(options.height), dpr: 2 },
    styleKeys: STYLE_KEYS,
    surfaces,
  };
  mkdirSync(dirname(options.out), { recursive: true });
  writeFileSync(options.out, JSON.stringify(result, null, 2));
  console.log(`${result.label} wrote ${options.out}`);
  for (const surface of surfaces) {
    console.log(` - ${surface.name}: found=${surface.found} role=${surface.popup?.role ?? null} items=${surface.items?.length ?? 0} popup=${surface.popup ? `${Math.round(surface.popup.rect.x)},${Math.round(surface.popup.rect.y)} ${Math.round(surface.popup.rect.w)}x${Math.round(surface.popup.rect.h)}` : 'none'} pos=${surface.popup?.style?.position ?? '-'} zi=${surface.popup?.style?.zIndex ?? '-'} anims=${(surface.during?.animations ?? []).length}`);
  }
} catch (error) {
  console.error(`${options.label ?? 'popover-facets'} FAILED: ${error?.message ?? error}`);
  const diag = await session.evaluate('(() => ({ href: location.href, text: (document.body?.innerText ?? "").slice(0, 160) }))()').catch(() => null);
  console.error('DIAG ' + JSON.stringify(diag));
  process.exitCode = 1;
} finally {
  await Promise.race([session.close(), delay(4000)]);
}
