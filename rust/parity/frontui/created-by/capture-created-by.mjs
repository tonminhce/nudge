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
const creds = JSON.parse(readFileSync(args.creds, 'utf8'));
const out = args.out;
if (!origin || !creds.email || !out) throw new Error('--origin --creds --out are required');
mkdirSync(dirname(out), { recursive: true });

const session = await openSession({ port: Number(args.port ?? 9493) });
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
await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
await session.settle(400);
await session.evaluate(`(() => {
  const button = document.querySelector('button[type="submit"]')
    ?? [...document.querySelectorAll('button')].find((n) => /sign in|continue|next/i.test(n.textContent ?? ''));
  button?.click();
  return Boolean(button);
})();`);
await wait('Boolean(document.querySelector("input[type=\\"password\\"]"))');
await session.fill('input[type="password"]', creds.password);
await session.settle(400);
await session.evaluate(`(() => {
  const button = document.querySelector('button[type="submit"]')
    ?? [...document.querySelectorAll('button')].find((n) => /sign in|continue|next/i.test(n.textContent ?? ''));
  button?.click();
  return Boolean(button);
})();`);
await wait('!location.pathname.startsWith("/welcome")');
}

await session.goto(`${origin}/objects/people`);
await wait('Boolean(document.querySelector(".record-table-row, tbody tr, [role=\\"row\\"], [data-testid^=\\"row-id-\\"]"))');
await session.settle(2500);

const report = await session.evaluate(`(() => {
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const styleOf = (el) => {
    const s = getComputedStyle(el);
    return {
      fontFamily: s.fontFamily, fontSize: s.fontSize, fontWeight: s.fontWeight, color: s.color,
      background: s.backgroundColor, whiteSpace: s.whiteSpace, textAlign: s.textAlign, padding: s.padding,
    };
  };
  const headers = [...document.querySelectorAll('th, [role="columnheader"], [class*="header-cell"], [class*="headerCell"]')]
    .filter((el) => el.getBoundingClientRect().height > 0);
  const headerLabels = headers.map((el) => (el.textContent || '').trim().replace(/\\s+/g, ' '));
  const createdIndex = headerLabels.findIndex((label) => /^created by/i.test(label));
  const rows = [...document.querySelectorAll('.record-table-row, tbody tr, [role="row"], [data-testid^="row-id-"]')]
    .filter((el) => !el.querySelector('.record-table-row, tbody tr, [role="row"], [data-testid^="row-id-"]'));
  const first = rows[0] ?? null;
  const cells = first ? [...first.children] : [];
  const cellAt = (index) => {
    const cell = cells[index] ?? null;
    if (!cell) return null;
    const text = cell.textContent ?? '';
    return {
      tag: cell.tagName,
      className: String(cell.className).slice(0, 120),
      text,
      codepoints: [...text].map((ch) => ch.codePointAt(0)),
      length: text.length,
      trimmedLength: text.trim().length,
      rect: box(cell),
      style: styleOf(cell),
      html: cell.outerHTML.replace(/\\s+/g, ' ').slice(0, 1600),
      labelText: cell.querySelector('.t-chip-label')?.textContent ?? null,
      labelCount: cell.querySelectorAll('.t-chip-label').length,
      avatarFallback: cell.querySelector('.t-avatar-fallback')?.textContent ?? null,
    };
  };
  return JSON.stringify({
    url: location.pathname,
    bodyText: (document.body.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 400),
    headerLabels,
    createdIndex,
    rowCount: rows.length,
    createdCell: createdIndex >= 0 ? cellAt(createdIndex) : null,
    rowCells: cells.map((cell, index) => ({ index, text: cell.textContent ?? '', className: String(cell.className).slice(0, 80) })),
    nameCell: cellAt(headerLabels.findIndex((label) => /^name/i.test(label))),
    inputs: [...document.querySelectorAll('input, textarea')].slice(0, 8).map((el) => {
      const s = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return {
        tag: el.tagName,
        type: el.getAttribute('type'),
        className: String(el.className).slice(0, 80),
        placeholder: el.getAttribute('placeholder'),
        color: s.color,
        caretColor: s.caretColor,
        visible: r.width > 0 && r.height > 0,
      };
    }),
  });
})()`);

const parsed = JSON.parse(report);
writeFileSync(out, JSON.stringify({ origin, capturedAt: new Date().toISOString(), ...parsed }, null, 2));
if (args['inputs-out']) {
  mkdirSync(dirname(args['inputs-out']), { recursive: true });
  writeFileSync(
    args['inputs-out'],
    JSON.stringify({ origin, capturedAt: new Date().toISOString(), url: parsed.url, inputs: parsed.inputs }, null, 2),
  );
}
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
console.log('wrote', out);
console.log('createdIndex', parsed.createdIndex, 'createdCell', JSON.stringify(parsed.createdCell && { text: parsed.createdCell.text, cps: parsed.createdCell.codepoints, len: parsed.createdCell.length }));
console.log('caret', JSON.stringify(parsed.inputs && parsed.inputs.map((input) => ({ className: input.className, color: input.color, caretColor: input.caretColor, visible: input.visible }))));
await session.close?.();
process.exit(0);
