import { writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const REFERENCE = process.env.REFERENCE_PARITY_ORIGIN ?? 'http://127.0.0.1:3001';

const selectors = {
  layout: '.swdi819',
  brand: '.f5jqen4',
  brandInner: 'div.si03ohs',
  logoImage: 'div.s1u3xbtx',
  logo: 'a[href="/welcome"]',
  badgeWrap: 'div:has(> span[class^="_root_"])',
  badge: 'span[class^="_root_"]',
  badgeFallback: 'span[class^="_fallback_"]',
  headingWrap: '.sfyinng',
  headingText: '.sfyinng > div > div',
  form: 'form',
  field: '.svbhmn0',
  input: 'input[autocomplete="email"]',
  btnWrap: '.su9hunl',
  submit: 'button[type="submit"]',
  footer: 'div:has(> a[href*="privacy"])',
};

const probe = `(() => {
  const selectors = ${JSON.stringify(selectors)};
  const props = [
    'display', 'position', 'inset', 'left', 'top', 'right', 'bottom', 'width', 'height',
    'minWidth', 'minHeight', 'maxWidth', 'margin', 'padding', 'textAlign', 'alignItems',
    'justifyContent', 'flexDirection', 'gap', 'fontFamily', 'fontSize', 'fontWeight',
    'letterSpacing', 'lineHeight', 'color', 'background', 'backgroundColor', 'border',
    'borderRadius', 'overflow', 'transform', 'lineBreak',
  ];
  const out = {};
  for (const [name, selector] of Object.entries(selectors)) {
    const node = document.querySelector(selector);
    if (!node) { out[name] = null; continue; }
    const s = getComputedStyle(node);
    const style = {};
    for (const p of props) style[p] = s[p];
    out[name] = {
      tag: node.tagName.toLowerCase(),
      className: typeof node.className === 'string' ? node.className : '',
      parentTag: node.parentElement?.tagName.toLowerCase() ?? null,
      parentClass: typeof node.parentElement?.className === 'string' ? node.parentElement.className : null,
      style,
      html: node.outerHTML.slice(0, 900),
      children: [...node.children].map((c) => ({
        tag: c.tagName.toLowerCase(),
        className: typeof c.className === 'string' ? c.className : '',
        text: (c.textContent ?? '').trim().slice(0, 30),
        html: c.outerHTML.slice(0, 400),
      })),
    };
  }
  return out;
})()`;

const session = await openSession({ port: Number(process.env.CDP_PORT ?? 9495) });
await session.goto(REFERENCE + '/welcome');
await session.wait('Boolean(document.querySelector("form"))', 30000);
await session.settle(1500);
const result = await session.evaluate(probe);
await session.close().catch(() => {});
const out = process.env.OUT ?? 'parity/ui/reference-welcome-dom-2026-12-01.json';
writeFileSync(out, JSON.stringify(result, null, 2));
for (const [name, value] of Object.entries(result)) {
  if (!value) { console.log(name, 'NOT FOUND'); continue; }
  console.log('===', name, value.tag, value.className);
  console.log('   html:', value.html.replace(/\s+/g, ' ').slice(0, 260));
}
console.log('output', out);
