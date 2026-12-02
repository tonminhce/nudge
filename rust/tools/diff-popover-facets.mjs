import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { parseArgs } from 'node:util';

const { values: options } = parseArgs({
  options: {
    reference: { type: 'string' },
    port: { type: 'string' },
    out: { type: 'string' },
    tolerance: { type: 'string', default: '0.5' },
  },
});

if (!options.reference || !options.port || !options.out) {
  throw new Error('usage: --reference <json> --port <json> --out <json> [--tolerance]');
}

const reference = JSON.parse(readFileSync(options.reference, 'utf8'));
const port = JSON.parse(readFileSync(options.port, 'utf8'));
const TOLERANCE = Number(options.tolerance);

const VOLATILE_ATTRS = new Set([
  'id', 'aria-controls', 'aria-labelledby', 'data-parity-pre', 'for', 'name', 'placeholder',
  'aria-activedescendant', 'data-id', 'key', 'value',
]);

const diffs = [];
const push = (path, referenceValue, portValue) => {
  if (String(referenceValue) !== String(portValue)) {
    diffs.push({ path, reference: referenceValue, port: portValue });
  }
};
const pushNumber = (path, referenceValue, portValue) => {
  const a = Number(referenceValue);
  const b = Number(portValue);
  if (!Number.isFinite(a) || !Number.isFinite(b)) return;
  if (Math.abs(a - b) <= TOLERANCE) return;
  diffs.push({ path, reference: Math.round(a * 100) / 100, port: Math.round(b * 100) / 100, delta: Math.round((b - a) * 100) / 100 });
};
const px = (value) => {
  const match = /(-?[\d.]+)px/.exec(String(value ?? ''));
  return match ? Number(match[1]) : null;
};
const pushStyle = (path, referenceValue, portValue) => {
  const a = px(referenceValue);
  const b = px(portValue);
  if (a !== null && b !== null && Math.abs(a - b) <= 0.1) return;
  if (a === null && b === null && String(referenceValue) === String(portValue)) return;
  push(path, referenceValue, portValue);
};
const pushRect = (path, referenceRect, portRect) => {
  if (!referenceRect || !portRect) return;
  for (const key of ['x', 'y', 'w', 'h']) pushNumber(`${path}.${key}`, referenceRect[key], portRect[key]);
};
const pushAttrs = (path, referenceAttrs = {}, portAttrs = {}) => {
  const keys = [...new Set([...Object.keys(referenceAttrs), ...Object.keys(portAttrs)])]
    .filter((key) => !VOLATILE_ATTRS.has(key))
    .sort();
  for (const key of keys) push(`${path}.attr.${key}`, referenceAttrs[key] ?? null, portAttrs[key] ?? null);
};
const pushFacet = (path, referenceStyle = {}, portStyle = {}) => {
  for (const key of Object.keys(referenceStyle)) pushStyle(`${path}.style.${key}`, referenceStyle[key], portStyle[key]);
};

const surfaceNames = [...new Set([...reference.surfaces.map((s) => s.name), ...port.surfaces.map((s) => s.name)])];
for (const name of surfaceNames) {
  const left = reference.surfaces.find((s) => s.name === name);
  const right = port.surfaces.find((s) => s.name === name);
  if (!left || !right) {
    push(`surface.${name}.captured`, Boolean(left), Boolean(right));
    continue;
  }
  push(`surface.${name}.found`, Boolean(left.found), Boolean(right.found));
  if (!left.found || !right.found) continue;
  push(`surface.${name}.trigger.tag`, left.trigger?.tag, right.trigger?.tag);
  pushAttrs(`surface.${name}.trigger`, left.trigger?.attrs, right.trigger?.attrs);
  pushRect(`surface.${name}.trigger.rect`, left.trigger?.rect, right.trigger?.rect);
  pushFacet(`surface.${name}.trigger`, left.trigger?.style, right.trigger?.style);
  push(`surface.${name}.popup.tag`, left.popup?.tag, right.popup?.tag);
  push(`surface.${name}.popup.role`, left.popup?.role, right.popup?.role);
  pushAttrs(`surface.${name}.popup`, left.popup?.attrs, right.popup?.attrs);
  pushRect(`surface.${name}.popup.rect`, left.popup?.rect, right.popup?.rect);
  pushFacet(`surface.${name}.popup`, left.popup?.style, right.popup?.style);
  const leftChain = left.popup?.chain ?? [];
  const rightChain = right.popup?.chain ?? [];
  push(`surface.${name}.popup.chain.depth`, leftChain.length, rightChain.length);
  const depth = Math.min(leftChain.length, rightChain.length);
  for (let index = 0; index < depth; index += 1) {
    push(`surface.${name}.popup.chain[${index}].tag`, leftChain[index].tag, rightChain[index].tag);
    push(`surface.${name}.popup.chain[${index}].position`, leftChain[index].style?.position, rightChain[index].style?.position);
    push(`surface.${name}.popup.chain[${index}].zIndex`, leftChain[index].style?.zIndex, rightChain[index].style?.zIndex);
    pushRect(`surface.${name}.popup.chain[${index}].rect`, leftChain[index].rect, rightChain[index].rect);
  }
  push(`surface.${name}.items.count`, left.items?.length ?? 0, right.items?.length ?? 0);
  const itemCount = Math.min(left.items?.length ?? 0, right.items?.length ?? 0);
  for (let index = 0; index < itemCount; index += 1) {
    const leftItem = left.items[index];
    const rightItem = right.items[index];
    const at = `surface.${name}.items[${index}]`;
    push(`${at}.role`, leftItem.role, rightItem.role);
    push(`${at}.text`, leftItem.text, rightItem.text);
    pushAttrs(at, leftItem.attrs, rightItem.attrs);
    pushRect(`${at}.rect`, leftItem.rect, rightItem.rect);
    pushFacet(at, leftItem.style, rightItem.style);
  }
  push(`surface.${name}.animations.count`, left.during?.animations?.length ?? 0, right.during?.animations?.length ?? 0);
  const animationCount = Math.min(left.during?.animations?.length ?? 0, right.during?.animations?.length ?? 0);
  for (let index = 0; index < animationCount; index += 1) {
    const at = `surface.${name}.animations[${index}]`;
    for (const key of ['state', 'duration', 'easing', 'property']) push(at + '.' + key, left.during.animations[index][key], right.during.animations[index][key]);
  }
  push(`surface.${name}.escape.closed`, left.afterEscape?.closed, right.afterEscape?.closed);
  push(`surface.${name}.escape.focusTag`, left.afterEscape?.focusTag, right.afterEscape?.focusTag);
  push(`surface.${name}.focus.inside`, left.focus?.inside, right.focus?.inside);
  push(`surface.${name}.focus.tag`, left.focus?.tag, right.focus?.tag);
  push(`surface.${name}.portalChildren.count`, left.portalChildren?.length ?? 0, right.portalChildren?.length ?? 0);
}

const output = {
  reference: resolve(options.reference),
  port: resolve(options.port),
  referenceMeta: { origin: reference.origin, route: reference.route, theme: reference.theme, prefersColorScheme: reference.prefersColorScheme, resolvedThemeClass: reference.resolvedThemeClass, viewport: reference.viewport },
  portMeta: { origin: port.origin, route: port.route, theme: port.theme, prefersColorScheme: port.prefersColorScheme, resolvedThemeClass: port.resolvedThemeClass, viewport: port.viewport },
  tolerance: TOLERANCE,
  differenceCount: diffs.length,
  perSurface: surfaceNames.map((name) => ({
    name,
    diffs: diffs.filter((entry) => entry.path.startsWith(`surface.${name}.`)).length,
  })),
  differences: diffs,
};
mkdirSync(dirname(resolve(options.out)), { recursive: true });
writeFileSync(options.out, JSON.stringify(output, null, 2));
console.log(`reference vs port: ${diffs.length} facet diffs`);
for (const surface of output.perSurface) console.log(` - ${surface.name}: ${surface.diffs}`);
for (const entry of diffs.slice(0, 80)) {
  console.log(` ${entry.path} ref=${JSON.stringify(entry.reference)} port=${JSON.stringify(entry.port)}`);
}
