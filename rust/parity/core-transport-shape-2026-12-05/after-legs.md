# After: core-plane writer battery, reference vs port

Instrument: `rust/tools/measure-content-type-dispatch.py` -- `--writer-battery` (48 legs, read-only), port `http://127.0.0.1:3093`, reference `http://127.0.0.1:3001`.

| total | before | after |
| --- | --- | --- |
| `legs` | 48 | 48 |
| `matching` | 23 | 38 |
| `diverging` | 25 | 10 |
| `agree_ct` | 29 | 41 |
| `agree_te` | 30 | 42 |
| `agree_cl` | 23 | 39 |
| `agree_etag` | 47 | 47 |
| `agree_data` | 42 | 42 |
| `agree_keys` | 42 | 42 |
| `agree_body` | 35 | 38 |
| framing-only divergent | 12 | 0 |
| payload/status divergent | 13 | 10 |

Census: the reference runs `{"data": {"people": {"totalCount": 3}}}` -> `{"data": {"people": {"totalCount": 3}}}` and the port `{"data": {"people": {"totalCount": 3}}}` -> `{"data": {"people": {"totalCount": 3}}}`. In this capture both census probes ran before the leg battery, so they do not bracket it: the `existing-root-empty-data-mutation` leg (`createPerson(data:{})`) is a real write and persisted one person per side per run. `final-writer-battery.json` re-runs the battery with that leg replaced by `existing-root-unwritable-payload` and the census bracketing the legs, with the same totals and `readOnly=true`.

| leg | ref writer | port writer (before -> after) | dims before | dims after |
| --- | --- | --- | --- | --- |
| `anonymous-subscription-introspection` | charset | charset -> charset | agree | agree |
| `bad-json-body` | charset | charset -> charset | body,cl,etag,status | body,cl,etag,status |
| `chart-data-missing-input` | charset | charset -> charset | agree | agree |
| `control-bare-unknown-selection` | charset | charset -> charset | agree | agree |
| `empty-json-body` | charset | charset -> charset | body,cl,status | body,cl,status |
| `existing-root-declared-variable` | bare | charset -> bare | body,cl,ct,te | agree |
| `existing-root-empty-data-mutation` | bare | charset -> bare | cl,ct,te | agree |
| `existing-root-record-not-found` | charset | charset -> charset | agree | agree |
| `existing-root-undeclared-variable` | bare | charset -> charset | body,cl,ct,data,keys,te | body,cl,ct,data,keys,te |
| `existing-root-unknown-argument` | bare | charset -> bare | body,cl,ct,te | body |
| `existing-root-unknown-selection` | bare | charset -> bare | cl,ct,te | agree |
| `existing-root-wrong-argument-type` | bare | charset -> bare | cl,ct,te | agree |
| `form-body-document` | charset | charset -> charset | agree | agree |
| `form-body-unknown-param` | charset | charset -> charset | agree | agree |
| `form-missing-argument` | bare | charset -> bare | cl,ct,te | agree |
| `form-people-success` | bare | charset -> bare | body,cl,ct,te | agree |
| `get-missing-argument` | charset | charset -> bare | body,cl,data,keys,status | body,cl,ct,data,keys,status,te |
| `get-people-success` | charset | charset -> bare | body,cl,data,keys | body,cl,ct,data,keys,te |
| `get-typename` | charset | charset -> charset | agree | agree |
| `get-unknown-field` | charset | charset -> charset | agree | agree |
| `get-with-document` | charset | charset -> charset | agree | agree |
| `graphql-media-missing-argument` | charset | charset -> bare | body,cl,data,keys | body,cl,ct,data,keys,te |
| `graphql-media-people` | charset | charset -> bare | body,cl,data,keys | body,cl,ct,data,keys,te |
| `graphql-media-typename` | charset | charset -> charset | agree | agree |
| `introspection-schema` | bare | charset -> bare | cl,ct,te | agree |
| `introspection-type` | bare | charset -> bare | cl,ct,te | agree |
| `literal-in-variable-position` | charset | charset -> charset | agree | agree |
| `malformed-bearer` | bare | bare -> bare | agree | agree |
| `missing-required-argument` | bare | charset -> bare | cl,ct,te | agree |
| `missing-token` | bare | bare -> bare | agree | agree |
| `multi-operation-no-name` | text/plain;charset=UTF-8 | charset -> charset | body,cl,ct,status | body,cl,ct,status |
| `null-in-non-null-variable` | charset | charset -> charset | agree | agree |
| `page-layout-create-bad-payload` | bare | charset -> bare | cl,ct,te | agree |
| `page-layout-destroy-bad-payload` | bare | charset -> bare | cl,ct,te | agree |
| `post-json-missing-argument` | bare | charset -> bare | cl,ct,te | agree |
| `post-json-typename` | charset | charset -> charset | agree | agree |
| `post-json-unknown-field` | charset | charset -> charset | agree | agree |
| `put-method` | bare | charset -> charset | body,cl,ct,data,keys,status,te | body,cl,ct,data,keys,status,te |
| `query-less-get` | charset | charset -> charset | agree | agree |
| `selection-under-scalar` | charset | charset -> charset | agree | agree |
| `success-data-only` | bare | charset -> bare | body,cl,ct,te | agree |
| `text-plain-body` | None | None -> None | agree | agree |
| `typename-alongside-root-field` | bare | charset -> bare | cl,ct,te | agree |
| `undeclared-variable` | charset | charset -> charset | agree | agree |
| `unknown-argument` | charset | charset -> charset | agree | agree |
| `unknown-field` | charset | charset -> charset | agree | agree |
| `unknown-field-under-connection-node` | bare | charset -> bare | cl,ct,te | agree |
| `wrong-argument-type` | charset | charset -> charset | agree | agree |

## Legs the split closed entirely (15)

- `existing-root-declared-variable`
- `existing-root-empty-data-mutation`
- `existing-root-unknown-selection`
- `existing-root-wrong-argument-type`
- `form-missing-argument`
- `form-people-success`
- `introspection-schema`
- `introspection-type`
- `missing-required-argument`
- `page-layout-create-bad-payload`
- `page-layout-destroy-bad-payload`
- `post-json-missing-argument`
- `success-data-only`
- `typename-alongside-root-field`
- `unknown-field-under-connection-node`

## Legs whose framing now diverges where it agreed before (4)

Each of these carries a payload divergence: the reference answers a refusal with no `data` root where the port serves the root, so the reference's framework writer is the correct answer for the reference's own payload. They are not counter-examples to the writer rule.

- `get-missing-argument`: reference 405 / no data / Can only perform a mutation operation from a POST request.; port 200 / data ['destroyPerson'] / Missing required argument: "id" (UUID)
- `get-people-success`: reference 200 / no data / Cannot query field "people" on type "Query".; port 200 / data ['people'] / no error
- `graphql-media-missing-argument`: reference 200 / no data / Cannot query field "destroyPerson" on type "Mutation".; port 200 / data ['destroyPerson'] / Missing required argument: "id" (UUID)
- `graphql-media-people`: reference 200 / no data / Cannot query field "people" on type "Query".; port 200 / data ['people'] / no error

## Divergences that are not framing (10)

Open rows. None of them is a writer choice.

- `bad-json-body` (body,cl,etag,status): reference 400 charset data=False no error / port 200 charset data=False POST body missing, invalid, or not JSON.
- `empty-json-body` (body,cl,status): reference 400 charset data=False POST body sent invalid JSON. / port 200 charset data=False Must provide query string.
- `existing-root-undeclared-variable` (body,cl,ct,data,keys,te): reference 200 bare data=True no error / port 200 charset data=False Variable "$undeclaredN" is not defined.
- `existing-root-unknown-argument` (body): reference 200 bare data=True Argument not allowed: bogusZzz / port 200 bare data=True no error
- `get-missing-argument` (body,cl,ct,data,keys,status,te): reference 405 charset data=False Can only perform a mutation operation from a POST request. / port 200 bare data=True Missing required argument: "id" (UUID)
- `get-people-success` (body,cl,ct,data,keys,te): reference 200 charset data=False Cannot query field "people" on type "Query". / port 200 bare data=True no error
- `graphql-media-missing-argument` (body,cl,ct,data,keys,te): reference 200 charset data=False Cannot query field "destroyPerson" on type "Mutation". / port 200 bare data=True Missing required argument: "id" (UUID)
- `graphql-media-people` (body,cl,ct,data,keys,te): reference 200 charset data=False Cannot query field "people" on type "Query". / port 200 bare data=True no error
- `multi-operation-no-name` (body,cl,ct,status): reference 500 text/plain;charset=UTF-8 data=False no error / port 200 charset data=False Must provide operation name if query contains multiple opera
- `put-method` (body,cl,ct,data,keys,status,te): reference 200 bare data=True no error / port 405 charset data=False GraphQL only supports GET and POST requests.
