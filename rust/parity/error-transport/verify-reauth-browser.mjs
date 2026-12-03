#!/usr/bin/env node
// Browser leg for tasks #188/#185: proves what the app does with a token the
// server rejects, on the bundle built from this branch.
//
//   node rust/parity/error-transport/verify-reauth-browser.mjs \
//       --base http://127.0.0.1:3022 --route /objects/people \
//       --token-file /tmp/et-port-token.json --label valid
//
// Reads only. Prints one JSON verdict per case and never prints a token.

import { openSession } from '../../tools/ui-parity-cdp.mjs';

function arg(name, fallback) {
  const index = process.argv.indexOf(`--${name}`);
  return index === -1 ? fallback : process.argv[index + 1];
}

const base = arg('base', 'http://127.0.0.1:3022').replace(/\/$/, '');
const route = arg('route', '/objects/people');
const label = arg('label', 'case');
const tokenFile = arg('token-file', '/tmp/et-port-token.json');
const settleMs = Number(arg('settle', '18000'));

const seeded = JSON.parse(await (await import('node:fs/promises')).readFile(tokenFile, 'utf8'));

const session = await openSession({ width: 1440, height: 900 });
const verdict = { label, base, route, token_source: tokenFile };
try {
  await session.goto(`${base}/`);
  await session.storage({
    'nudge.token': seeded.token,
    'nudge.workspaceId': seeded.workspaceId,
  });
  const requests = [];
  session.onMessage((message) => {
    if (message.method !== 'Network.responseReceived') return;
    const { url, status } = message.params.response;
    if (!url.endsWith('/graphql') && !url.endsWith('/metadata')) return;
    requests.push({ path: new URL(url).pathname, status });
  });
  await session.goto(`${base}${route}`);

  const started = Date.now();
  let grid = false;
  let authAttribute = null;
  while (Date.now() - started < settleMs) {
    await session.settle(500);
    authAttribute = await session.evaluate(
      'document.documentElement.getAttribute("data-auth-result")',
    );
    grid = await session.evaluate('Boolean(document.querySelector(".record-table-row"))');
    if (grid || authAttribute === 'err') break;
  }
  await session.settle(4000);

  const state = await session.evaluate(`(() => ({
    href: location.href.replace(${JSON.stringify(base)}, ''),
    tokenStored: localStorage.getItem('nudge.token') !== null,
    userLoaded: document.documentElement.getAttribute('data-auth-user') === 'loaded',
    shell: Boolean(document.querySelector('.app-root, .record-table, .sign-in-up-page, .welcome-page')),
    signOutVisible: Boolean(document.querySelector('.sign-in-up-page, .welcome-page'))
      || /welcome|sign-in/.test(location.pathname),
    markers: Object.fromEntries([...document.documentElement.attributes]
      .filter((attribute) => attribute.name.startsWith('data-'))
      .map((attribute) => [attribute.name, attribute.value])),
  }))();`);

  verdict.auth_result = authAttribute;
  verdict.grid_rows = await session.evaluate(
    'document.querySelectorAll(".record-table-row").length',
  );
  verdict.requests = requests;
  verdict.page = state;
  verdict.screenshot = arg('screenshot', '');
  if (verdict.screenshot) {
    try {
      const png = await session.tab.screenshot();
      await (await import('node:fs/promises')).writeFile(verdict.screenshot, png);
    } catch (error) {
      verdict.screenshot_error = String(error?.message ?? error);
    }
  }
} finally {
  await session.close();
}

console.log(JSON.stringify(verdict, null, 2));
