import { writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const NUDGE = process.env.NUDGE_PARITY_ORIGIN ?? 'http://127.0.0.1:3027';
const EMAIL = process.env.WELCOME_SIGNUP_EMAIL ?? `parity-capture-${Date.now()}@nudge.test`;
const PASSWORD = 'parity-password-8';
const OUT = process.env.WELCOME_SIGNUP_JSON ?? 'parity/ui/welcome-signup-payload-2026-12-01.json';
const PORT = Number(process.env.WELCOME_SIGNUP_PORT ?? 9491);
const PATTERN = '*/auth/sign-up*';

const session = await openSession({ port: PORT });
const paused = [];
session.onMessage((message) => {
  if (message.method === 'Fetch.requestPaused') paused.push(message.params);
});

try {
  await session.goto(`${NUDGE}/welcome`);
  await session.wait('Boolean(document.querySelector("form"))', 40000);
  await session.settle(1500);
  const heading = await session.evaluate('document.querySelector(".auth-heading-text")?.innerText ?? null');
  await session.fill('input[autocomplete="email"]', EMAIL);
  await session.settle(600);
  await session.click('button[type="submit"]');
  await session.wait('Boolean(document.querySelector("input[type=password]"))', 20000);
  await session.fill('input[type="password"]', PASSWORD);
  await session.settle(600);
  await session.cdp('Fetch.enable', { patterns: [{ urlPattern: PATTERN, requestStage: 'Request' }] });
  await session.click('button[type="submit"]');
  const deadline = Date.now() + 20000;
  while (Date.now() < deadline && paused.length === 0) {
    await session.settle(200);
  }
  for (const params of paused) {
    await session.cdp('Fetch.failRequest', {
      requestId: params.requestId,
      errorReason: 'Aborted',
    }).catch(() => {});
  }
  await session.settle(1500);
  const pathname = await session.evaluate('location.pathname');
  const stillOnPassword = await session.evaluate('Boolean(document.querySelector("input[type=password]"))');
  await session.cdp('Fetch.disable').catch(() => {});

  const requests = paused.map((params) => {
    const payload = (() => {
      try {
        return params.request.postData ? JSON.parse(params.request.postData) : null;
      } catch {
        return null;
      }
    })();
    if (payload && 'password' in payload) payload.password = '[redacted]';
    const body = payload ? JSON.stringify(payload) : (params.request.postData ?? null);
    return {
      url: params.request.url,
      method: params.request.method,
      body,
      payload,
      keys: payload ? Object.keys(payload).sort() : [],
    };
  });

  if (requests.length !== 1) {
    throw new Error(`EXPECTED_ONE_SIGN_UP request, captured ${requests.length}`);
  }
  const displayName = requests[0].payload?.workspaceDisplayName ?? null;
  if (!displayName) {
    throw new Error(`SIGN_UP_PAYLOAD_MISSING_DISPLAY_NAME body=${requests[0].body}`);
  }
  if (heading !== `Welcome, ${displayName}.`) {
    throw new Error(`HEADING_PAYLOAD_MISMATCH heading=${heading} payload=${displayName}`);
  }

  const report = {
    capturedAt: new Date().toISOString(),
    origin: NUDGE,
    interception: 'cdp-fetch-requestPaused',
    heading,
    email: EMAIL,
    requests,
    workspaceDisplayName: displayName,
    workspaceDisplayNameMatchesHeading: true,
    signUpAbortedBeforeServer: pathname === '/welcome',
    stateAfterAbortedSubmit: stillOnPassword ? 'still-on-password' : 'navigated',
  };
  writeFileSync(OUT, `${JSON.stringify(report, null, 2)}\n`);
  console.log(OUT);
  console.log(JSON.stringify(report, null, 2));
} finally {
  await session.close();
}
