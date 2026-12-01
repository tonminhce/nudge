import { writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { openSession } from './ui-parity-cdp.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const assets = resolve(here, '../crates/front-app/assets');

const order = [
  'tokens-light.css',
  'tokens-dark.css',
  'style.css',
  'parity-cells.css',
  'primitives.css',
  'animations.css',
];

const probes = [
  ['recordTableRow', 'div', 'record-table-row'],
  ['tableRow', 'div', 't-table-row'],
  ['drawerItem', 'div', 'drawer-item'],
  ['collapsibleContent', 'div', 't-collapsible-content'],
  ['button', 'button', 't-button'],
  ['listItemAction', 'div', 't-list-item-action'],
  ['sidePanelShell', 'div', 'record-side-panel-shell'],
  ['commandMenuPanel', 'div', 'command-menu-panel'],
  ['commandMenuItem', 'div', 'command-menu-item'],
  ['switchThumb', 'div', 't-switch-thumb'],
  ['toastItem', 'div', 't-toast-item'],
  ['authInput', 'input', 'auth-input'],
  ['authSubmit', 'button', 'auth-submit'],
  ['authBrand', 'div', 'auth-brand'],
  ['authBrandInner', 'div', 'auth-brand-inner'],
  ['authLogo', 'a', 'auth-logo'],
  ['authLogoMark', 'div', 'auth-logo-mark'],
  ['authBadgeWrap', 'div', 'auth-workspace-badge-wrap'],
  ['authBadge', 'span', 'auth-workspace-badge'],
  ['authBadgeFallback', 'span', 'auth-workspace-badge > span'],
  ['authForm', 'form', 'auth-form'],
  ['authFooter', 'div', 'auth-footer'],
  ['authSubmitRow', 'div', 'auth-submit-row'],
];

const links = order
  .map((name) => `<link rel="stylesheet" href="${pathToFileURL(join(assets, name)).href}" />`)
  .join('\n');

const body = probes
  .map(([id, tag, cls]) => `<${tag} id="${id}" class="${cls}">probe</${tag}>`)
  .join('\n');

const htmlPath = join(tmpdir(), 'nudge-port-css-probe.html');
writeFileSync(
  htmlPath,
  `<!doctype html><html><head><meta charset="utf-8" />${links}</head><body><div class="light" id="light">${body}</div><div class="dark" id="dark">${body}</div></body></html>`,
);

const session = await openSession({ port: Number(process.env.CDP_PORT ?? 9490) });
await session.goto(pathToFileURL(htmlPath).href);
await session.wait('document.readyState === "complete"', 30000);
await session.settle(600);

const result = await session.evaluate(`(() => {
  const read = (root) => {
    const out = {};
    for (const node of root.querySelectorAll('[id]')) {
      const s = getComputedStyle(node);
      out[node.id] = {
        className: node.className,
        tag: node.tagName.toLowerCase(),
        parentTag: node.parentElement?.tagName.toLowerCase() ?? null,
        parentClass: typeof node.parentElement?.className === 'string' ? node.parentElement.className : null,
        childTags: [...node.children].map((c) => c.tagName.toLowerCase()),
        rect: { x: node.getBoundingClientRect().width, y: node.getBoundingClientRect().height },
        transitionProperty: s.transitionProperty,
        transitionDuration: s.transitionDuration,
        transitionTimingFunction: s.transitionTimingFunction,
        position: s.position,
        inset: s.inset,
        textAlign: s.textAlign,
        margin: s.margin,
        minWidth: s.minWidth,
        minHeight: s.minHeight,
        width: s.width,
        height: s.height,
        color: s.color,
        backgroundColor: s.backgroundColor,
        border: s.border,
        fontFamily: s.fontFamily,
        fontSize: s.fontSize,
        fontWeight: s.fontWeight,
      };
    }
    return out;
  };
  const root = getComputedStyle(document.documentElement);
  const tok = (name) => root.getPropertyValue(name).trim();
  const glyphs = {};
  const sample = document.querySelector('#light .auth-workspace-badge > span');
  const font = sample ? getComputedStyle(sample).font : getComputedStyle(document.body).font;
  for (const letter of ['M', 'N']) {
    const probe = document.createElement('span');
    probe.textContent = letter;
    probe.style.cssText = 'position:absolute;visibility:hidden;white-space:pre;font:' + font;
    document.body.appendChild(probe);
    glyphs[letter] = probe.getBoundingClientRect().width;
    probe.remove();
  }
  return {
    tokens: {
      instant: tok('--t-animation-duration-instant'),
      fast: tok('--t-animation-duration-fast'),
      normal: tok('--t-animation-duration-normal'),
      slow: tok('--t-animation-duration-slow'),
      clickableBackgroundTransition: tok('--t-clickable-element-background-transition'),
    },
    light: read(document.querySelector('#light')),
    dark: read(document.querySelector('#dark')),
    glyphs,
    glyphFont: font,
  };
})()`);

await session.close().catch(() => {});
const outPath = process.env.OUT ?? 'parity/ui/port-css-transition-2026-12-01.json';
writeFileSync(outPath, JSON.stringify(result, null, 2));
console.log('tokens', JSON.stringify(result.tokens));
console.log('glyph font:', result.glyphFont);
console.log('glyph widths:', JSON.stringify(result.glyphs));
for (const [id, value] of Object.entries(result.dark)) {
  console.log(
    id.padEnd(20),
    value.tag.padEnd(6),
    value.position.padEnd(9),
    value.inset.padEnd(22),
    value.textAlign.padEnd(7),
    value.margin.padEnd(14),
    value.width.padEnd(8),
    value.height.padEnd(8),
    value.color,
  );
}
console.log('output', outPath);
