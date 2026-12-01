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
  ['drawerSectionLabel', 'div', 'drawer-section-label'],
  ['collapsibleContent', 'div', 't-collapsible-content'],
  ['button', 'button', 't-button'],
  ['listItemAction', 'div', 't-list-item-action'],
  ['sidePanelShell', 'div', 'record-side-panel-shell'],
  ['commandMenuPanel', 'div', 'command-menu-panel'],
  ['commandMenuItem', 'div', 'command-menu-item'],
  ['switchThumb', 'div', 't-switch-thumb'],
  ['toastItem', 'div', 't-toast-item'],
  ['toastDismiss', 'div', 't-toast-dismiss'],
  ['authInput', 'input', 'auth-input'],
  ['authSubmit', 'button', 'auth-submit'],
  ['recordTableHead', 'div', 'record-table-head'],
  ['recordTableAddNew', 'div', 'record-table-add-new'],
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
  `<!doctype html><html class="light"><head><meta charset="utf-8" />${links}</head><body>${body}</body></html>`,
);

const session = await openSession({ port: Number(process.env.CDP_PORT ?? 9490) });
await session.goto(pathToFileURL(htmlPath).href);
await session.wait('document.readyState === "complete"', 30000);
await session.settle(600);

const result = await session.evaluate(`(() => {
  const root = getComputedStyle(document.documentElement);
  const tok = (name) => root.getPropertyValue(name).trim();
  const out = {
    tokens: {
      instant: tok('--t-animation-duration-instant'),
      fast: tok('--t-animation-duration-fast'),
      normal: tok('--t-animation-duration-normal'),
      slow: tok('--t-animation-duration-slow'),
      clickableBackgroundTransition: tok('--t-clickable-element-background-transition'),
    },
    elements: {},
  };
  for (const node of document.querySelectorAll('[id]')) {
    const s = getComputedStyle(node);
    out.elements[node.id] = {
      className: node.className,
      transitionProperty: s.transitionProperty,
      transitionDuration: s.transitionDuration,
      transitionTimingFunction: s.transitionTimingFunction,
      transitionDelay: s.transitionDelay,
    };
  }
  return out;
})()`);

await session.close().catch(() => {});
const outPath = process.env.OUT ?? 'parity/ui/port-css-transition-2026-12-01.json';
writeFileSync(outPath, JSON.stringify(result, null, 2));
console.log('tokens', JSON.stringify(result.tokens));
for (const [id, value] of Object.entries(result.elements)) {
  console.log(id.padEnd(20), value.transitionProperty.padEnd(28), value.transitionDuration.padEnd(16), value.transitionTimingFunction);
}
console.log('output', outPath);
