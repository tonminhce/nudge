import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

const origin = args.origin;
const out = args.out;
if (!origin || !out) throw new Error('--origin and --out are required');
mkdirSync(dirname(out), { recursive: true });

const session = await openSession({ port: Number(args.port ?? 9521) });
const wait = (cond, ms = 30000) => session.wait(cond, ms);

if (args.token) {
  const seeded = JSON.parse(readFileSync(args.token, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await session.settle(1500);
  await session.evaluate(`(() => {
    localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)});
    localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
    localStorage.setItem('nudge.theme', 'light');
    return true;
  })();`);
} else {
  await session.goto(`${origin}/welcome`);
  await wait('Boolean(document.querySelector("input"))');
  const creds = JSON.parse(readFileSync(args.creds, 'utf8'));
  await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('Boolean(document.querySelector("input[type=\\"password\\"]"))');
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('!location.pathname.startsWith("/welcome")');
}

await session.goto(`${origin}/objects/people`);
await wait('Boolean(document.querySelector(".record-table-row, tbody tr, [role=\\"row\\"]"))');
await session.settle(2000);

const nameCell = await session.evaluate(`(() => {
  const row = document.querySelector('.record-table-row, tbody tr, [role="row"]');
  const cell = row ? row.querySelector('.record-table-cell-inner') : null;
  cell?.click();
  return Boolean(cell);
})()`);
await session.settle(1500);
const afterNameCell = await session.evaluate(`(() => JSON.stringify({
  url: location.pathname + location.search,
  title: document.title,
  sidePanel: document.querySelectorAll('aside.record-side-panel, [role="dialog"][aria-label="Record details"]').length,
  recordShow: location.pathname.startsWith('/object/'),
}))()`);

await session.goto(`${origin}/objects/people`);
await wait('Boolean(document.querySelector(".record-table-row, tbody tr, [role=\\"row\\"]"))');
await session.settle(1500);

const opened = await session.evaluate(`(() => {
  const trigger = [...document.querySelectorAll('button, a')]
    .find((node) => /command menu/i.test(node.getAttribute('aria-label') ?? '') || /^command menu$/i.test((node.textContent ?? '').trim()));
  trigger?.click();
  return Boolean(trigger);
})()`);
await wait('Boolean(document.querySelector("#command-menu-results"))', 15000).catch(() => {});

const report = await session.evaluate(`(() => {
  const results = document.querySelector('#command-menu-results');
  const items = results ? [...results.querySelectorAll('button.command-menu-item')].slice(0, 3) : [];
  return JSON.stringify({
    url: location.pathname,
    opened: Boolean(results),
    results: results ? {
      tag: results.tagName,
      className: String(results.className),
      role: results.getAttribute('role'),
      ariaLabel: results.getAttribute('aria-label'),
      childCount: results.children.length,
    } : null,
    items: items.map((item) => ({
      tag: item.tagName,
      role: item.getAttribute('role'),
      ariaSelected: item.getAttribute('aria-selected'),
      ariaLabel: item.getAttribute('aria-label'),
      className: String(item.className),
      text: (item.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 60),
    })),
    listboxCount: document.querySelectorAll('[role="listbox"]').length,
    optionCount: document.querySelectorAll('[role="option"]').length,
    ariaSelectedCount: document.querySelectorAll('[aria-selected]').length,
  });
})()`);

const parsed = JSON.parse(report);
parsed.nameCell = { clicked: nameCell, after: JSON.parse(afterNameCell) };
writeFileSync(out, JSON.stringify({ origin, capturedAt: new Date().toISOString(), ...parsed }, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
console.log('nameCell', JSON.stringify(parsed.nameCell));
console.log('trigger opened', opened, JSON.stringify(parsed));
await session.close?.();
process.exit(0);
