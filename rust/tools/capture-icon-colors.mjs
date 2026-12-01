import { readFileSync, writeFileSync } from 'node:fs';

import { openSession, writeFile } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const LABEL = process.env.CAPTURE_LABEL ?? 'capture';

if (!ORIGIN || !CREDS || !OUT) {
  throw new Error('CAPTURE_ORIGIN, CAPTURE_CREDS and CAPTURE_OUT are required');
}

const creds = JSON.parse(readFileSync(CREDS, 'utf8'));

const TOKENS = [
  '--t-font-color-primary',
  '--t-font-color-secondary',
  '--t-font-color-tertiary',
  '--t-font-color-light',
  '--t-font-color-extra-light',
  '--t-color-blue',
  '--t-color-red11',
];

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const wait = async (predicate, timeoutMs = 30000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await predicate()) return true;
    await delay(250);
  }
  return false;
};

const probes = JSON.parse(process.env.CAPTURE_PROBES ?? '[]');

const readColors = (probeList, tokenList, theme) => {
  const rootSelector = theme === 'dark' ? '.dark' : '.light';
  const themed = document.querySelector(rootSelector) ?? document.documentElement;
  const rootStyle = getComputedStyle(themed);
  const tokens = {};
  for (const token of tokenList) tokens[token] = rootStyle.getPropertyValue(token).trim();
  const icon = {};
  for (const item of probeList) {
    const node = document.querySelector(item.selector);
    if (!node) {
      icon[item.label] = { found: false };
      continue;
    }
    const svg = node.matches('svg') ? node : node.querySelector('svg');
    const computed = getComputedStyle(svg ?? node);
    icon[item.label] = {
      found: true,
      color: computed.color,
      stroke: svg ? computed.stroke : null,
      strokeAttr: svg ? svg.getAttribute('stroke') : null,
    };
  }
  return JSON.stringify({ tokens, icon }, null, 2);
};

const session = await openSession({ port: 9350 + (process.pid % 120) });

try {
  await session.goto(`${ORIGIN}/welcome`);
  await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 30000);
  await session.settle(800);
  const preAuth = JSON.parse(
    await session.evaluate(
      `(${readColors.toString()})(${JSON.stringify([{ label: 'login_icon', selector: 'svg' }])}, ${JSON.stringify(TOKENS)}, ${JSON.stringify(THEME)})`,
    ),
  );
  await session.evaluate(`(() => {
    localStorage.setItem('nudge.theme', ${JSON.stringify(THEME)});
    return true;
  })();`);
  await session.settle(300);
  await session.focus('input[autocomplete="email"], input[type="email"], input');
  await session.insertText(creds.email);
  await session.settle(300);
  await session.clickText('continue|sign in|log in|next');
  const hasPassword = await wait(
    async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'),
    20000,
  );
  if (hasPassword) {
    await session.focus('input[type=password]');
    await session.insertText(creds.password);
    await session.settle(300);
    await session.clickText('sign in|log in|continue');
  }
  const authed = await wait(
    async () => await session.evaluate('Boolean(location.pathname && !location.pathname.startsWith("/welcome"))'),
    30000,
  );

  await session.goto(`${ORIGIN}${ROUTE}`);
  await wait(
    async () => await session.evaluate('Boolean(document.querySelector(".workspace-shell, main, [class*=record-index], [class*=RecordIndex], svg"))'),
    20000,
  );
  await session.settle(1200);

  const colors = await session.evaluate(
    `(${readColors.toString()})(${JSON.stringify(probes)}, ${JSON.stringify(TOKENS)}, ${JSON.stringify(THEME)})`,
  );
  const parsed = JSON.parse(colors);
  const result = { label: LABEL, origin: ORIGIN, route: ROUTE, theme: THEME, authed, preAuth, route_capture: parsed };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  await writeFile(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${LABEL} wrote ${OUT} (authed=${authed})`);
  console.log(JSON.stringify({ preAuth: preAuth.tokens, routeTokens: parsed.tokens, routeIcons: parsed.icon }, null, 2));
} finally {
  await session.close();
}
