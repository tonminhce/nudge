import { readFileSync } from 'node:fs';

const [refPath, portPath, afterPath] = process.argv.slice(2);
if (!refPath || !portPath) throw new Error('usage: diff-filters-sort.mjs <reference.json> <port.json> [port-after.json]');

const load = (p) => JSON.parse(readFileSync(p, 'utf8'));
const ref = load(refPath);
const port = load(portPath);
const after = afterPath ? load(afterPath) : null;

const TRIGGER_PROPS = ['padding', 'borderTopWidth', 'borderTopColor', 'borderRadius', 'color', 'backgroundColor', 'height', 'fontSize', 'fontWeight', 'cursor'];

const triggerCompare = (label) => {
  const r = ref.triggers[label];
  const rows = [];
  for (const prop of TRIGGER_PROPS) {
    const rv = r?.style?.[prop] ?? r?.[prop] ?? null;
    const pv = port.triggers[label]?.style?.[prop] ?? port.triggers[label]?.[prop] ?? null;
    const av = after?.triggers[label]?.style?.[prop] ?? after?.triggers[label]?.[prop] ?? null;
    rows.push({ prop, ref: rv, port: pv, after: av, matches: rv === pv, matchesAfter: after ? rv === av : null });
  }
  return rows;
};

const nodeCount = (side, which) => side[which]?.nodes?.length ?? 0;

const report = (title, rows) => {
  console.log(`\n=== ${title} ===`);
  for (const row of rows) {
    const mark = row.matches ? 'MATCH' : 'diff ';
    const afterMark = row.after === null ? '' : (row.matchesAfter ? ' ->MATCH' : ' ->diff');
    console.log(`  ${mark} ${row.prop.padEnd(16)} ref=${String(row.ref).padEnd(28)} port=${String(row.port)}${afterMark ? ` after=${row.after}${afterMark}` : ''}`);
  }
  const matched = rows.filter((r) => r.matches).length;
  const matchedAfter = after ? rows.filter((r) => r.matchesAfter).length : null;
  console.log(`  -> ${matched}/${rows.length} props match before${matchedAfter === null ? '' : `, ${matchedAfter}/${rows.length} after`}`);
  return { matched, total: rows.length, matchedAfter };
};

const summary = {
  filterNodes: { reference: nodeCount(ref, 'filter'), port: nodeCount(port, 'filter'), after: after ? nodeCount(after, 'filter') : null },
  sortNodes: { reference: nodeCount(ref, 'sort'), port: nodeCount(port, 'sort'), after: after ? nodeCount(after, 'sort') : null },
  referenceFilterFieldList: ref.filter.fieldList,
  referenceSortFieldList: ref.sort.fieldList,
  portFilterFieldList: port.filter.fieldList,
  portSortFieldList: port.sort.fieldList,
};

console.log(JSON.stringify(summary, null, 2));
report('Filter trigger (closed)', triggerCompare('filterClosed'));
report('Sort trigger (closed)', triggerCompare('sortClosed'));
report('Filter trigger (open/active)', triggerCompare('filterOpen'));
