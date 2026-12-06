const fs = require('fs');
const D = '/app/packages/twenty-shared/dist/utils/filter/dates/utils/';
const EXTRA = [
  '/app/packages/twenty-shared/dist/utils/safeParseRelativeDateFilterJsonStringified.mjs',
  '/app/packages/twenty-shared/dist/utils/filter/dates/utils/isSubDayRelativeDateFilterUnit.mjs',
  '/app/packages/twenty-server/dist/modules/workflow/workflow-actions/filter/utils/parse-and-evaluate-relative-date-filter.util.js',
];
const names = [
  'relativeDateFilterDirectionSchema',
  'relativeDateFilterUnitSchema',
  'relativeDateFilterStringifiedSchema',
  'resolveRelativeDateFilter',
  'resolveRelativeDateFilterStringified',
  'resolveRelativeDateTimeFilter',
  'resolveRelativeDateTimeFilterStringified',
  'getPeriodStart',
  'getNextPeriodStart',
  'addUnitToDateTime',
  'addUnitToZonedDateTime',
];
const out = { capturedAt: new Date().toISOString(), side: 'reference', files: {} };
for (const n of names) {
  for (const ext of ['.mjs', '.js']) {
    try {
      const txt = fs.readFileSync(D + n + ext, 'utf8');
      out.files[n + ext] = txt;
      break;
    } catch (e) {}
  }
}
for (const p of EXTRA) {
  try { out.files[p.split('/').pop()] = fs.readFileSync(p, 'utf8'); } catch (e) { out.files[p.split('/').pop()] = null; }
}
console.log(JSON.stringify(out));
