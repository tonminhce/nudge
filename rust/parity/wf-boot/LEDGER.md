# Ledger rows for #242 / #247 — staged, not applied

`rust/parity/RESUME-2026-12-03.md:140` puts ledger text in the lane directory and keeps
`rust/UI_PARITY.md` / `rust/FEATURE-PARITY.md` with the batch owner. The block below is what the batch
owner applies when the chain is not in flight.

### #242 / #247 — the workflow wake loops in a booted process

- Mount chain, code-true: `lib.rs:85` → `consumers.rs:73` (`consume = true`) →
  `workflow/dispatcher.rs:699` → the four `tokio::spawn`s at `:703-706`. The api process takes
  `consumers.rs:29` (`consume = false`) and only produces.
- Before `feature/wf-boot` nothing shipped ran the worker: `git grep -ln nudge-worker main` hit only
  `rust/crates/server/Cargo.toml` and parity prose — no launch site in `rust/infra/**`,
  `rust/tools/test-workspace.sh:163` or `.github/workflows/ci.yml:161`. OPEN as a deployment gap
  (#247).
- Fixed on `feature/wf-boot` (`78b9428a`): `rust/infra/Dockerfile:16` copies the worker binary and
  `rust/infra/docker-compose.prod.yml:41-62` runs it with `entrypoint: ["nudge-worker"]` (`:45`).
  `command:` would not work — docker appends it to the image `ENTRYPOINT`
  (`rust/infra/Dockerfile:21`), which is what `feature/wf-mount`'s
  `rust/parity/workflow-mount/HANDOFF.md` proposed untested.
- Pinned by four tests in the new `mod tests` of `rust/crates/server/src/consumers.rs`, flipped red by
  `rust/parity/wf-boot/flip-mount.sh` (FLIP1 mount boolean, FLIP2 spawn line, FLIP3 compose line).
- Already proven live by another lane, not re-run for the email leg:
  `rust/parity/backend/worker-topology-measured-proof-2026-12-03.json` captured
  `workflow trigger dispatcher installed` in a real `nudge-worker` log (email leg of the same install).
- CLOSED for the workflow leg by `feature/wf-boot`: a `nudge-server` + `nudge-worker` pair on main-tip
  binaries opened a run from a real `company.created`, suspended it on a 3-second `DELAY`, wrote
  `core."pendingWakeUp"` itself and drove the run to `COMPLETED`. Captured in
  `rust/parity/wf-boot/out/` (`legA_RC=0`, `legB_RC=0`, `wake_row_armed_by_the_engine=1`,
  `run_resumed_to_completion=1`); the mount and dispatch lines are quoted in
  `rust/parity/wf-boot/MOUNT-242.md` §6. Two fixture facts needed for that path: the port's root is
  `createCompany`/`CompanyCreateInput` (`query/entry/schema.rs:102`, `:297`), and a trigger whose
  application has no role opens nothing (`workflow/dispatcher.rs:390`,
  `workflow/condition_service.rs:548`).
- Still OPEN: any two-sided reference capture of a WAIT, impossible read-only — 0 `workflowRun` rows in
  all 63 reference schemas and 0 rows in `core."pendingWakeUp"`
  (`rust/parity/wf-boot/reference-workflow-run-census-2026-12-03.txt`).

### #240 — the 41-row REST cluster, mapped to declared upstream surface

- Evidence: `rust/parity/wf-boot/rest-surface-census-2026-12-03.json` (45 controllers parsed from the
  shipped engine dist, base paths resolved against the twenty-shared `ApiPath` enum, guards + filters +
  per-file `@license` markers) and `rust/parity/wf-boot/REST-CENSUS-240-225.md` (the mapping prose).
- The 41 REST rows in `rust/parity/backend/api-surface-diff-2026-12-03-batchM.json` are 37
  `route-extra` + 4 `route-missing`. The 37 `/auth/*` extras are already closed as class (a) by
  `rust/parity/backend/REST-AUTH-CENSUS.md`; this census confirms it structurally — upstream's `/auth`
  is exactly 17 redirect/callback routes, none of them the port's 37.
- The 4 `route-missing` rows: `/rest/open-api/core` + `/rest/open-api/metadata` are declared
  (`OpenApiController`, baseless, 2 GETs) with live captures already on main
  (`rest-routes/ref_rest_open-api_{core,metadata}_{authed,unauth}.txt` — authed 200 / unauth 403), so
  both rows are a real port gap with reference evidence on disk; `/rest/ai/generate-text` is declared
  (`POST`, JwtAuthGuard + AccessPolicyGuard) but entitlement-gated upstream — status-equivalent 400s,
  success-path uncapturable read-only (ceiling); `/file` is a bare-path artifact — the baseless
  `FileController` declares only subpath routes, so the reference's 404 there is cannot-route.
  Cross-reference: the `feature/rest-routes` lane 2 (`1390cf46`) probes the same rows live — the port
  already answers the open-api alias authed-200 with a Nest-scale document (5,038 B vs 894,909 B, the
  gap is the document not the route) and proved `/file` a phantom base path both sides 404 byte-identical
  (differ fix #253); if that branch lands first, read the open-api rows as document-residual only.

### #225 — `/app/billing` declared surface, capture legs stay ceiling

- Declared half closed by the same census: `app-billing.controller.js` (Enterprise-licensed) declares
  `GET /app/billing/credits` and `POST /app/billing/charge`, guarded `JwtAuthGuard` +
  `AccessPolicyGuard` (application-principal-only config quoted in the lane's probe notes).
- Capture half unchanged: 0 billing tables in any reference schema, `core."apiKey"` rows carry no
  token-hash or applicationId column, `applicationAuthorization` 0 rows — an APPLICATION_ACCESS token
  is unmintable read-only, so the five guarded legs stay labelled CEILING, not closed.
