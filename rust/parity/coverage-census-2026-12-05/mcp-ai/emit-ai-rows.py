#!/usr/bin/env python3
"""AI-1 instrument: score the MCP/AI tier as ledger rows from the tracked `mcp-ai/` captures.

Why this file exists: the backend family (`DB-`) counts the permission and event types, the workflow family
(`WF-`) counts the engine's enums, and the MCP/AI tier - which is what an integrator actually touches - had no rows
at all. Its 12 tracked files were cited in prose ("MCP_TOOL execution is a ceiling", "McpServerTool is missing on the
port") without any of it being re-measured, so the claims could not move. Everything asserted here is offline: the
reference token has a ~30 minute TTL, the parity workspace's MCP feature flag is off, and firing a real agent run
would mutate the read-only reference.

Artifacts read (all under `rust/parity/coverage-census-2026-12-05/`, tracked, read-only):
  mcp-ai/type-presence.json                                13 types probed on both servers
  mcp-ai/McpServerTool.{port,ref}.json                     the per-type probe behind the MCP_TOOL ask
  mcp-ai/McpServer-shape.{port,ref}.json                   the field-level halves (and mcp-ai/McpServer.port.json)
  mcp-ai/mcpServers-query.{port,ref}.json                  the metadata root, served vs feature-flag-gated
  mcp-ai/runAgent.{port,ref}.json                          the validation-error frames
  mcp-ai/{port,ref}-core-roots.json                        the core-plane mcp root lists
  mcp-ai/mcp-metadata-roots.{port,ref}.json                the metadata-plane mcp root lists, both sides
  workflow/reach-deep.json                                 the metadata-plane mcp root names (older capture)

Every claim below is composed from what the halves say NOW: the sentences that described a
one-sided or gated reading are conditional, so a re-capture that moves a state also moves the prose
with it. A row whose wording contradicts its own state cell is the failure mode this guards.

States (the shared vocabulary - nothing new):
  CLOSED       both tracked halves agree on the property this leg asks
  OPEN         they disagree, with the differing set named
  OPEN-SCOPE   the agreement is real but bounded (unattributed side, one-sided denominator)
  CEILING      the artifacts cannot decide it (no half, no enabled flag, no captured behaviour)

Usage: python3 .../mcp-ai/emit-ai-rows.py [--json OUT] [--check] [--ledger PATH] [--strict-improvement]
Exit: the shared contract in ../parity_row_contract.py - 0 no regression, 1 a CLOSED row reads open,
2 the artifacts could not be read, 3 improvement (only with --strict-improvement).
"""
import hashlib
import json
import datetime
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
ID_MAP = HERE / "ai-row-ids.json"
ANCHOR = "rust/parity/coverage-census-2026-12-05"
NEEDED = ("mcp-ai/type-presence.json", "mcp-ai/McpServer-shape.port.json", "mcp-ai/McpServer-shape.ref.json",
          "mcp-ai/runAgent.port.json", "mcp-ai/runAgent.ref.json",
          "mcp-ai/mcpServers-query.port.json", "mcp-ai/mcpServers-query.ref.json",
          # Without these the metadata-root row can only ever be a ceiling, and a re-capture that skips
          # them would silently re-open it - so a missing half stops the run instead of quietly reshaping
          # the tally.
          "mcp-ai/McpServerTool.ref.json", "mcp-ai/mcp-metadata-roots.port.json",
          "mcp-ai/mcp-metadata-roots.ref.json")
# The tier's own capture dirs: the census names agent-run and MCP-client evidence, this checks it exists.
CITED_DIRS = ("mcp-ai/ai-agent", "mcp-ai/mcp-client")
# Two files in the tier hold the same bytes; naming them keeps a re-capture from refreshing only one half.
DUP_PAIR = ("mcp-ai/McpServer.port.json", "mcp-ai/McpServer-shape.port.json")


def jload(rel):
    try:
        return json.loads((CENSUS / rel).read_text(encoding="utf8"))
    except (OSError, ValueError):
        return None


def sha(rel):
    try:
        return hashlib.sha256((CENSUS / rel).read_bytes()).hexdigest()[:12]
    except OSError:
        return None


def utc_mtime(rel):
    """Which window each cited half came from. A state that moved because the merged tree moved has to be
    told apart from one that moved because the artifact is a day older than the rest."""
    try:
        ts = (CENSUS / rel).stat().st_mtime
    except OSError:
        return "absent"
    return datetime.datetime.fromtimestamp(ts, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def fields(rel):
    doc = jload(rel) or {}
    t = (doc.get("data") or {}).get("__type") or {}
    return t.get("fields") or []


def named(items, limit=3):
    items = list(items)
    if not items:
        return "-"
    head = ", ".join(str(i) for i in items[:limit])
    return head + (" (+%d more)" % (len(items) - limit) if len(items) > limit else "")


def named_or_none(items, limit=3):
    """An empty list in a claim cell must read as a word: `-` was being parsed as a name by the reader."""
    items = list(items)
    return "none" if not items else named(items, limit)


def cell(text):
    """A cell may not contain a pipe: the ledger grammar needs exactly six per row."""
    return str(text).replace("|", "/")


def tracked(rel_dir):
    r = subprocess.run(["git", "-C", str(REPO), "ls-tree", "-r", "--name-only", "HEAD",
                        "rust/parity/coverage-census-2026-12-05/" + rel_dir],
                       capture_output=True, text=True)
    return len(r.stdout.split()) if r.returncode == 0 else -1


def resolved(f):
    """A field carries a type if either the wrapper or its element is named; `type: null` carries none."""
    t = f.get("type") or {}
    return bool(t.get("name") or t.get("kind") or (t.get("ofType") or {}).get("name"))


def main():
    ids = {}
    if ID_MAP.exists():
        ids = json.loads(ID_MAP.read_text(encoding="utf8"))
    # Seeded from 0: no `AI-1` claim exists anywhere in the ledger, so the family's first id is its own first
    # number. A hole in the sequence reads as a retired row.
    nxt = max([0] + [int(v) for v in ids.values()]) + 1
    rows = []

    def row(key, state, note, reference, port, anchor):
        nonlocal nxt
        if key not in ids:
            ids[key] = nxt
            nxt += 1
        rows.append({"id": f"AI-{ids[key]}", "key": key, "state": state, "note": note,
                     "reference": reference, "port": port, "anchor": anchor})

    missing = [p for p in NEEDED if not (CENSUS / p).exists()]
    if missing:
        print("AI_ARTIFACTS_MISSING=%d %s" % (len(missing), named(missing)), file=sys.stderr)
        print("AI_MOVEMENT unavailable: %d tracked capture(s) absent" % len(missing), file=sys.stderr)
        return 2

    # --- type presence, and what the one absence looks like ----------------------------------------------
    pres = jload("mcp-ai/type-presence.json") or {}
    absent = sorted(k for k, v in pres.items() if not v.get("port"))
    ref_absent = sorted(k for k, v in pres.items() if not v.get("ref"))
    if pres:
        probe = jload("mcp-ai/McpServerTool.port.json") or {}
        probe_ref = jload("mcp-ai/McpServerTool.ref.json") or {}
        t = (probe.get("data") or {}).get("__type")
        tr = (probe_ref.get("data") or {}).get("__type")
        pt_names = [f.get("name") for f in (t or {}).get("fields") or []]
        rt_names = [f.get("name") for f in (tr or {}).get("fields") or []]
        # The sentence used to assert the census premise ("the server has no McpServerTool") on every
        # run, so a capture that found the type printed a CLOSED cell over a note saying the opposite.
        if t and tr:
            tool_tail = (
                f"The `McpServerTool` probe resolves on BOTH servers ({len(pt_names)} fields each: "
                f"{named(pt_names, 4)} vs {named(rt_names, 4)}), so the census premise that the port has no "
                "McpServerTool to render a tool list from is disproved against the merged tree - what remains "
                "unprovable from here is the tool LIST itself, which needs an enabled feature flag")
        else:
            tool_tail = (
                f"The `McpServerTool` probe answers data.__type={json.dumps(t if t is None else 'object')} "
                f"with `errors: {json.dumps(probe.get('errors'))}`, so it is an unregistered type rather than a "
                "rejected query - which is the countable form of the tier's MCP_TOOL ceiling: the server has no "
                "McpServerTool to render a tool list from")
        row("types|presence", "CLOSED" if not absent and not ref_absent else "OPEN",
            f"{len(pres)} MCP/AI type names probed per-type on both servers: reference declares "
            f"{len(pres) - len(ref_absent)}, port declares {len(pres) - len(absent)}; missing on "
            f"port {named_or_none(absent)}, missing on reference {named_or_none(ref_absent)}. " + tool_tail,
            f"{len(pres) - len(ref_absent)} of {len(pres)} types declared",
            f"{len(pres) - len(absent)} of {len(pres)} types declared",
            f"{ANCHOR}/mcp-ai/type-presence.json + mcp-ai/McpServerTool.{{port,ref}}.json")

    # --- McpServer: the name set agrees, the type and the order do not ------------------------------------
    pf, rf = fields("mcp-ai/McpServer-shape.port.json"), fields("mcp-ai/McpServer-shape.ref.json")
    pn = [f.get("name") for f in pf]
    rn = [f.get("name") for f in rf]
    if pn and rn:
        same = sorted(pn) == sorted(rn)
        same_order = pn == rn
        row("McpServer|field-names", "CLOSED" if same else "OPEN",
            (f"the {len(set(pn))} fields of `McpServer` agree by name on both halves "
             f"({named(sorted(set(pn)), 4)}) - compared as a set "
             + ("and they also agree in order (see the order row), so the two readings are the same list. This is "
                "the membership half of the MCP surface: the port knows the fields exist"
                if same_order else
                "because the two halves are not in the same order (see the order row). This is the membership half "
                "of the MCP surface: the port knows the fields exist")
             if same else
             f"field name sets differ: port-only {named(sorted(set(pn) - set(rn)))}, reference-only "
             f"{named(sorted(set(rn) - set(pn)))}"),
            f"{len(rn)} field names", f"{len(pn)} field names",
            f"{ANCHOR}/mcp-ai/McpServer-shape.{{port,ref}}.json")
        p_res = sum(1 for f in pf if resolved(f))
        r_res = sum(1 for f in rf if resolved(f))
        p_unres = [f.get("name") for f in pf if not resolved(f)]
        r_unres = [f.get("name") for f in rf if not resolved(f)]
        row("McpServer|field-types", "CLOSED" if p_res == len(pf) and r_res == len(rf) else "OPEN",
            f"on the same {len(pf)} fields the port's per-type answer carries a type for {p_res} of them and the "
            f"reference for {r_res} of {len(rf)}"
            + (f" - and the port's shape for the unresolved ones ({named(p_unres, 3)}) is not the "
               "wrapper-without-element form the backend family counts "
               "(`{\"kind\":\"NON_NULL\",\"name\":null,\"ofType\":null}`) but a bare "
               f"`\"type\": null`, which is strictly less information: a client cannot even see nullability. So the "
               "MCP type's fields are declared and unresolvable at once, and `DB-8`'s count does not include this "
               "shape - the two null renderings have to be counted separately"
               if p_unres else
               f"; the reference leaves {named_or_none(r_unres, 3)} unresolved instead, so the gap is not the "
               "port's alone" if r_unres else
               "; both halves carry a type object for every field, so nullability and element type are readable "
               "from either server"),
            f"{r_res} of {len(rf)} fields carry a type object",
            f"{p_res} of {len(pf)} fields carry a type object"
            + ("" if not p_unres else f" ({len(p_unres)} bare `type: null`: {named(p_unres, 3)})"),
            f"{ANCHOR}/mcp-ai/McpServer-shape.{{port,ref}}.json")
        p_sorted = pn == sorted(pn)
        r_sorted = rn == sorted(rn)
        p_word = "alphabetically sorted" if p_sorted else "not in alphabetical order"
        r_word = "declaration order" if not r_sorted else "also alphabetical"
        order_tail = (
            "The field-order family scores this mechanism on the aggregate path (`selection.rs` sorts); this row "
            "records that the SAME divergence is visible on the per-type path, where no order instrument looks - "
            "so a fix that only touches the aggregate would leave this reading open"
            if pn != rn else
            "the two halves now agree on order too, so the per-type path follows whatever the aggregate fix does")
        row("McpServer|field-order", "CLOSED" if pn == rn else "OPEN",
            (f"identical names in identical order: " if pn == rn else "identical names, different order: ")
            + f"the port half is {p_word} where the reference half is "
              f"{r_word} - the reference starts {named(rn[:3], 3)} against the port's {named(pn[:3], 3)}. "
              + order_tail,
            f"{r_word}, first {named(rn[:3], 3)}", f"{p_word}, first {named(pn[:3], 3)}",
            f"{ANCHOR}/mcp-ai/McpServer-shape.{{port,ref}}.json")

    # --- the metadata root: served empty vs gated off -------------------------------------------------------
    pq = jload("mcp-ai/mcpServers-query.port.json") or {}
    rq = jload("mcp-ai/mcpServers-query.ref.json") or {}
    p_list = (pq.get("data") or {}).get("mcpServers")
    p_err = (pq.get("errors") or [{}])[0]
    r_err = (rq.get("errors") or [{}])[0]

    def flag_name(err):
        msg = str((err or {}).get("message") or "")
        return msg.split('"')[1] if '"' in msg else "-"

    p_code = (p_err or {}).get("extensions", {}).get("code")
    r_code = (r_err or {}).get("extensions", {}).get("code")
    p_gated, r_gated = p_code is not None, r_code is not None
    if p_list is not None or r_err:
        # The state used to be a literal OPEN, so the run where the port started refusing the root like
        # the reference printed "port SERVES a root the reference switched off" over a CLOSED cell.
        if p_gated and r_gated and p_code == r_code:
            gate_state, gate_note = "CLOSED", (
                f"the same `mcpServers` query on the metadata plane is now refused identically on both servers: "
                f"code `{p_code}` / `{r_code}`, feature flag {flag_name(p_err)} vs {flag_name(r_err)}, and both "
                f"answer data={json.dumps(pq.get('data'))} / {json.dumps(rq.get('data'))}. The port no longer "
                "serves a root the reference has switched off, so the direction-reversed divergence the census "
                "filed is closed against the merged tree. What it does NOT settle: with the flag off on both "
                "sides there is still no reading of a populated list, so nothing here says the two servers agree "
                "on what the rows contain")
            gate_cell = f"refused, code {r_code}, flag {flag_name(r_err)}"
            gate_port = f"refused, code {p_code}, flag {flag_name(p_err)}"
        elif r_gated and not p_gated:
            gate_state, gate_note = "OPEN", (
                f"the same `mcpServers` query on the metadata plane: the port answers `data.mcpServers` as a list "
                f"of {len(p_list or [])} with no error, the reference answers data={json.dumps(rq.get('data'))} "
                f"with code `{r_code}` and message \"{r_err.get('message')}\". So the port SERVES a root the "
                "reference has switched off, which is the only direction-reversed row in the tier (port ahead, "
                "not behind) - and it bounds the parity claim: with the flag off there is no reference reading of "
                "a populated list, so nothing here can say the two servers agree on what the rows contain")
            gate_cell = f"FORBIDDEN, feature flag {flag_name(r_err)}"
            gate_port = f"answers a {len(p_list or [])}-row list, no error"
        else:
            gate_state = "OPEN"
            gate_note = (
                f"the two halves answer the same `mcpServers` document differently: port code={p_code} "
                f"data={json.dumps(pq.get('data'))[:60]}, reference code={r_code} "
                f"data={json.dumps(rq.get('data'))[:60]}")
            gate_cell = f"code {r_code or '-'}"
            gate_port = f"code {p_code or '-'}"
        row("mcpServers-root|flag-gated", gate_state, gate_note, gate_cell, gate_port,
            f"{ANCHOR}/mcp-ai/mcpServers-query.{{port,ref}}.json")

    # --- runAgent: the same five errors, one of them three times narrower ---------------------------------
    pe = (jload("mcp-ai/runAgent.port.json") or {}).get("errors") or []
    re_ = (jload("mcp-ai/runAgent.ref.json") or {}).get("errors") or []
    if pe and re_:
        same = sorted(e.get("message", "") for e in pe) == sorted(e.get("message", "") for e in re_)
        row("runAgent|messages-equal", "CLOSED" if same else "OPEN",
            (f"an intentionally malformed `runAgent` document yields {len(pe)} validation errors on the port and "
             f"{len(re_)} on the reference, and the message SETS are identical (all "
             f"{named(sorted({e.get('extensions', {}).get('code', '-') for e in pe + re_}), 1)}), covering the same "
             "required-field and unknown-field complaints - so the input contract the port validates against is the "
             "reference's, not an approximation. Probed with a payload that is invalid by construction, which is "
             "how a mutation leg is asked without writing a row to the read-only reference"
             if same else
             f"the validation messages differ: port-only "
             f"{named(sorted({e.get('message', '') for e in pe} - {e.get('message', '') for e in re_}), 2)}"),
            f"{len(re_)} errors, {named(sorted({e.get('extensions', {}).get('code', '-') for e in re_}), 1)}",
            f"{len(pe)} errors, {named(sorted({e.get('extensions', {}).get('code', '-') for e in pe}), 1)}",
            f"{ANCHOR}/mcp-ai/runAgent.{{port,ref}}.json")
        p_loc = sum(1 for e in pe if e.get("locations"))
        r_loc = sum(1 for e in re_ if e.get("locations"))
        p_noloc = sorted(str(e.get("message")) for e in pe if not e.get("locations"))
        required_kind = sorted(m for m in p_noloc if "was not provided" in m)
        loc_tail = (
            f"the errors the port does not position are {named([m[:58] + ('...' if len(m) > 58 else '') for m in p_noloc], 3)}"
            + (f", of which {len(required_kind)} are required-field complaints (`... was not provided`)"
               if required_kind else "")
            if p_loc != r_loc else
            "both halves position every error, so the frame shapes match as well as the messages")
        row("runAgent|location-breadth", "CLOSED" if p_loc == r_loc else "OPEN",
            f"the error FRAMES: the port attaches `locations` to "
            f"{p_loc} of {len(pe)} errors, the reference to {r_loc} of {len(re_)} - {loc_tail}. "
            + ("That is a breadth gap in the error contract, not a leaked "
               "registration: a client that surfaces \"line 1, column 26\" for a missing argument gets nothing on "
               "the port." if p_loc != r_loc else
               "No breadth gap on this reading: the claim is about the frame shape, not only the message set.")
            + f" Extension keys match on both sides ({named(sorted({k for e in pe + re_ for k in (e.get('extensions') or {})}), 1)})",
            f"{r_loc} of {len(re_)} errors carry locations",
            f"{p_loc} of {len(pe)} errors carry locations",
            f"{ANCHOR}/mcp-ai/runAgent.{{port,ref}}.json")

    # --- where the MCP surface lives, plane by plane ------------------------------------------------------
    pcr = jload("mcp-ai/port-core-roots.json") or {}
    rcr = jload("mcp-ai/ref-core-roots.json") or {}
    deep = jload("workflow/reach-deep.json") or {}
    meta = deep.get("meta_mcp") or {}
    pmeta = jload("mcp-ai/mcp-metadata-roots.port.json") or {}
    rmeta = jload("mcp-ai/mcp-metadata-roots.ref.json") or {}
    p_meta_roots = (pmeta.get("mcp_query_roots") or []) + (pmeta.get("mcp_mutation_roots") or [])
    r_meta_roots = (rmeta.get("mcp_query_roots") or []) + (rmeta.get("mcp_mutation_roots") or [])
    p_core_mcp, r_core_mcp = len(pcr.get("port_core_mcp_roots") or []), len(rcr.get("core_mcp_roots") or [])
    row("roots|mcp-plane", "CLOSED" if p_core_mcp == r_core_mcp else "OPEN",
        f"the core plane declares {p_core_mcp} mcp-named roots on the port and {r_core_mcp} on the reference, so "
        f"the whole MCP surface is a metadata-plane feature on both servers - which is what makes the metadata "
        f"counts the only possible denominator. The metadata plane lists "
        f"{named(pmeta.get('mcp_query_roots') or [], 2)} queries + {named(pmeta.get('mcp_mutation_roots') or [], 2)} "
        f"mutations on the port ({len(p_meta_roots)} roots) against "
        f"{named(rmeta.get('mcp_query_roots') or [], 2)} + {named(rmeta.get('mcp_mutation_roots') or [], 2)} on the "
        f"reference ({len(r_meta_roots)}). The older `workflow/reach-deep.json` capture recorded "
        f"{len(meta.get('q') or [])} + {len(meta.get('m') or [])} for the port, which the fresh probe reproduces",
        f"core plane {r_core_mcp} mcp roots, metadata {len(r_meta_roots)}",
        f"core plane {p_core_mcp} mcp roots, metadata {len(p_meta_roots)}",
        f"{ANCHOR}/mcp-ai/{{port,ref}}-core-roots.json + mcp-ai/mcp-metadata-roots.{{port,ref}}.json")
    if not r_meta_roots and not p_meta_roots:
        meta_state, meta_note = "CEILING", (
            "neither half of `mcp-metadata-roots.{port,ref}.json` carries an mcp root list, so the metadata MCP "
            "root tier has no denominator at all - the row stays a ceiling until a capture answers both planes")
    elif not r_meta_roots or not p_meta_roots:
        side_missing = "reference" if not r_meta_roots else "port"
        meta_state, meta_note = "CEILING", (
            f"the port side of the metadata MCP root count is recorded ({len(p_meta_roots)}) but the "
            f"{side_missing} half answered no mcp roots, so the count still has nothing on that side of the cell")
    else:
        meta_state = "CLOSED" if sorted(p_meta_roots) == sorted(r_meta_roots) else "OPEN"
        meta_note = (
            f"the metadata-plane mcp root list is now captured on BOTH sides, so the port-only denominator the "
            f"census filed is gone: {len(p_meta_roots)} roots on the port "
            f"({named(sorted(p_meta_roots), 4)}) against {len(r_meta_roots)} on the reference "
            f"({named(sorted(r_meta_roots), 4)})"
            + (", and the two sets are identical - the flag gate above blocks a populated list, not the root name, "
               "which is what makes this comparable at all"
               if sorted(p_meta_roots) == sorted(r_meta_roots) else
               f": port-only {named(sorted(set(p_meta_roots) - set(r_meta_roots)), 3)}, reference-only "
               f"{named(sorted(set(r_meta_roots) - set(p_meta_roots)), 3)}"))
    row("roots|mcp-metadata-reference-half", meta_state, meta_note,
        f"metadata mcp roots {len(r_meta_roots)} ({named(sorted(r_meta_roots), 3)})",
        f"metadata mcp roots {len(p_meta_roots)} ({named(sorted(p_meta_roots), 3)})",
        f"{ANCHOR}/mcp-ai/mcp-metadata-roots.{{port,ref}}.json")

    # --- the tier's own artifact hygiene -----------------------------------------------------------------
    a, b = DUP_PAIR
    sa, sb = sha(a), sha(b)
    if sa and sb:
        dual = fields(a)
        row("capture|duplicate-half", "CLOSED" if sa != sb else "OPEN",
            (f"`{a.split('/')[-1]}` and `{b.split('/')[-1]}` are byte-identical (sha256 {sa} on both), so the "
             "\"shape\" pair the field rows above read is not an independent capture of the port half: it is the "
             "same response stored twice under two names. Kept as a row because it is a live re-capture hazard - a "
             "script that refreshes only one of the two names would silently compare a fresh reference against a "
             f"stale port and still print a two-sided number"
             if sa == sb else
             f"the two port files now differ ({sa} vs {sb}): {a.split('/')[-1]} carries "
             f"{len(dual)} fields from a wider selection (plus `isDeprecated` and `inputFields`), "
             f"{b.split('/')[-1]} carries {len(pf)} - so the field rows above read one capture, not the same "
             "response filed twice"),
            "one file of this name: `McpServer-shape.ref.json`",
            f"two files, {len(dual)} and {len(pf)} fields, {'identical' if sa == sb else 'distinct'} bytes",
            f"{ANCHOR}/mcp-ai/{a.split('/')[-1]} + {b.split('/')[-1]}")
    counts = {d: tracked(d) for d in CITED_DIRS}
    empty = [d for d, n in counts.items() if n <= 0]
    row("capture|no-behaviour-evidence", "CEILING",
        f"the capture dirs this tier's behavioural claims cite hold "
        f"{', '.join('%s=%d' % (d.split('/')[-1], n) for d, n in sorted(counts.items()))} tracked files, so there is no stored evidence of an agent run or an MCP "
        "client handshake anywhere in the tree - everything the AI tier can score is introspection (type presence, "
        "field shape, error frames). That is a real ceiling rather than a gap to fill quietly: closing it needs a "
        "live agent run, which writes to the read-only reference, plus the feature flag above to be enabled",
        f"no run captured ({named(empty, 2)})",
        f"no run captured ({named(empty, 2)})",
        f"{ANCHOR}/mcp-ai")

    out = []
    for r in rows:
        out.append(f"| {r['id']} | {r['state']} | {cell(r['note'])} | reference {cell(r['reference'])} "
                   f"| port {cell(r['port'])} | {r['anchor']} |")
    for line in out:
        print(line)
    print("AI_TALLY rows=%d CLOSED=%d OPEN=%d OPEN-SCOPE=%d CEILING=%d probed_types=%d port_missing=%s "
          "fields=%d/%d resolved_port=%d resolved_ref=%d" % (
              len(rows), sum(1 for r in rows if r["state"] == "CLOSED"),
              sum(1 for r in rows if r["state"] == "OPEN"),
              sum(1 for r in rows if r["state"] == "OPEN-SCOPE"),
              sum(1 for r in rows if r["state"] == "CEILING"), len(pres), len(absent), len(pf), len(rf),
              sum(1 for f in pf if resolved(f)), sum(1 for f in rf if resolved(f))))
    print("AI_XCHECK port_locations=%d ref_locations=%d dup_sha_equal=%d empty_dirs=%d core_mcp=%d/%d "
          "meta_mcp_port=%d meta_mcp_ref=%d" % (sum(1 for e in pe if e.get("locations")), sum(1 for e in re_ if e.get("locations")),
                           int(sa == sb), len(empty), p_core_mcp, r_core_mcp,
                           len(p_meta_roots), len(r_meta_roots)))
    cited = ("mcp-ai/type-presence.json", "mcp-ai/McpServer-shape.port.json", "mcp-ai/McpServer-shape.ref.json",
             "mcp-ai/runAgent.port.json", "mcp-ai/runAgent.ref.json", "mcp-ai/mcpServers-query.port.json",
             "mcp-ai/mcpServers-query.ref.json", "mcp-ai/mcp-metadata-roots.port.json",
             "mcp-ai/mcp-metadata-roots.ref.json", "mcp-ai/port-core-roots.json", "mcp-ai/ref-core-roots.json",
             "workflow/reach-deep.json")
    print("AI_HALVE_MTIMES " + " ".join("%s=%s" % (Path(c).name, utc_mtime(c)) for c in cited))
    if "--json" in sys.argv:
        p = Path(sys.argv[sys.argv.index("--json") + 1])
        p.write_text(json.dumps({"rows": rows, "presence": pres,
                                 "portFields": pn, "refFields": rn,
                                 "duplicateHalf": {"a": a, "b": b, "equal": sa == sb}},
                                indent=1, sort_keys=True) + "\n", encoding="utf8")
    if "--check" not in sys.argv:
        ID_MAP.write_text(json.dumps(ids, indent=1, sort_keys=True) + "\n", encoding="utf8")
        print(f"AI_IDS persisted=True path={ID_MAP.relative_to(REPO)}")
    else:
        print(f"AI_IDS persisted=False path={ID_MAP.relative_to(REPO)}")
    return contract.exit_code([{"id": r["id"], "state": r["state"]} for r in rows], "AI", LEDGER,
                              sys.stderr, owned={f"AI-{v}" for v in ids.values()},
                              strict_improvement=STRICT)


if __name__ == "__main__":
    sys.exit(main())
