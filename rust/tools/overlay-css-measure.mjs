import { writeFile, mkdir } from 'node:fs/promises';
import { openSession } from './ui-parity-cdp.mjs';

const FIXTURE = 'file:///Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/overlays-visual/rust/parity/overlays/fixture.html';
const CSS = process.env.CSS;
const LABEL = process.env.LABEL ?? 'after';
if (!CSS) throw new Error('Set CSS=/abs/path/to/primitives.css');

const PARTS = [
  'menu', 'menuContent', 'menuItem', 'menuItem3', 'menuSeparator',
  'popover', 'dialog', 'dialogHeader', 'dialogBody', 'dialogFooter',
  'tab', 'tabList', 'tabContent',
];
const KEYS = [
  'borderRadius', 'cornerShape', 'backgroundColor', 'color', 'padding',
  'border', 'boxShadow', 'backdropFilter', 'minHeight', 'fontSize',
  'fontWeight', 'transitionDuration', 'transitionTimingFunction', 'overflow', 'gap',
];

const session = await openSession({ width: 1280, height: 900, port: 9520 });
try {
  const url = `${FIXTURE}?css=${encodeURIComponent('file://' + CSS)}`;
  await session.goto(url);
  await session.wait('document.documentElement.dataset.ready === "1"', 20000);
  await session.settle(1200);
  const result = await session.evaluate(`(() => {
    const parts = ${JSON.stringify(PARTS)};
    const keys = ${JSON.stringify(KEYS)};
    const out = { css: ${JSON.stringify(CSS)}, nodes: {} };
    for (const part of parts) {
      const node = document.querySelector('[data-part="' + part + '"]');
      if (!node) { out.nodes[part] = null; continue; }
      const s = getComputedStyle(node);
      const rec = {};
      for (const k of keys) rec[k] = s[k];
      const r = node.getBoundingClientRect();
      rec._rect = { w: Math.round(r.width), h: Math.round(r.height) };
      out.nodes[part] = rec;
    }
    return out;
  })();`);
  await mkdir('parity/overlays', { recursive: true });
  await writeFile(`parity/overlays/fixture-${LABEL}.json`, JSON.stringify(result, null, 2));
  for (const part of PARTS) {
    const n = result.nodes[part];
    if (!n) { process.stdout.write(`${part}: MISSING\n`); continue; }
    process.stdout.write(`${part}: r=${n.borderRadius} corner=${n.cornerShape || '-'} bg=${(n.backgroundColor || '').slice(0,26)} color=${(n.color || '').slice(0,26)} pad=${n.padding} minH=${n.minHeight} fs=${n.fontSize} fw=${n.fontWeight} brd=${(n.border || '').slice(0,20)} trans=${n.transitionDuration} ${n.transitionTimingFunction}\n`);
  }
  process.stdout.write(`\nwrote parity/overlays/fixture-${LABEL}.json\n`);
} finally {
  await session.close();
}
