# BEFORE: core-plane writer battery, reference vs port

Instrument: `rust/tools/measure-content-type-dispatch.py` -- `--writer-battery` (48 legs, one POST/GET per row, read-only).

Reference `http://127.0.0.1:3001` (workspace vhost taken from `/tmp/nudge-ref-token.json`), port `http://127.0.0.1:3093`.

Totals: legs=48 matching=23 diverging=25; per-dimension agreement ct=29 te=30 cl=23 etag=47 data=42 keys=42 body=35.

Row census: reference `totalCount` 2, port 1 at the time these probes ran (the two workspaces hold different rows, which is why the `body` column disagrees more often than the contract does). This is NOT a read-only proof - the instrument took both census probes before the legs, and the `existing-root-empty-data-mutation` leg (`createPerson(data:{})`) persists one person per side per run. See `readonly-check.md`; the instrument now uses `existing-root-unwritable-payload` and brackets the battery with the census.

| leg | ref st / ct / TE / CL | port st / ct / TE / CL | ref data | port data | dims |
| --- | --- | --- | --- | --- | --- |
| `anonymous-subscription-introspection` | 200 / charset / - / 122 | 200 / charset / - / 122 | - | - | agree |
| `bad-json-body` | 400 / charset / - / 135 | 200 / charset / - / 117 | - | - | body,cl,etag,status |
| `chart-data-missing-input` | 200 / charset / - / 167 | 200 / charset / - / 167 | - | - | agree |
| `control-bare-unknown-selection` | 200 / charset / - / 163 | 200 / charset / - / 163 | - | - | agree |
| `empty-json-body` | 400 / charset / - / 195 | 200 / charset / - / 89 | - | - | body,cl,status |
| `existing-root-declared-variable` | 200 / bare / chunked / - | 200 / charset / - / 36 | people | people | body,cl,ct,te |
| `existing-root-empty-data-mutation` | 200 / bare / chunked / - | 200 / charset / - / 71 | createPerson | createPerson | cl,ct,te |
| `existing-root-record-not-found` | 200 / charset / - / 174 | 200 / charset / - / 174 | - | - | agree |
| `existing-root-undeclared-variable` | 200 / bare / chunked / - | 200 / charset / - / 177 | people | - | body,cl,ct,data,keys,te |
| `existing-root-unknown-argument` | 200 / bare / chunked / - | 200 / charset / - / 36 | people | people | body,cl,ct,te |
| `existing-root-unknown-selection` | 200 / bare / chunked / - | 200 / charset / - / 37 | people | people | cl,ct,te |
| `existing-root-wrong-argument-type` | 200 / bare / chunked / - | 200 / charset / - / 208 | people | people | cl,ct,te |
| `form-body-document` | 200 / charset / - / 31 | 200 / charset / - / 31 | __typename | __typename | agree |
| `form-body-unknown-param` | 400 / charset / - / 112 | 400 / charset / - / 112 | - | - | agree |
| `form-missing-argument` | 200 / bare / chunked / - | 200 / charset / - / 211 | destroyPerson | destroyPerson | cl,ct,te |
| `form-people-success` | 200 / bare / chunked / - | 200 / charset / - / 36 | people | people | body,cl,ct,te |
| `get-missing-argument` | 405 / charset / - / 121 | 200 / charset / - / 211 | - | destroyPerson | body,cl,data,keys,status |
| `get-people-success` | 200 / charset / - / 161 | 200 / charset / - / 36 | - | people | body,cl,data,keys |
| `get-typename` | 200 / charset / - / 31 | 200 / charset / - / 31 | __typename | __typename | agree |
| `get-unknown-field` | 200 / charset / - / 167 | 200 / charset / - / 167 | - | - | agree |
| `get-with-document` | 200 / charset / - / 31 | 200 / charset / - / 31 | __typename | __typename | agree |
| `graphql-media-missing-argument` | 200 / charset / - / 172 | 200 / charset / - / 211 | - | destroyPerson | body,cl,data,keys |
| `graphql-media-people` | 200 / charset / - / 161 | 200 / charset / - / 36 | - | people | body,cl,data,keys |
| `graphql-media-typename` | 200 / charset / - / 31 | 200 / charset / - / 31 | __typename | __typename | agree |
| `introspection-schema` | 200 / bare / chunked / - | 200 / charset / - / 52 | __schema | __schema | cl,ct,te |
| `introspection-type` | 200 / bare / chunked / - | 200 / charset / - / 37 | __type | __type | cl,ct,te |
| `literal-in-variable-position` | 200 / charset / - / 301 | 200 / charset / - / 301 | - | - | agree |
| `malformed-bearer` | 200 / bare / chunked / - | 200 / bare / chunked / - | - | - | agree |
| `missing-required-argument` | 200 / bare / chunked / - | 200 / charset / - / 211 | destroyPerson | destroyPerson | cl,ct,te |
| `missing-token` | 200 / bare / chunked / - | 200 / bare / chunked / - | - | - | agree |
| `multi-operation-no-name` | 500 / text/plain;charset=UTF-8 / - / 1079 | 200 / charset / - / 143 | - | - | body,cl,ct,status |
| `null-in-non-null-variable` | 200 / charset / - / 170 | 200 / charset / - / 170 | - | - | agree |
| `page-layout-create-bad-payload` | 200 / bare / chunked / - | 200 / charset / - / 214 | createPerson | createPerson | cl,ct,te |
| `page-layout-destroy-bad-payload` | 200 / bare / chunked / - | 200 / charset / - / 211 | destroyPerson | destroyPerson | cl,ct,te |
| `post-json-missing-argument` | 200 / bare / chunked / - | 200 / charset / - / 211 | destroyPerson | destroyPerson | cl,ct,te |
| `post-json-typename` | 200 / charset / - / 31 | 200 / charset / - / 31 | __typename | __typename | agree |
| `post-json-unknown-field` | 200 / charset / - / 167 | 200 / charset / - / 167 | - | - | agree |
| `put-method` | 200 / bare / chunked / - | 405 / charset / - / 107 | people | - | body,cl,ct,data,keys,status,te |
| `query-less-get` | 200 / charset / - / 89 | 200 / charset / - / 89 | - | - | agree |
| `selection-under-scalar` | 200 / charset / - / 169 | 200 / charset / - / 169 | - | - | agree |
| `success-data-only` | 200 / bare / chunked / - | 200 / charset / - / 36 | people | people | body,cl,ct,te |
| `text-plain-body` | 415 / None / chunked / - | 415 / None / chunked / - | - | - | agree |
| `typename-alongside-root-field` | 200 / bare / chunked / - | 200 / charset / - / 155 | - | - | cl,ct,te |
| `undeclared-variable` | 200 / charset / - / 334 | 200 / charset / - / 334 | - | - | agree |
| `unknown-argument` | 200 / charset / - / 169 | 200 / charset / - / 169 | - | - | agree |
| `unknown-field` | 200 / charset / - / 167 | 200 / charset / - / 167 | - | - | agree |
| `unknown-field-under-connection-node` | 200 / bare / chunked / - | 200 / charset / - / 102 | people | people | cl,ct,te |
| `wrong-argument-type` | 200 / charset / - / 169 | 200 / charset / - / 169 | - | - | agree |

## Framing-only divergences (12)

Every one of these is the writer choice alone: same status, same payload shape, same error codes. These are the rows the ledger scores as `error-contentType` plus the legs the ledger battery does not post.

- `existing-root-empty-data-mutation`
- `existing-root-unknown-selection`
- `existing-root-wrong-argument-type`
- `form-missing-argument`
- `introspection-schema`
- `introspection-type`
- `missing-required-argument`
- `page-layout-create-bad-payload`
- `page-layout-destroy-bad-payload`
- `post-json-missing-argument`
- `typename-alongside-root-field`
- `unknown-field-under-connection-node`

## Divergences that are not framing (13)

Recorded as open rows; none of them is closed by the writer split.

- `bad-json-body` (body,cl,etag,status): reference 400 ct=application/json; charset=utf-8 keys=None no error / port 200 ct=application/json; charset=utf-8 keys=None POST body missing, invalid, or not JSON.
- `empty-json-body` (body,cl,status): reference 400 ct=application/json; charset=utf-8 keys=None POST body sent invalid JSON. / port 200 ct=application/json; charset=utf-8 keys=None Must provide query string.
- `existing-root-declared-variable` (body,cl,ct,te): reference 200 ct=application/json keys=['people'] no error / port 200 ct=application/json; charset=utf-8 keys=['people'] no error
- `existing-root-undeclared-variable` (body,cl,ct,data,keys,te): reference 200 ct=application/json keys=['people'] no error / port 200 ct=application/json; charset=utf-8 keys=None Variable "$undeclaredN" is not defined.
- `existing-root-unknown-argument` (body,cl,ct,te): reference 200 ct=application/json keys=['people'] Argument not allowed: bogusZzz / port 200 ct=application/json; charset=utf-8 keys=['people'] no error
- `form-people-success` (body,cl,ct,te): reference 200 ct=application/json keys=['people'] no error / port 200 ct=application/json; charset=utf-8 keys=['people'] no error
- `get-missing-argument` (body,cl,data,keys,status): reference 405 ct=application/json; charset=utf-8 keys=None Can only perform a mutation operation from a POST request. / port 200 ct=application/json; charset=utf-8 keys=['destroyPerson'] Missing required argument: "id" (UUID)
- `get-people-success` (body,cl,data,keys): reference 200 ct=application/json; charset=utf-8 keys=None Cannot query field "people" on type "Query". / port 200 ct=application/json; charset=utf-8 keys=['people'] no error
- `graphql-media-missing-argument` (body,cl,data,keys): reference 200 ct=application/json; charset=utf-8 keys=None Cannot query field "destroyPerson" on type "Mutation". / port 200 ct=application/json; charset=utf-8 keys=['destroyPerson'] Missing required argument: "id" (UUID)
- `graphql-media-people` (body,cl,data,keys): reference 200 ct=application/json; charset=utf-8 keys=None Cannot query field "people" on type "Query". / port 200 ct=application/json; charset=utf-8 keys=['people'] no error
- `multi-operation-no-name` (body,cl,ct,status): reference 500 ct=text/plain;charset=UTF-8 keys=None no error / port 200 ct=application/json; charset=utf-8 keys=None Must provide operation name if query contains multiple opera
- `put-method` (body,cl,ct,data,keys,status,te): reference 200 ct=application/json keys=['people'] no error / port 405 ct=application/json; charset=utf-8 keys=None GraphQL only supports GET and POST requests.
- `success-data-only` (body,cl,ct,te): reference 200 ct=application/json keys=['people'] no error / port 200 ct=application/json; charset=utf-8 keys=['people'] no error
