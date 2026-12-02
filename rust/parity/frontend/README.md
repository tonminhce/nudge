# Stub-page parity captures (`/workflows`, `/workflow/:id`, `/agents`, `/agent/:id`)

Evidence for the lane that replaced the `<StubPage>` mounts with real pages. Every claim in the
`FE stub routes` section of `rust/UI_PARITY.md` comes from a file in this directory: DOM tree,
computed styles, interactive nodes, wire requests and a PNG, per route, per theme, both sides.

## Layout

| path | contents |
| --- | --- |
| `workflows/`, `agents/` | one `<mode>-<route>-{dom,styles,interactive,requests}.json` + `.png` set per route. `-light` suffix = light theme, no suffix = dark. `mode` is `reference` or `nudge`. |
| `reference-graphql-documents.json` | every GraphQL document the reference actually sent while these routes were open, keyed by `operationName`, with its `plane`, the capture it came from and its `variables`. `core_index.rs` pins six of these with `include_str!`. |
| `diff-stub-output.txt` | the numeric two-sided delta tables (re-generated, do not hand-edit). |
| `chat/`, `onboarding/`, `redirects/` | pre-existing captures from the earlier reference sweeps, kept because the extractor reads them too. |

## Re-run

The reference at `http://127.0.0.1:3001` is **read-only** — these commands only GET and sign in.

```sh
# 0. one-time: a private database + fixture user for the port side
/opt/homebrew/bin/psql -h 127.0.0.1 -p 5444 -U postgres -c 'CREATE DATABASE nudge_stub_parity'
python3 ../../tools/seed-parity-fixture.py          # creates probe@local.test in workspace 225e7928-...
#    creds kept in /tmp/nudge-stub-port-creds.json, reference creds in /tmp/nudge-ref-creds.json

# 1. build and serve the bundle under test
cd ../../crates/front-app
CARGO_TARGET_DIR=/private/tmp/nudge-fe-stub-target CARGO_BUILD_JOBS=2 trunk build --release
python3 start-stub-parity-server.py                 # :3077, NUDGE_FRONTEND_DIST = this worktree's dist

# 2. mint an origin-bound token for each side (~30 min lifetime)
STUB_REF_CRED=/tmp/nudge-ref-creds.json   STUB_REF_TOKEN=/tmp/nudge-stub-ref-token.json \
STUB_PORT_CRED=/tmp/nudge-stub-port-creds.json STUB_PORT_TOKEN=/tmp/nudge-stub-port-token.json \
STUB_PORT_ORIGIN=http://127.0.0.1:3077 python3 mint-stub-tokens.py both

# 3. sweep both sides, both themes
ROUTES='[{"name":"workflows","path":"/workflows","group":"workflows"},
         {"name":"workflow","path":"/workflow/00000000-0000-4000-8000-000000000001","group":"workflows"},
         {"name":"agents","path":"/agents","group":"agents"},
         {"name":"agent","path":"/agent/00000000-0000-4000-8000-000000000001","group":"agents"}]'

# reference, dark (no name suffix) and light (-light suffix)
PARITY_MODE=reference PARITY_ORIGIN=http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 \
PARITY_TOKEN=/tmp/nudge-stub-ref-token.json PARITY_CREDS=/tmp/nudge-ref-creds.json \
PARITY_OUT=. PARITY_THEME=dark PARITY_SETTLE=6000 PARITY_ROUTES="$ROUTES" node capture-stub-page.mjs
PARITY_MODE=reference ... PARITY_THEME=light PARITY_ROUTES=''   # re-run with -light names on route.name

# port, same two themes
PARITY_MODE=nudge PARITY_ORIGIN=http://127.0.0.1:3077 PARITY_TOKEN=/tmp/nudge-stub-port-token.json \
PARITY_OUT=. PARITY_THEME=light PARITY_ROUTES="$ROUTES" node capture-stub-page.mjs

# 4. turn the wire traffic into the pinned document contract, then diff
python3 extract-reference-documents.py
node diff-stub-capture.mjs > diff-stub-output.txt

# 5. the executable half of the same evidence
cd ../..
CARGO_TARGET_DIR=/private/tmp/nudge-fe-stub-target cargo test -j 2 -p nudge-front-app --bins core_index
```

`capture-stub-page.mjs` knobs: `PARITY_MODE`, `PARITY_ORIGIN`, `PARITY_TOKEN`, `PARITY_CREDS`,
`PARITY_ROUTES` (JSON list of `{name,path,group?}`), `PARITY_OUT`, `PARITY_ROOT`, `PARITY_THEME`,
`PARITY_SETTLE`, `PARITY_WIDTH`/`PARITY_HEIGHT`, `PARITY_CDP_PORT`, `PARITY_LOGGED_OUT=1`.

## What the captures can and cannot prove

- The reference workspace holds **zero** `coreWorkflows` rows, so `/workflows` there is the empty
  branch (`Add your first Workflow` + CTA). The port cannot reach that branch because the
  `coreWorkflows` root is missing on both planes, so the port renders its error branch. The
  error-branch geometry is still two-sided: the reference's `/agents` card is a real error card
  (`findManyAgents` answers FORBIDDEN for the probe user) and is measured against the port's
  error card on `/workflows`.
- The reference `/agent/:id` for an unknown id redirects to `/not-found`; the port now does the
  same (`agents/nudge-agent-light-dom.json` url field). Proven by the redirect target, not by
  inventing an agent.
- A workflow with steps, a live agent and a chat thread cannot be captured on either side without
  writing to the read-only reference, so those states are open rows in `rust/UI_PARITY.md`, not
  parity claims.
