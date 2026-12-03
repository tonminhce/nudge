# H2 — the page-layout not-found envelope (metadata plane + its REST facade)

Row: `getPageLayout` / `getPageLayoutTab` (and the widget/list siblings in the same file) answer
the wrong not-found contract. Closed 2026-12-03 with two-sided HTTP captures on both planes.

## Setup

| side | base | how |
| --- | --- | --- |
| reference | `http://127.0.0.1:3001` + `Host: ws-…localhost:3001` | read-only, token from `rust/tools/mint-reference-token.py` |
| port | `http://127.0.0.1:3051` | second `nudge-server` built from this worktree (`NODE_PORT=3051`, `NUDGE_FRONTEND_DIST`) |

Probes: `probe-h2-layout-tab-envelope.py` (GraphQL, 17 cases) and the REST route comparison in
`rest-two-sided.txt`. Both record the **raw `data` value**, which the parked `md-error` lane's
probe collapsed to `bool(body["data"])` and therefore lost.

## Sub-question (a): who decides that `getPageLayout` keeps `data` and `getPageLayoutTab` does not

Measured on the reference, `data={"getPageLayout": null}` vs `data=null`, and — with an alias —
`data={"a": null}`. So the key is the **response key** (alias wins), and the value is an explicit
null. That is graphql-js null propagation, not a writer detail:

* `page-layout/resolvers/page-layout.resolver.ts:102` — `@Query(() => PageLayoutDTO, { nullable: true })`
* `page-layout-tab/resolvers/page-layout-tab.resolver.ts:81` — `@Query(() => PageLayoutTabDTO)`
* `page-layout-widget/resolvers/page-layout-widget.resolver.ts:125` — `@Query(() => PageLayoutWidgetDTO)`

A non-null root field that errors nullifies the whole selection set (see `tab-beside-good`: the
sibling `getPageLayouts` data disappears too); a nullable root is resolved to `null` and its
siblings survive (`layout-beside-good`).

On the port the deciding code is the writer, not the resolver: `metadata/api/handlers.rs:283`
turned every error into `ResponsePayload::errors(…)`, and `ResponsePayload::errors`
(`handlers.rs:96`) forces `data: None`. The nullability information already existed in
`selection.rs:4576` `ROOT_TYPE_TEXTS` and agrees with the upstream decorators
(`("getPageLayout","PageLayout")` nullable vs `("getPageLayoutTab","PageLayoutTab!")`,
`("getPageLayoutWidget","PageLayoutWidget!")`), so the fix is to let the writer consult it.
`root_declares_nullable_data` (`selection.rs:12541`) is that lookup; 33 of the 361 listed roots are
nullable (`nullable-roots.txt`) and `getPageLayout` is the only page-layout one.

## Sub-question (b): the UUID gate contradicts the port's own argument contract

`ARG_SPECS` (`selection.rs:5229-5235`) declares `("id","String!",true,"")` for all three read roots,
and the reference's own validation error says so — measured `layout-missing-arg`:
`Field "getPageLayout" argument "id" of type "String!" is required, but it was not provided.`
Both sides already agree on that row. A `Uuid::parse_str` gate before the lookup therefore invented
a `BAD_USER_INPUT`/`id must be a valid UUID` answer that the contract does not allow. The reference
treats the id as an opaque string: `Page layout with ID "not-a-uuid" not found`.

Same conclusion on the REST plane, from the port's own facade (see below): a non-UUID id yields
`404 PAGE_LAYOUT_NOT_FOUND` with the echoed id, not a `400`.

## Measured contract (reference)

| case | http | code | extension keys | userFriendlyMessage | data |
| --- | --- | --- | --- | --- | --- |
| `getPageLayout(id:"not-a-uuid")` | 200 | `NOT_FOUND` | `code,userFriendlyMessage` | `An error occurred.` | `{"getPageLayout":null}` |
| `getPageLayout(id:"abc")` | 200 | `NOT_FOUND` | `code,userFriendlyMessage` | `An error occurred.` | `{"getPageLayout":null}` |
| `getPageLayout(id:<absent uuid>)` | 200 | `NOT_FOUND` | `code,userFriendlyMessage` | `An error occurred.` | `{"getPageLayout":null}` |
| `a: getPageLayout(id:"not-a-uuid")` | 200 | `NOT_FOUND` | `code,userFriendlyMessage` | `An error occurred.` | `{"a":null}` |
| `getPageLayoutTab(id:"not-a-uuid")` | 200 | `NOT_FOUND` | `code,userFriendlyMessage` | `An error occurred.` | `null` |
| `getPageLayoutWidget(id:"not-a-uuid")` | 200 | `NOT_FOUND` | `code,userFriendlyMessage` | `An error occurred.` | `null` |
| `getPageLayoutTabs(pageLayoutId:"not-a-uuid")` | 200 | – | – | – | `{"getPageLayoutTabs":[]}` |
| `getPageLayoutWidgets(pageLayoutTabId:<absent uuid>)` | 200 | – | – | – | `{"getPageLayoutWidgets":[]}` |

No `subCode` anywhere on the GraphQL plane. Message literals from
`page-layout/exceptions/page-layout.exception.ts:53` and
`page-layout-tab/exceptions/page-layout-tab.exception.ts:53`; the envelope comes from
`page-layout/utils/page-layout-graphql-api-exception-handler.util.ts:29` mapping `*_NOT_FOUND` to
`NotFoundError`.

## The REST coupling (why the subCode could not simply be deleted)

`rest_metadata/mod.rs:732` `dispatch_node` calls the **same** `metadata::api::handlers::dispatch`,
and `graphql_failure` (`rest_metadata/mod.rs:911-915`) reads `extensions["subCode"]` and uses it as
the REST body's `code`. `rest_metadata/entities.rs:608`/`633`/`635`/`663` also match
`list_parent_errors` on that value. Deleting the subCode from the error would silently turn
`GET /rest/metadata/pageLayoutTabs?pageLayoutId=…` from `200 []` into a `404`.

The reference proves both halves, measured read-only:

```
ref   /rest/metadata/pageLayouts/not-a-uuid                      404 {"statusCode":404,"error":"Error","messages":["Page layout with ID \"not-a-uuid\" not found"],"code":"PAGE_LAYOUT_NOT_FOUND"}
port  /rest/metadata/pageLayouts/not-a-uuid                      400 {"statusCode":400,"error":"BadRequestException","messages":["id must be a valid UUID"]}
```

So the subCode is kept on the `GraphQlError` and hidden only from the serialized GraphQL payload:
`GraphQlError::with_rest_sub_code` (`errors.rs:72`) plus the `sub_code_for_rest_only` flag honoured
in `to_json` (`errors.rs:178`). `rest_metadata/**` is untouched.

## Port BEFORE → AFTER

BEFORE (`before-two-sided.txt`, `cases=17 matched=4`): every malformed id answered
`BAD_USER_INPUT id must be a valid UUID` with keys `code` only; every absent id answered
`NOT_FOUND` with a flat message, `subCode`, and the exception's own friendly text
(`Page layout not found.`); `data` was always `null`; the list roots errored instead of answering
`[]`.

AFTER: `after-two-sided.txt` / `rest-after.txt` — see `LEDGER-ROWS.md` row H2 for the counts.

## Source map for the messages this lane did NOT capture

The metadata resolvers route the mutations through the flat-entity utils, whose literals differ
from the read path:

| site (upstream) | message |
| --- | --- |
| `flat-page-layout/utils/from-destroy-page-layout-input-to-flat-page-layout-or-throw.util.ts:38` | `Page layout to destroy not found` |
| `flat-page-layout/utils/from-update-page-layout-input-to-flat-page-layout-to-update-or-throw.util.ts:45` | `Page layout to update not found` |
| `flat-page-layout-tab/utils/from-destroy-page-layout-tab-input-to-flat-page-layout-tab-or-throw.util.ts:40` | `Page layout tab to destroy not found` |
| `flat-page-layout-tab/utils/from-update-page-layout-tab-input-to-flat-page-layout-tab-to-update-or-throw.util.ts:48` | `Page layout tab to update not found` |
| `flat-page-layout-widget/utils/from-destroy-page-layout-widget-input-to-flat-page-layout-widget-or-throw.util.ts:36` | `Page layout widget to destroy not found` |
| `page-layout-tab/exceptions/page-layout-tab.exception.ts:59` (key `PAGE_LAYOUT_NOT_FOUND`) | `Page layout not found` (no id) |
| `page-layout-widget/exceptions/page-layout-widget.exception.ts:63` (key `PAGE_LAYOUT_TAB_NOT_FOUND`) | `Page layout tab not found` (no id) |
| `page-layout/services/page-layout.service.ts:179` / `page-layout-widget/services/page-layout-widget.service.ts:555` | echo `… with ID "<id>" not found` |

The **envelope** (no GraphQL-visible subCode, `userFriendlyMessage: "An error occurred."`) is the
same handler for every one of those throw sites, so it was applied file-wide. The **messages** for
the write roots are source-referenced, not captured: a destroy/update probe would be a mutation
against a strictly read-only reference. That row stays OPEN in `LEDGER-ROWS.md`.
