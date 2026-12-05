import { writeFileSync } from 'node:fs';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

// Reads the ancestor chain above the first record row on both sides, with the computed style of each
// level. CC-11 claims the reference wraps the table in a drag-select gater the port lacks; this names
// what that wrapper actually changes for a rendered row, so a port-side fix matches a measured property
// instead of a class name.
const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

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
  const head = document.querySelector('.record-table-head, thead, [class*="header-row"]');
  return JSON.stringify({
    url: location.pathname + location.search,
    gater: gater ? describe(gater, -1) : null,
    body: describe(document.body, -2),
    rowChain: chain,
    head: head ? describe(head, -3) : null,
    cellSelect: (() => {
      const cell = document.querySelector('[data-testid="editable-cell-display-mode"], .record-table-cell-display, td');
      return cell ? describe(cell, -4) : null;
    })(),
  });
})();`;

const out = {};
for (const side of ['port', 'reference']) {
  const session = await openSession({ port: Number(args[`cdp${side}`]) });
  out[side] = JSON.parse(await session.evaluate(EXPR));
  await session.close();
}

writeFileSync(args.out, JSON.stringify(out, null, 2));
for (const [side, dump] of Object.entries(out)) {
  console.log(side, 'gater=', dump.gater ? `${dump.gater.cls} userSelect=${dump.gater.userSelect}` : 'ABSENT');
  for (const level of dump.rowChain) {
    console.log(`  ${side} d${level.depth} ${level.tag}.${level.cls.slice(0, 60)} userSelect=${level.userSelect} position=${level.position} overflow=${level.overflow} cursor=${level.cursor}`);
  }
}
console.log('WROTE', args.out);
