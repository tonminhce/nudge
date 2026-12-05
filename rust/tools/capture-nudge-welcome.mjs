import { readFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';
import { captureSurface, diffSurfaces, saveCapture, saveDiff } from './ui-parity-harness.mjs';

const NUDGE = process.env.NUDGE_PARITY_ORIGIN ?? 'http://127.0.0.1:3023';
const DIRECTORY = process.env.PARITY_DIRECTORY ?? 'parity/ui';

const ATTR_IGNORES = ['attributes.class', 'attributes.id', 'attributes.style', 'attributes.for'];

const nudgeSelectors = {
  layout: '.auth-layout',
  brand: '.auth-brand',
  logo: '.auth-logo',
  badgeWrap: '.auth-workspace-badge-wrap',
  badge: '.auth-workspace-badge',
  badgeFallback: '.auth-workspace-badge > span',
  headingWrap: '.auth-heading',
  headingText: '.auth-heading-text',
  form: '.auth-form',
  field: '.auth-field',
  input: '.auth-input',
  btnWrap: '.auth-submit-row',
  submit: '.auth-submit',
  footer: '.auth-footer',
  privacy: '.auth-footer a[href*="privacy"]',
  terms: '.auth-footer a[href*="terms"]',
};

const ignoreSelectors = [...ATTR_IGNORES, 'selectors.*.svg.markup.innerHTML'];
const textSelectors = ['badgeFallback', 'headingText'];

const ignores = (() => {
  const names = ['document.title', 'document.url', 'document.bodyBackground', 'document.bodyFont'];
  for (const suffix of ignoreSelectors) {
    const tail = suffix.replace(/^selectors\.\*\./, '').replace(/^\*\./, '');
    for (const key of Object.keys(nudgeSelectors)) names.push(`selectors.${key}.${tail}`);
  }
  for (const key of textSelectors) names.push(`selectors.${key}.text`);
  return [...new Set(names)];
})();

const session = await openSession({ port: Number(process.env.CDP_PORT ?? 9499) });
await session.goto(NUDGE + '/welcome');
await session.storage({ 'nudge.theme': process.env.NUDGE_THEME ?? 'dark' });
await session.reload();
await session.wait('Boolean(document.querySelector("form"))', 30000);
await session.settle(1200);
const capture = await captureSurface(session.tab, nudgeSelectors, { settleMs: 900 });
await saveCapture(capture, 'welcome-nudge', DIRECTORY);
await session.close().catch(() => {});

const reference = JSON.parse(readFileSync(`${DIRECTORY}/welcome-reference.json`, 'utf8'));
const diff = diffSurfaces(reference, capture, { tolerance: 0, ignore: ignores });
await saveDiff(diff, 'welcome-diff', DIRECTORY);

const groups = new Map();
for (const entry of diff.differences) {
  const key = entry.path.replace(/\[\d+\]/g, '[]').replace(/\.[a-z]+$/, '');
  if (!groups.has(key)) groups.set(key, []);
  groups.get(key).push(entry);
}
console.log('welcome differences:', diff.differenceCount);
for (const [key, entries] of groups) {
  console.log(`  ${entries.length}x ${key}`);
  for (const entry of entries) {
    console.log(`      ${entry.path}: reference=${JSON.stringify(entry.reference)} nudge=${JSON.stringify(entry.nudge)}`);
  }
}
console.log('captures', `${DIRECTORY}/welcome-nudge.json`, `${DIRECTORY}/welcome-diff.json`);
