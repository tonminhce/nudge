(async () => {
  const utils = await import('/app/packages/twenty-shared/dist/utils/index.mjs');
  const { Temporal } = await import('temporal-polyfill');

  const units = ['SECOND', 'MINUTE', 'HOUR', 'DAY', 'WEEK', 'MONTH', 'QUARTER', 'YEAR'];
  const directions = ['THIS', 'PAST', 'NEXT'];
  // Fixed reference instants so the window is reproducible: a mid-week, mid-month, mid-year
  // instant and a boundary instant.
  const instants = [
    '2026-12-06T15:30:45.123Z',
    '2026-01-01T00:00:00.000Z',
    '2026-03-31T23:59:59.999Z',
    '2026-07-04T12:00:00.000Z',
  ];

  const rows = [];
  for (const iso of instants) {
    const zdt = Temporal.Instant.from(iso).toZonedDateTimeISO('UTC');
    for (const unit of units) {
      for (const direction of directions) {
        // 'NULL' marks the absent key, 'nullish' the explicit json null that zod's .nullish()
        // lets through and that the evaluator's isDefined guard then has to catch.
        for (const amount of ['NULL', 1, 3, 'nullish']) {
          const filter = { direction, unit };
          if (amount === 'nullish') filter.amount = null;
          else if (amount !== 'NULL') filter.amount = amount;
          let out;
          try {
            const r = utils.resolveRelativeDateTimeFilter(filter, zdt);
            out = {
              start: r ? r.start.toInstant().toString() : null,
              end: r ? r.end.toInstant().toString() : null,
            };
          } catch (error) {
            out = { throw: String(error.message) };
          }
          rows.push({
            id: `W-${iso.slice(0, 10).replaceAll('-', '')}-${unit}-${direction}-A${amount === 'NULL' ? 'X' : amount === 'nullish' ? 'N' : amount}`,
            now: iso,
            filter,
            out,
          });
        }
      }
    }
  }

  // The week anchor is the one piece of the contract the unit/direction table cannot see, so walk
  // every direction and allowed firstDayOfTheWeek over the same instants for the WEEK unit.
  for (const iso of instants) {
    const zdt = Temporal.Instant.from(iso).toZonedDateTimeISO('UTC');
    for (const direction of directions) {
      for (const firstDayOfTheWeek of ['MONDAY', 'SATURDAY', 'SUNDAY']) {
        for (const amount of [1, 3]) {
          const filter = { direction, unit: 'WEEK', amount, firstDayOfTheWeek };
          let out;
          try {
            const r = utils.resolveRelativeDateTimeFilter(filter, zdt);
            out = {
              start: r ? r.start.toInstant().toString() : null,
              end: r ? r.end.toInstant().toString() : null,
            };
          } catch (error) {
            out = { throw: String(error.message) };
          }
          rows.push({
            id: `W-${iso.slice(0, 10).replaceAll('-', '')}-WEEK-${direction}-F${firstDayOfTheWeek.slice(0, 2)}-A${amount}`,
            now: iso,
            filter,
            out,
          });
        }
      }
    }
  }

  const schemaProbe = (value) => {
    let parsed = null;
    try { parsed = utils.safeParseRelativeDateFilterJsonStringified(value) ?? null; } catch (e) { parsed = 'THROW'; }
    return { input: value, parsed };
  };
  const probes = [
    '{"direction":"PAST","amount":3,"unit":"DAY"}',
    '{"direction":"THIS","unit":"MONTH"}',
    '{"direction":"PAST","amount":"3","unit":"DAY"}',
    '{"direction":"PAST","amount":"03","unit":"DAY"}',
    '{"direction":"PAST","amount":2.5,"unit":"DAY"}',
    '{"direction":"PAST","amount":0,"unit":"DAY"}',
    '{"direction":"PAST","amount":-3,"unit":"DAY"}',
    '{"direction":"PAST","amount":true,"unit":"DAY"}',
    '{"direction":"PAST","amount":false,"unit":"DAY"}',
    '{"direction":"PAST","amount":[3],"unit":"DAY"}',
    '{"direction":"PAST","amount":[3,4],"unit":"DAY"}',
    '{"direction":"PAST","amount":[] ,"unit":"DAY"}',
    '{"direction":"PAST","amount":"","unit":"DAY"}',
    '{"direction":"PAST","amount":"undefined","unit":"DAY"}',
    '{"direction":"PAST","amount":null,"unit":"DAY"}',
    '{"direction":"THIS","amount":null,"unit":"DAY"}',
    '{"direction":"NEXT","amount":null,"unit":"DAY"}',
    '{"direction":"PAST","unit":"DAY"}',
    '{"direction":"THIS","unit":"WEEK"}',
    '{"direction":"MIDDLE","amount":1,"unit":"DAY"}',
    '{"direction":"PAST","amount":1,"unit":"DAYS"}',
    '{"direction":"PAST","amount":1,"unit":"second"}',
    '{"direction":"PAST","amount":1,"unit":"DAY","firstDayOfTheWeek":"SUNDAY"}',
    '{"direction":"PAST","amount":1,"unit":"DAY","firstDayOfTheWeek":"WEDNESDAY"}',
    '{"direction":"PAST","amount":1,"unit":"DAY","firstDayOfTheWeek":1}',
    '{"direction":"PAST","amount":1,"unit":"DAY","timezone":"Asia/Ho_Chi_Minh"}',
    '{"direction":"PAST","amount":1,"unit":"DAY","timezone":5}',
    '{"direction":"PAST","amount":1,"unit":"DAY","bogus":1}',
    '{"direction":"PAST","amount":1}',
    '{"unit":"DAY","amount":1}',
    'not json',
    '2026-01-01T00:00:00Z',
    'undefined',
    'null',
    '"PAST_3_DAY"',
    'PAST_3_DAY',
    '{}',
  ];

  // The end-to-end evaluator, with a fixed left instant and a real now (not reproducible), so the
  // boolean legs are only captured for the parse-failure inputs that ignore the clock.
  const evaluatorRows = [];
  const pe = require('/app/packages/twenty-server/dist/modules/workflow/workflow-executor/workflow-actions/filter/utils/parse-and-evaluate-relative-date-filter.util.js');
  for (const p of probes) {
    evaluatorRows.push({
      input: p,
      parsed: schemaProbe(p).parsed,
      answerFarPast: (() => { try { return pe.parseAndEvaluateRelativeDateFilter({ dateToCheck: new Date('2001-01-01T00:00:00Z'), relativeDateString: p }); } catch (e) { return 'THROW ' + e.message; } })(),
      answerDistantFuture: (() => { try { return pe.parseAndEvaluateRelativeDateFilter({ dateToCheck: new Date('2099-01-01T00:00:00Z'), relativeDateString: p }); } catch (e) { return 'THROW ' + e.message; } })(),
    });
  }

  console.log(JSON.stringify({
    capturedAt: new Date().toISOString(),
    side: 'reference',
    captureMethod: 'node -e inside twenty-ref importing twenty-shared/dist/utils/index.mjs (resolveRelativeDateTimeFilter, safeParseRelativeDateFilterJsonStringified) and the workflow-actions parse-and-evaluate-relative-date-filter util; read-only, the container was not written to',
    windowRows: rows,
    evaluatorRows,
  }, null, 2));
})();
