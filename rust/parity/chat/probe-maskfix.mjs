import { writeFileSync } from 'node:fs';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const i = arg.indexOf('=');
    return i < 0 ? [arg, '1'] : [arg.slice(0, i).replace(/^--/, ''), arg.slice(i + 1)];
  }),
);

const origin = args.origin.replace(/\/$/, '');
const theme = args.theme ?? 'light';
const outPrefix = args.out ?? '/tmp/chat-maskfix';
const rule = args.rule ?? '';
const creds = JSON.parse(process.env.NUDGE_CHAT_CREDS ?? 'null');
if (!creds) throw new Error('NUDGE_CHAT_CREDS required');

const session = await openSession({ width: 1440, height: 900 });
const { evaluate, cdp } = session;
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

await session.goto(origin + '/');
await session.storage({
  'nudge.token': creds.token,
  'nudge.workspaceId': creds.workspaceId ?? '',
  'nudge.serverUrl': origin,
  'nudge.theme': theme,
});
await cdp('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-color-scheme', value: theme }],
});
await session.goto(origin + '/chat');
let up = false;
for (let i = 0; i < 30; i += 1) {
  await delay(1000);
  up = await evaluate('Boolean(document.querySelector(".chat-avatar-anim ._eye_15z29_2"))');
  if (up) break;
}
if (!up) {
  console.log('no avatar eye found');
  await session.close();
  process.exit(1);
}
await delay(2000);
writeFileSync(`${outPrefix}-before.png`, await session.tab.screenshot());
await evaluate(`(() => {
  const style = document.createElement('style');
  style.textContent = ${JSON.stringify(rule)};
  document.head.appendChild(style);
})()`);
await delay(1200);
writeFileSync(`${outPrefix}-after.png`, await session.tab.screenshot());
const state = await evaluate(`(() => {
  const el = document.querySelector('.chat-avatar-anim ._eye_15z29_2');
  const body = document.querySelector('.chat-avatar-body');
  const s = getComputedStyle(el);
  const b = getComputedStyle(body);
  return { eye: { maskSize: s.maskSize, maskRepeat: s.maskRepeat }, body: { maskSize: b.maskSize, maskRepeat: b.maskRepeat } };
})()`);
console.log(JSON.stringify(state));
await session.close();
