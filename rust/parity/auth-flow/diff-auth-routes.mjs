import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));

const ROUTES = [
  'verify-email', 'reset-password-token', 'invite-hash', 'workspace-activation',
  'create/profile', 'sync/emails', 'invite-team', 'book-call', 'plan-required',
  'authorize', 'getting-started', 'dpa',
];

const STATES = ['guest', 'session'];
const THEMES = ['light', 'dark'];

const ROLE_KEYS = [
  'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'color',
  'backgroundColor', 'borderRadius', 'padding', 'border', 'boxShadow', 'textTransform',
  'textAlign', 'height', 'width', 'opacity', 'cursor',
  'animationName', 'animationDuration', 'animationTimingFunction', 'animationDelay',
  'transitionDuration', 'transitionTimingFunction',
];

const num = (value) => Number.parseFloat(String(value ?? '').replace(/px$/, ''));

const P3_TO_SRGB = [
  [0.8225, 0.1774, 0.0],
  [0.0332, 0.9669, 0.0],
  [0.0171, 0.0724, 0.9108],
];

const parseColor = (raw) => {
  const value = String(raw ?? '').trim();
  if (!value || value === 'none') return null;
  let match = value.match(/^rgba?\(([^)]+)\)$/i);
  if (match) {
    const parts = match[1].split(/[\s,/]+/).filter(Boolean).map(Number);
    return { space: 'srgb', rgb: [parts[0], parts[1], parts[2]], alpha: parts[3] ?? 1 };
  }
  match = value.match(/^color\((display-p3|srgb|a98-rgb)\s+([^)]+)\)$/i);
  if (match) {
    const space = match[1].toLowerCase();
    const parts = match[2].trim().split(/[\s/]+/).filter(Boolean).map(Number);
    let rgb = [parts[0] * 255, parts[1] * 255, parts[2] * 255];
    if (space === 'display-p3') {
      rgb = P3_TO_SRGB.map((row) => row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]);
    }
    return { space: 'srgb', rgb, alpha: parts[3] ?? 1 };
  }
  return { space: 'raw', rgb: null, alpha: 1, raw: value };
};

const colorClose = (a, b) => {
  const left = parseColor(a);
  const right = parseColor(b);
  if (!left || !right) return left === right;
  if (left.space === 'raw' || right.space === 'raw') return normText(left.raw ?? a) === normText(right.raw ?? b);
  const dr = Math.abs(left.rgb[0] - right.rgb[0]);
  const dg = Math.abs(left.rgb[1] - right.rgb[1]);
  const db = Math.abs(left.rgb[2] - right.rgb[2]);
  const da = Math.abs((left.alpha ?? 1) - (right.alpha ?? 1));
  return Math.max(dr, dg, db) <= 2 && da <= 0.02;
};

const normText = (value) =>
  String(value ?? '')
    .toLowerCase()
    .replace(/["']/g, '')
    .replace(/\s+/g, ' ')
    .replace(/\s*([,/)])\s*/g, '$1')
    .trim();

const COLOR_KEYS = new Set(['color', 'backgroundColor', 'borderColor', 'border', 'boxShadow', 'backgroundImage']);

const styleEqual = (key, left, right) => {
  if (COLOR_KEYS.has(key)) return colorClose(left, right);
  const a = normText(left);
  const b = normText(right);
  if (a === b) return true;
  const x = num(a);
  const y = num(b);
  if (Number.isFinite(x) && Number.isFinite(y) && /^[-\d.]+(px)?$/.test(a) && /^[-\d.]+(px)?$/.test(b)) {
    return Math.abs(x - y) <= 0.5;
  }
  return false;
};

const loadCapture = (route, side, state, theme) => {
  const path = join(HERE, route, `${side}-${state}-${theme}.json`);
  if (!existsSync(path)) return null;
  try {
    return JSON.parse(readFileSync(path, 'utf8'));
  } catch {
    return null;
  }
};

const textKey = (node) => {
  const label = (node.fullText || node.text || '').toLowerCase().replace(/\s+/g, ' ').trim().slice(0, 48);
  if (label) return `${node.tag}|${label}`;
  return `${node.tag}|cls:${node.cls || '-'}|${Math.round(node.box.y / 40)}`;
};

const indexElements = (payload) => {
  const map = new Map();
  for (const node of payload?.dom?.elements ?? []) {
    if (node.tag === 'body' || node.tag === 'html') continue;
    const key = textKey(node);
    if (!map.has(key)) map.set(key, []);
    map.get(key).push(node);
  }
  return map;
};

const animationTuples = (payload) => {
  const out = [];
  for (const animation of payload?.dom?.animations ?? []) {
    out.push(`${animation.name ?? 'anon'}:${animation.duration}:${animation.easing}`);
  }
  for (const node of payload?.dom?.elements ?? []) {
    const names = String(node.style?.animationName ?? 'none').split(',');
    const durations = String(node.style?.animationDuration ?? '0s').split(',');
    const easings = String(node.style?.animationTimingFunction ?? 'ease').split(',');
    if (names.length === 1 && names[0].trim() === 'none') continue;
    names.forEach((name, i) => {
      out.push(`${name.trim()}:${(durations[i] ?? durations[0]).trim()}:${(easings[i] ?? easings[0]).trim()}`);
    });
  }
  return [...new Set(out)].sort();
};

const compareElements = (reference, port) => {
  const refIndex = indexElements(reference);
  const portIndex = indexElements(port);
  const missing = [];
  const extra = [];
  const styled = [];
  let compared = 0;
  for (const [key, nodes] of refIndex) {
    const mine = portIndex.get(key) ?? [];
    if (!mine.length) {
      missing.push(key);
      continue;
    }
    const count = Math.min(nodes.length, mine.length);
    for (let position = 0; position < count; position += 1) {
      compared += 1;
      const delta = {};
      for (const property of ROLE_KEYS) {
        if (!styleEqual(property, nodes[position].style?.[property], mine[position].style?.[property])) {
          delta[property] = { reference: nodes[position].style?.[property], port: mine[position].style?.[property] };
        }
      }
      const axes = ['x', 'y', 'w', 'h'].filter((axis) => Math.abs((nodes[position].box?.[axis] ?? 0) - (mine[position].box?.[axis] ?? 0)) > 1);
      if (axes.length) delta.box = { axes, reference: nodes[position].box, port: mine[position].box };
      if (Object.keys(delta).length) styled.push({ key, delta });
    }
    if (mine.length !== nodes.length) {
      (mine.length > nodes.length ? extra : missing).push(`${key}#count=${nodes.length}->${mine.length}`);
    }
  }
  for (const key of portIndex.keys()) if (!refIndex.has(key)) extra.push(key);
  return { missing, extra, styled, compared };
};

const compareRoles = (reference, port) => {
  const roles = {};
  for (const role of ['heading', 'primaryCta', 'card']) {
    const left = reference?.roles?.[role] ?? null;
    const right = port?.roles?.[role] ?? null;
    if (!left || !right) {
      roles[role] = { status: !left && !right ? 'absent-both' : !left ? 'port-only' : 'reference-only', reference: left?.fullText ?? null, port: right?.fullText ?? null };
      continue;
    }
    const delta = {};
    for (const property of ROLE_KEYS) {
      if (!styleEqual(property, left.style?.[property], right.style?.[property])) {
        delta[property] = { reference: left.style?.[property], port: right.style?.[property] };
      }
    }
    const axes = ['x', 'y', 'w', 'h'].filter((axis) => Math.abs((left.box?.[axis] ?? 0) - (right.box?.[axis] ?? 0)) > 1);
    if (axes.length) delta.box = { axes, reference: left.box, port: right.box };
    roles[role] = {
      status: Object.keys(delta).length ? 'delta' : 'match',
      reference: { text: left.fullText, box: left.box, style: left.style },
      port: { text: right.fullText, box: right.box, style: right.style },
      delta,
    };
  }
  return roles;
};

const themeEvidence = (payload) => payload?.dom?.theme ?? null;

const rows = [];
for (const route of ROUTES) {
  for (const state of STATES) {
    for (const theme of THEMES) {
      const reference = loadCapture(route, 'reference', state, theme);
      const port = loadCapture(route, 'port', state, theme);
      const base = { route, state, theme, referenceLanded: reference?.landed?.path ?? null, portLanded: port?.landed?.path ?? null };
      if (!reference && !port) continue;
      if (!reference || !port) {
        rows.push({
          ...base,
          verdict: 'unproven',
          reason: `missing ${reference ? 'port' : 'reference'} capture (${state}/${theme})`,
          referenceVerdict: reference?.verdict ?? null,
          portVerdict: port?.verdict ?? null,
        });
        continue;
      }
      if (reference.verdict === 'unproven') {
        rows.push({
          ...base,
          verdict: 'unproven',
          reason: `reference not reachable read-only: ${reference.reason}`,
          referenceVerdict: reference.verdict,
          portVerdict: port.verdict,
          referenceNodes: reference.dom.nodeCount,
          portNodes: port.dom.nodeCount,
        });
        continue;
      }
      const sameLanding = base.referenceLanded === base.portLanded;
      if (!sameLanding || reference.verdict !== port.verdict) {
        rows.push({
          ...base,
          verdict: 'unproven',
          reason: `sides do not compare the same page (reference ${reference.verdict} ${base.referenceLanded} vs port ${port.verdict} ${base.portLanded})`,
          referenceVerdict: reference.verdict,
          portVerdict: port.verdict,
          referenceNodes: reference.dom.nodeCount,
          portNodes: port.dom.nodeCount,
        });
        continue;
      }
      if (reference.verdict === 'redirect-contract') {
        rows.push({
          ...base,
          verdict: 'routing-match',
          reason: 'both sides redirect to the same target; content of that target is a different surface, not diffed here',
          referenceVerdict: reference.verdict,
          portVerdict: port.verdict,
          referenceNodes: reference.dom.nodeCount,
          portNodes: port.dom.nodeCount,
        });
        continue;
      }
      const elements = compareElements(reference, port);
      const roles = compareRoles(reference, port);
      const rolePairs = Object.values(roles).filter((r) => r?.reference && r?.port).length;
      const refAnimations = animationTuples(reference);
      const portAnimations = animationTuples(port);
      const animationDelta = [
        ...refAnimations.filter((t) => !portAnimations.includes(t)).map((t) => `reference-only ${t}`),
        ...portAnimations.filter((t) => !refAnimations.includes(t)).map((t) => `port-only ${t}`),
      ];
      const roleDelta = Object.entries(roles)
        .filter(([, value]) => value.status === 'delta' || value.status === 'reference-only' || value.status === 'port-only')
        .map(([name]) => name);
      const nodeDelta = (port.dom?.nodeCount ?? 0) - (reference.dom?.nodeCount ?? 0);
      const styleLegEmpty = elements.compared === 0 && rolePairs === 0;
      const themeMismatch = [
        ['reference', reference.dom?.theme?.colorScheme],
        ['port', port.dom?.theme?.colorScheme],
      ].filter(([, scheme]) => scheme && scheme !== theme).map(([which]) => `${which} reported ${which === 'reference' ? reference.dom.theme.colorScheme : port.dom.theme.colorScheme}`);
      const totalDelta = elements.styled.length + elements.missing.length + elements.extra.length +
        roleDelta.length + animationDelta.length;
      let verdict;
      if (styleLegEmpty) verdict = 'unproven';
      else if (themeMismatch.length) verdict = 'unproven';
      else if (totalDelta === 0) verdict = 'match';
      else verdict = 'delta';
      rows.push({
        ...base,
        verdict,
        reason: styleLegEmpty
          ? 'computed-style leg produced no comparable element pair'
          : themeMismatch.length
            ? `theme emulation did not take: ${themeMismatch.join(', ')}`
            : null,
        referenceVerdict: reference.verdict,
        portVerdict: port.verdict,
        referenceNodes: reference.dom.nodeCount,
        portNodes: port.dom.nodeCount,
        nodeDelta,
        elementsCompared: elements.compared,
        rolePairsCompared: rolePairs,
        styledDeltas: elements.styled.length,
        missingNodes: elements.missing,
        extraNodes: elements.extra,
        roleDeltas: roleDelta,
        animationDelta,
        animations: { reference: refAnimations, port: portAnimations },
        roles,
        themeEvidence: { reference: themeEvidence(reference), port: themeEvidence(port) },
        paramsAreReal: { reference: reference.paramsAreReal, port: port.paramsAreReal },
        detail: { styled: elements.styled },
      });
    }
  }
}

writeFileSync(join(HERE, 'diff.json'), JSON.stringify({ generatedAt: new Date().toISOString(), rows }, null, 1));

const short = (path) => (path ?? '—');
const table = [
  '| route | state/theme | reference landed | port landed | nodes ref→port | elements compared | style deltas | role deltas | animation deltas | verdict |',
  '| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |',
];
for (const row of rows) {
  table.push(
    `| /${row.route} | ${row.state}/${row.theme} | ${short(row.referenceLanded)} | ${short(row.portLanded)} | ` +
      `${row.referenceNodes ?? '—'}→${row.portNodes ?? '—'} | ${row.elementsCompared ?? 0}${row.rolePairsCompared ? `+${row.rolePairsCompared}r` : ''} | ` +
      `${row.styledDeltas ?? 0} | ${(row.roleDeltas ?? []).length} | ${(row.animationDelta ?? []).length} | ` +
      `**${row.verdict.toUpperCase()}**${row.reason ? ` — ${row.reason}` : ''} |`,
  );
}

const detail = [];
for (const row of rows) {
  if (row.verdict === 'match' || row.verdict === 'routing-match') continue;
  detail.push(`### /${row.route} — ${row.state}/${row.theme} — ${row.verdict}`);
  if (row.reason) detail.push(`- reason: ${row.reason}`);
  detail.push(`- landed: reference \`${short(row.referenceLanded)}\` · port \`${short(row.portLanded)}\``);
  if (row.nodeDelta != null) detail.push(`- node delta: ${row.nodeDelta > 0 ? '+' : ''}${row.nodeDelta} (${row.referenceNodes} → ${row.portNodes})`);
  for (const key of row.missingNodes ?? []) detail.push(`- reference-only node: ${key}`);
  for (const key of row.extraNodes ?? []) detail.push(`- port-only node: ${key}`);
  for (const entry of row.animationDelta ?? []) detail.push(`- animation: ${entry}`);
  for (const name of row.roleDeltas ?? []) {
    const role = row.roles?.[name];
    if (!role || !role.delta) {
      detail.push(`- role ${name}: ${role?.status}`);
      continue;
    }
    const keys = Object.entries(role.delta)
      .map(([key, pair]) => `${key} ref=${JSON.stringify(pair.reference)} port=${JSON.stringify(pair.port)}`)
      .join(' · ');
    detail.push(`- role ${name} ("${role.reference?.text ?? ''}" vs "${role.port?.text ?? ''}"): ${keys}`);
  }
  for (const entry of (row.detail?.styled ?? []).slice(0, 40)) {
    const keys = Object.entries(entry.delta)
      .map(([key, pair]) => `${key} ref=${JSON.stringify(pair.reference)} port=${JSON.stringify(pair.port)}`)
      .join(' · ');
    detail.push(`- element ${entry.key}: ${keys}`);
  }
  if ((row.detail?.styled ?? []).length > 40) detail.push(`- … ${row.detail.styled.length - 40} more styled elements`);
  detail.push('');
}

const roleLine = (role) => {
  const keys = Object.entries(role?.delta ?? {})
    .map(([key, pair]) => {
      if (key === 'box') return `box axes=${pair.axes.join('')} ref=${JSON.stringify(pair.reference)} port=${JSON.stringify(pair.port)}`;
      return `${key} ref=${JSON.stringify(pair.reference)} port=${JSON.stringify(pair.port)}`;
    })
    .join(' · ');
  return keys || 'no keys';
};

const roleTable = ['## Computed-style pairs (heading / primary CTA / card surface)', ''];
for (const row of rows) {
  if (!row.roles) continue;
  roleTable.push(`### /${row.route} — ${row.state}/${row.theme}`);
  for (const name of ['heading', 'primaryCta', 'card']) {
    const role = row.roles[name];
    if (!role) continue;
    if (role.status !== 'match') {
      roleTable.push(`- ${name}: ${role.status}${role.status === 'delta' ? ` — ${roleLine(role)}` : ''}${role.reference?.text || role.port?.text ? ` (ref "${role.reference?.text ?? ''}" / port "${role.port?.text ?? ''}")` : ''}`);
      continue;
    }
    roleTable.push(`- ${name}: match — "${role.reference.text}"`);
    roleTable.push(`  - font ${role.reference.style.fontSize}/${role.reference.style.fontWeight} family=${role.reference.style.fontFamily} color=${role.reference.style.color}`);
    roleTable.push(`  - port  ${role.port.style.fontSize}/${role.port.style.fontWeight} family=${role.port.style.fontFamily} color=${role.port.style.color}`);
    roleTable.push(`  - radius=${role.reference.style.borderRadius}/${role.port.style.borderRadius} padding=${role.reference.style.padding}/${role.port.style.padding}`);
    roleTable.push(`  - animation=${role.reference.style.animationName} ${role.reference.style.animationDuration}:${role.reference.style.animationTimingFunction} / port=${role.port.style.animationName} ${role.port.style.animationDuration}:${role.port.style.animationTimingFunction}`);
  }
  roleTable.push('');
}

const summary = {
  total: rows.length,
  match: rows.filter((r) => r.verdict === 'match').length,
  routingMatch: rows.filter((r) => r.verdict === 'routing-match').length,
  delta: rows.filter((r) => r.verdict === 'delta').length,
  unproven: rows.filter((r) => r.verdict === 'unproven').length,
};

const report = [
  `# Auth capture 2 — state-controlled two-sided capture`,
  ``,
  `Generated ${new Date().toISOString()}. ${summary.total} rows: ${summary.match} match, ` +
    `${summary.routingMatch} routing-match, ${summary.delta} delta, ${summary.unproven} unproven.`,
  ``,
  `A row is **match** only when both sides landed on the same path, both verdicts are \`page\`, and the`,
  `computed-style leg compared at least one element pair with zero deltas. \`routing-match\` means both`,
  `sides redirect to the same target — the redirect is the contract, the target page is not diffed.`,
  `\`unproven\` means no like-for-like pair exists; it is never a pass.`,
  ``,
  table.join('\n'),
  '',
  roleTable.join('\n'),
  '## Per-row detail',
  '',
  detail.join('\n'),
].join('\n');

writeFileSync(join(HERE, 'AUTH-CAPTURE-2.md'), report);
console.log(report.split('\n').slice(0, table.length + 10).join('\n'));
console.log(`\nsummary: ${JSON.stringify(summary)}`);
