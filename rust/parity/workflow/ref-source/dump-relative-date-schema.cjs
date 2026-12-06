const fs = require('fs');
const D = '/app/packages/twenty-shared/dist/utils/filter/dates/utils/';
const want = [
  'relativeDateFilterSchema',
  'getNextPeriodStart',
  'addUnitToZonedDateTime',
  'subUnitFromZonedDateTime',
  'addUnitToDateTime',
  'getFirstDayOfTheWeekAsISONumber',
];
const out = { capturedAt: new Date().toISOString(), side: 'reference', files: {} };
for (const n of want) {
  for (const ext of ['.mjs', '.js']) {
    try { out.files[n + ext] = fs.readFileSync(D + n + ext, 'utf8'); break; } catch (e) {}
  }
}
// and answer the shape questions directly by EXECUTING the shipped code
(async () => {
const utils = await import('/app/packages/twenty-shared/dist/utils/index.mjs');
out.exec = {};
const probes = {
  json_past: '{"direction":"PAST","amount":3,"unit":"DAY"}',
  json_this: '{"direction":"THIS","unit":"MONTH"}',
  json_amount_string: '{"direction":"PAST","amount":"3","unit":"DAY"}',
  json_bad_unit: '{"direction":"PAST","amount":3,"unit":"DAYS"}',
  json_extra_key: '{"direction":"PAST","amount":3,"unit":"DAY","bogus":1}',
  json_no_amount: '{"direction":"PAST","unit":"DAY"}',
  json_this_no_amount: '{"direction":"THIS","unit":"WEEK"}',
  plain_date: '2026-01-01T00:00:00Z',
};
for (const [k, v] of Object.entries(probes)) {
  let parsed = null;
  try { parsed = utils.safeParseRelativeDateFilterJsonStringified(v) ?? null; } catch (e) { parsed = 'THROW ' + e.message; }
  out.exec[k] = { input: v, parsed };
}
console.log(JSON.stringify(out));
})();
