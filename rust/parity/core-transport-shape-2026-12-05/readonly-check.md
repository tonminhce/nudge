# Core-plane writer split — measurement note (lane `83964a70…`, 2026-12-04)

## The battery writes rows, and the instrument said it did not

`--writer-battery` had two defects that only showed up when the capture was repeated:

1. The `people totalCount` census probes both ran **before** the leg list, so the artifact printed
   `readOnly: true` without ever looking at the database after the mutations.
2. `existing-root-empty-data-mutation` (`mutation{ createPerson(data:{}){ id } }`) looked like a
   payload that is invalid by construction. It is not: both the reference and the port answer
   `{"data":{"createPerson":{"id":"<uuid>"}}}` with HTTP 200, so every run persisted one person row
   into the reference parity workspace and one into `nudge_ui_parity`.

Row arithmetic observed across the session (reference): 2 rows at the `before` capture, 3 at the
`after` capture, 4 when listed directly — three rows all carrying `createdAt` on 2026-12-04 and all
fields null, matching the three battery runs. The port showed the same three-row growth plus the one
seeded row `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed` (`createdAt` 2026-11-28), which is the fixture.

## What was done about it

- The leg is now `existing-root-unwritable-payload`
  (`mutation{ createPerson(data:{ bogusZzz: "x" }){ id } }`). Both sides answer
  `{"data":{"createPerson":null},"errors":[{… "code":"BAD_USER_INPUT","subCode":"INVALID_ARGS_DATA"}]}`
  bare with chunked transfer — the same writer class the old leg demonstrated — and the row census
  stays at 1 before and after.
- The census now brackets the battery (`before` runs first, `after` runs after the last leg) and
  `readOnly` in the artifact is computed from it, not hardcoded.
- The rows this session created were removed with the planes' own `destroyPerson`, one side at a
  time, and re-censused. See `row-cleanup.txt` for the three ids per side and the post-cleanup
  `totalCount` of 1 on each. `destroyPerson` is a hard delete on the reference, so there is no
  `deletedAt` residue to filter on afterwards.
- `final-writer-battery.{json,txt}` is the post-cleanup re-run of the fixed instrument: **48 legs,
  38 matching, 10 diverging, agree_ct=41 agree_te=42 agree_cl=39 agree_etag=47 agree_data=42
  agree_keys=42 agree_body=38**, `read_only=True`, census 1 → 1 on both sides. The totals are
  identical to `after-writer-battery.json`, so the writer verdict does not depend on the row counts.

## Note for whoever re-runs this

The instrument is read-only again, but the core plane has no transactional probe mode: any future leg
whose payload the reference *accepts* writes rows. Probe with a field the input type does not have.
