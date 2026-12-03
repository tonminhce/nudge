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
const out = args.out ?? `/tmp/chat-avatar-probe-${theme}.json`;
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
let ready = false;
let diag = null;
for (let i = 0; i < 30; i += 1) {
  await delay(1000);
  diag = await evaluate(`({
    path: location.pathname,
    hasAvatar: Boolean(document.querySelector('.chat-avatar')),
    surface: Boolean(document.querySelector('[data-page-surface="main"]')),
    text: (document.body?.innerText ?? '').replace(/\s+/g,' ').slice(0, 600),
    mainHtml: (document.querySelector('main')?.outerHTML ?? document.body?.innerHTML ?? '').slice(0, 300),
  })`);
  if (diag.hasAvatar) { ready = true; break; }
}
if (!ready) {
  console.log(JSON.stringify({ failed: 'avatar never appeared', diag }));
  await session.close();
  process.exit(1);
}
await delay(2500);

const probe = await evaluate(`(() => {
  const pick = (el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return {
      cls: el.className,
      rect: [r.x, r.y, r.width, r.height].map((v) => Math.round(v * 100) / 100),
      backgroundColor: s.backgroundColor,
      maskImage: (s.maskImage || s.webkitMaskImage || '').slice(0, 90),
      maskImageLen: (s.maskImage || s.webkitMaskImage || '').length,
      maskSize: s.maskSize || s.webkitMaskSize || null,
      webkitMaskSize: s.webkitMaskSize || null,
      maskRepeat: s.maskRepeat || s.webkitMaskRepeat || null,
      maskPosition: s.maskPosition || s.webkitMaskPosition || null,
      maskMode: s.maskMode || null,
      webkitMaskAlphaThreshold: s.webkitMaskAlphaThreshold || null,
      animationName: s.animationName,
      animationDuration: s.animationDuration,
      transform: s.transform,
      animations: el.getAnimations().map((a) => a.animationName ?? a.constructor.name),
    };
  };
  const root = document.querySelector('.chat-avatar, [class*="_root_1qqt5"]');
  return {
    root: root ? pick(root) : null,
    children: root ? [...root.querySelectorAll('*')].map(pick) : [],
    sheetRules: (() => {
      const hits = [];
      for (const sheet of document.styleSheets) {
        let rules;
        try { rules = sheet.cssRules; } catch { continue; }
        for (const rule of rules) {
          if (rule.selectorText && /_eye_15z29_2/.test(rule.selectorText)) hits.push(rule.cssText.slice(0, 400));
        }
      }
      return hits;
    })(),
  };
})()`);

writeFileSync(out, JSON.stringify(probe, null, 1));
console.log(JSON.stringify({ root: probe.root, children: probe.children, sheetRules: probe.sheetRules }, null, 1));
await session.close();
