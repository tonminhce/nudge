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

const session = await openSession({ port: Number(args.port ?? 9591) });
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
  const creds = JSON.parse(readFileSync(args.creds, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await wait('Boolean(document.querySelector("input"))');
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
await session.settle(2500);

const report = await session.evaluate(`(() => {
  const px = (value) => Math.round(Number(value) * 1000) / 1000;
  const first = (selectors) => {
    for (const selector of selectors) {
      const node = document.querySelector(selector);
      if (node) return node;
    }
    return null;
  };
  const box = (node) => {
    if (!node) return null;
    const rect = node.getBoundingClientRect();
    return { x: px(rect.x), y: px(rect.y), w: px(rect.width), h: px(rect.height), bottom: px(rect.bottom), right: px(rect.right) };
  };
  const container = first(['[id^="record-table-people"]', '.record-table']);
  const header = first(['.header-cell.record-table-column-field-0']);
  const row = first(['div:has(> .table-cell-0-0)', '.record-table-row']);
  const containerStyle = container ? getComputedStyle(container) : null;
  const headerChildren = header
    ? [...header.children].map((child) => ({
        tag: child.tagName,
        cls: String(child.className).slice(0, 60),
        ...box(child),
      }))
    : [];
  const rowStyle = row ? getComputedStyle(row) : null;
  return JSON.stringify({
    url: location.pathname,
    viewport: { w: window.innerWidth, h: window.innerHeight },
    container: container ? {
      cls: String(container.className).slice(0, 80),
      minWidth: containerStyle.minWidth,
      width: containerStyle.width,
      ...box(container),
      minWidthRules: [...document.styleSheets].flatMap((sheet) => {
        let rules = [];
        try {
          rules = [...sheet.cssRules];
        } catch {}
        return rules
          .filter((rule) => rule.selectorText && rule.style && rule.style.minWidth)
          .filter((rule) => {
            try {
              return container.matches(rule.selectorText);
            } catch {
              return false;
            }
          })
          .map((rule) => ({
            href: sheet.href ? sheet.href.split('/').pop() : 'inline',
            selector: rule.selectorText,
            minWidth: rule.style.minWidth,
          }));
      }),
      inlineStyle: container.getAttribute('style'),
      columnWidths: [...document.querySelectorAll('.record-table-column-field-0, .record-table-column-field-1, .record-table-column-field-2, [class*="record-table-column-field-"]')]
        .slice(0, 6)
        .map((cell) => {
          const style = getComputedStyle(cell);
          return { cls: String(cell.className).slice(0, 60), width: style.width, minWidth: style.minWidth, maxWidth: style.maxWidth };
        }),
    } : null,
    header: header ? {
      cls: String(header.className).slice(0, 80),
      ...box(header),
      children: headerChildren,
    } : null,
    row: row ? {
      cls: String(row.className).slice(0, 80),
      text: (row.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 120),
      position: rowStyle.position,
      inset: rowStyle.inset,
      dataRecordId: row.getAttribute('data-record-id'),
      dataRowIndex: row.getAttribute('data-row-index'),
      tabindex: row.getAttribute('tabindex'),
      ...box(row),
    } : null,
  });
})()`);

const parsed = JSON.parse(report);
writeFileSync(out, JSON.stringify({ origin, capturedAt: new Date().toISOString(), ...parsed }, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
console.log(JSON.stringify(parsed));
await session.close?.();
process.exit(0);
