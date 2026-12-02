import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { parseArgs } from 'node:util';

import { openSession } from './ui-parity-cdp.mjs';

const { values: options } = parseArgs({
  options: {
    origin: { type: 'string' },
    token: { type: 'string' },
    out: { type: 'string' },
    route: { type: 'string', default: '/objects/people' },
    theme: { type: 'string', default: 'system' },
    scheme: { type: 'string', default: 'light' },
    selector: { type: 'string', default: '[data-testid="workspace-dropdown"]' },
    label: { type: 'string', default: 'drawer-header' },
  },
});

if (!options.origin || !options.token || !options.out) {
  throw new Error('usage: --origin --token --out [--route --theme --scheme --selector --label]');
}

const STYLE_KEYS = [
  'display', 'position', 'top', 'right', 'bottom', 'left', 'inset', 'transform', 'zIndex',
  'width', 'height', 'minWidth', 'maxWidth', 'padding', 'margin', 'gap', 'flexDirection',
  'alignItems', 'justifyContent', 'flex', 'flexShrink', 'boxSizing', 'overflow', 'borderRadius',
  'border', 'borderWidth', 'borderStyle', 'borderColor', 'backgroundColor', 'color',
  'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'opacity', 'boxShadow',
  'cursor', 'whiteSpace', 'textOverflow', 'userSelect', 'textAlign', 'verticalAlign',
];

const EXTRACTOR = `(() => {
  const STYLE_KEYS = ${JSON.stringify(STYLE_KEYS)};
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const facet = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of STYLE_KEYS) o[k] = s[k]; return o; };
  const attrs = (el) => { const o = {}; for (const a of el.attributes) { if (a.name === 'style' || /^_r_/.test(a.name)) continue; o[a.name] = a.value.slice(0, 60); } return o; };
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean);
  const named = (el) => cls(el).filter((n) => !/^s[0-9a-z]{5,}$/.test(n) && !/^_[a-zA-Z]/.test(n));
  const node = (el) => ({
    tag: el.tagName.toLowerCase(),
    cls: cls(el).slice(0, 6),
    named: named(el),
    attrs: attrs(el),
    text: (el.childElementCount === 0 ? (el.textContent ?? '').replace(/\\s+/g, ' ').trim() : '').slice(0, 40),
    rect: box(el),
    style: facet(el),
  });
  window.__headerDump = (selector, up, down) => {
    const start = document.querySelector(selector);
    if (!start) return null;
    const ancestors = [];
    let nodeRef = start;
    for (let i = 0; i < up && nodeRef && nodeRef.tagName !== 'HTML'; i += 1) { ancestors.push(node(nodeRef)); nodeRef = nodeRef.parentElement; }
    const subtree = [];
    const walk = (el, depth) => {
      if (depth > down) return;
      subtree.push({ depth, ...node(el) });
      for (const child of el.children) walk(child, depth + 1);
    };
    walk(start, 0);
    return { selector: start.getAttribute('data-testid') ?? start.className, ancestors, subtree };
  };
  return true;
})()`;

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const session = await openSession({ port: 9700 + (process.pid % 40), width: 1440, height: 900 });

await session.cdp('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-color-scheme', value: options.scheme }],
});

try {
  const seeded = JSON.parse(readFileSync(options.token, 'utf8'));
  await session.goto(`${options.origin}/welcome`);
  await session.wait('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)', 60000);
  await session.settle(800);
  await session.storage({
    'nudge.token': seeded.token,
    'nudge.workspaceId': seeded.workspaceId,
    'nudge.serverUrl': options.origin,
    'nudge.theme': options.theme,
  });
  await session.goto(`${options.origin}${options.route}`);
  const mounted = await session.wait('Boolean(document.querySelector(\'[data-testid="workspace-dropdown"]\'))', 60000);
  if (!mounted) throw new Error(`workspace chip never rendered at ${options.origin}${options.route}`);
  await session.settle(2000);
  await session.evaluate(EXTRACTOR);
  const dump = await session.evaluate(
    `window.__headerDump(${JSON.stringify(options.selector)}, 4, 4)`,
  );
  const result = {
    label: options.label,
    origin: options.origin,
    route: options.route,
    theme: options.theme,
    prefersColorScheme: options.scheme,
    styleKeys: STYLE_KEYS,
    dump: JSON.parse(dump ?? 'null'),
  };
  mkdirSync(dirname(options.out), { recursive: true });
  writeFileSync(options.out, JSON.stringify(result, null, 2));
  console.log(`${options.label} wrote ${options.out}`);
  if (!result.dump) {
    console.log('dump: null (selector did not match)');
  } else {
    for (const n of result.dump.subtree) {
      console.log(` ${'  '.repeat(n.depth)}${n.tag}.${(n.named || []).join('.')} ${n.rect.w}x${n.rect.h}@${n.rect.x},${n.rect.y} pad=${n.style.padding} border=${n.style.borderWidth} gap=${n.style.gap} fw=${n.style.fontWeight} bg=${n.style.backgroundColor} "${n.text}"`);
    }
  }
} catch (error) {
  console.error(`${options.label} FAILED: ${error?.message ?? error}`);
  process.exitCode = 1;
} finally {
  await Promise.race([session.close(), delay(4000)]);
}
