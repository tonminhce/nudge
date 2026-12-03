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

const loadPair = (directory) => {
  for (const suffix of ['.json', '-guest.json']) {
    const reference = join(directory, `reference${suffix}`);
    const port = join(directory, `port${suffix}`);
    if (existsSync(reference) && existsSync(port)) {
      return {
        state: suffix === '.json' ? 'authed' : 'guest',
        reference: JSON.parse(readFileSync(reference, 'utf8')),
        port: JSON.parse(readFileSync(port, 'utf8')),
      };
    }
  }
  const only = (base) => {
    for (const suffix of ['.json', '-guest.json']) {
      const path = join(directory, `${base}${suffix}`);
      if (existsSync(path)) return { payload: JSON.parse(readFileSync(path, 'utf8')), file: `${base}${suffix}` };
    }
    return null;
  };
  return { state: 'partial', reference: only('reference')?.payload ?? null, port: only('port')?.payload ?? null };
};

const textNodes = (capture) =>
  (capture?.dom?.elements ?? []).filter((element) => element.text !== '');

const textKey = (node) => `${node.depth}|${node.tag}|${node.text.slice(0, 48).toLowerCase()}`;

const indexByText = (capture) => {
  const map = new Map();
  for (const node of textNodes(capture?.dom)) {
    const key = textKey(node);
    if (!map.has(key)) map.set(key, []);
    map.get(key).push(node);
  }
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
  const animations = (capture) =>
    (capture?.dom?.animations ?? []).map((animation) => `${animation.duration}:${animation.easing}`);
  return {
    referenceNodes: reference?.dom?.nodeCount ?? null,
    portNodes: port?.dom?.nodeCount ?? null,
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
  const reference = load(directory, 'reference');
  const port = load(directory, 'port');
  if (!reference || !port) {
    rows.push({
      route,
      referenceNodes: reference?.payload?.dom?.nodeCount ?? null,
      portNodes: port?.payload?.dom?.nodeCount ?? null,
      missing: [],
      extra: [],
      styled: [],
      open: `missing ${reference ? '' : 'reference '}${port ? '' : 'port'} capture`,
    });
    continue;
  }
  const result = compare(reference.payload, port.payload);
  rows.push({ route, referenceFile: reference.file, portFile: port.file, ...result });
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
  '| route | reference nodes | port nodes | style deltas | verdict |',
  '| --- | --- | --- | --- | --- |',
];
for (const row of rows) {
  const deltas = (row.styled?.length ?? 0) + (row.missing?.length ?? 0) + (row.extra?.length ?? 0);
  const verdict = row.open ? `OPEN — ${row.open}` : deltas === 0 ? 'MATCH' : `DELTA (${deltas})`;
  lines.push(
    `| /${routePath(row.route)} | ${row.referenceNodes ?? '—'} | ${row.portNodes ?? '—'} | ${deltas} | ${verdict} |`,
  );
}
console.log(lines.join('\n'));

function routePath(route) {
  if (route === 'reset-password-token') return 'reset-password/:token';
  if (route === 'invite-hash') return 'invite/:hash';
  return route;
}
