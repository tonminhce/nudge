const fs = require('fs');
const path = require('path');
const SHARED = '/app/packages/twenty-shared/dist';

function read(p) {
  try { return fs.readFileSync(p, 'utf8'); } catch (e) { return null; }
}

function slice(src, startMarker, endMarkers) {
  if (!src) return null;
  const i = src.indexOf(startMarker);
  if (i === -1) return null;
  let end = src.length;
  for (const m of endMarkers) {
    const j = src.indexOf(m, i + startMarker.length);
    if (j !== -1 && j < end) end = j;
  }
  return src.slice(i, Math.min(end, i + 4000));
}

const out = { files: {}, symbols: {} };
const indexMjs = read(path.join(SHARED, 'utils/index.mjs'));
const indexCjs = read(path.join(SHARED, 'utils/index.cjs'));
const relMjs = read(path.join(SHARED, 'utils/filter/dates/utils/resolveRelativeDateFilter.mjs'));
const parseRel = read(path.join(SHARED, 'modules/workflow/workflow-actions/filter/utils/parse-and-evaluate-relative-date-filter.util.mjs'));

out.files = {
  'utils/index.mjs': indexMjs ? indexMjs.length : null,
  'utils/filter/dates/utils/resolveRelativeDateFilter.mjs': relMjs ? relMjs.length : null,
  'workflow-actions/filter/utils/parse-and-evaluate-relative-date-filter.util.mjs': parseRel ? parseRel.length : null,
};

// listing of the dates dir so the next capture knows what exists
out.datesDir = (() => {
  const dir = path.join(SHARED, 'utils/filter/dates');
  try { return fs.readdirSync(dir, { recursive: true }).slice(0, 60); } catch (e) { return ['ERR ' + e.message]; }
})();

const srcForSlice = indexMjs || indexCjs || '';
for (const name of ['getPeriodStart', 'getNextPeriodStart', 'addUnitToZonedDateTime', 'subUnitFromZonedDateTime', 'resolveRelativeDateFilter', 'RelativeDateDirection', 'RelativeDateUnit']) {
  const hit = slice(srcForSlice, name, ['\n//# sourceMappingURL', '\nconst ' + name, '\nfunction ' + name + '(']);
  out.symbols[name] = hit ? hit.slice(0, 1600) : null;
}
out.parseRelBody = parseRel;
out.resolveRelBody = relMjs;
out.indexHasRelativeTokens = {
  THIS: srcForSlice.includes("'THIS'") || srcForSlice.includes('"THIS"'),
  PAST: srcForSlice.includes("'PAST'") || srcForSlice.includes('"PAST"'),
  FUTURE: srcForSlice.includes("'FUTURE'") || srcForSlice.includes('"FUTURE"'),
  DAYS: srcForSlice.includes('DAYS'),
  WEEKS: srcForSlice.includes('WEEKS'),
  MONTHS: srcForSlice.includes('MONTHS'),
  YEARS: srcForSlice.includes('YEARS'),
  HOURS: srcForSlice.includes('HOURS'),
  MINUTES: srcForSlice.includes('MINUTES'),
};
console.log(JSON.stringify(out));
