import { readFileSync } from 'node:fs';

const REF = process.env.DIFF_REF ?? 'parity/ui/show-page-reference-2026-12-01.json';
const NUDGE = process.env.DIFF_NUDGE ?? 'parity/ui/show-page-nudge-after-2026-12-01.json';
const PROPS = ['fontSize', 'fontWeight', 'color', 'backgroundColor', 'gap', 'padding', 'borderTopWidth', 'borderTopColor', 'borderBottomWidth', 'borderBottomColor', 'borderRadius', 'alignItems', 'flexDirection'];
const color = (v) => String(v ?? '').replace('color(display-p3 ', 'p3').replace('rgba(0, 0, 0, 0)', 'transparent');

const load = (file) => JSON.parse(readFileSync(file, 'utf8'));
const pick = (n) => ({
  chain: n.chain, tag: n.tag, cls: n.cls || '-', text: (n.text ?? '').slice(0, 26),
  rect: n.rect ? `${Math.round(n.rect.w)}x${Math.round(n.rect.h)}@(${Math.round(n.rect.x)},${Math.round(n.rect.y)})` : '-',
  style: Object.fromEntries(PROPS.map((p) => [p, color(n.style?.[p])])),
});

const probes = [
  ['panel root', (n) => n.chain === 'p'],
  ['header', (n) => /record-side-panel-header/.test(n.cls) || (n.tag === 'header')],
  ['title block', (n) => n.cls === 'side-panel-title'],
  ['title container', (n) => n.cls === 'side-panel-title-container'],
  ['title portal', (n) => n.cls === 'side-panel-title-portal'],
  ['identifier', (n) => n.cls === 'side-panel-identifier'],
  ['identity', (n) => n.cls === 'side-panel-title-identity'],
  ['avatar slot', (n) => n.cls === 'side-panel-avatar-slot'],
  ['avatar', (n) => /avatar/i.test(n.cls) && n.cls !== 'side-panel-avatar-slot'],
  ['text container', (n) => n.cls === 'side-panel-title-text-container'],
  ['title heading', (n) => n.tag === 'h3'],
  ['title label', (n) => n.cls === 'side-panel-title-label'],
  ['title value', (n) => n.cls === 'side-panel-title-value'],
  ['actions row', (n) => n.cls === 'side-panel-actions'],
  ['header btn', (n) => n.tag === 'button' && /^24x24/.test(n.rect)],
  ['content', (n) => /record-side-panel-content/.test(n.cls) || n.role === 'region'],
  ['scroll', (n) => /side-panel-scroll/.test(n.cls)],
  ['field list', (n) => /field-list/.test(n.cls)],
  ['field row', (n) => /field-row/.test(n.cls)],
  ['field heading', (n) => /field-heading/.test(n.cls)],
  ['field icon', (n) => /field-icon/.test(n.cls)],
  ['field label', (n) => /field-label/.test(n.cls)],
  ['field value', (n) => /field-value/.test(n.cls) && !/text/.test(n.cls)],
  ['field text', (n) => /field-value-text/.test(n.cls)],
  ['footer', (n) => /side-panel-footer/.test(n.cls) && !/actions|options|menu/i.test(n.cls)],
  ['footer actions', (n) => /footer-actions/.test(n.cls)],
];

const rows = [];
const collect = (capture, side) => {
  for (const [name, match] of probes) {
    const hits = capture.nodes.map(pick).filter(match);
    hits.slice(0, side === 'ref' ? 99 : 3).forEach((node, i) => rows.push({ name, i, side, node }));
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

const line = (label, n) => `${label.padEnd(15)} ${n.tag.padEnd(6)} ${(n.cls || '-').padEnd(28)} ${n.rect.padEnd(20)} ${JSON.stringify(Object.fromEntries(Object.entries(n.style).filter(([, v]) => v && v !== 'normal' && v !== '0px' && v !== 'auto'))).slice(0, 220)}`;

for (const [key, pair] of byKey) {
  if (!pair.ref || !pair.nudge) {
    console.log(`\n## ${key}`);
    if (pair.ref) console.log('  REF only  ', line(pair.ref.cls, pair.ref));
    if (pair.nudge) console.log('  NUDGE only', line(pair.nudge.cls, pair.nudge));
    continue;
  }
  const diffs = [];
  if (pair.ref.tag !== pair.nudge.tag) diffs.push(`tag ${pair.ref.tag}->${pair.nudge.tag}`);
  if (pair.ref.rect !== pair.nudge.rect) diffs.push(`rect ${pair.ref.rect}->${pair.nudge.rect}`);
  for (const p of PROPS) if (pair.ref.style[p] !== pair.nudge.style[p]) diffs.push(`${p} ${pair.ref.style[p]}->${pair.nudge.style[p]}`);
  console.log(`\n## ${key} ${diffs.length ? diffs.join(' | ') : 'MATCH'}`);
  if (diffs.length) {
    console.log('  ref  ', line('', pair.ref));
    console.log('  nudge', line('', pair.nudge));
  }
}

console.log(`\nref nodes=${ref.nodes.length} nudge nodes=${nudge.nodes.length}`);
console.log('ref tokens:', JSON.stringify(ref.tokens ?? {}));
console.log('nudge tokens:', JSON.stringify(nudge.tokens ?? {}));
