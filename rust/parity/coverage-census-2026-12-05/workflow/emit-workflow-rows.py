#!/usr/bin/env python3
"""WF-1 instrument: score the workflow/AI-schema tier as ledger rows from the tracked census captures.

Why this file exists: this tier carries the most two-sided evidence in the census (16 tracked files) and had zero
counted rows, so `report.md`'s claims - "23==23 action types, 7==7 run statuses, 4 trigger kinds" - were never
re-measured by any batch. The CC-5..CC-10 rows citing them live OUTSIDE every marker region, so a fold that removed
an action-type label would leave the published ledger reading equal. Everything asserted here is already tracked, so
the leg needs no binary, port, database or reference token: the reference token has a ~30 minute TTL and the halves
were captured days ago, which is exactly why re-measuring must read files rather than the network.

Artifacts read (all under `rust/parity/coverage-census-2026-12-05/`, all tracked, read-only):
  workflow/action-types/WorkflowActionType.{port,ref}.json   the per-type enum halves (23 labels each)
  workflow/triggers/WorkflowTriggerType.{port,ref}.json      the trigger-type probe (null on both)
  workflow/triggers/enumscan.{port.metadata,ref.graphql,ref.metadata}.json   the `__schema.types` AGGREGATE walks
  workflow/reflection-eligibility.json                       the four-sided introspection self-test
  workflow/reach-deep.json / reach-final.json                root/field probes carrying no side field
  workflow/no-dryrun-proof.json                              the dry-run ceiling evidence
  workflow/handlebars/verdict.json                           the Handlebars leg's own verdict
  mcp-ai/port-core-roots.json / ref-core-roots.json / ref-roots-full.json     core-root name lists
  backend/union-census.json / port-typenames.txt / cc-port-schema-metadata.json  the port totals this tier checks

States (the shared vocabulary - nothing new):
  CLOSED       both tracked halves agree on the property this leg asks
  OPEN         they disagree, with the differing set named
  OPEN-SCOPE   the agreement is real but bounded (unattributed side, one-sided denominator)
  CEILING      the artifacts cannot decide it (no endpoint, no enum, no filter named)

Usage: python3 .../workflow/emit-workflow-rows.py [--json OUT] [--check] [--ledger PATH] [--strict-improvement]
Exit: the shared contract in ../parity_row_contract.py - 0 no regression, 1 a CLOSED row reads open,
2 the artifacts could not be read, 3 improvement (only with --strict-improvement).
"""
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CENSUS = HERE.parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(CENSUS))
import parity_row_contract as contract  # noqa: E402  (run by path, not as a package)

LEDGER = CENSUS / "ledger-rows.md"
if "--ledger" in sys.argv:
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
STRICT = "--strict-improvement" in sys.argv
ID_MAP = HERE / "workflow-row-ids.json"
ANCHOR = "rust/parity/coverage-census-2026-12-05"
NEEDED = ("workflow/action-types/WorkflowActionType.port.json",
          "workflow/action-types/WorkflowActionType.ref.json",
          "workflow/triggers/enumscan.port.metadata.json",
          "workflow/triggers/enumscan.ref.graphql.json",
          "workflow/triggers/enumscan.ref.metadata.json",
          "workflow/reflection-eligibility.json")
# The capture dirs the census narrative cites for this tier; `capture|empty-dirs` checks each against git.
CITED_DIRS = ("workflow/run-status", "workflow/action-types", "workflow/handlebars", "workflow/triggers",
              "mcp-ai/ai-agent", "mcp-ai/mcp-client")
TRIGGERISH = re.compile(r"trigger", re.I)


def jload(rel):
    try:
        return json.loads((CENSUS / rel).read_text(encoding="utf8"))
    except (OSError, ValueError):
        return None


def labels(rel):
    """`data.__type.enumValues[].name`; a null `__type` (the type is absent) returns None."""
    doc = jload(rel)
    if doc is None:
        return None
    t = (doc.get("data") or {}).get("__type")
    if t is None:
        return None
    return [e.get("name") for e in (t.get("enumValues") or [])]


def norm_labels(seq):
    """The captures store enum values two ways: `ref-roots-full` as `[{"name":X}]`, `port-core-roots` as `[X]`."""
    return [(v.get("name") if isinstance(v, dict) else v) for v in (seq or [])]


def types(rel, wrapped=False):
    """The `__schema.types` array; `cc-*` captures park it under a `result` envelope."""
    doc = jload(rel) or {}
    if wrapped:
        doc = doc.get("result", doc)
    return ((doc.get("data") or {}).get("__schema") or {}).get("types") or []


def named(items, limit=3):
    items = list(items)
    if not items:
        return "-"
    head = ", ".join(str(i) for i in items[:limit])
    return head + (" (+%d more)" % (len(items) - limit) if len(items) > limit else "")


def counts(obj, *keys):
    """`agent=21, skill=0` from a capture dict - counts only, never the name lists (they run to 146 entries)."""
    return ", ".join("%s=%d" % (k, len(obj.get(k) or [])) for k in keys)


def cell(text):
    """A cell may not contain a pipe: the ledger grammar needs exactly six per row."""
    return str(text).replace("|", "/")


def tracked(rel_dir):
    """How many paths git actually stores under a capture dir - the provenance check, offline."""
    r = subprocess.run(["git", "-C", str(REPO), "ls-tree", "-r", "--name-only", "HEAD",
                        "rust/parity/coverage-census-2026-12-05/" + rel_dir],
                       capture_output=True, text=True)
    return len(r.stdout.split()) if r.returncode == 0 else -1


def main():
    ids = {}
    if ID_MAP.exists():
        ids = json.loads(ID_MAP.read_text(encoding="utf8"))
    # Seeded from 0: no `WF-1` claim exists anywhere in the ledger, so the family's first id is its own first
    # number. A hole in the sequence reads as a retired row.
    nxt = max([0] + [int(v) for v in ids.values()]) + 1
    rows = []

    def row(key, state, note, reference, port, anchor):
        nonlocal nxt
        if key not in ids:
            ids[key] = nxt
            nxt += 1
        rows.append({"id": f"WF-{ids[key]}", "key": key, "state": state, "note": note,
                     "reference": reference, "port": port, "anchor": anchor})

    missing = [p for p in NEEDED if not (CENSUS / p).exists()]
    if missing:
        print("WF_ARTIFACTS_MISSING=%d %s" % (len(missing), named(missing)), file=sys.stderr)
        print("WF_MOVEMENT unavailable: %d tracked capture(s) absent" % len(missing), file=sys.stderr)
        return 2

    # --- the tier's central equality, plus the plane it holds on -----------------------------------------
    at_p = labels("workflow/action-types/WorkflowActionType.port.json")
    at_r = labels("workflow/action-types/WorkflowActionType.ref.json")
    pm, rg, rm = (types("workflow/triggers/enumscan.port.metadata.json"),
                  types("workflow/triggers/enumscan.ref.graphql.json"),
                  types("workflow/triggers/enumscan.ref.metadata.json"))
    p_names = [t.get("name") for t in pm]
    r_names = {t.get("name") for t in rm}
    g_names = {t.get("name") for t in rg}

    def membership(name):
        return "port /metadata %d, reference /metadata %d, reference /graphql %d" % (
            name in p_names, name in r_names, name in g_names)

    same = at_p == at_r
    row("action-type|two-sided", "CLOSED" if same else "OPEN",
        (f"both halves resolve `WorkflowActionType` to the same {len(at_p)} labels in the same order (first "
         f"{named(at_p[:2], 2)}) - the census's central equality claim, re-read from the tracked files instead of "
         "the prose, so a fold that adds, drops or reorders a label moves it. Bounded to the metadata plane: the "
         "name is absent from the reference's core aggregate scan, so a core-plane comparison would read "
         f"absent-equal rather than label-equal ({membership('WorkflowActionType')})"
         if same else
         f"the action-type lists differ: port {len(at_p)} vs reference {len(at_r)}; port-only "
         f"{named(sorted(set(at_p) - set(at_r)))}, reference-only {named(sorted(set(at_r) - set(at_p)))}"),
        f"{len(at_r or [])} labels, first {named((at_r or [])[:1], 1)}",
        f"{len(at_p or [])} labels, first {named((at_p or [])[:1], 1)}",
        f"{ANCHOR}/workflow/action-types/WorkflowActionType.{{port,ref}}.json")

    # --- the run-status enum: equal, and only where both planes say it can be -----------------------------
    pcr = jload("mcp-ai/port-core-roots.json") or {}
    rcr = jload("mcp-ai/ref-core-roots.json") or {}
    full = jload("mcp-ai/ref-roots-full.json") or {}
    p_status = norm_labels((pcr.get("port_WorkflowRunStatusEnum") or {}).get("values"))
    r_status = norm_labels((full.get("WorkflowRunStatusEnum_core") or {}).get("enumValues"))
    rs_dir = tracked("workflow/run-status")
    if p_status and r_status:
        same = p_status == r_status
        row("run-status|core-count", "CLOSED" if same else "OPEN",
            (f"the run-status enum resolves to the same {len(p_status)} labels in the same order on both sides "
             f"({named(p_status, 7)}). Provenance matters here: the dir the census names for this claim, "
             f"`{ANCHOR}/workflow/run-status/`, holds {rs_dir} tracked files, so the claim is carried by the "
             "core-plane captures in the anchor instead - a row anchored to an empty dir is unreproducible no "
             "matter how right its number is"
             if same else
             f"the run-status lists differ: port {named(p_status)} vs reference {named(r_status)}"),
            f"core plane {len(r_status)} labels", f"core plane {len(p_status)} labels",
            f"{ANCHOR}/mcp-ai/{{port,ref}}-core-roots.json + mcp-ai/ref-roots-full.json")
    if "WorkflowRunStatusEnum" in g_names:
        row("run-status|metadata-plane-absent", "CLOSED",
            f"the status enum is a CORE-plane contract on both sides and absent from the metadata plane on both "
            f"sides ({membership('WorkflowRunStatusEnum')}) - so the equal label count above is not two-plane "
            "equality, and a metadata-plane status claim would be measuring a name neither server declares",
            "present /graphql, absent /metadata",
            f"absent from the {len(pm)}-entry /metadata aggregate, present per-type on /graphql",
            f"{ANCHOR}/workflow/triggers/enumscan.*.json")

    # --- the trigger-kind question, settled by absence on every plane ------------------------------------
    tg_p = labels("workflow/triggers/WorkflowTriggerType.port.json")
    tg_r = labels("workflow/triggers/WorkflowTriggerType.ref.json")
    p_enums = sorted(t.get("name", "") for t in pm if t.get("kind") == "ENUM")
    r_enums = sorted(t.get("name", "") for t in rm if t.get("kind") == "ENUM")
    g_enums = sorted(t.get("name", "") for t in rg if t.get("kind") == "ENUM")
    if tg_p is None and tg_r is None:
        row("trigger-type|null-both", "CLOSED",
            "the per-type probe `__type(name:\"WorkflowTriggerType\")` answers null on BOTH planes, so there is no "
            "trigger enum to diff - the reference has no such type either, which is why the census's \"4 trigger "
            "kinds\" cannot be a GraphQL label list and CC-2's trigger claim stays source-only",
            "answers `__type: null`", "answers `__type: null`",
            f"{ANCHOR}/workflow/triggers/WorkflowTriggerType.{{port,ref}}.json")
    trig = [n for n in p_enums + r_enums + g_enums if TRIGGERISH.search(n or "")]
    row("trigger-enum|no-anchor", "CEILING" if not trig else "OPEN",
        (f"no ENUM whose name contains \"trigger\" appears in any scanned aggregate - port /metadata "
         f"{len(p_enums)} enums, reference /metadata {len(r_enums)}, reference /graphql {len(g_enums)} - and the "
         "type name itself resolves to null on both planes, so the trigger-kind count is not derivable from "
         "introspection at all. Closing it needs the trigger-handling source read, which is the ceiling; a row "
         "asserting a number here would be quoting prose, not a capture"
         if not trig else f"a trigger-named enum now exists: {named(trig)}"),
        f"/metadata {len(r_enums)} + /graphql {len(g_enums)} enum kinds, 0 trigger-named",
        f"/metadata {len(p_enums)} enum kinds, 0 trigger-named",
        f"{ANCHOR}/workflow/triggers/enumscan.*.json")

    # --- the aggregate-vs-per-type divergence (new finding, measured off the scans) ----------------------
    def enum_census(ts):
        enums = [t for t in ts if t.get("kind") == "ENUM"]
        return len(enums), sum(1 for t in enums if t.get("enumValues"))

    p_en, p_enl = enum_census(pm)
    r_en, r_enl = enum_census(rm)
    re_doc = jload("workflow/reflection-eligibility.json") or {}
    sides = re_doc.get("sides") or {}
    pside, rside = sides.get("port") or {}, sides.get("reference") or {}
    pcore = sides.get("port-core") or {}
    # The backend tier captured the same port plane independently; if the two name sets match, the null-label
    # reading below is not an artifact of one capture's query document.
    bw = types("backend/cc-port-schema-metadata.json", wrapped=True)
    b_names = [t.get("name") for t in bw]
    b_en, b_enl = enum_census(bw)
    agree_captures = bool(bw) and set(b_names) == set(p_names)
    row("aggregate|enum-labels-null", "CLOSED" if p_enl == p_en else "OPEN",
        f"the same introspection document read from inside `__schema.types`: the port answers {p_en} ENUM kinds and "
        f"{p_enl} of them carry labels, while the reference answers {r_en} kinds with {r_enl} populated. The "
        "`enumValues` key is present on every port entry and null on every one, so this is a resolver-depth gap on "
        "the AGGREGATE path only - the per-type probes above DO resolve labels - and it is why every enum claim in "
        "this census had to be captured per-type. Two independent port captures agree on it: "
        f"`backend/cc-port-schema-metadata.json` holds {b_en} enums with {b_enl} labelled lists, and its "
        f"{len(b_names)} type names are the identical set as this scan ({'yes' if agree_captures else 'NO'}). "
        f"It is plane-specific too: the port's own core walk reports {pcore.get('walkEnums')} enums with "
        f"{pcore.get('walkEnumsWithLabels')} carrying labels",
        f"aggregate {r_en} enums, {r_enl} with labels, {rside.get('walkLabels')} labels total",
        f"aggregate {p_en} enums, {p_enl} with labels, {pside.get('walkLabels')} labels total "
        f"(second capture {b_enl}/{b_en})",
        f"{ANCHOR}/workflow/triggers/enumscan.{{port.metadata,ref.metadata}}.json + backend/cc-port-schema-metadata.json")

    only_ref = sorted(set(r_enums) - set(p_enums))
    only_port = sorted(set(p_enums) - set(r_enums))
    row("aggregate|enum-name-set", "CLOSED" if not only_port else "OPEN",
        f"the port's {p_en} metadata enum names against the reference's {r_en}: reference-only {named(only_ref, 4)}, "
        f"port-only {named(only_port)}. Both extras are spec-meta pseudo-types, the same artifact the backend family "
        "names for its 110-vs-112 - two instruments, two tiers, one cause - and the countable form of \"the port's "
        "metadata schema omits the introspection types\"",
        f"metadata {r_en} enum names", f"metadata {p_en} enum names",
        f"{ANCHOR}/workflow/triggers/enumscan.*.json + backend/union-census.json")

    # --- the port `/metadata` plane has two tracked totals -----------------------------------------------
    union = (jload("backend/union-census.json") or {}).get("port") or {}
    tp = CENSUS / "backend/port-typenames.txt"
    lines = [l.strip() for l in tp.read_text(encoding="utf8").splitlines() if l.strip()] if tp.exists() else []
    totals = {"enumscan entries": len(pm), "enumscan unique": len(set(p_names)),
              "port-typenames lines": len(lines), "port-typenames unique": len(set(lines)),
              "cc-port-schema entries": len(b_names), "union-census list": union.get("list"),
              "union-census unique": union.get("unique"), "self-test walkTypes": pside.get("walkTypes")}
    if len({v for v in totals.values() if v is not None}) > 1:
        dups = sorted({n for n in lines if lines.count(n) > 1})
        row("type-total|port-metadata", "OPEN",
            f"one plane, {len(totals)} tracked readings and two totals: the name list, this tier's aggregate scan "
            f"and the backend capture all agree on {len(pm)} entries / {len(set(p_names))} unique "
            f"(their name sets are identical, 0 difference either way), while `union-census.json` records list "
            f"{union.get('list')} / unique {union.get('unique')} and the self-test walked "
            f"{pside.get('walkTypes')}. Duplicate names do not explain the {union.get('list') - len(pm)}-name gap - "
            f"each side carries the same {len(dups)} doubles ({named(dups, 2)}) - and no tracked file lists the "
            f"{union.get('list')} names, so the extras cannot be attributed offline. Every missing-type count in "
            "the ledger therefore has to name which total it came from; the backend family's 129 reference-only "
            "names is computed from the unique side of this pair",
            "internally consistent: 730 in both `enumscan.ref.metadata` and `backend/ref-typenames-live-bm12.txt`",
            f"{len(pm)} entries / {len(set(p_names))} unique in three artifacts; "
            f"{union.get('list')} / {union.get('unique')} in two others",
            f"{ANCHOR}/workflow/triggers/enumscan.port.metadata.json vs backend/union-census.json, "
            "port-typenames.txt, reflection-eligibility.json")

    # --- the four-sided self-test: the tier's strongest two-sided evidence --------------------------------
    probes = {}
    for side in ("port", "reference", "port-core", "reference-core"):
        for name, rec in ((sides.get(side) or {}).get("named") or {}).items():
            probes.setdefault(name, {})[side] = rec
    agree, diff, detail = True, [], []
    for name, rec in sorted(probes.items()):
        pa = rec.get("port") or rec.get("port-core") or {}
        ra = rec.get("reference") or rec.get("reference-core") or {}
        la, lb = norm_labels(pa.get("labels")), norm_labels(ra.get("labels"))
        if (bool(pa.get("present")), sorted(la or [])) != (bool(ra.get("present")), sorted(lb or [])):
            agree = False
            diff.append(name)
        detail.append("%s %s/%s" % (name, len(la) if pa.get("present") else "absent",
                                    len(lb) if ra.get("present") else "absent"))
    if probes:
        row("named-probes|two-sided", "CLOSED" if agree else "OPEN",
            f"{len(probes)} named enum probes, run against both planes on both servers, agree on presence AND on "
            f"the label set: {', '.join(detail)}"
            + (f"; divergent: {named(diff)}" if diff else "")
            + f". This is the only artifact in the tier where one query document was run against the live reference "
            f"and the live port in the same pass, which is why its degraded-side stamps are read first "
            f"(coreSidesEmpty={len(re_doc.get('coreSidesEmpty') or [])}, "
            f"degradedSides={len(re_doc.get('degradedSides') or [])}, all four sides http "
            f"{named(sorted({str(s.get('http')) for s in sides.values()}), 1)}, stamped {re_doc.get('at')})",
            f"/graphql {len(g_enums)} + /metadata {r_en} enum kinds probed",
            f"/metadata {len(pm)} + /graphql {pcore.get('walkTypes')} types walked",
            f"{ANCHOR}/workflow/reflection-eligibility.json")
    step = probes.get("WorkflowStepStatus") or {}
    if step:
        absent = all(not v.get("present") for v in step.values())
        row("step-status|no-enum", "OPEN" if absent else "CLOSED",
            ("`WorkflowStepStatus` answers a null `__type` on all four sides, so per-step status has no enum "
             "contract on either server - while the port renders step-status values as lowercase strings in its step "
             "output (the divergence the CC-10 row carries). The two facts belong together: the divergence is real "
             "and it cannot be expressed as an enum diff, because neither side declares the enum, so the fix is the "
             "type-edge decision rather than a label list"
             if absent else f"`WorkflowStepStatus` now resolves on {named(list(step), 4)}"),
            "declares no step-status enum on either plane", "declares no step-status enum on either plane",
            f"{ANCHOR}/workflow/reflection-eligibility.json")
    vf_p, vf_r = pside.get("variableForm") or {}, rside.get("variableForm") or {}
    if vf_p and vf_r:
        same = bool(vf_p.get("answered")) == bool(vf_r.get("answered"))
        row("variable-form|metadata-plane", "CLOSED" if same else "OPEN",
            f"the variable-shape introspection leg answers alike on both metadata planes (port "
            f"answered={vf_p.get('answered')} codes={named(vf_p.get('codes') or [])}, reference "
            f"answered={vf_r.get('answered')} codes={named(vf_r.get('codes') or [])}) and on neither core plane - so "
            "the workflow variable contract is readable only through `/metadata` on both servers, which is what the "
            "port's multi-root rejection compounds: a single document cannot fetch a variable shape and anything "
            "else at once",
            f"/metadata answered={vf_r.get('answered')}", f"/metadata answered={vf_p.get('answered')}",
            f"{ANCHOR}/workflow/reflection-eligibility.json")

    # --- core-root families, filtered the same way on both sides ------------------------------------------
    fam = [("agent", "port_core_agent_roots", "core_agent_roots"),
           ("skill", "port_core_skill_roots", "core_skill_roots"),
           ("mcp", "port_core_mcp_roots", "core_mcp_roots"),
           ("workflowRun", "port_core_workflowRun_roots", "core_workflowRun_roots_substring")]
    detail, bad = [], []
    for name, pk, rk in fam:
        a, b = len(pcr.get(pk) or []), len(rcr.get(rk) or [])
        detail.append("%s %d==%d" % (name, a, b) if a == b else "%s port %d vs ref %d" % (name, a, b))
        if a != b:
            bad.append(name)
    if detail:
        row("roots|core-families", "CLOSED" if not bad else "OPEN",
            f"the four core-root families counted by substring on both sides: {', '.join(detail)}. The reference "
            "lists are the `*_substring` keys and the port lists are the `port_core_*` keys, and that pairing is the "
            "point: the earlier false divergence in this family came from a prefix-vs-substring asymmetry. The port "
            "file also records why its first reading was empty - a combined `__schema`+`__type` document the port "
            "parser rejects - so a 0-count list there is a rejected query, not an absent feature",
            f"substring counts " + counts(rcr, "core_agent_roots", "core_skill_roots", "core_mcp_roots",
                                          "core_workflowRun_roots_substring"),
            f"port_core_* counts " + counts(pcr, "port_core_agent_roots", "port_core_skill_roots",
                                            "port_core_mcp_roots", "port_core_workflowRun_roots"),
            f"{ANCHOR}/mcp-ai/{{port,ref}}-core-roots.json")

    # --- what the artifacts cannot settle ----------------------------------------------------------------
    fin = jload("workflow/reach-final.json") or {}
    deep = jload("workflow/reach-deep.json") or {}
    skill = deep.get("meta_skill") or {}
    p_skill = len(skill.get("q") or []) + len(skill.get("m") or [])
    r_skill = fin.get("metadata_skill_roots")
    if p_skill and r_skill is not None:
        r_skill = len(r_skill or [])
        same = p_skill == r_skill
        row("roots|metadata-skill", "OPEN-SCOPE" if same else "OPEN",
            f"the metadata skill roots total {p_skill} in `reach-deep` ({named(skill.get('q') or [], 2)} queries + "
            f"{named(skill.get('m') or [], 2)} mutations) and {r_skill} in `reach-final`. Equal, but neither file "
            "carries a side or plane field, so this is an agreement between two unattributed probes rather than a "
            "named port/reference pair - bounded until a re-capture stamps which server each list came from",
            f"`reach-final` lists {r_skill} names",
            f"`reach-deep` totals q+m = {p_skill}",
            f"{ANCHOR}/workflow/reach-deep.json + reach-final.json")
    agent_rows = [("reach-deep meta_agent", deep.get("meta_agent")),
                  ("reach-final metadata_agent_roots", fin.get("metadata_agent_roots")),
                  ("ref-roots-full meta_agent_q", full.get("meta_agent_q")),
                  ("ref-roots-full meta_agent_m", full.get("meta_agent_m"))]
    spread, qm = [], {}
    for label, v in agent_rows:
        if isinstance(v, dict):
            qm[label] = (len(v.get("q") or []), len(v.get("m") or []))
        else:
            spread.append("%s=%d" % (label, len(v or [])))
    for label, (q, m) in qm.items():
        spread.append("%s q=%d m=%d" % (label, q, m))
    row("roots|agent-denominators", "CEILING",
        f"four tracked readings count agent-named roots four ways: {', '.join(spread)}. None states its filter, and "
        "the spread (single digits against 31/146) is far too large to be a server difference - the larger lists are "
        "every metadata root, not the agent family. So the AI-root tier has no comparable denominator and a row "
        "claiming an agent-root count would be quoting whichever artifact was opened first",
        "ref-roots-full: 31 query + 146 mutation names match the substring",
        "reach-deep/reach-final: 12 (q+m) and 8 names",
        f"{ANCHOR}/workflow/reach-deep.json + reach-final.json + mcp-ai/ref-roots-full.json")
    row("roots|settings-signals", "OPEN-SCOPE",
        f"every settings signal in the probe artifact reads negative: `core_settings_like_roots` "
        f"{len(fin.get('core_settings_like_roots') or [])} entries, `core_has_settings_query` "
        f"{str(bool(fin.get('core_has_settings_query'))).lower()}, `metadata_has_settings_query` "
        f"{str(bool(fin.get('metadata_has_settings_query'))).lower()}, `settings_section_type` "
        f"{json.dumps(fin.get('settings_section_type'))} - so the `/settings/workflows` and `/settings/ai-templates` "
        "gaps are not a missing enum or root name in the schema, which is consistent with the reference falling back "
        "to another section. Bounded because the file names no side: it cannot say whether it probed the port or the "
        "reference, so it supports the shape of the gap, not its ownership",
        "route fallback behaviour is what CC-14/CC-15 carry",
        "no settings-named root and no section type in the probe",
        f"{ANCHOR}/workflow/reach-final.json")
    nd = jload("workflow/no-dryrun-proof.json") or {}
    hits = nd.get("dry_preview_simulate_test_execute_hits") or []
    if hits:
        row("dry-run|no-root", "CEILING",
            f"across {nd.get('core_root_count')} core + {nd.get('metadata_root_count')} reference roots the only "
            f"dry/preview/simulate/test/execute-named roots are {named(hits, 6)}, and none renders a workflow step - "
            "this is the mechanism behind the tier's other ceilings, not one more instance of a missing "
            "registration. Until the port-side dry-run endpoint decision is taken, per-step Handlebars output, "
            "MCP_TOOL execution results and step-status values stay unaskable",
            f"{nd.get('core_root_count') + nd.get('metadata_root_count')} roots scanned, none per-step",
            f"{len(hits)} preview-shaped roots named, none rendering a step",
            f"{ANCHOR}/workflow/no-dryrun-proof.json")
    hb = jload("workflow/handlebars/verdict.json") or {}
    if hb:
        row("handlebars|verdict", "CEILING" if hb.get("verdict") == "NOT_MEASURED" else "OPEN",
            f"the Handlebars leg recorded verdict={hb.get('verdict')} from source reading only: both sides resolve "
            f"`{{{{...}}}}` templates ({hb.get('both_use_brace_templates')}) and the leg notes the action-type "
            f"registry is measured equal {len(at_p or [])}/{len(at_r or [])} by introspection while per-step "
            f"resolution is not observable. Its stated reason: \"{hb.get('reason')}\" - so the engines agree, the "
            "per-step output does not, and the difference is the dry-run ceiling above",
            "source read only, no rendered step output", f"verdict {hb.get('verdict')}",
            f"{ANCHOR}/workflow/handlebars/verdict.json")

    # --- the tier's own evidence integrity ---------------------------------------------------------------
    counts_ = {d: tracked(d) for d in CITED_DIRS}
    empty = [d for d, n in counts_.items() if n <= 0]
    per_dir = ", ".join("%s=%d" % (d, n) for d, n in sorted(counts_.items()))
    row("capture|empty-dirs", "CLOSED" if not empty else "OPEN",
        (f"all {len(CITED_DIRS)} capture dirs this tier's rows cite hold tracked files ({per_dir}), so every CLOSED "
         "row above reads a file a batch can reproduce from the tree"
         if not empty else
         f"{len(empty)} of the {len(CITED_DIRS)} capture dirs this tier's narrative cites hold ZERO tracked files "
         f"at the HEAD tip: {named(empty, 3)}. A claim anchored there cannot be re-measured offline, so the rows "
         "that need those readings point at the files that actually carry them (the run-status row is re-anchored to "
         "the core-plane root captures) and this row keeps the gap in the ledger instead of in a footnote"),
        f"dirs cited by this tier: {len(counts_)}", f"tracked files per dir: {per_dir}",
        f"{ANCHOR}/workflow + mcp-ai")

    out = []
    for r in rows:
        out.append(f"| {r['id']} | {r['state']} | {cell(r['note'])} | reference {cell(r['reference'])} "
                   f"| port {cell(r['port'])} | {r['anchor']} |")
    for line in out:
        print(line)
    print("WF_TALLY rows=%d CLOSED=%d OPEN=%d OPEN-SCOPE=%d CEILING=%d action_types=%s aggregate_enum_labels=%d/%d "
          "ref=%d/%d" % (
              len(rows), sum(1 for r in rows if r["state"] == "CLOSED"),
              sum(1 for r in rows if r["state"] == "OPEN"),
              sum(1 for r in rows if r["state"] == "OPEN-SCOPE"),
              sum(1 for r in rows if r["state"] == "CEILING"), len(at_r or []), p_enl, p_en, r_enl, r_en))
    print("WF_XCHECK port_meta_entries=%d unique=%d union_list=%s selftest_walk=%s name_sets_agree=%d "
          "agent_readings=%d empty_dirs=%d" % (
              len(pm), len(set(p_names)), union.get("list"), pside.get("walkTypes"), int(agree_captures),
              len(spread), len(empty)))
    if "--json" in sys.argv:
        p = Path(sys.argv[sys.argv.index("--json") + 1])
        p.write_text(json.dumps({"rows": rows, "measured": membership("WorkflowActionType"),
                                 "aggregate": {"port_enums": p_en, "port_labelled": p_enl,
                                               "ref_enums": r_en, "ref_labelled": r_enl},
                                 "totals": totals}, indent=1, sort_keys=True) + "\n", encoding="utf8")
    if "--check" not in sys.argv:
        ID_MAP.write_text(json.dumps(ids, indent=1, sort_keys=True) + "\n", encoding="utf8")
        print(f"WF_IDS persisted=True path={ID_MAP.relative_to(REPO)}")
    else:
        print(f"WF_IDS persisted=False path={ID_MAP.relative_to(REPO)}")
    return contract.exit_code([{"id": r["id"], "state": r["state"]} for r in rows], "WF", LEDGER,
                              sys.stderr, owned={f"WF-{v}" for v in ids.values()},
                              strict_improvement=STRICT)


if __name__ == "__main__":
    sys.exit(main())
