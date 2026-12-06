# Trigger surface, measured live on both planes — 2026-12-06

The lead this dir answers: "`rust/parity/ui/objects-plane-wire-diff-2026-11-30.json` carries five
`*TriggerSettings` names and the port declares them, so the trigger kinds may be five, not four."

What the capture actually holds: those five names sit in `roles[7]` (`role: logic-functions`,
`operation: FindManyLogicFunctions`) under `reference.topLevelFields` — they are **field names on the
`LogicFunction` object type**, and the same role's `nudge` half is empty (`topLevelFields: 0`), which is why
the names looked like an unproven vocabulary. Nothing in the capture names a trigger *kind*.

Re-run (both need a live plane; `mint-port-token.py` signs into the parity server, `mint-reference-token.py`
mints a ~30-minute reference token, and a dead token is refused by the probe rather than written):

    python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-workflow.json
    python3 rust/tools/mint-port-token.py http://127.0.0.1:3076 /tmp/wf5-port-token.json
    python3 scan-trigger-types.py refmeta   http://127.0.0.1:3001/metadata ws-17jjf9u2w16ju9hkk0noxopgi.localhost /tmp/ref-token-workflow.json
    python3 scan-trigger-types.py refcore   http://127.0.0.1:3001/graphql  ws-17jjf9u2w16ju9hkk0noxopgi.localhost /tmp/ref-token-workflow.json
    python3 scan-trigger-types.py port_metadata http://127.0.0.1:3076/metadata "" /tmp/wf5-port-token.json
    python3 scan-trigger-types.py port_graphql  http://127.0.0.1:3076/graphql  "" /tmp/wf5-port-token.json
    python3 read-carrier-fields.py <same four argument shapes>

Stamps from this round (`origin/main` untouched; port plane = the field-renderers lane's live `:3076`
server, read-only introspection only, no mutation):

| plane | types | names matching `trigger` | names ending `TriggerSettings` | trigger-named ENUMs |
| --- | --- | --- | --- | --- |
| reference `/metadata` | 730 | 13 | **0** | **0** |
| reference `/graphql`  | 664 | **0** | **0** | **0** |
| port `/metadata`      | 605 | 12 | **0** | **0** |
| port `/graphql`       | 670 | **0** | **0** | **0** |

Carrier field reads: `LogicFunction` (`/metadata`) is published by both sides with **18 fields each, same
18 names, the five `*TriggerSettings` among them on both sides**; `WorkflowRun` (`/graphql`) is published by
both sides with **18 fields each, no field name containing "trigger"**. The only metadata-plane trigger-name
difference is `GettingStartedWorkflowPreviewTrigger`, reference-only (13 vs 12).

Field **order** differs and is recorded as an observation, not a divergence: the reference returns
declaration order (`id, name, description, runtime, …`), the port returns alphabetical order
(`applicationId, canRunOnDemand, createdAt, …`), zero names in common-only.
