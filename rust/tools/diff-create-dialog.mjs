import { readFileSync } from 'node:fs';

const REF = process.env.DIFF_REF ?? 'parity/ui/create-dialog-reference-2026-12-01.json';
const NUDGE = process.env.DIFF_NUDGE ?? 'parity/ui/create-dialog-nudge-after-2026-12-01.json';
const PROPS = [
  'fontSize',
  'fontWeight',
  'color',
  'backgroundColor',
  'gap',
  'padding',
  'borderTopWidth',
  'borderTopColor',
  'borderLeftWidth',
  'borderLeftColor',
  'borderRadius',
  'alignItems',
  'justifyContent',
  'flexDirection',
  'overflow',
];
const color = (v) =>
  String(v ?? '')
    .replace('color(display-p3 ', 'p3')
    .replace('rgba(0, 0, 0, 0)', 'transparent');
const px = (n, k) => Math.round(n?.rect?.[k] ?? 0);
const load = (file) => JSON.parse(readFileSync(file, 'utf8'));
const pick = (n) => ({
  chain: n.chain,
  tag: n.tag,
  cls: n.cls || '-',
  aria: n.aria ?? '-',
  testid: n.testid ?? '-',
  text: (n.text ?? '').slice(0, 26),
  rect: `${px(n, 'w')}x${px(n, 'h')}@(${px(n, 'x')},${px(n, 'y')})`,
  style: Object.fromEntries(PROPS.map((p) => [p, color(n.style?.[p])])),
});

const probes = [
  ['panel root', (n) => n.depth === 0],
  ['panel shell', (n) => n.tag === 'aside' || (n.role === 'dialog' && n.depth === 1)],
  ['body wrapper', (n) => px(n, 'h') === 900 && px(n, 'w') === 399],
  ['header row', (n) => px(n, 'h') === 48 && px(n, 'w') > 300],
  [
    'title chain',
    (n) =>
      /record-create-title-(block|inner|content|label)/.test(n.cls) ||
      (px(n, 'h') === 24 && px(n, 'w') > 300 && px(n, 'x') < 1100 && px(n, 'y') < 100),
  ],
  ['title identity', (n) => px(n, 'y') < 100 && px(n, 'h') === 24 && px(n, 'w') > 100 && px(n, 'w') < 200],
  ['icon chip', (n) => n.tag === 'div' && px(n, 'w') === 24 && px(n, 'h') === 24 && Boolean(n.icon)],
  ['chip glyph', (n) => n.tag === 'svg' && px(n, 'w') === 16],
  ['title heading', (n) => n.tag === 'h3' || n.cls === 't-dialog-title'],
  ['title copy', (n) => /^Create [A-Z]/.test(n.text ?? '')],
  ['header actions', (n) => /record-create-header-actions/.test(n.cls) || (px(n, 'h') === 24 && px(n, 'w') < 60 && px(n, 'w') > 20)],
  ['close button', (n) => (n.aria ?? '') === 'Close side panel'],
  ['panel body', (n) => px(n, 'h') === 852 || /record-create-content/.test(n.cls)],
  ['form', (n) => n.tag === 'form'],
  [
    'fields list',
    (n) =>
      /record-create-fields/.test(n.cls) ||
      (px(n, 'w') === 367 && n.tag === 'div' && n.style?.gap === '12px'),
  ],
  ['footer', (n) => px(n, 'h') === 41 || /record-create-footer$/.test(n.cls)],
  ['footer actions', (n) => /record-create-actions$/.test(n.cls) || (px(n, 'w') === 375 && px(n, 'h') === 24)],
  ['kebab button', (n) => (n.aria ?? '') === 'Options'],
  ['create button', (n) => (n.testid ?? '') === 'record-creation-form-create-button'],
  ['create label', (n) => (n.text ?? '') === 'Create' && n.tag === 'span'],
  ['kbd hint', (n) => (n.text ?? '') === '⌘⏎'],
];

const rows = [];
const collect = (capture, side) => {
  for (const [name, match] of probes) {
    capture.nodes
      .filter((n) => match(n))
      .slice(0, 6)
      .forEach((node, i) => rows.push({ name, i, side, node: pick(node) }));
  }
};

const ref = load(REF);
const nudge = load(NUDGE);
collect(ref, 'ref');
collect(nudge, 'nudge');

const byKey = new Map();
for (const r of rows) {
  const k = `${r.name}#${r.i}`;
  if (!byKey.has(k)) byKey.set(k, {});
  byKey.get(k)[r.side] = r.node;
}

const glyph = (n) => /tabler-icon-([\w-]+)/.exec(n.cls ?? '')?.[1] ?? null;

const line = (label, n) =>
  `${label.padEnd(12)} ${n.tag.padEnd(6)} ${(n.cls || '-').padEnd(30)} ${n.rect.padEnd(18)} ${JSON.stringify(
    Object.fromEntries(Object.entries(n.style).filter(([, v]) => v && v !== 'normal' && v !== '0px' && v !== 'auto')),
  ).slice(0, 200)}`;

let paired = 0;
let clean = 0;
const summary = [];
for (const [key, pair] of byKey) {
  if (!pair.ref || !pair.nudge) {
    summary.push(`${key}: ${pair.ref ? 'reference-only' : 'port-only'}`);
    console.log(`\n## ${key} UNPAIRED`);
    if (pair.ref) console.log('  ref  ', line('', pair.ref));
    if (pair.nudge) console.log('  nudge', line('', pair.nudge));
    continue;
  }
  paired += 1;
  const diffs = [];
  if (pair.ref.tag !== pair.nudge.tag) diffs.push(`tag ${pair.ref.tag}->${pair.nudge.tag}`);
  const refGlyph = glyph(pair.ref);
  const nudgeGlyph = glyph(pair.nudge);
  if (refGlyph && nudgeGlyph && refGlyph !== nudgeGlyph) diffs.push(`glyph ${refGlyph}->${nudgeGlyph}`);
  if (pair.ref.rect !== pair.nudge.rect) diffs.push(`rect ${pair.ref.rect}->${pair.nudge.rect}`);
  for (const p of PROPS) {
    if (pair.ref.style[p] !== pair.nudge.style[p]) diffs.push(`${p} ${pair.ref.style[p] || '-'}->${pair.nudge.style[p] || '-'}`);
  }
  if (diffs.length) {
    summary.push(`${key}: ${diffs.length} delta(s)`);
    console.log(`\n## ${key} ${diffs.join(' | ')}`);
    console.log('  ref  ', line('', pair.ref));
    console.log('  nudge', line('', pair.nudge));
  } else {
    clean += 1;
    console.log(`\n## ${key} MATCH`);
  }
}

console.log(
  `\npairs=${paired} clean=${clean} deltas=${paired - clean} unpaired=${summary.filter((s) => /only/.test(s)).length}`,
);
console.log(`ref nodes=${ref.nodes.length} nudge nodes=${nudge.nodes.length}`);
console.log('ref tokens:', JSON.stringify(ref.tokens ?? {}));
console.log('nudge tokens:', JSON.stringify(nudge.tokens ?? {}));
for (const s of summary) console.log(`  - ${s}`);
