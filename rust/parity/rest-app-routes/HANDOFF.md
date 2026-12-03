# Handoff — record-dispatcher validation order (needed to close 5 legs of #215)

`rust/crates/server/src/query/entry/rest.rs` is owned by another lane, so nothing here is applied.
Five authed legs in `../diff-extra-after.txt` / `../diff-main-after.txt` differ only because of the
order in which `dispatch_rest` (`rest.rs:365`) resolves the object name versus validating the path.

## Measured reference behaviour (Twenty 2.61.0, `http://127.0.0.1:3001`, authed)

| request | reference body (verbatim) |
|---|---|
| `GET /rest/nope/not-a-uuid` | `{"statusCode":400,"error":"BadRequestException","messages":["'not-a-uuid' is not a valid UUID"]}` |
| `GET /rest/nope/00000000-0000-0000-0000-000000000000` | `{"statusCode":400,"error":"BadRequestException","messages":["'00000000-0000-0000-0000-000000000000' is not a valid UUID"]}` |
| `PATCH /rest/nope/x/restore` | `{"statusCode":400,"error":"BadRequestException","messages":["'x' is not a valid UUID"]}` |
| `GET /rest/nope/1/2` | `{"statusCode":400,"error":"BadRequestException","messages":["Query path '/rest/nope/1/2' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies"]}` |
| `GET /rest/nope` | `{"statusCode":400,"error":"BadRequestException","messages":["object 'nope' not found. eg: companies"]}` |
| `GET /rest/nope/groupBy` | `{"statusCode":400,"error":"BadRequestException","messages":["object 'nope' not found. eg: companies"]}` |
| `GET /rest/nope/batch` | `{"statusCode":400,"error":"BadRequestException","messages":["'batch' is not a valid UUID"]}` |

Raw captures: `../dispatcher-order-probe.txt` and `action-literal-probe.txt`. The last two rows are the constraint: the id-UUID
guard must exempt only the action literals that the reference actually routes per method (`groupBy`
for `GET`), and `batch` is a `POST`-only action, so a `GET .../batch` must fall through to the id
guard instead of answering 405.

## The change, as patches against the current file

1. `rest.rs:448-453` — the shape guard runs *after* `rest_object(schema, object)?` at `rest.rs:440`.
   Move the whole `if path.len() > 3 || (path.len() == 3 && (*method != Method::PATCH || path[2] != "restore"))`
   block above `let object = path[0];` (`rest.rs:439`).

2. Immediately after the moved shape guard, validate the id segment before the object is resolved.
   The action literals that the reference routes by `path[1]` — and therefore must stay exempt from
   the UUID check — are measured in `action-literal-probe.txt`: `groupBy` for `GET`, `duplicates` for
   `GET` and `POST`, `merge` for `GET` and `PATCH`. `batch` is **not** one of them:

   ```rust
   let action_literal = match *method {
       Method::GET => matches!(path.get(1), Some(&"groupBy") | Some(&"duplicates") | Some(&"merge")),
       Method::POST => path.get(1) == Some(&"duplicates"),
       Method::PATCH => path.get(1) == Some(&"merge"),
       _ => false,
   };
   if path.len() >= 2 && !action_literal {
       parse_path_uuid(path[1])?;
   }
   ```

   `parse_path_uuid` already exists at `rest.rs:1106-1111` and already filters on
   `get_version_num() == 4`, which is why the reference rejects the nil UUID in row 2 of the table.
   For the 3-segment `PATCH /{object}/{id}/restore` form the guard sees `path[1]` (the id), which is
   the row-3 behaviour.

3. `rest.rs:376-383` — the reserved-word branch is keyed on the wrong segment. The port reads
   `reserved = path.get(1)` and treats `/{object}/batch` as the batch route, but the reference's
   batch path is `/rest/batch/{object}`: `POST /rest/batch/nope` and `GET /rest/batch/nope` both
   answer `object 'nope' not found. eg: companies` there, while the port answers
   `object 'batch' not found. eg: companies`. Conversely `POST /rest/nope/batch` answers
   `'batch' is not a valid UUID` on the reference (it is an id position) but
   `object 'nope' not found` on the port. The branch has to key on `path.first() == Some(&"batch")`,
   and the `*method != Method::POST` return of `RestError::method_not_allowed()` must go — the
   reference reaches the id guards instead.

4. Two further `path[1]` divergences are visible in `action-literal-probe.txt` and are part of the
   same route-matching order, not of #215: `POST /rest/nope/duplicates` answers
   `{"statusCode":400,"error":"TypeError","messages":["Cannot read properties of undefined (reading 'data')"]}`
   and `PATCH /rest/nope/merge` answers
   `{"statusCode":400,"error":"TypeError","messages":["Cannot read properties of undefined (reading 'conflictPriorityIndex')"]}`
   — the reference resolves those action routes before the object name and then reads the request
   body, so the port's `object 'nope' not found` for a valid-looking action path is downstream of the
   same fix.

## What must stay green

- `rest.rs:2130-2165` (`an_unknown_object_path_is_a_bad_request`,
  `ordinary_rest_errors_keep_their_existing_shape`) and the pins at
  `rest_metadata/mod.rs:1782`, `:1852`, `:1932`, `:1965` — all one-segment or already-UUID cases.
- The currently byte-identical legs `GET /rest/front-components`, `GET /rest/sdk-client` (single
  segment → `object 'x' not found`) and `GET /rest/nope/groupBy`.
- `/rest/companies/groupBy?...` group-by legs (see the `group_by` wording row in `LEDGER.md`).

## Which #215 legs this closes

`DELETE /rest/ai-front-components/drafts/{id}`,
`GET /rest/ai-front-components/drafts/{id}/preview-error`,
`GET /rest/ai-front-components/drafts` (main battery, labelled "no draft"),
`POST /rest/sdk-client/metadata`, `PUT /rest/front-components/{id}`.
