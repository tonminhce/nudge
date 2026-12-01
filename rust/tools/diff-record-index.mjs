import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname } from 'node:path';

const REF = process.env.PARITY_REF;
const PORT = process.env.PARITY_PORT_JSON;
const OUT = process.env.PARITY_OUT;
const TOL = Number(process.env.PARITY_TOL ?? 0.5);

if (!REF || !PORT) throw new Error('PARITY_REF and PARITY_PORT_JSON are required');

const ref = JSON.parse(readFileSync(REF, 'utf8'));
const port = JSON.parse(readFileSync(PORT, 'utf8'));

const GEOMETRY = ['x', 'y', 'w', 'h'];
const STYLE_KEYS = [
  'display', 'position', 'zIndex', 'top', 'left', 'width', 'minWidth', 'height',
  'gridTemplateColumns', 'flexDirection', 'alignItems', 'justifyContent', 'gap',
  'padding', 'margin', 'fontSize', 'fontWeight', 'lineHeight', 'fontFamily',
  'color', 'backgroundColor', 'borderBottomWidth', 'borderBottomColor',
  'borderRightWidth', 'borderRightColor', 'borderTopWidth', 'borderRadius',
  'boxShadow', 'opacity', 'overflow', 'whiteSpace', 'cursor', 'boxSizing', 'transition',
];

const normalize = (value) => {
  if (value === null || value === undefined || value === '') return null;
  const text = String(value).trim();
  const rgb = text.match(/^rgba?\(([^)]+)\)$/);
  if (rgb) {
    const parts = rgb[1].split(',').map((p) => Number(p.trim()));
    const [r, g, b] = parts.map((p) => Math.round(p));
    return `#${[r, g, b].map((p) => p.toString(16).padStart(2, '0')).join('')}${parts.length > 3 && parts[3] !== '1' ? '/' + parts[3] : ''}`;
  }
  const p3 = text.match(/^color\(display-p3\s+([^)]+)\)$/);
  if (p3) {
    const parts = p3[1].split(/[\s/]+/).filter(Boolean).map((p) => Number(p));
    const [r, g, b] = parts.slice(0, 3).map((p) => Math.round(p * 255));
    const alpha = parts.length > 3 ? '/' + parts[3] : '';
    return `#${[r, g, b].map((p) => p.toString(16).padStart(2, '0')).join('')}${alpha}`;
  }
  return text.replace(/\s+/g, ' ');
};

const numeric = (value) => {
  const match = String(value).match(/-?\d+(\.\d+)?/);
  return match ? Number(match[0]) : null;
};

const differences = [];
const keys = [...new Set([...Object.keys(ref.nodes), ...Object.keys(port.nodes)])];
for (const key of keys) {
  const a = ref.nodes[key];
  const b = port.nodes[key];
  const aFound = a?.found === true;
  const bFound = b?.found === true;
  if (!aFound && !bFound) continue;
  if (!aFound) {
    differences.push({ key, kind: 'reference-missing', reference: null, nudge: `${b.tag}.${b.cls} @${b.rect.x},${b.rect.y} ${b.rect.w}x${b.rect.h}` });
    continue;
  }
  if (!bFound) {
    differences.push({ key, kind: 'port-missing', reference: `${a.tag}.${a.cls} @${a.rect.x},${a.rect.y} ${a.rect.w}x${a.rect.h}`, nudge: null });
    continue;
  }
  for (const axis of GEOMETRY) {
    const rv = a.rect[axis];
    const nv = b.rect[axis];
    if (Math.abs(rv - nv) > TOL) differences.push({ key, kind: 'geometry', field: axis, reference: rv, nudge: nv, delta: Math.round((nv - rv) * 100) / 100 });
  }
  for (const field of STYLE_KEYS) {
    const rv = normalize(a.style?.[field]);
    const nv = normalize(b.style?.[field]);
    if (rv === nv) continue;
    const rn = numeric(rv);
    const nn = numeric(nv);
    if (rn !== null && nn !== null && String(rv).replace(/[-\d.]/g, '') === String(nv).replace(/[-\d.]/g, '') && Math.abs(rn - nn) <= TOL) continue;
    differences.push({ key, kind: 'style', field, reference: a.style?.[field], nudge: b.style?.[field] });
  }
  if ((a.role ?? null) !== (b.role ?? null)) differences.push({ key, kind: 'aria', field: 'role', reference: a.role, nudge: b.role });
  if ((a.aria ?? null) !== (b.aria ?? null)) differences.push({ key, kind: 'aria', field: 'aria-label', reference: a.aria, nudge: b.aria });
  if ((a.own ?? '') !== (b.own ?? '')) differences.push({ key, kind: 'text', field: 'ownText', reference: a.own, nudge: b.own });
  if (a.found && b.found && a.tag !== b.tag) differences.push({ key, kind: 'structure', field: 'tag', reference: `${a.tag}.${a.cls}`, nudge: `${b.tag}.${b.cls}` });
}

const grouped = {};
for (const entry of differences) {
  const bucket = `${entry.key}:${entry.kind}${entry.field ? ':' + entry.field : ''}`;
  grouped[bucket] = (grouped[bucket] ?? 0) + 1;
}

const summary = {
  reference: { origin: ref.origin, route: ref.route, theme: ref.themeAttr, headPosition: ref.headSticky },
  nudge: { origin: port.origin, route: port.route, theme: port.themeAttr, headPosition: port.headSticky },
  bodyBackground: { reference: ref.bodyBackground, nudge: port.bodyBackground },
  differenceCount: differences.length,
  byKind: differences.reduce((acc, e) => ({ ...acc, [e.kind]: (acc[e.kind] ?? 0) + 1 }), {}),
  differences,
};

if (OUT) {
  mkdirSync(dirname(OUT), { recursive: true });
  writeFileSync(OUT, JSON.stringify(summary, null, 2));
}

console.log(`=== ${ref.side} grid node-pair diff ===`);
console.log(`theme ref=${ref.themeAttr} port=${port.themeAttr} | head ref=${ref.headSticky.position}/z${ref.headSticky.zIndex} port=${port.headSticky.position}/z${port.headSticky.zIndex}`);
console.log(`bodyBackground ref=${ref.bodyBackground} port=${port.bodyBackground}`);
console.log(`differences: ${differences.length} ${JSON.stringify(summary.byKind)}`);
const seen = new Set();
for (const entry of differences) {
  const sig = `${entry.kind}${entry.field ?? ''}`;
  if (process.env.PARITY_ALL !== '1' && seen.has(`${entry.key}${sig}`) && seen.size > 400) continue;
  seen.add(`${entry.key}${sig}`);
  if (entry.kind === 'style') console.log(`  style  ${entry.key}.${entry.field}: ref=${entry.reference} port=${entry.nudge}`);
  else if (entry.kind === 'geometry') console.log(`  geom   ${entry.key}.${entry.field}: ref=${entry.reference} port=${entry.nudge} (Δ${entry.delta})`);
  else console.log(`  ${entry.kind.padEnd(6)} ${entry.key}: ${JSON.stringify(entry.reference)} -> ${JSON.stringify(entry.nudge)}`);
}
if (OUT) console.log(`wrote ${OUT}`);
