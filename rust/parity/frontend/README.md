# Stub-page parity captures (`/workflows`, `/workflow/:id`, `/agents`, `/agent/:id`, onboarding, utility routes)

Evidence for the lane that replaced the `<StubPage>` mounts with real pages. Every claim in the
`FE stub routes` section of `rust/UI_PARITY.md` comes from a file in this directory: DOM tree,
computed styles, interactive nodes, wire requests and a PNG, per route, per theme, both sides.

## Layout

| path | contents |
| --- | --- |
| `workflows/`, `agents/` | one `<mode>-<route>-{dom,styles,interactive,requests}.json` + `.png` set per route. `-light` suffix = light theme, no suffix = dark. `mode` is `reference` or `nudge`. |
| `reference-graphql-documents.json` | every GraphQL document the reference actually sent while these routes were open, keyed by `operationName`, with its `plane`, the capture it came from and its `variables`. `core_index.rs` pins six of these with `include_str!`. |
| `diff-stub-output.txt` | the numeric two-sided delta tables for clusters 1–2 (re-generated, do not hand-edit). |
| `onboarding/diff-onboarding-{dark,light}.txt` | the same tables for the onboarding routes, 5 pairs per theme. |
| `chat/`, `redirects/` | pre-existing captures from the earlier reference sweeps, kept because the extractor reads them too. |
| `utility/` | the twelve utility routes both sides, plus the `StubPage` state kept as `nudge-before-*`. `utility/{reference,nudge}-routes.json` hold where each route actually landed (url / node count / title), written by `summarize-route-landings.py`. |
| `<mode>-summary.json` | one sweep's route table (nodes / interactive / requests / title). The capture script overwrites it in `PARITY_OUT` on every run, so the copies here are the ones worth keeping. |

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

## The onboarding cluster (`onboarding/`)

Same harness, three extra knobs: the routes carry query strings, the pending frame needs a short
settle, and one branch needs a real token row. The invalid values below are invalid **by construction**
— nothing in these commands writes to `twenty_ref`.

```sh
# 1. the five states, both sides, both themes
ROUTES_REF='[{"name":"verify-email","path":"/verify-email"},
            {"name":"verify-email-token","path":"/verify-email?email=probe%40local.test&emailVerificationToken=00000000-0000-4000-8000-000000000009"},
            {"name":"reset-uuid","path":"/reset-password/00000000000000000000000000000000"},
            {"name":"invite-hash","path":"/invite/00000000-0000-4000-8000-000000000000"},
            {"name":"invite-valid","path":"/invite/2cd863e7-a152-442a-b94d-aec2930bc819"}]'
ROUTES_PORT="${ROUTES_REF//2cd863e7-a152-442a-b94d-aec2930bc819/a9bc3907-146c-49a8-9815-0d394308934c}"

PARITY_MODE=reference PARITY_ORIGIN=http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 \
PARITY_TOKEN=/tmp/nudge-stub-ref-token.json PARITY_CREDS=/tmp/nudge-ref-creds.json \
PARITY_OUT=onboarding PARITY_THEME=dark PARITY_SETTLE=6000 \
PARITY_ROUTES="$ROUTES_REF" node capture-stub-page.mjs
#    repeat with PARITY_THEME=light: the harness appends `-light` to every filename itself
#    port side: PARITY_MODE=nudge PARITY_ORIGIN=http://127.0.0.1:3077 PARITY_TOKEN=/tmp/nudge-stub-port-token.json

# 2. the pending frame: catch it before the REST answer lands (port shows 9 nodes, reference races to 3)
PARITY_MODE=nudge PARITY_ORIGIN=http://127.0.0.1:3077 PARITY_TOKEN=/tmp/nudge-stub-port-token.json \
PARITY_OUT=onboarding PARITY_THEME=dark PARITY_SETTLE=250 \
PARITY_ROUTES='[{"name":"verify-email-pending","path":"/verify-email?email=probe%40local.test&emailVerificationToken=00000000-0000-4000-8000-000000000009"}]' \
node capture-stub-page.mjs

# 3. the accepted reset branch, through the port's own server (never through the reference)
plain=$(openssl rand -hex 32); echo "$plain" > /tmp/onb-reset-plain.txt
hashed=$(python3 -c "import hashlib;print(hashlib.sha256(open('/tmp/onb-reset-plain.txt').read().strip().encode()).hexdigest())")
/opt/homebrew/bin/psql "postgres://postgres:postgres@127.0.0.1:5444/nudge_stub_parity" -c \
 "insert into core.\"appToken\" (\"userId\",\"workspaceId\",type,value,\"expiresAt\") values \
  ('e0b86d82-abdf-41cb-81b5-e09f2cb30ed6','225e7928-607e-438c-b6c2-950a7b675206', \
   'PASSWORD_RESET_TOKEN','$hashed', now() + interval '30 minutes')"
PARITY_MODE=nudge PARITY_ORIGIN=http://127.0.0.1:3077 PARITY_TOKEN=/tmp/nudge-stub-port-token.json \
PARITY_OUT=onboarding PARITY_THEME=dark PARITY_SETTLE=4000 \
PARITY_ROUTES="[{\"name\":\"reset-form\",\"path\":\"/reset-password/$plain\"}]" node capture-stub-page.mjs

# 4. the delta tables (5 pairs per theme)
DARK='[["onboarding/reference-verify-email-token","onboarding/nudge-verify-email-token"],
       ["onboarding/reference-verify-email","onboarding/nudge-verify-email"],
       ["onboarding/reference-reset-uuid","onboarding/nudge-reset-uuid"],
       ["onboarding/reference-invite-hash","onboarding/nudge-invite-hash"],
       ["onboarding/reference-invite-valid","onboarding/nudge-invite-valid"]]'
LIGHT='[["onboarding/reference-verify-email-token-light","onboarding/nudge-verify-email-token-light"],
        ["onboarding/reference-verify-email-light","onboarding/nudge-verify-email-light"],
        ["onboarding/reference-reset-uuid-light","onboarding/nudge-reset-uuid-light"],
        ["onboarding/reference-invite-hash-light","onboarding/nudge-invite-hash-light"],
        ["onboarding/reference-invite-valid-light","onboarding/nudge-invite-valid-light"]]'
DIFF_PROBES=onboarding DIFF_PAIRS="$DARK"  node diff-stub-capture.mjs > onboarding/diff-onboarding-dark.txt
DIFF_PROBES=onboarding DIFF_PAIRS="$LIGHT" node diff-stub-capture.mjs > onboarding/diff-onboarding-light.txt
```

`DIFF_PROBES=onboarding` selects the onboarding probe set in `diff-stub-capture.mjs`
(`ONBOARDING_PROBES`): headline, subtitle, email chip, the circular icon and its frame, both buttons, the
button content and label spans, the toast message and icon, the brand link, the welcome/invite heading,
the avatar tile and the legal links. Probes use `up: N` to anchor on an ancestor, which is how the
styled-components hashes on the reference side are matched to this lane's `onboarding-*` classes.

The `*-before-*` frames (`nudge-verify-email-before`, `nudge-reset-uuid-before`,
`nudge-invite-hash-before`) are the `StubPage` state on the same URLs — kept so the before/after pair is
measurable rather than asserted.

## The utility cluster (`utility/`)

These routes are gates, not pages: the sweep records where each one lands. `PARITY_OUT` is resolved
against this directory (the script's own location), so `PARITY_OUT=utility` writes into `utility/`.

```sh
# 1. the eleven desktop cases, both sides, dark theme
REF=http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001
PARITY_MODE=reference PARITY_ORIGIN=$REF PARITY_TOKEN=/tmp/nudge-stub-ref-token.json \
PARITY_CREDS=/tmp/nudge-ref-creds.json PARITY_OUT=utility PARITY_THEME=dark PARITY_SETTLE=6000 \
PARITY_ROUTES_FILE=utility/routes-desktop.json node capture-stub-page.mjs
PARITY_MODE=nudge PARITY_ORIGIN=http://127.0.0.1:3077 PARITY_TOKEN=/tmp/nudge-stub-port-token.json \
PARITY_OUT=utility PARITY_THEME=dark PARITY_SETTLE=6000 \
PARITY_ROUTES_FILE=utility/routes-desktop.json node capture-stub-page.mjs

# 2. the mobile branch of /home (390x844) and the /page/:id pair with a real non-standalone layout id
PARITY_MODE=reference ... PARITY_WIDTH=390 PARITY_HEIGHT=844 \
PARITY_ROUTES_FILE=utility/routes-mobile.json node capture-stub-page.mjs
PARITY_MODE=reference ... PARITY_ROUTES_FILE=utility/routes-page-layout-reference.json node capture-stub-page.mjs
PARITY_MODE=nudge     ... PARITY_ROUTES_FILE=utility/routes-page-layout-port.json     node capture-stub-page.mjs

# 3. where each route landed
python3 summarize-route-landings.py utility reference
python3 summarize-route-landings.py utility nudge
python3 summarize-route-landings.py utility nudge-before   # the StubPage state
```

`utility/routes-page-layout-{reference,port}.json` point at layout ids read out of each database
(read-only `select id, type from core."pageLayout" where type <> 'STANDALONE_PAGE' limit 1`; reference
`670e5340-fa36-4334-a941-a2cc1b974bdc`, port `30139f19-2d1f-5b30-bf5e-01daaa0b99b2`) because neither
workspace holds a `STANDALONE_PAGE` row, so the rendered branch cannot be paired from either side.

The reference's onboarding-status fixture user is `COMPLETED`, which is why `/sync/emails`,
`/invite-team`, `/book-call` and `/plan-required` leave the route on both sides; the in-step branch is
pinned by tests in `rust/crates/front-app/src/pages/utility.rs` instead of a capture.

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
- On the reference, a bad token resolves before the frame is taken, so `reference-verify-email-pending`
  holds 3 nodes (an unhydrated root) rather than its pending card. The port's pending geometry is
  therefore paired against the upstream components
  (`OnboardingVerifyLayout.tsx`, `EmailVerificationSent.tsx`), not against a reference frame, and is
  recorded as such.
- The reference's *accepted* states — a valid reset token, a verified email, a populated invite — need
  writes to `twenty_ref`, so `nudge-reset-form` is a port-only frame produced by step 3 above. The
  rejected/redirect branches stay two-sided because their tokens are invalid by construction.
