import { readFileSync, writeFileSync } from 'node:fs';

const REF = process.env.SHOW_PAGE_REFERENCE_JSON;
const PORT = process.env.SHOW_PAGE_PORT_JSON;
const OUT = process.env.SHOW_PAGE_DIFF_OUT;

if (!REF || !PORT) throw new Error('SHOW_PAGE_REFERENCE_JSON and SHOW_PAGE_PORT_JSON are required');

const reference = JSON.parse(readFileSync(REF, 'utf8'));
const port = JSON.parse(readFileSync(PORT, 'utf8'));

const ALIGN = process.env.SHOW_PAGE_ALIGN ?? 'aside';
const asideChain = (nodes) => {
  const root = nodes.find((node) => node.chain === 'p');
  if (!root) return null;
  if (root.tag === 'aside') return 'p';
  const child = nodes.find((node) => node.chain === 'p.0');
  return child?.tag === 'aside' ? 'p.0' : null;
};
const align = (nodes) => {
  const aside = asideChain(nodes);
  if (!aside) return nodes;
  if (ALIGN === 'root') {
    if (aside !== 'p') return nodes;
    return nodes.map((node) => ({
      ...node,
      chain: node.chain === 'p' ? 'p.0' : `p.0${node.chain.slice(1)}`,
    }));
  }
  return nodes
    .filter((node) => node.chain === aside || node.chain.startsWith(`${aside}.`))
    .map((node) => ({ ...node, chain: `p${node.chain.slice(aside.length)}` }));
};
const refNodes = align(reference.nodes ?? []);
const portNodes = align(port.nodes ?? []);

const byChain = (nodes) => new Map(nodes.map((node) => [node.chain, node]));
const refIndex = byChain(refNodes);
const portIndex = byChain(portNodes);

const PROPS = [
  ['display', 'style.display'],
  ['position', 'style.position'],
  ['gap', 'style.gap'],
  ['padding', 'style.padding'],
  ['height', 'style.height'],
  ['fontSize', 'style.fontSize'],
  ['fontWeight', 'style.fontWeight'],
  ['color', 'style.color'],
  ['backgroundColor', 'style.backgroundColor'],
  ['borderRadius', 'style.borderRadius'],
  ['borderBottomWidth', 'style.borderBottomWidth'],
  ['overflow', 'style.overflow'],
  ['justifyContent', 'style.justifyContent'],
  ['alignItems', 'style.alignItems'],
  ['zIndex', 'style.zIndex'],
];

const num = (v) => (typeof v === 'number' ? Math.round(v * 10) / 10 : v);
const rectOf = (node) => {
  const r = node.rect ?? {};
  return `x${num(r.x)} y${num(r.y)} ${num(r.w)}x${num(r.h)}`;
};
const rectDelta = (a, b) => {
  const d = (k) => num((b.rect?.[k] ?? 0) - (a.rect?.[k] ?? 0));
  return `dx${d('x')} dy${d('y')} dw${d('w')} dh${d('h')}`;
};
const label = (node) => `${node.tag}${node.cls ? `.${node.cls.split('.')[0]}` : ''}${node.aria ? `[${node.aria}]` : ''}${node.testid ? `[${node.testid}]` : ''}`;
const styleAt = (node, path) => path.split('.').reduce((acc, key) => acc?.[key], node);

const chains = [...new Set([...refIndex.keys(), ...portIndex.keys()])].sort((a, b) => {
  const pa = a.split('.').length - b.split('.').length;
  return pa !== 0 ? pa : a.localeCompare(b);
});

const rows = [];
for (const chain of chains) {
  const ref = refIndex.get(chain);
  const portNode = portIndex.get(chain);
  if (!ref) {
    rows.push({ kind: 'port-only', chain, ref: '', port: label(portNode), rect: rectOf(portNode), styles: '' });
    continue;
  }
  if (!portNode) {
    rows.push({ kind: 'ref-only', chain, ref: label(ref), port: '', rect: rectOf(ref), styles: '' });
    continue;
  }
  const diffs = PROPS.filter(([name, path]) => {
    const a = styleAt(ref, path);
    const b = styleAt(portNode, path);
    return a !== b;
  }).map(([name]) => `${name}: ref ${styleAt(ref, PROPS.find(([n]) => n === name)[1])} / port ${styleAt(portNode, PROPS.find(([n]) => n === name)[1])}`);
  const sameTag = ref.tag === portNode.tag;
  const sameText = (ref.text ?? '') === (portNode.text ?? '');
  const geometry = rectDelta(ref, portNode);
  const clean = sameTag && sameText && geometry === 'dx0 dy0 dw0 dh0' && diffs.length === 0;
  rows.push({
    kind: clean ? 'match' : 'diff',
    chain,
    ref: `${label(ref)} "${(ref.text ?? '').slice(0, 24)}"`,
    port: `${label(portNode)} "${(portNode.text ?? '').slice(0, 24)}"`,
    rect: geometry,
    styles: diffs.join('; '),
  });
}

const counts = {
  reference: refNodes.length,
  port: portNodes.length,
  matched: rows.filter((row) => row.kind === 'match').length,
  mismatched: rows.filter((row) => row.kind === 'diff').length,
  referenceOnly: rows.filter((row) => row.kind === 'ref-only').length,
  portOnly: rows.filter((row) => row.kind === 'port-only').length,
};

const lines = [];
lines.push('| area | chain | reference node | port node | rect delta | style deltas |');
lines.push('| --- | --- | --- | --- | --- | --- |');
for (const row of rows) {
  const area = row.chain.split('.').length <= 2 ? 'shell' : row.chain.startsWith('p.1') ? 'header' : row.chain.startsWith('p.2') ? 'body/footer' : 'other';
  lines.push(`| ${row.kind} ${area} | \`${row.chain}\` | ${row.ref} | ${row.port} | ${row.rect} | ${row.styles} |`);
}

const report = { counts, referenceRoot: reference.rootRect ?? reference.root?.rect, portRoot: port.rootRect, rows };
if (OUT) writeFileSync(OUT, JSON.stringify(report, null, 2));
console.log(JSON.stringify(counts, null, 2));
console.log(lines.join('\n'));
