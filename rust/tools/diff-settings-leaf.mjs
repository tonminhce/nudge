import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = new URL(process.env.LEAF_DIFF_DIR ?? '../parity/settings/leaf/', import.meta.url)
  .pathname;
const refDir = new URL(process.env.LEAF_DIFF_REF_DIR ?? process.env.LEAF_DIFF_DIR ?? '../parity/settings/leaf/', import.meta.url).pathname;
const prefix = process.env.LEAF_DIFF_PREFIX ?? 'nudge';
const base = process.env.LEAF_DIFF_OUT ?? 'leaf-diff';
const routes = (process.env.LEAF_DIFF_ROUTES ?? 'settings-profile,settings-community,settings-experience').split(',');

const num = (value) => Number.parseFloat(String(value ?? '').replace(/px$/, '')) || 0;
const leftOf = (page) => {
  const nodes = (page?.leafModel ?? []).filter((l) => l.rect?.w > 1 && !(l.rect.x === 0 && l.rect.y === 0));
  return nodes.length ? Math.min(...nodes.map((l) => l.rect.x)) : 0;
};
const styleDelta = (a, b) => {
  const keys = ['fontSize', 'fontWeight', 'color', 'backgroundColor', 'padding', 'borderRadius', 'gap', 'textTransform', 'letterSpacing'];
  const out = {};
  for (const key of keys) {
    const left = a?.[key] ?? '';
    const right = b?.[key] ?? '';
    if (left !== right) out[key] = { reference: left, nudge: right };
  }
  return out;
};
const hrefKey = (href) =>
  (href ?? '')
    .split('?')[0]
    .replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi, '<id>')
    .replace(/[0-9a-f]{16,}/gi, '<id>');
const keyOf = (node) => `${node.kind}::${(node.text ?? '').trim().toLowerCase()}::${hrefKey(node.href)}::${node.inputType ?? ''}`;
const index = (page) => {
  const map = new Map();
  for (const node of page?.leafModel ?? []) {
    const key = keyOf(node);
    if (!map.has(key)) map.set(key, []);
    map.get(key).push(node);
  }
  return map;
};

const report = [];
for (const route of routes) {
  const refPath = join(refDir, `reference-${route}.json`);
  const nudgePath = join(dir, `${prefix}-${route}.json`);
  if (!existsSync(refPath) || !existsSync(nudgePath)) {
    report.push({ route, skipped: 'missing capture', reference: existsSync(refPath), nudge: existsSync(nudgePath) });
    continue;
  }
  const ref = JSON.parse(readFileSync(refPath, 'utf8'));
  const nudge = JSON.parse(readFileSync(nudgePath, 'utf8'));
  const refLeft = leftOf(ref);
  const nudgeLeft = leftOf(nudge);
  const refIndex = index(ref);
  const nudgeIndex = index(nudge);
  const missing = [];
  const extra = [];
  const styled = [];
  for (const [key, nodes] of refIndex) {
    const mine = nudgeIndex.get(key) ?? [];
    const count = nodes.length - mine.length;
    if (count > 0) missing.push({ node: nodes[0].text ?? nodes[0].href ?? nodes[0].kind, kind: nodes[0].kind, count });
    for (let i = 0; i < Math.min(nodes.length, mine.length); i++) {
      const deltas = styleDelta(nodes[i].style, mine[i].style);
      const refRect = nodes[i].rect;
      const nudgeRect = mine[i].rect;
      const geometry = {};
      for (const axis of ['w', 'h']) if (num(refRect?.[axis]) !== num(nudgeRect?.[axis])) geometry[axis] = { reference: refRect?.[axis], nudge: nudgeRect?.[axis] };
      const refX = refRect ? refRect.x - refLeft : null;
      const nudgeX = nudgeRect ? nudgeRect.x - nudgeLeft : null;
      if (refX !== null && nudgeX !== null && Math.abs(refX - nudgeX) > 6) geometry.left = { reference: refX, nudge: nudgeX };
      const refY = refRect?.y;
      const nudgeY = nudgeRect?.y;
      if (refY !== undefined && nudgeY !== undefined && Math.abs(refY - nudgeY) > 12) geometry.y = { reference: refY, nudge: nudgeY };
      if (Object.keys(deltas).length || Object.keys(geometry).length) {
        styled.push({ text: nodes[i].text ?? nodes[i].href ?? nodes[i].kind, kind: nodes[i].kind, style: deltas, geometry });
      }
    }
  }
  for (const [key, nodes] of nudgeIndex) if (!refIndex.has(key)) extra.push({ node: nodes[0].text ?? nodes[0].href ?? nodes[0].kind, kind: nodes[0].kind, count: nodes.length });
  report.push({
    route,
    leaves: { reference: ref.leafModel.length, nudge: nudge.leafModel.length },
    container: { reference: ref.containerStyle, nudge: nudge.containerStyle, delta: styleDelta(ref.containerStyle, nudge.containerStyle) },
    headerTopBar: { reference: (ref.topBars ?? []).map((b) => ({ cls: b.cls, rect: b.rect, bg: b.style.backgroundColor })), nudge: (nudge.topBars ?? []).map((b) => ({ cls: b.cls, rect: b.rect, bg: b.style.backgroundColor })) },
    missing,
    extra,
    deltas: styled,
  });
}

writeFileSync(join(dir, `${base}.json`), JSON.stringify(report, null, 2));
const md = [];
for (const item of report) {
  md.push(`## ${item.route}`);
  if (item.skipped) { md.push(`_${item.skipped}_`); md.push(''); continue; }
  md.push(`leaves: reference ${item.leaves.reference}, nudge ${item.leaves.nudge}`);
  md.push(`container delta: ${JSON.stringify(item.container.delta)}`);
  md.push(`missing on nudge (${item.missing.length}): ${item.missing.map((m) => `${m.kind} "${m.node}"${m.count > 1 ? ` x${m.count}` : ''}`).join('; ') || 'none'}`);
  md.push(`extra on nudge (${item.extra.length}): ${item.extra.map((m) => `${m.kind} "${m.node}"`).join('; ') || 'none'}`);
  md.push(`style/geometry deltas (${item.deltas.length}):`);
  for (const d of item.deltas) md.push(`- ${d.kind} "${String(d.text).slice(0, 40)}" ${JSON.stringify({ ...d.style, ...d.geometry })}`);
  md.push('');
}
writeFileSync(join(dir, `${base}.md`), `# Settings leaf diff (reference 2.61.0 vs nudge ${new Date().toISOString().slice(0, 10)})\n\n${md.join('\n')}\n`);
process.stdout.write(`wrote ${join(dir, `${base}.md`)} and ${join(dir, `${base}.json`)}\n`);
