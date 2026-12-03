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
const outPrefix = args.out ?? `/tmp/chat-ring-${theme}`;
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
  up = await evaluate('Boolean(document.querySelector(".chat-ring-track"))');
  if (up) break;
}
if (!up) {
  console.log(JSON.stringify({ failed: 'ring never appeared', path: await evaluate('location.pathname') }));
  await session.close();
  process.exit(1);
}
await delay(2000);

const read = () =>
  evaluate(`(() => {
    const wrap = document.querySelector('.chat-ring-track');
    const svg = wrap && wrap.querySelector('svg');
    const track = document.querySelector('.chat-ring-track-circle');
    const ind = document.querySelector('.chat-ring-indicator');
    const cw = getComputedStyle(wrap);
    const sw = svg ? getComputedStyle(svg) : null;
    const t = getComputedStyle(track);
    const i = getComputedStyle(ind);
    return {
      wrapRect: wrap.getBoundingClientRect().toJSON(),
      wrap: { transform: cw.transform, display: cw.display },
      svg: sw && { transform: sw.transform, w: sw.width, h: sw.height },
      track: { stroke: t.stroke, strokeWidth: t.strokeWidth, fill: t.fill, opacity: t.opacity },
      indicator: {
        stroke: i.stroke,
        strokeDasharray: i.strokeDasharray,
        strokeDashoffset: i.strokeDashoffset,
        strokeLinecap: i.strokeLinecap,
      },
      trackAttrs: {
        stroke: track.getAttribute('stroke'),
        r: track.getAttribute('r'),
        dasharray: track.getAttribute('stroke-dasharray'),
      },
    };
  })()`);

const before = await read();
writeFileSync(`${outPrefix}-before.png`, await session.tab.screenshot());
if (rule) {
  await evaluate(`(() => {
    const style = document.createElement('style');
    style.textContent = ${JSON.stringify(rule)};
    document.head.appendChild(style);
  })()`);
  await delay(1200);
}
const after = rule ? await read() : null;
if (rule) writeFileSync(`${outPrefix}-after.png`, await session.tab.screenshot());
console.log(JSON.stringify({ theme, before, after }, null, 1));
await session.close();
