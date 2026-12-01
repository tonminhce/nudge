import { writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const NUDGE = process.env.NUDGE_PARITY_ORIGIN ?? 'http://127.0.0.1:3027';
const EXTRA = (process.env.WELCOME_NAME_ORIGINS ?? '')
  .split(',')
  .map((origin) => origin.trim())
  .filter(Boolean);
const OUT = process.env.WELCOME_NAME_JSON ?? 'parity/ui/welcome-workspace-name-probe-2026-12-01.json';
const PORT = Number(process.env.WELCOME_NAME_PORT ?? 9481);

const QUERY = 'query GetPublicWorkspaceDataByDomain($origin: String!) { getPublicWorkspaceDataByDomain(origin: $origin) { id displayName logo } }';

const PROBE = `(() => {
  const badge = document.querySelector('.auth-workspace-badge');
  const fallback = badge ? badge.querySelector('span') : null;
  const styles = fallback ? getComputedStyle(fallback) : null;
  return {
    origin: location.origin,
    heading: document.querySelector('.auth-heading-text')?.innerText ?? null,
    badgeGlyph: fallback?.textContent?.trim() ?? null,
    badgeColor: styles?.color ?? null,
    badgeBackground: badge ? getComputedStyle(badge).backgroundColor : null,
  };
})();`;

const SERVER_PROBE = `(async () => {
  const response = await fetch('/metadata', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      operationName: 'GetPublicWorkspaceDataByDomain',
      query: ${JSON.stringify(QUERY)},
      variables: { origin: location.origin },
    }),
  });
  const payload = await response.json();
  return payload?.data?.getPublicWorkspaceDataByDomain?.displayName ?? null;
})();`;

async function probe(origin, portOffset) {
  const session = await openSession({ port: PORT + portOffset });
  try {
    await session.goto(`${origin}/welcome`);
    await session.wait('Boolean(document.querySelector("form"))', 40000);
    await session.settle(2000);
    const rendered = await session.evaluate(PROBE);
    const served = await session.evaluate(SERVER_PROBE);
    return { ...rendered, servedDisplayName: served, nameMatchesPublicData: rendered.heading === `Welcome, ${served}.` };
  } catch (error) {
    return { origin, error: error.message };
  } finally {
    await session.close();
  }
}

const targets = [NUDGE, ...EXTRA.filter((origin) => origin !== NUDGE)];
const results = [];
for (const [index, origin] of targets.entries()) {
  results.push(await probe(origin, index));
}
const report = { capturedAt: new Date().toISOString(), query: QUERY, results };
writeFileSync(OUT, `${JSON.stringify(report, null, 2)}\n`);
console.log(OUT);
console.log(JSON.stringify(results, null, 2));
