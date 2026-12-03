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

const normClass = (cls) =>
  String(cls || '')
    .split(/\s+/)
    .filter(Boolean)
    .map((token) => token.replace(/_[a-z0-9]{3,}_\d+$/, '').replace(/^_/, ''))
    .filter(Boolean)
    .sort()
    .join(' ');

const pairKey = (node) => {
  const label = normText(node.fullText || node.text).slice(0, 60);
  if (label) return { kind: 'text', key: `${node.tag}#${label}` };
  const cls = normClass(node.cls);
  if (cls) return { kind: 'class', key: `${node.tag}.${cls}` };
  return null;
};

const indexElements = (payload) => {
  const map = new Map();
  const unkeyed = new Map();
  for (const node of payload?.dom?.elements ?? []) {
    if (node.tag === 'body' || node.tag === 'html') continue;
    const pair = pairKey(node);
    if (!pair) {
      unkeyed.set(node.tag, (unkeyed.get(node.tag) ?? 0) + 1);
      continue;
    }
    if (!map.has(pair.key)) map.set(pair.key, { kind: pair.kind, nodes: [] });
    map.get(pair.key).nodes.push(node);
  }
  return { map, unkeyed };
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

const iconTokens = (payload) => {
  const out = new Set();
  for (const node of payload?.dom?.elements ?? []) {
    for (const token of String(node.cls ?? '').split(/\s+/)) {
      if (/^tabler-icon-[a-z0-9-]+$/.test(token)) out.add(token.replace(/^tabler-icon-/, ''));
    }
  }
  return out;
};

const compareElements = (reference, port) => {
  const { map: refIndex, unkeyed: refUnkeyed } = indexElements(reference);
  const { map: portIndex, unkeyed: portUnkeyed } = indexElements(port);
  const refIcons = iconTokens(reference);
  const portIcons = iconTokens(port);
  const iconMissing = [...refIcons].filter((name) => !portIcons.has(name)).sort();
  const iconExtra = [...portIcons].filter((name) => !refIcons.has(name)).sort();
  const textMissing = [];
  const textExtra = [];
  const classMissing = [];
  const classExtra = [];
  const styled = [];
  let compared = 0;
  const push = (list, key, note) => list.push(`${key}${note}`);
  for (const [key, entry] of refIndex) {
    const mine = portIndex.get(key)?.nodes ?? [];
    const bucket = entry.kind === 'text' ? textMissing : classMissing;
    if (!mine.length) {
      push(bucket, key, '');
      continue;
    }
    const count = Math.min(entry.nodes.length, mine.length);
    for (let position = 0; position < count; position += 1) {
      compared += 1;
      const delta = {};
      for (const property of ROLE_KEYS) {
        if (!styleEqual(property, entry.nodes[position].style?.[property], mine[position].style?.[property])) {
          delta[property] = { reference: entry.nodes[position].style?.[property], port: mine[position].style?.[property] };
        }
      }
      const axes = ['x', 'y', 'w', 'h'].filter((axis) => Math.abs((entry.nodes[position].box?.[axis] ?? 0) - (mine[position].box?.[axis] ?? 0)) > 1);
      if (axes.length) delta.box = { axes, reference: entry.nodes[position].box, port: mine[position].box };
      if (Object.keys(delta).length) styled.push({ key, kind: entry.kind, delta });
    }
    if (mine.length !== entry.nodes.length) {
      const note = `#count=${entry.nodes.length}->${mine.length}`;
      (mine.length > entry.nodes.length ? (entry.kind === 'text' ? textExtra : classExtra) : bucket).push(key + note);
    }
  }
  for (const [key, entry] of portIndex) {
    if (refIndex.has(key)) continue;
    (entry.kind === 'text' ? textExtra : classExtra).push(key);
  }
  const unkeyed = {};
  for (const tag of new Set([...refUnkeyed.keys(), ...portUnkeyed.keys()])) {
    const left = refUnkeyed.get(tag) ?? 0;
    const right = portUnkeyed.get(tag) ?? 0;
    if (left !== right) unkeyed[tag] = { reference: left, port: right };
  }
  return {
    textMissing, textExtra, classMissing, classExtra, styled, compared, unkeyed,
    iconMissing, iconExtra, iconsCompared: [...refIcons].filter((name) => portIcons.has(name)).sort(),
    textResiduals: textMissing.length + textExtra.length,
    classResiduals: classMissing.concat(classExtra).filter((key) => !/tabler-icon-[a-z0-9-]+$/.test(key)).length,
  };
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
      const base = { route, state, theme, referenceLanded: reference?.landed?.path ?? null, portLanded: port?.landed?.path ?? null, portBundle: port?.bundle?.wasmSha256 ?? null };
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
      const visibleTextDeltas = elements.styled.filter((entry) => entry.kind === 'text');
      const iconDelta = elements.iconMissing.length + elements.iconExtra.length;
      const totalDelta = visibleTextDeltas.length + elements.textResiduals +
        roleDelta.length + animationDelta.length + iconDelta;
      const softDelta = elements.styled.filter((entry) => entry.kind === 'class').length +
        elements.classResiduals + Object.keys(elements.unkeyed).length;
      let verdict;
      let reason = null;
      if (styleLegEmpty) {
        verdict = 'unproven';
        reason = 'computed-style leg produced no comparable element pair';
      } else if (themeMismatch.length) {
        verdict = 'unproven';
        reason = `theme emulation did not take: ${themeMismatch.join(', ')}`;
      } else if (totalDelta > 0) {
        verdict = 'delta';
        const legs = [
          [visibleTextDeltas.length, 'paired element style'],
          [elements.textResiduals, 'visible text node'],
          [iconDelta, 'icon glyph'],
          [roleDelta.length, 'role'],
          [animationDelta.length, 'animation'],
        ].filter(([count]) => count).map(([count, name]) => `${count} ${name}`);
        reason = `visible difference in ${legs.join(' + ')}`;
      } else if (softDelta > 0) {
        verdict = 'style-match';
        reason = `${softDelta} structural residual(s): hashed vs stable class names and text-less wrappers, no visible difference measured`;
      }
      rows.push({
        ...base,
        verdict: verdict ?? 'match',
        reason,
        referenceVerdict: reference.verdict,
        portVerdict: port.verdict,
        referenceNodes: reference.dom.nodeCount,
        portNodes: port.dom.nodeCount,
        nodeDelta,
        elementsCompared: elements.compared,
        rolePairsCompared: rolePairs,
        styledDeltas: visibleTextDeltas.length,
        classStyledDeltas: elements.styled.length - visibleTextDeltas.length,
        missingNodes: elements.textMissing,
        extraNodes: elements.textExtra,
        classMissing: elements.classMissing,
        classExtra: elements.classExtra,
        unkeyedNodes: elements.unkeyed,
        iconDeltas: iconDelta,
        iconMissing: elements.iconMissing,
        iconExtra: elements.iconExtra,
        iconsMatched: elements.iconsCompared,
        structuralResiduals: softDelta,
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
  '| route | state/theme | reference landed | port landed | nodes ref→port | pairs | text deltas | icon deltas | role deltas | animation deltas | structural residuals | verdict |',
  '| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |',
];
for (const row of rows) {
  table.push(
    `| /${row.route} | ${row.state}/${row.theme} | ${short(row.referenceLanded)} | ${short(row.portLanded)} | ` +
      `${row.referenceNodes ?? '—'}→${row.portNodes ?? '—'} | ${row.elementsCompared ?? 0}${row.rolePairsCompared ? `+${row.rolePairsCompared}r` : ''} | ` +
      `${row.styledDeltas ?? 0} | ${row.iconDeltas ?? 0} | ${(row.roleDeltas ?? []).length} | ${(row.animationDelta ?? []).length} | ${row.structuralResiduals ?? 0} | ` +
      `**${row.verdict.toUpperCase()}**${row.reason ? ` — ${row.reason}` : ''} |`,
  );
}

const roleLine = (entry) => Object.entries(entry?.delta ?? {})
  .map(([key, pair]) => {
    if (key === 'box') return `box axes=${pair.axes.join('')} ref=${JSON.stringify(pair.reference)} port=${JSON.stringify(pair.port)}`;
    return `${key} ref=${JSON.stringify(pair.reference)} port=${JSON.stringify(pair.port)}`;
  })
  .join(' · ') || 'no keys';

const classText = (list) => (list ?? []).slice(0, 12).join(', ') + ((list ?? []).length > 12 ? `, …+${list.length - 12}` : '');
const detail = [];
for (const row of rows) {
  if (row.verdict === 'match' || row.verdict === 'routing-match') continue;
  detail.push(`### /${row.route} — ${row.state}/${row.theme} — ${row.verdict}`);
  if (row.reason) detail.push(`- reason: ${row.reason}`);
  detail.push(`- landed: reference \`${short(row.referenceLanded)}\` · port \`${short(row.portLanded)}\``);
  if (row.nodeDelta != null) detail.push(`- node delta: ${row.nodeDelta > 0 ? '+' : ''}${row.nodeDelta} (${row.referenceNodes} → ${row.portNodes})`);
  for (const key of row.missingNodes ?? []) detail.push(`- reference-only text node: ${key}`);
  for (const key of row.extraNodes ?? []) detail.push(`- port-only text node: ${key}`);
  for (const entry of row.animationDelta ?? []) detail.push(`- animation: ${entry}`);
  for (const name of row.roleDeltas ?? []) {
    const role = row.roles?.[name];
    if (!role || !role.delta) {
      detail.push(`- role ${name}: ${role?.status}`);
      continue;
    }
    detail.push(`- role ${name} ("${role.reference?.text ?? ''}" vs "${role.port?.text ?? ''}"): ${roleLine(role)}`);
  }
  const textStyled = (row.detail?.styled ?? []).filter((e) => e.kind === 'text');
  for (const entry of textStyled.slice(0, 40)) detail.push(`- element ${entry.key}: ${roleLine(entry)}`);
  if (textStyled.length > 40) detail.push(`- … ${textStyled.length - 40} more text-keyed styled elements`);
  if (row.iconDeltas) {
    detail.push(`- icon glyph difference (scored as visible): ${(row.iconMissing ?? []).map((n) => `reference \`${n}\``).join(', ')}${row.iconMissing?.length && row.iconExtra?.length ? ' vs ' : ''}${(row.iconExtra ?? []).map((n) => `port \`${n}\``).join(', ')}`);
  }
  if (row.iconsMatched?.length) detail.push(`- icon glyphs paired and style-compared: ${row.iconsMatched.map((n) => `\`${n}\``).join(', ')}`);
  if (row.classStyledDeltas) detail.push(`- ${row.classStyledDeltas} class-keyed pair(s) with style deltas (hashed-name pairing, lower confidence)`);
  const scoredIcons = (list) => (list ?? []).filter((key) => !/tabler-icon-[a-z0-9-]+$/.test(key));
  const refStructural = scoredIcons(row.classMissing);
  const portStructural = scoredIcons(row.classExtra);
  if (refStructural.length) detail.push(`- reference-only class-keyed wrappers (not scored): ${classText(refStructural)}`);
  if (portStructural.length) detail.push(`- port-only class-keyed wrappers (not scored): ${classText(portStructural)}`);
  if (Object.keys(row.unkeyedNodes ?? {}).length) detail.push(`- text-less/class-less nodes counted but not paired: ${JSON.stringify(row.unkeyedNodes)}`);
  detail.push('');
}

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
  styleMatch: rows.filter((r) => r.verdict === 'style-match').length,
  routingMatch: rows.filter((r) => r.verdict === 'routing-match').length,
  delta: rows.filter((r) => r.verdict === 'delta').length,
  unproven: rows.filter((r) => r.verdict === 'unproven').length,
};

const bundles = [...new Set(rows.map((r) => r.portBundle).filter(Boolean))];
const bundleWarnings = [];
if (bundles.length > 1) bundleWarnings.push(`rows were captured against more than one port build (${bundles.join(', ')})`);
const portRows = rows.filter((r) => r.portBundle);
if (bundles.length === 1 && portRows.length && portRows.length < rows.filter((r) => r.portLanded).length) {
  bundleWarnings.push('some port rows carry no bundle identity');
}

const report = [
  `# Auth capture 2 — state-controlled two-sided capture`,
  ``,
  `Generated ${new Date().toISOString()}. ${summary.total} rows: ${summary.match} match, ` +
    `${summary.styleMatch} style-match, ${summary.routingMatch} routing-match, ${summary.delta} delta, ${summary.unproven} unproven.`,
  ``,
  `Port build: ${bundles.join(', ') || 'no port captures yet'} (sha256 of the served wasm, first 16).`,
  ...(bundleWarnings.length ? [` coherence warnings: ${bundleWarnings.join('; ')}`] : []),
  ``,
  `A row is **match** only when both sides landed on the same path, both verdicts are \`page\`, and the`,
  `computed-style leg compared at least one element pair with zero deltas. **style-match** means the visible`,
  `text and every paired role/computed style agree, and the only leftovers are class-name or wrapper differences`,
  `from Emotion hashing vs the port's stable classes — a naming difference, not a rendered one. **routing-match**`,
  `means both sides redirect to the same target — the redirect is the contract, the target page is not diffed.`,
  `**unproven** means no like-for-like pair exists; it is never a pass.`,
  `The icon leg compares the \`tabler-icon-*\` glyph names present on each page: a swapped glyph is a visible`,
  `difference and is scored, while the wrapper class it hangs on is not a second finding.`,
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
