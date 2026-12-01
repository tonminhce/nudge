import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

const [leftPath, rightPath, outPath, leftLabel, rightLabel] = process.argv.slice(2);
if (!leftPath || !rightPath || !outPath) {
  throw new Error('usage: diff-workspace-switcher.mjs <left.json> <right.json> <out.json> [leftLabel] [rightLabel]');
}
const LEFT = leftLabel ?? 'reference';
const RIGHT = rightLabel ?? 'nudge';
const left = JSON.parse(readFileSync(leftPath, 'utf8'));
const right = JSON.parse(readFileSync(rightPath, 'utf8'));
const leftZoom = Number(left.rootZoom) || 1;
const rightZoom = Number(right.rootZoom) || 1;

const CHIP_KEYS = [
  'display', 'alignItems', 'gap', 'height', 'width', 'minWidth', 'padding', 'borderRadius',
  'border', 'backgroundColor', 'color', 'fontSize', 'fontWeight', 'cursor', 'boxSizing',
];
const AVATAR_KEYS = ['width', 'height', 'borderRadius', 'backgroundColor', 'color', 'fontSize'];
const POPOVER_KEYS = [
  'width', 'maxWidth', 'padding', 'gap', 'borderRadius', 'border', 'backgroundColor',
  'boxShadow', 'backdropFilter', 'overflow', 'zIndex', 'position',
];
const ROW_KEYS = [
  'display', 'alignItems', 'gap', 'minHeight', 'height', 'padding', 'borderRadius',
  'backgroundColor', 'color', 'fontSize', 'fontWeight',
];

const diffs = [];
const px = (value) => {
  const match = /(-?[\d.]+)px/.exec(String(value ?? ''));
  return match ? Number(match[1]) : null;
};
const push = (path, kind, expected, actual) => {
  if (String(expected) !== String(actual)) diffs.push({ path, kind, [LEFT]: expected, [RIGHT]: actual });
};
const pushStyle = (path, expected, actual) => {
  const a = px(expected);
  const b = px(actual);
  if (a !== null && b !== null && Math.abs(a - b) <= 0.1) return;
  if (a === null && b === null && String(expected) === String(actual)) return;
  push(path, 'style', expected, actual);
};
const pushSize = (path, expected, actual) => {
  if (!(Number(expected) > 0 && Number(actual) > 0)) return;
  const a = Number(expected) / leftZoom;
  const b = Number(actual) / rightZoom;
  if (Math.abs(a - b) <= 0.5) return;
  push(path, 'size', Math.round(a * 100) / 100, Math.round(b * 100) / 100);
};

const leftChip = left.chip;
const rightChip = right.chip;
push('chip.found', 'structure', Boolean(leftChip), Boolean(rightChip));
if (leftChip && rightChip) {
  push('chip.text', 'content', leftChip.text, rightChip.text);
  for (const key of ['aria-haspopup', 'aria-expanded', 'aria-label', 'role', 'tabindex']) {
    push(`chip.attr.${key}`, 'structure', leftChip.attrs?.[key] ?? null, rightChip.attrs?.[key] ?? null);
  }
  for (const key of CHIP_KEYS) pushStyle(`chip.style.${key}`, leftChip.style?.[key], rightChip.style?.[key]);
  pushSize('chip.rect.h', leftChip.rect?.h, rightChip.rect?.h);
  pushSize('chip.rect.w', leftChip.rect?.w, rightChip.rect?.w);
  const leftAvatar = leftChip.children?.find((c) => c.tag === 'img' || /avatar/i.test(c.attrs?.class ?? ''));
  const rightAvatar = rightChip.children?.find((c) => c.tag === 'img' || /avatar/i.test(c.attrs?.class ?? ''));
  push('chip.avatar.found', 'structure', Boolean(leftAvatar), Boolean(rightAvatar));
  if (leftAvatar && rightAvatar) {
    for (const key of AVATAR_KEYS) pushStyle(`chip.avatar.${key}`, leftAvatar.style?.[key], rightAvatar.style?.[key]);
    pushSize('chip.avatar.w', leftAvatar.rect?.w, rightAvatar.rect?.w);
    pushSize('chip.avatar.h', leftAvatar.rect?.h, rightAvatar.rect?.h);
  }
}

const leftPopover = left.popover ?? {};
const rightPopover = right.popover ?? {};
push('popover.found', 'structure', Boolean(leftPopover.popoverFound), Boolean(rightPopover.popoverFound));
push('popover.role', 'structure', leftPopover.roleRoots?.[0]?.role ?? null, rightPopover.roleRoots?.[0]?.role ?? null);
if (leftPopover.tree && rightPopover.tree) {
  for (const key of POPOVER_KEYS) pushStyle(`popover.style.${key}`, leftPopover.tree.style?.[key], rightPopover.tree.style?.[key]);
  pushSize('popover.rect.w', leftPopover.tree.rect?.w, rightPopover.tree.rect?.w);
  pushSize('popover.rect.h', leftPopover.tree.rect?.h, rightPopover.tree.rect?.h);
}

const normalise = (item) => (item.text ?? '').replace(/\s+/g, ' ').trim().toLowerCase();
const leftItems = leftPopover.items ?? [];
const rightItems = rightPopover.items ?? [];
push('popover.itemCount', 'structure', leftItems.length, rightItems.length);
const leftByName = new Map(leftItems.map((item) => [normalise(item), item]));
const rightByName = new Map(rightItems.map((item) => [normalise(item), item]));
for (const [name, item] of leftByName) {
  const match = rightByName.get(name);
  if (!match) {
    push(`item.${name || '(empty)'}.present`, 'structure', true, false);
    continue;
  }
  push(`item.${name}.role`, 'structure', item.role, match.role);
  for (const key of ROW_KEYS) pushStyle(`item.${name}.${key}`, item.style?.[key], match.style?.[key]);
  pushSize(`item.${name}.h`, item.rect?.h, match.rect?.h);
}
for (const name of rightByName.keys()) {
  if (!leftByName.has(name)) push(`item.${name || '(empty)'}.extra`, 'structure', false, true);
}

push('close.escape', 'structure', left.afterEscape?.stillOpen === false, right.afterEscape?.stillOpen === false);
push('close.escapeFocus', 'structure', Boolean(left.afterEscape?.isChip), Boolean(right.afterEscape?.isChip));
push('close.outside', 'structure', left.afterOutside?.stillOpen === false, right.afterOutside?.stillOpen === false);

const summary = {
  left: LEFT,
  right: RIGHT,
  leftOrigin: left.origin,
  rightOrigin: right.origin,
  total: diffs.length,
  byKind: diffs.reduce((acc, d) => { acc[d.kind] = (acc[d.kind] ?? 0) + 1; return acc; }, {}),
  diffs,
};
mkdirSync(dirname(outPath), { recursive: true });
writeFileSync(outPath, JSON.stringify(summary, null, 2));
console.log(`${LEFT} vs ${RIGHT}: ${diffs.length} diffs`);
for (const d of diffs) console.log(`  ${d.path} [${d.kind}] ${LEFT}=${JSON.stringify(d[LEFT])} ${RIGHT}=${JSON.stringify(d[RIGHT])}`);
