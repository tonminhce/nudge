import { readFileSync, writeFileSync } from 'node:fs';

const [refPath, nudgePath, outPath] = process.argv.slice(2);
const ref = JSON.parse(readFileSync(refPath, 'utf8'));
const nudge = JSON.parse(readFileSync(nudgePath, 'utf8'));
const refZoom = Number(ref.rootZoom) || 1;
const nudgeZoom = Number(nudge.rootZoom) || 1;

const GROUP_KEYS = ['display', 'flexDirection', 'alignItems', 'gap', 'height', 'borderBottomWidth', 'borderBottomStyle', 'boxSizing', 'minWidth'];
const TAB_KEYS = ['display', 'alignItems', 'justifyContent', 'height', 'padding', 'gap', 'borderRadius', 'backgroundColor', 'color', 'fontSize', 'fontWeight', 'transition', 'flexShrink', 'minWidth', 'cursor', 'border'];
const ICON_KEYS = ['display', 'alignItems', 'justifyContent', 'width', 'height', 'position', 'flexShrink'];
const LABEL_KEYS = ['display', 'minWidth', 'overflow', 'textOverflow', 'whiteSpace'];

const diffs = [];
const px = (value) => {
  const match = /(-?[\d.]+)px/.exec(String(value ?? ''));
  return match ? Number(match[1]) : null;
};
const push = (path, kind, expected, actual) => {
  if (String(expected) !== String(actual)) diffs.push({ path, kind, reference: expected, nudge: actual });
};
const pushStyle = (path, expected, actual) => {
  const left = px(expected);
  const right = px(actual);
  if (left !== null && right !== null && Math.abs(left - right) <= 0.1) return;
  push(path, 'style', expected, actual);
};
const pushSize = (path, expected, actual) => {
  if (!(Number(expected) > 0 && Number(actual) > 0)) return;
  const left = Number(expected) / refZoom;
  const right = Number(actual) / nudgeZoom;
  if (Math.abs(left - right) <= 0.5) return;
  push(path, 'size', Math.round(left * 100) / 100, Math.round(right * 100) / 100);
};

push('switcher.found', 'structure', Boolean(ref.group), Boolean(nudge.group));
if (ref.group && nudge.group) {
  push('switcher.role', 'structure', 'group', nudge.group.tag === 'div' ? 'group' : 'missing');
  for (const key of GROUP_KEYS) pushStyle(`switcher.style.${key}`, ref.group.style[key], nudge.group.style[key]);
  pushSize('switcher.rect.h', ref.group.rect.h, nudge.group.rect.h);
}

const byLabel = (capture, label) => (capture.tabs ?? []).find((tab) => tab.ariaLabel === label);
for (const label of ['Home', 'Settings']) {
  const r = byLabel(ref, label);
  const n = byLabel(nudge, label);
  if (!r || !n) {
    push(`tab.${label}.present`, 'structure', Boolean(r), Boolean(n));
    continue;
  }
  push(`tab.${label}.ariaCurrent`, 'structure', r.ariaCurrent, n.ariaCurrent);
  for (const key of TAB_KEYS) pushStyle(`tab.${label}.style.${key}`, r.style[key], n.style[key]);
  pushSize(`tab.${label}.rect.h`, r.rect.h, n.rect.h);
  if (r.iconBox && n.iconBox) {
    for (const key of ICON_KEYS) pushStyle(`tab.${label}.iconBox.${key}`, r.iconBox.style[key], n.iconBox.style[key]);
    pushSize(`tab.${label}.iconBox.w`, r.iconBox.rect.w, n.iconBox.rect.w);
  }
  if (r.svg && n.svg) {
    push(`tab.${label}.svg.strokeAttr`, 'style', r.svg.strokeAttr, n.svg.strokeAttr);
    pushSize(`tab.${label}.svg.w`, r.svg.rect.w, n.svg.rect.w);
  }
  if (r.label && n.label) {
    for (const key of LABEL_KEYS) pushStyle(`tab.${label}.label.${key}`, r.label.style[key], n.label.style[key]);
    push(`tab.${label}.label.text`, 'structure', r.label.text, n.label.text);
    pushSize(`tab.${label}.label.w`, r.label.rect.w, n.label.rect.w);
  }
  if (r.parent && n.parent && !n.parent.cls?.includes('t-tooltip-trigger')) {
    push(`tab.${label}.parentIsGroup`, 'structure', r.parent.isGroup, n.parent.isGroup);
  }
}

const report = {
  reference: refPath,
  nudge: nudgePath,
  rootZoom: { reference: refZoom, nudge: nudgeZoom },
  checked: { groupKeys: GROUP_KEYS.length, tabKeys: TAB_KEYS.length, tabs: 2 },
  diffs,
  diffCount: diffs.length,
};
writeFileSync(outPath, JSON.stringify(report, null, 2));
console.log(`diff pairs: reference tabs=${(ref.tabs ?? []).length} nudge tabs=${(nudge.tabs ?? []).length} zoom ref=${refZoom} nudge=${nudgeZoom}`);
console.log(`diffCount=${diffs.length}`);
for (const d of diffs) console.log(`  [${d.kind}] ${d.path}: ref=${JSON.stringify(d.reference)} nudge=${JSON.stringify(d.nudge)}`);
