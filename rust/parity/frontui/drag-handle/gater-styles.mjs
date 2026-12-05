import { writeFileSync } from 'node:fs';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

// Reads the ancestor chain above the first record row, plus the search/command button's tabindex, on both
// sides. CC-11 claims the reference wraps the table in a drag-select gater the port lacks, and CC-13 claims
// the reference's command-menu button carries tabindex=0 where the port's carries none. Both claims are
// about INHERITED computed style or an attribute, so they need a live read on each side, not a source grep.
const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

const ROUTE = args.route ?? '/objects/people';
const CELL_PRESENT = 'Boolean(document.querySelector(\'.record-table-row, [data-testid="table-row"], .record-table-cell-display, td\'))';

const EXPR = `(() => {
  const props = ['userSelect','cursor','position','overflow','display','width','height','touchAction','pointerEvents'];
  const describe = (node, depth) => {
    const style = getComputedStyle(node);
    const out = { depth, tag: node.tagName, cls: String(node.className ?? '').slice(0, 160) };
    for (const prop of props) out[prop] = style[prop];
    return out;
  };
  const gater = document.querySelector('[class*="gater-for-drag-select"]');
  const row = document.querySelector('.record-table-row, [data-testid="table-row"], tr[class*="record"]');
  const chain = [];
  let node = row;
  for (let i = 0; i < 7 && node && node !== document.body; i += 1) {
    chain.push(describe(node, i));
    node = node.parentElement;
  }
  const searchNodes = [...document.querySelectorAll('button, [role="button"]')]
    .filter((candidate) => /search|command/i.test(candidate.getAttribute('aria-label') ?? '')
      || /search|command/i.test(String(candidate.className ?? '')))
    .slice(0, 4)
    .map((candidate) => ({
      tag: candidate.tagName,
      ariaLabel: candidate.getAttribute('aria-label'),
      cls: String(candidate.className).slice(0, 90),
      tabindex: candidate.getAttribute('tabindex'),
      cursor: getComputedStyle(candidate).cursor,
    }));
  return JSON.stringify({
    url: location.pathname + location.search,
    gater: gater ? describe(gater, -1) : null,
    searchButtons: searchNodes,
    body: describe(document.body, -2),
    rowChain: chain,
    head: (() => {
      const head = document.querySelector('.record-table-head, thead, [class*="header-row"]');
      return head ? describe(head, -3) : null;
    })(),
    cellSelect: (() => {
      const cell = document.querySelector('[data-testid="editable-cell-display-mode"], .record-table-cell-display, td');
      return cell ? describe(cell, -4) : null;
    })(),
  });
})();`;

const out = {};
for (const side of ['port', 'reference']) {
  const origin = args[`origin${side}`];
  if (!origin) throw new Error(`--origin${side} is required`);
  const session = await openSession({ port: Number(args[`cdp${side}`]) });
  await session.goto(`${origin}${ROUTE}`);
  await session.wait(CELL_PRESENT, 20000).catch(() => false);
  await session.settle(1500);
  out[side] = JSON.parse(await session.evaluate(EXPR));
  await session.close();
}

writeFileSync(args.out, JSON.stringify(out, null, 2));
for (const [side, dump] of Object.entries(out)) {
  console.log(side, 'gater=', dump.gater ? `${dump.gater.cls} userSelect=${dump.gater.userSelect} cursor=${dump.gater.cursor}` : 'ABSENT');
  for (const btn of dump.searchButtons) {
    console.log(`  ${side} button aria=${btn.ariaLabel} cls=${btn.cls.slice(0, 40)} tabindex=${JSON.stringify(btn.tabindex)} cursor=${btn.cursor}`);
  }
  for (const level of dump.rowChain) {
    console.log(`  ${side} d${level.depth} ${level.tag}.${level.cls.slice(0, 52)} userSelect=${level.userSelect} position=${level.position} overflow=${level.overflow} cursor=${level.cursor}`);
  }
}
console.log('WROTE', args.out);
