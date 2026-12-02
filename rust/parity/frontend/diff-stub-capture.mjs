import { readFileSync } from 'node:fs';

const PREFIXES = process.env.DIFF_PAIRS
  ? JSON.parse(process.env.DIFF_PAIRS)
  : [
      ['workflows/reference-workflows-light', 'workflows/nudge-workflows-light'],
      ['workflows/reference-workflow-light', 'workflows/nudge-workflow-light'],
      ['agents/reference-agents-light', 'agents/nudge-agents-light'],
      ['agents/reference-agent-light', 'agents/nudge-agent-light'],
      ['workflows/reference-workflows', 'workflows/nudge-workflows'],
      ['workflows/reference-workflow-detail', 'workflows/nudge-workflow'],
      ['agents/reference-agents', 'agents/nudge-agents'],
      ['agents/reference-agent-detail', 'agents/nudge-agent'],
    ];

const PROPS = [
  'fontSize', 'fontWeight', 'lineHeight', 'color', 'backgroundColor', 'padding', 'gap',
  'borderRadius', 'borderBottomWidth', 'borderBottomColor', 'boxShadow', 'display',
  'flexDirection', 'alignItems', 'minHeight', 'height', 'transitionDuration',
  'transitionTimingFunction', 'textTransform',
];

const clean = (value) =>
  String(value ?? '').replace('color(display-p3 ', 'p3').replace('rgba(0, 0, 0, 0)', 'transparent');

const load = (prefix, kind) => JSON.parse(readFileSync(`${prefix}-${kind}.json`, 'utf8'));

const side = (prefix) => {
  const dom = load(prefix, 'dom');
  const styles = load(prefix, 'styles');
  const byPath = new Map(styles.map((entry) => [entry.path, entry]));
  return { dom, nodes: dom.structure, byPath };
};

const find = (side, probe) => {
  for (const node of side.nodes) {
    if (probe.classes && !node.classes.some((cls) => probe.classes.test(cls))) continue;
    if (probe.tag && node.tag !== probe.tag) continue;
    if (probe.text && !probe.text.test(node.text)) continue;
    if (probe.depth !== undefined && node.depth !== probe.depth) continue;
    if (probe.geom) {
      const [x, y, w, h] = [node.box.x, node.box.y, node.box.width, node.box.height];
      const inside = (range, value) => value >= range[0] && value <= range[1];
      const ok =
        inside(probe.geom.x, x) &&
        inside(probe.geom.y, y) &&
        inside(probe.geom.width, w) &&
        inside(probe.geom.height, h);
      if (!ok) continue;
    }
    const styled = side.byPath.get(node.path);
    if (!styled) continue;
    return { node, styled };
  }
  return null;
};

const PROBES = [
  { name: 'page card', tag: 'div', geom: { x: [215, 226], y: [44, 52], width: [1200, 1240], height: [700, 900] } },
  { name: 'header title', text: /^(Workflows|Agents)$/, tag: 'h1' },
  { name: 'shell icon slot', classes: /icon/ },
  { name: 'filter button', classes: /IconButton|core-index-button/ },
  { name: 'empty headline', text: /^(Add your first Workflow|Add your first Agent|Something went wrong)$/ },
  { name: 'empty subtitle', text: /Please try again later|automate your work/ },
  { name: 'empty action', text: /^Add a Workflow$|^Add an Agent$/ },
  { name: 'unavailable message', text: /^(Workflow not found|Could not load this workflow)\.$/ },
  { name: 'breadcrumb', classes: /breadcrumb/ },
  { name: 'identifier bar', classes: /identifier/ },
  { name: 'identifier title', classes: /core-index-title/ },
  { name: 'created label', text: /^Created / },
];

const rows = [];
for (const [refPrefix, nudgePrefix] of PREFIXES) {
  const ref = side(refPrefix);
  const nudge = side(nudgePrefix);
  rows.push(`### ${refPrefix.split('/')[0]} ${ref.dom.url} vs ${nudge.dom.url}`);
  rows.push(`- nodes: reference ${ref.nodes.length}, port ${nudge.nodes.length}`);
  rows.push(`- document title: reference \`${ref.dom.title}\`, port \`${nudge.dom.title}\``);
  for (const probe of PROBES) {
    const left = find(ref, probe);
    const right = find(nudge, probe);
    if (!left && !right) continue;
    if (!left || !right) {
      rows.push(
        `- ${probe.name}: ${left ? 'reference only' : 'port only'}${
          left ? ` \`${left.node.classes.join(' ')}\` ${box(left.node)}` : ` \`${right.node.classes.join(' ')}\` ${box(right.node)}`
        }`,
      );
      continue;
    }
    const deltas = [];
    for (const key of ['width', 'height', 'x', 'y']) {
      const d = +(+right.node.box[key] - +left.node.box[key]).toFixed(1);
      if (Math.abs(d) > 0.05) deltas.push(`${key} ${sign(d)}px`);
    }
    for (const prop of PROPS) {
      const a = clean(left.styled.styles[prop]);
      const b = clean(right.styled.styles[prop]);
      if (a !== b) deltas.push(`${prop}: ${a} -> ${b}`);
    }
    rows.push(
      `- ${probe.name}: \`${left.node.classes.join(' ') || left.node.tag}\` "${left.node.text}" vs \`${
        right.node.classes.join(' ') || right.node.tag
      }\` "${right.node.text}"${deltas.length ? ' — ' + deltas.join(', ') : ' — identical box and probed styles'}`,
    );
  }
  rows.push('');
}

function box(node) {
  return `${node.box.width}x${node.box.height}@(${node.box.x},${node.box.y})`;
}

function sign(value) {
  return value > 0 ? `+${value}` : String(value);
}

console.log(rows.join('\n'));
