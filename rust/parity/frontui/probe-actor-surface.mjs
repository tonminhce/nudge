import { readFileSync } from 'node:fs';
import { openSession } from '../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(process.argv.slice(2).reduce((pairs, token, index, list) => {
  if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
  return pairs;
}, []));

const origin = args.origin;
const creds = JSON.parse(readFileSync(args.creds, 'utf8'));
if (!origin || !creds.email) throw new Error('--origin and --creds are required');

const session = await openSession({ port: Number(args.port ?? 9488) });
const wait = (cond, ms = 25000) => session.wait(cond, ms);
const clickSubmit = () => session.evaluate(`(() => {
  const button = document.querySelector('button[type="submit"]')
    ?? [...document.querySelectorAll('button')].find((n) => /sign in|continue|next/i.test(n.textContent ?? ''));
  button?.click();
  return Boolean(button);
})();`);

await session.goto(`${origin}/welcome`);
await wait('Boolean(document.querySelector("input"))');
await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
await session.settle(500);
await clickSubmit();
await wait('Boolean(document.querySelector("input[type=password]"))');
await session.fill('input[type="password"]', creds.password);
await session.settle(500);
await clickSubmit();
await wait('!location.pathname.startsWith("/welcome")');

await session.goto(`${origin}/objects/people`);
await wait('Boolean(document.querySelector("[data-testid=\\"table-row\\"], .record-table-row, tbody tr, [role=\\"row\\"]"))');
const clicked = await session.evaluate(`(() => {
  const row = document.querySelector('[data-testid="table-row"], .record-table-row, tbody tr, [role="row"]')
    ?? [...document.querySelectorAll('div')].find((n) => n.className && String(n.className).includes('tableRow'));
  if (!row) return 'NO_ROW';
  const cell = row.querySelector('.record-table-cell-display, .table-cell, td') ?? row;
  cell.click();
  return (row.className || row.getAttribute('data-testid') || row.tagName) + '';
})()`);
await session.settle(3000);

const report = await session.evaluate(`(() => {
  const describe = (node) => node ? node.outerHTML.replace(/\\s+/g, ' ').slice(0, 420) : null;
  const byText = (label) => [...document.querySelectorAll('*')]
    .filter((n) => n.children.length < 12 && (n.textContent || '').trim().toLowerCase() === label)
    .map((n) => ({ tag: n.tagName, cls: String(n.className).slice(0, 80), parent: describe(n.parentElement).slice(0, 200) }));
  const aside = document.querySelector('aside, [class*=sidePanel], [class*=side-panel], [data-testid*=panel i]');
  const labelOf = (label) => [...document.querySelectorAll('*')]
    .filter((n) => n.children.length < 12 && (n.textContent || '').trim().toLowerCase() === label)
    .sort((a, b) => (a.textContent || '').length - (b.textContent || '').length)[0] ?? null;
  const gridCensus = () => {
    const headCells = [...document.querySelectorAll('th, [role=\"columnheader\"], [class*=\"header-cell\"], [class*=\"headerCell\"]')]
      .filter((el) => el.getBoundingClientRect().height > 0);
    const rowNodes = [...document.querySelectorAll('[data-testid^=\"row-id-\"], .record-table-row, tbody tr, [role=\"row\"]')]
      .filter((el) => !el.querySelector('[data-testid^=\"row-id-\"], .record-table-row, tbody tr, [role=\"row\"]'));
    const firstRow = rowNodes[0] ?? null;
    const cells = firstRow ? [...firstRow.children] : [];
    return {
      headerLabels: headCells.map((el) => (el.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 28)),
      headerRects: headCells.map((el) => box(el)),
      rowCount: rowNodes.length,
      cellTexts: cells.map((el) => el.textContent ?? ''),
      cellClasses: cells.map((el) => String(el.className).slice(0, 60)),
      cellHtml: cells.map((el) => el.outerHTML.replace(/\s+/g, ' ').slice(0, 220)),
    };
  };
  const headerOf = (label) => {
    const hit = labelOf(label);
    if (!hit) return null;
    const cell = hit.closest('th, [role=\"columnheader\"], [class*=\"header-cell\"], [class*=\"headerCell\"]') ?? hit.parentElement ?? hit;
    return cell;
  };
  const cellText = (label) => {
    const header = headerOf(label);
    if (!header) return { found: false };
    const headRow = header.parentElement ?? header;
    const headCells = [...headRow.children];
    const index = headCells.indexOf(header);
    const rows = [...document.querySelectorAll('[data-testid^=\"row-id-\"], .record-table-row, tbody tr, [role=\"row\"]')]
      .filter((n) => !n.querySelector('[data-testid^=\"row-id-\"]'));
    const first = rows[0];
    if (!first) return { found: true, header: true, cell: null };
    const cell = first.children[index] ?? null;
    if (!cell) return { found: true, header: true, cell: null, index, rows: rows.length };
    const text = cell.textContent ?? '';
    return {
      found: true,
      header: true,
      index,
      cellTag: cell.tagName,
      cellClass: String(cell.className).slice(0, 120),
      text,
      textCodepoints: [...text].map((ch) => ch.codePointAt(0)),
      textLength: text.length,
      trimmedLength: text.trim().length,
      html: cell.outerHTML.replace(/\s+/g, ' ').slice(0, 420),
    };
  };
  return {
    landedUrl: location.pathname,
    grid: gridCensus(),
    createdByCell: cellText('created by'),
    asideFound: Boolean(aside),
    asideTag: aside ? aside.tagName : null,
    asideClass: aside ? String(aside.className).slice(0, 120) : null,
    asideTextHead: aside ? (aside.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 600) : null,
    createdByExact: byText('created by'),
    createdTimeExact: byText('created time'),
    avatarChips: [...document.querySelectorAll('aside [class*=avatar i], aside [class*=chip i], aside span[class*=_root_]')]
      .slice(0, 6).map((n) => describe(n)),
  };
})()`);

console.log(JSON.stringify({ clicked, ...report }, null, 1));
if (process.argv.includes('--shot')) {
  const { writeFileSync } = await import('node:fs');
  writeFileSync(process.argv[process.argv.indexOf('--shot') + 1], await session.tab.screenshot());
}
await session.close?.();
process.exit(0);
