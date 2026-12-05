import { readFileSync } from 'node:fs';
import { openSession } from '/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui/rust/tools/ui-parity-cdp.mjs';

const REF = 'http://127.0.0.1:3001';
const creds = JSON.parse(readFileSync('/tmp/nudge-ref-creds.json', 'utf8'));
const free = parseInt(process.env.FREE_PCT ?? '99', 10);
if (free < 25) {
  console.log('SKIP_LOW_RAM');
  process.exit(0);
}

const session = await openSession({ port: 9481 });
try {
  await session.goto(REF + '/welcome');
  await session.wait('Boolean(document.querySelector("input"))', 30000);
  await session.fill('input[autocomplete="email"], input[type="email"], input', creds.email);
  await session.settle(400);
  const submit = () => session.evaluate(`(() => {
    const b = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((n) => /sign in|continue|next/i.test(n.textContent ?? ''));
    if (!b) throw new Error('MISSING_SUBMIT');
    b.click();
    return true;
  })();`);
  await submit();
  await session.wait('Boolean(document.querySelector("input[type=password]"))', 20000);
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await submit();
  await session.wait('!location.pathname.startsWith("/welcome")', 30000);
  await session.goto(REF + '/objects/people');
  await session.wait('Boolean(document.querySelector("div:has(> .table-cell-0-0)"))', 30000);
  await session.settle(1500);

  const dump = await session.evaluate(`(() => {
    const row = document.querySelector('div:has(> .table-cell-0-0)');
    const head = document.querySelector('.header-cell.record-table-column-field-1');
    const frozen = document.querySelector('.header-cell.record-table-column-field-0');
    const add = document.querySelector('.header-cell.record-table-column-add-column-button');
    const body = row ? row.parentElement : null;
    const raw = (node, limit) => node ? node.outerHTML.replace(/\\s+/g, ' ').slice(0, limit) : null;
    return JSON.stringify({
      gripCell: raw(row ? row.children[0] : null, 1400),
      rowSeam: raw(row ? row.lastElementChild : null, 700),
      headFrozenChildren: frozen ? [...frozen.children].map((c) => raw(c, 400)) : null,
      headChildren: head ? [...head.children].map((c) => raw(c, 400)) : null,
      addChilderen: add ? [...add.children].map((c) => raw(c, 700)) : null,
      bodyChildren: body ? [...body.children].map((c) => raw(c, 260)) : null,
      bodySelf: raw(body, 300),
      containerTail: body ? [...body.parentElement.children].map((c) => raw(c, 200)) : null,
    }, null, 1);
  })();`);
  console.log(dump);
} finally {
  await session.close().catch(() => {});
}
