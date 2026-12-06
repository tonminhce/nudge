// Read-only capture of the REFERENCE keyboard-shortcuts help surface: the decoded group
// headings, the semantic label of each row and the key glyphs it teaches, plus the whole
// surface DOM so the grouping can be re-derived offline without a second browser run.
//
//   node capture-reference-dialog.mjs --out reference-dialog [--base http://127.0.0.1:3001]
//
// Auth uses the reference's own sign-in form. Nothing is written to the reference: this is
// navigation plus keyboard input in a local browser.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

const BASE = args.base ?? 'http://127.0.0.1:3001';
const OUT = resolve(process.cwd(), args.out ?? 'reference-dialog');
const CREDS = args.creds ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = args.tokenfile ?? '/tmp/ref-token-hotkeys.json';
const runLog = [];
const say = (msg) => {
  runLog.push(msg);
  console.log(msg);
};
mkdirSync(dirname(OUT + '.json'), { recursive: true });

const session = await openSession({ port: Number(args.port ?? 9333), width: 1440, height: 900 });
const wait = (cond, ms = 30000) => session.wait(cond, ms);

try {
  const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
  const res = await fetch(`${BASE}/metadata`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', authorization: `Bearer ${seeded.token}` },
    body: JSON.stringify({ query: 'query { __schema { queryType { fields { name } } } }' }),
  });
  const body = await res.json();
  say(
    `token_probe http=${res.status} countable_fields=${body?.data?.__schema?.queryType?.fields?.length ?? 0} errors=${Boolean(body?.errors)}`,
  );
} catch (error) {
  say(`token_probe FAILED ${error.message}`);
}

async function key({ key: keyName, code, vk, shift = false, meta = false, ctrl = false, print }) {
  let modifiers = 0;
  if (alt(shift)) modifiers |= 8;
  if (alt(ctrl)) modifiers |= 2;
  if (alt(meta)) modifiers |= 4;
  const base = {
    key: keyName,
    code,
    windowsVirtualKeyCode: vk,
    nativeVirtualKeyCode: vk,
    modifiers,
  };
  await session.cdp('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...base });
  if (print) {
    await session.cdp('Input.dispatchKeyEvent', { type: 'char', ...base, text: print });
  }
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
}
const alt = (flag) => (flag ? 1 : 0);

const KEYS = {
  'shift+/': { key: '/', code: 'Slash', vk: 191, shift: true, print: '/' },
  'shift+?': { key: '?', code: 'Slash', vk: 191, shift: true, print: '?' },
  'meta+shift+?': { key: '?', code: 'Slash', vk: 191, shift: true, meta: true, print: '?' },
  'ctrl+shift+?': { key: '?', code: 'Slash', vk: 191, shift: true, ctrl: true, print: '?' },
  'meta+k': { key: 'k', code: 'KeyK', vk: 75, meta: true, print: 'k' },
  escape: { key: 'Escape', code: 'Escape', vk: 27 },
};

const DETECT = `(() => {
  const clean = (s) => (s ?? '').replace(/\\s+/g, ' ').trim();
  const text = clean(document.body?.textContent ?? '');
  const fixed = [...document.querySelectorAll('div')].filter((d) => {
    const cs = getComputedStyle(d);
    const r = d.getBoundingClientRect();
    return cs.position === 'fixed' && r.width > 320 && r.height > 160;
  });
  return {
    hasWords: /keyboard shortcuts/i.test(text),
    overlayCount: fixed.length,
    overlayTexts: fixed.map((f) => clean(f.textContent).slice(0, 260)).slice(0, 6),
    dialogRole: document.querySelectorAll('[role="dialog"],[aria-modal="true"]').length,
  };
})()`;

const PROBE = `(() => {
  const text = (node) => (node?.textContent ?? '').replace(/\\s+/g, ' ').trim();
  const cls = (node) => String(node?.className?.baseVal ?? node?.className ?? '').slice(0, 70);
  const candidates = [
    ...document.querySelectorAll('[role="dialog"], [aria-modal="true"]'),
    ...[...document.querySelectorAll('div')].filter((d) => {
      const cs = getComputedStyle(d);
      const r = d.getBoundingClientRect();
      return cs.position === 'fixed' && r.width > 320 && r.height > 160;
    }),
  ];
  const scored = candidates
    .map((node) => ({ node, t: text(node) }))
    .filter((c) => c.t.length > 20)
    .sort((a, b) => a.t.length - b.t.length);
  const dialog = scored.find((c) => /shortcut|hotkey/i.test(c.t))?.node ?? scored[0]?.node ?? null;
  const leaves = [];
  if (dialog) {
    let order = 0;
    for (const node of dialog.querySelectorAll('*')) {
      if (node.children.length) continue;
      const t = text(node);
      if (!t) continue;
      const chain = [];
      for (let p = node, depth = 0; p && p !== dialog && depth < 6; p = p.parentElement, depth += 1) {
        chain.push(p.tagName.toLowerCase() + '.' + cls(p).split(/\\s+/)[0]);
      }
      leaves.push({ i: order++, tag: node.tagName.toLowerCase(), cls: cls(node), text: t.slice(0, 60), chain });
    }
  }
  const out = {
    url: location.href,
    dialogCls: dialog ? cls(dialog) : '',
    dialogRole: dialog ? (dialog.getAttribute('role') ?? '') : '',
    headings: dialog ? [...dialog.querySelectorAll('h1,h2,h3,h4,h5,h6')].map((h) => ({ text: text(h), cls: cls(h) })) : [],
    leaves,
    outerLength: dialog ? dialog.outerHTML.length : 0,
    outer: dialog ? dialog.outerHTML.slice(0, 200000) : '',
  };
  return { ...out, outer: undefined, outerHtml: out.outer };
})()`;

try {
  const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
  await session.goto(`${BASE}/welcome`);
  await session.settle(4000);
  await wait('Boolean(document.querySelector("input"))');
  await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
  await session.settle(500);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('Boolean(document.querySelector("input[type=\\"password\\"]"))');
  await session.fill('input[type="password"]', creds.password);
  await session.settle(500);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('!location.pathname.startsWith("/welcome")', 40000);
  await session.goto(`${BASE}/objects/people`);
  await session.settle(7000);
  say(`landed: ${await session.evaluate('location.pathname')}`);

  const triggers = [];
  for (const name of ['shift+/', 'shift+?', 'meta+shift+?', 'ctrl+shift+?']) {
    await session.evaluate('document.body?.focus(); true;');
    await key(KEYS[name]);
    await session.settle(2500);
    const state = await session.evaluate(DETECT);
    triggers.push({ via: `key:${name}`, ...state });
    say(`key ${name}: ${JSON.stringify(state)}`);
    if (state.hasWords || state.dialogRole || state.overlayCount) break;
    await key(KEYS.escape);
    await session.settle(1200);
  }

  if (!triggers.at(-1).hasWords) {
    const menus = await session.evaluate(
      `(() => {
        const clean = (s) => (s ?? '').replace(/\\s+/g, ' ').trim();
        const openers = [...document.querySelectorAll('button,[role="button"]')]
          .map((b) => clean(b.textContent) || (b.getAttribute('aria-label') ?? ''))
          .filter(Boolean);
        return JSON.stringify(openers.slice(0, 80));
      })()`,
    );
    say(`buttons: ${menus}`);
    for (const matcher of ['Help', 'Settings', 'Keyboard']) {
      try {
        await session.clickText(matcher);
        await session.settle(2500);
        const state = await session.evaluate(DETECT);
        triggers.push({ via: `click:${matcher}`, ...state });
        say(`click ${matcher}: ${JSON.stringify(state)}`);
        if (state.hasWords) break;
        const inner = await session.evaluate(
          `(() => {
            const clean = (s) => (s ?? '').replace(/\\s+/g, ' ').trim();
            const hit = [...document.querySelectorAll('button,[role="button"],li,a')].find((n) => /keyboard shortcuts/i.test(clean(n.textContent)));
            if (!hit) return 'NO_INNER';
            hit.click();
            return 'CLICKED ' + clean(hit.textContent).slice(0, 40);
          })()`,
        );
        say(`  inner: ${inner}`);
        await session.settle(2500);
        const after = await session.evaluate(DETECT);
        triggers.push({ via: `click-inner:${matcher}`, ...after });
        if (after.hasWords) break;
        await key(KEYS.escape);
        await session.settle(1000);
      } catch (error) {
        say(`click ${matcher}: ${error.message.slice(0, 80)}`);
      }
    }
  }

  const final = await session.evaluate(PROBE);
  final.triggers = triggers;
  final.tokenProbe = runLog[0] ?? '';
  final.runLog = runLog;
  writeFileSync(OUT + '.json', JSON.stringify(final, null, 2) + '\n');
  writeFileSync(OUT + '.html', final.outerHtml ?? '');
  try {
    writeFileSync(OUT + '.png', await session.tab.screenshot());
  } catch (error) {
    say(`screenshot skipped: ${error.message}`);
  }
  say(`leaves=${final.leaves.length} headings=${JSON.stringify(final.headings.map((h) => h.text))} outer=${final.outerLength}`);
  for (const l of final.leaves.slice(0, 60)) say(`  #${l.i} <${l.tag}.${l.cls.split(' ')[0]}> "${l.text}"`);
  if (!final.leaves.length) {
    say('NO SURFACE READ — nothing was captured, this run is not evidence');
    process.exitCode = 1;
  }
} finally {
  await session.close();
}
