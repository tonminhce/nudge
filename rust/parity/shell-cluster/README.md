# Workspace-shell cluster captures (2026-12-03, feature/shell-cluster)

Two-sided evidence for the five shell rows: the 404 page, the app-header wordmark over the
record title, the 48 px band above `/workflows` and `/agents`, the `Filter` button over an empty
card, and the missing toast layer.

## Setup

```sh
# reference (read-only, no writes of any kind): :3001, host alias origin
# port: this worktree's trunk bundle served on :3023 against a private DB copy
python3 rust/parity/shell-cluster/start-port-server.py   # pid /tmp/nudge-shell-server.pid
trunk build --release --config crates/front-app/Trunk.toml   # from rust/, CARGO_TARGET_DIR=/tmp/nudge-target-shell-cluster
python3 rust/parity/frontend/mint-stub-tokens.py ref
STUB_PORT_CRED=/tmp/nudge-stub-port-creds.json STUB_PORT_ORIGIN=http://127.0.0.1:3023 \
  STUB_PORT_TOKEN=/tmp/nudge-shell-port-token.json python3 rust/parity/frontend/mint-stub-tokens.py port
cd rust/parity/frontend
# reference side
PARITY_MODE=reference PARITY_ROUTES_FILE=../shell-cluster/routes-ref-desktop.json \
  PARITY_OUT=../shell-cluster/after PARITY_THEME=dark PARITY_CDP_PORT=9373 node capture-stub-page.mjs
# port side
PARITY_MODE=nudge PARITY_ORIGIN=http://127.0.0.1:3023 PARITY_TOKEN=/tmp/nudge-shell-port-token.json \
  PARITY_ROUTES_FILE=../shell-cluster/routes-port-desktop.json \
  PARITY_OUT=../shell-cluster/after PARITY_THEME=dark PARITY_CDP_PORT=9372 node capture-stub-page.mjs
python3 ../shell-cluster/measure.py > ../shell-cluster/diff-cluster.txt
```

`before/` is the same routes measured on the pre-change bundle (`main` at `62f73541`, same routes, same settle);
`after/` is this branch's bundle, and `after/` also carries the reference side re-captured in the
same browser session so both sides come from one theme (dark), one viewport (1440x900), one settle.
`after/regression/` re-checks the two routes the band change could have broken
(`/settings/profile`, `/`).

## Measured rows

| row | reference (measured) | port before | port after |
| --- | --- | --- | --- |
| 1 `/not-found` bg image | `dark-background/404_bg.png` (597.5,266.7,245,220.4) | no image, plain `.not-found` grid | `dark-background/404_bg.png` (597.7,267,244.5,220) |
| 1 `/not-found` moving image | `dark-moving-image/404.png` (627.5,292,185,169.8) | absent | (627.5,292,185,169.8) |
| 2 `/objects/people` header-logo vs record-title | no `header-logo` node; band is `s11skfdf` (221,0,1219,48) | logo (232,11.5,84,24) over title (233,16,63.1,16) → 1009.6 px² overlap | logo (0,0,0,0) → 0 px² overlap |
| 2 brand row in the rail | `s1wp4mbq` (8,9.5,154,28) | `t-popover-trigger` (8,9.5,154,28) | unchanged (8,9.5,154,28) |
| 3 `/workflows` header title | (233,15.5,87.5,16) | (234,63.5,87.5,16) → +48 | (234,15.5,87.5,16) |
| 3 `/workflows` empty-state art | (233,361.5,160,100) band-free | (413.4) | (361.5) |
| 3 `/agents` header title | (233,15.5,64.7,16) | (234,63.5,64.7,16) → +48 | (234,15.5,64.7,16) |
| 4 `/objects/people` Filter/Sort/Options | (1279.1,59.5,30.8,16) (1329.9,59.5,25.5,16) (1375.4,59.5,47.6,16) | identical | identical |
| 5 toast layer | `_root_1q2cc_1` (1428,888,0,0) | no node | `t-toast-viewport` (1428,888,0,0) |
| guard `/objects/people` table head | reference probes table at y=88 | (221,88,1340,33) | (221,88,1340,33) |
| guard `/settings/profile` content column | (220,0,1220,900) | (220,0,1220,900) | (220,0,1220,900) |

Row 2 was decided from the band enumeration, not by hiding the wordmark: the reference has no
global header node on `/workflows`, `/agents`, `/objects/people` or `/objects/probes` (search the
`before/wordmark/reference-people-dom.json` structure for `app-header` → no match). Its content-column
band holds only the record tabs and title plus the options button, and its brand identity sits in the
rail row `(8,9.5,154,28)` — which the port already reproduces (`workspace-switcher`, same box). The
`.app-header` is therefore a port-only duplicate of that rail row, so it is hidden per route class
rather than repositioned.

## Open / not closed by these captures

- Record **show** pages (`/objects/people/<uuid>`) are still in the `is-record-band` question: the
  memo in `src/layout.rs` only matches `/objects/<singular>` with no further segment, so a show page
  keeps the app-header. No two-sided show-page capture in this directory proves either way.
- The reference `/agents` landing shows its own error card (`Something went wrong`, y=513.6) because
  the AI roots are entitlement-gated on that workspace, so the agents empty-state content is not
  two-sided capturable; only the band rows (title y=15.5, actions y=11.5) are compared.
- Row 4's ledger premise ("the reference has no `Filter` node in the empty/error branch") is
  refuted by the measurement above: both sides emit Filter/Sort/Options at the same boxes. The
  remaining divergence on those routes was the 48 px band, which the `is-bare-view` class removes.
- The toast **component** stays with the error-code-transport lane (`crates/front-ui/src/components/toast.rs`);
  this lane only mounts the viewport. That file's wasm clippy `redundant_locals` errors are listed in
  `REPORT-wasm-clippy-handoff.md` with the exact patch (plus the two other base-side wasm
  lints in `overlay_support.rs` and `front-core/src/file_upload.rs` that make the `-D warnings` leg red).
