import { readFileSync } from 'node:fs';

import { captureSurface, diffSurfaces, saveCapture, saveDiff } from './ui-parity-harness.mjs';
import { openSession } from './ui-parity-cdp.mjs';

const NUDGE = process.env.NUDGE_PARITY_ORIGIN ?? 'http://127.0.0.1:3023';
const REFERENCE_JSON = process.env.WELCOME_REFERENCE_JSON ?? '/tmp/welcome-reference.json';
const OUT = process.env.WELCOME_OUT ?? 'parity/ui';
const NAME = process.env.WELCOME_NAME ?? 'welcome-badge';

const ATTR_IGNORES = ['attributes.class', 'attributes.id', 'attributes.style', 'attributes.for'];
const IGNORE_SELECTORS = [...ATTR_IGNORES, 'selectors.*.svg.markup.innerHTML'];
const TEXT_SELECTORS = ['badgeFallback', 'headingText'];

const NUDGE_SELECTORS = {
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
  privacy: 'a[href*="privacy"]',
  terms: 'a[href*="terms"]',
};

const ignoreFor = (selectors) => {
  const names = [
    'document.title',
    'document.url',
    'document.bodyBackground',
    'document.bodyFont',
  ];
  for (const suffix of IGNORE_SELECTORS) {
    const tail = suffix.replace(/^selectors\.\*\./, '').replace(/^\*\./, '');
    for (const key of Object.keys(selectors)) names.push(`selectors.${key}.${tail}`);
  }
  for (const key of TEXT_SELECTORS) names.push(`selectors.${key}.text`);
  return [...new Set(names)];
};

const reference = JSON.parse(readFileSync(REFERENCE_JSON, 'utf8'));

const session = await openSession({ port: 9455 });
try {
  await session.goto(`${NUDGE}/welcome`);
  await session.evaluate(`(() => {
    localStorage.setItem('nudge.theme', 'dark');
    return true;
  })();`);
  await session.reload();
  await session.wait('Boolean(document.querySelector("form"))', 30000);
  await session.settle(1200);
  const nudge = await captureSurface(session.tab, NUDGE_SELECTORS, { settleMs: 900 });
  await saveCapture(nudge, `${NAME}-nudge`, OUT);
  const diff = diffSurfaces(reference, nudge, {
    tolerance: 0,
    visualOnly: false,
    ignore: ignoreFor(NUDGE_SELECTORS),
  });
  await saveDiff(diff, `${NAME}-diff`, OUT);
  const badge = diff.differences.filter((entry) => /badge/i.test(entry.path));
  console.log(`differences: ${diff.differenceCount}`);
  console.log(`badge-related: ${badge.length}`);
  const byProperty = {};
  for (const entry of diff.differences) {
    const property = entry.path.replace(/^selectors\.[^.]+\./, '');
    byProperty[property] = (byProperty[property] ?? 0) + 1;
  }
  console.log(JSON.stringify(byProperty, null, 2));
  console.log('--- badge entries ---');
  for (const entry of badge) {
    console.log(
      `${entry.path}\n  ref=${JSON.stringify(entry.reference)} nudge=${JSON.stringify(entry.nudge)}${
        entry.delta === undefined ? '' : ` delta=${entry.delta}`
      }`,
    );
  }
} finally {
  await session.close();
}
