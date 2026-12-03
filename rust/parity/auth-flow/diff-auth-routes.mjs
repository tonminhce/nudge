import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));

const STYLE_KEYS = [
  'fontSize',
  'fontWeight',
  'lineHeight',
  'color',
  'backgroundColor',
  'padding',
  'margin',
  'borderRadius',
  'gap',
  'boxShadow',
  'display',
  'flexDirection',
  'alignItems',
  'justifyContent',
  'opacity',
  'transition',
];

const ROUTES = [
  'verify-email',
  'reset-password-token',
  'invite-hash',
  'workspace-activation',
  'create/profile',
  'sync/emails',
  'invite-team',
  'book-call',
  'plan-required',
  'authorize',
  'getting-started',
  'dpa',
];

const num = (value) => Number.parseFloat(String(value ?? '').replace(/px$/, ''));
const same = (a, b) => {
  const x = num(a);
  const y = num(b);
  if (Number.isFinite(x) && Number.isFinite(y)) return Math.abs(x - y) <= 0.5;
  return String(a ?? '') === String(b ?? '');
};

const loadPair = (directory, suffix) => {
  const reference = join(directory, `reference${suffix}`);
  const port = join(directory, `port${suffix}`);
  if (!existsSync(reference) || !existsSync(port)) return null;
  return {
    state: suffix === '.json' ? 'authed' : 'guest',
    reference: JSON.parse(readFileSync(reference, 'utf8')),
    port: JSON.parse(readFileSync(port, 'utf8')),
  };
};

const loadPairs = (directory) => {
  const found = ['.json', '-guest.json']
    .map((suffix) => loadPair(directory, suffix))
    .filter(Boolean);
  if (found.length) return found;
  const only = (base) => {
    for (const suffix of ['.json', '-guest.json']) {
      const path = join(directory, `${base}${suffix}`);
      if (existsSync(path)) return { payload: JSON.parse(readFileSync(path, 'utf8')), file: `${base}${suffix}` };
    }
    return null;
  };
  return [{ state: 'partial', reference: only('reference')?.payload ?? null, port: only('port')?.payload ?? null }];
};

const elementsOf = (payload) => (payload?.dom?.elements ?? []).filter(
  (element) => typeof element?.tag === 'string',
);

const textNodes = (payload) => elementsOf(payload).filter((element) => element.text !== '');

const textKey = (node) => `${node.depth}|${node.tag}|${node.text.slice(0, 48).toLowerCase()}`;

const indexByText = (payload) => {
  const map = new Map();
  for (const node of textNodes(payload)) {
    const key = textKey(node);
    if (!map.has(key)) map.set(key, []);
    map.get(key).push(node);
  }
  return map;
};

const tagCounts = (payload) => {
  const map = new Map();
  for (const node of elementsOf(payload)) map.set(node.tag, (map.get(node.tag) ?? 0) + 1);
  return map;
};

const compare = (reference, port) => {
  const refIndex = indexByText(reference);
  const portIndex = indexByText(port);
  const missing = [];
  const extra = [];
  const styled = [];
  for (const [key, nodes] of refIndex) {
    const mine = portIndex.get(key) ?? [];
    if (!mine.length) {
      missing.push(key);
      continue;
    }
    const count = Math.min(nodes.length, mine.length);
    for (let position = 0; position < count; position += 1) {
      const left = nodes[position];
      const right = mine[position];
      const delta = {};
      for (const property of STYLE_KEYS) {
        if (!same(left.style?.[property], right.style?.[property])) {
          delta[property] = { reference: left.style?.[property], nudge: right.style?.[property] };
        }
      }
      const box = ['x', 'y', 'w', 'h'].filter((axis) => Math.abs((left.box?.[axis] ?? 0) - (right.box?.[axis] ?? 0)) > 1);
      if (box.length) delta.box = { axis: box, reference: left.box, nudge: right.box };
      if (Object.keys(delta).length) styled.push({ key, delta });
    }
    if (mine.length !== nodes.length) {
      (mine.length > nodes.length ? extra : missing).push(`${key}#count ${nodes.length}->${mine.length}`);
    }
  }
  for (const key of portIndex.keys()) if (!refIndex.has(key)) extra.push(key);
  const refTags = tagCounts(reference);
  const portTags = tagCounts(port);
  const structure = [];
  for (const tag of new Set([...refTags.keys(), ...portTags.keys()])) {
    const left = refTags.get(tag) ?? 0;
    const right = portTags.get(tag) ?? 0;
    if (left !== right) structure.push({ tag, reference: left, nudge: right });
  }
  const animations = (capture) =>
    (capture?.dom?.animations ?? []).map((animation) => `${animation.duration}:${animation.easing}`);
  return {
    referenceNodes: reference?.dom?.nodeCount ?? null,
    portNodes: port?.dom?.nodeCount ?? null,
    referenceUrl: reference?.dom?.finalUrl ?? null,
    portUrl: port?.dom?.finalUrl ?? null,
    structure,
    referenceText: (reference?.dom?.text ?? '').replace(/\s+/g, ' ').trim(),
    portText: (port?.dom?.text ?? '').replace(/\s+/g, ' ').trim(),
    missing,
    extra,
    styled,
    animations: { reference: animations(reference), port: animations(port) },
  };
};

const rows = [];
for (const route of ROUTES) {
  const directory = join(HERE, route);
  for (const pair of loadPairs(directory)) {
    if (!pair.reference || !pair.port) {
      rows.push({
        route,
        side: pair.reference ? 'reference only' : pair.port ? 'port only' : 'no capture',
        referenceNodes: pair.reference?.dom?.nodeCount ?? null,
        portNodes: pair.port?.dom?.nodeCount ?? null,
        structure: [],
        missing: [],
        extra: [],
        styled: [],
        open: 'no comparable pair',
      });
      continue;
    }
    const result = compare(pair.reference, pair.port);
    rows.push({ route, side: pair.state, ...result });
  }
}

writeFileSync(
  join(HERE, 'diff.json'),
  JSON.stringify(
    { generatedAt: new Date().toISOString(), routes: rows.map(({ referenceText, portText, ...row }) => row) },
    null,
    2,
  ),
);

const lines = [
  '| route | pair | reference nodes | port nodes | style deltas | verdict |',
  '| --- | --- | --- | --- | --- | --- |',
];
for (const row of rows) {
  const style = row.styled?.length ?? 0;
  const words = (row.missing?.length ?? 0) + (row.extra?.length ?? 0);
  const shape = row.structure?.length ?? 0;
  const deltas = style + words + shape;
  const parts = [];
  if (style) parts.push(`${style} style`);
  if (words) parts.push(`${words} text`);
  if (shape) parts.push(`${shape} tag-count`);
  const verdict = row.open
    ? `OPEN — ${row.open}`
    : deltas === 0
      ? 'MATCH'
      : `DELTA (${style} style, ${words} text, ${shape} tags)`;
  lines.push(
    `| /${routePath(row.route)} | ${row.side ?? '—'} | ${row.referenceNodes ?? '—'} | ${row.portNodes ?? '—'} | ${style} | ${verdict} |`,
  );
}
console.log(lines.join('\n'));

const detail = [];
for (const row of rows) {
  if (row.open || (!row.styled?.length && !row.missing?.length && !row.extra?.length)) continue;
  detail.push(`### /${routePath(row.route)} (${row.side})`);
  detail.push(`- landed: reference \`${shortUrl(row.referenceUrl)}\` · port \`${shortUrl(row.portUrl)}\``);
  for (const key of row.missing ?? []) detail.push(`- reference-only node: ${key}`);
  for (const key of row.extra ?? []) detail.push(`- port-only node: ${key}`);
  for (const entry of row.styled ?? []) {
    const keys = Object.keys(entry.delta).join(', ');
    detail.push(`- ${entry.key}: ${keys}`);
  }
}
writeFileSync(join(HERE, 'diff-detail.md'), `${detail.join('\n')}\n`);

function routePath(route) {
  if (route === 'reset-password-token') return 'reset-password/:token';
  if (route === 'invite-hash') return 'invite/:hash';
  return route;
}

function shortUrl(url) {
  if (!url) return '—';
  const withoutOrigin = url.replace(/^https?:\/\/[^/]+/, '');
  return withoutOrigin.split('?')[0] || '/';
}
