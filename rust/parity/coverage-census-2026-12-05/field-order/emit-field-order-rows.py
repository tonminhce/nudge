#!/usr/bin/env python3
"""FO instrument: score the metadata field-ORDER tier as ledger rows, offline, from tracked captures.

Why this file exists: the ledger carried CC-30 as "one mechanism, 10 names" - a count taken from the twelve
types a single batch had happened to register. The two fresh halves this instrument reads show the same
mechanism on **294 type/plane pairs** (190 OBJECT `fields` + 104 INPUT_OBJECT `inputFields`), and CC-30's
stated cause ("every field list is stored as a `BTreeMap` or built with a `.sort()`") is not what the tree
does: of the eleven `.sort*` call sites in `selection.rs`, seven are inside `mod tests` and the four outside
it all build SUGGESTION or validation lists (`known_type_names`, `enum_suggestion`, `did_you_mean`,
`union_fragment_suggestion`), none of them on a TYPE field-list path. `type_fields_answer` emits
`fields.to_vec()` - the order the static registry array is WRITTEN in - so a type's alphabetical output is
authored, not sorted at runtime. The ROOTS are the exception and they are named as one: `roots_of_kind` in
`operation_kind.rs` merges `ROOT_KINDS` with `service::STUB_ROOTS` and sorts the result, so `Mutation`/`Query`
order cannot be fixed by authoring a table - it needs that sort removed. Both facts are re-measured here every
batch: the pair counts from the captures, the sort inventory from the source, the root path from its own file.

Because the order is authored, a lane editing `TYPE_REGISTRY` / `INPUT_TYPES` changes the answer WITHOUT
changing either capture. The `halves-vs-registry` row therefore compares the halves' `capturedAt` against the
newest commit that touched either const span (`git log -L`, falling back to file-level provenance), and prints
the source-side projection - how many of the walked lists the authored order now equals. That projection is
DERIVED from the tree, never a contract: it can say an order row is stale, it cannot close one.

Sources read (all tracked, no server, no token, no database):
  field-order/ref-field-order.json   480 shared names, reference `/metadata`, captured 2026-12-06 in one window
  field-order/port-field-order.json  the same names on the port, same window, same single-root `__type(name:)` shape

Each half also carries the aggregate-path reading (`__schema{types{fields}}`) and the root field counts with
and without `includeDeprecated`, because those are the two ways this tier's numbers could silently stop
comparing like-for-like.

Exit contract (shared with KS/MO/PR, implemented in ../parity_row_contract.py): 0 = nothing moved,
1 = a row the published ledger scores CLOSED measures open, 2 = could not judge.

Usage: python3 rust/parity/coverage-census-2026-12-05/field-order/emit-field-order-rows.py [--json <out>]
                                                                                          [--check] [--ledger <path>]
"""
import calendar
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(HERE.parent))  # the contract module sits one level up, beside ledger-rows.md
import parity_row_contract as contract  # noqa: E402  (not a package import: these run by path)
LEDGER = REPO / "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
if "--ledger" in sys.argv:  # author-only: point the comparison at another copy, to prove rc 1 is reachable
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
REF_ART = HERE / "ref-field-order.json"
PORT_ART = HERE / "port-field-order.json"
ID_MAP = HERE / "fo-row-ids.json"
SELECTION = "rust/crates/server/src/metadata/api/selection.rs"
OPERATION_KIND = "rust/crates/server/src/metadata/api/operation_kind.rs"
ROOT_NAMES = ("Query", "Mutation", "Subscription")
SORT_SITES = re.compile(r"^\s*\w[\w.]*\.sort(_unstable|_by)?\(", re.M)
# The six widest divergent surfaces at capture time, pinned BY NAME rather than recomputed as "top 6":
# a lane that fixes `Mutation` must close FO-4, not rotate the list so the ledger reads `tracked_absent`.
# `Company`/`Person` are not in the walk set at all (the 480 names come from the tracked shape pair), so the
# pins are taken from what both planes actually resolve.
PINNED = [("Mutation", "fields"), ("Query", "fields"), ("Workspace", "fields"),
          ("View", "fields"), ("Application", "fields"), ("UpdateWorkspaceInput", "inputFields")]
WINDOW_SECONDS = 5 * 60


def parse_stamp(text):
    from datetime import datetime
    return datetime.strptime(text, "%Y-%m-%dT%H:%M:%SZ")


def names(side, type_name, plane):
    entry = (side["types"].get(type_name) or {})
    return list(entry.get(plane) or [])


def first_diff(a, b):
    for i, (x, y) in enumerate(zip(a, b)):
        if x != y:
            return i
    return min(len(a), len(b))


def head(lst, n=6):
    return "[" + ", ".join(lst[:n]) + (", ...]" if len(lst) > n else "]")


def main():
    out_json = None
    if "--json" in sys.argv:
        out_json = sys.argv[sys.argv.index("--json") + 1]
    check = "--check" in sys.argv
    for art in (REF_ART, PORT_ART):
        if not art.is_file():
            print(f"FO_LEG_BROKEN={art.name} absent - the tier cannot be judged without both halves")
            return 2
    try:
        ref = json.load(open(REF_ART, encoding="utf8"))
        port = json.load(open(PORT_ART, encoding="utf8"))
    except (OSError, ValueError) as exc:
        print(f"FO_LEG_BROKEN={type(exc).__name__} - not a code verdict")
        return 2
    ids = json.load(open(ID_MAP, encoding="utf8")) if ID_MAP.exists() else {}
    # The mechanism claim is measured from the tree, not remembered: everything between `type_fields_answer`
    # and `introspected_type_ref_answer` is the field-list emission path, and a `.sort` appearing there means
    # the alphabetical order became a runtime sort - which changes what a fix has to touch.
    src = (REPO / SELECTION).read_text(encoding="utf8", errors="replace")
    path_start = src.find("fn type_fields_answer")
    path_stop = src.find("fn introspected_type_ref_answer")
    field_path = src[path_start:path_stop] if -1 not in (path_start, path_stop) and path_stop > path_start else ""
    field_sort_sites = len(re.findall(r"\.sort(?:_unstable|_by)?\(", field_path))
    sort_sites = len(SORT_SITES.findall(src))
    # The root plane has its own emission path, and it is NOT the authored-array one: `roots_of_kind` merges
    # two tables and sorts the result, which is why `Mutation`/`Query` stayed alphabetical through the whole
    # registry reorder. Read the function from the tree every run so the row cannot quote a rotted line.
    ok_src = ""
    if (REPO / OPERATION_KIND).is_file():
        ok_src = (REPO / OPERATION_KIND).read_text(encoding="utf8", errors="replace")
    fn_start = ok_src.find("pub fn roots_of_kind(")
    fn_body = ok_src[fn_start:ok_src.find("\n}", fn_start)] if fn_start >= 0 else ""
    root_path_sort_sites = len(re.findall(r"\.sort(?:_unstable|_by|_by_key)?\(", fn_body))
    sort_m = re.search(r"^\s*(\w[\w.]*\.sort(?:_unstable|_by|_by_key)?)\(", fn_body, re.M)
    roots_sort_stmt = sort_m.group(1) if sort_m else "(no sort in roots_of_kind)"
    roots_sort_line = (ok_src.count("\n", 0, fn_start + sort_m.start()) + 1) if fn_start >= 0 and sort_m else 0
    # Does the root answer come from an authored declaration table, or from the sorted merge itself? That is
    # the difference between "no registry edit can close this" and "the reorder closed it and a sort remains in
    # the tail". Read it from the function body every run, never from this file's own prose.
    root_authored_ref = "root_declaration_order(" in fn_body
    _d = ok_src.find("fn root_declaration_order(")
    root_authored_line = (ok_src.count("\n", 0, _d) + 1) if _d >= 0 else 0

    def line_of(needle):
        """Resolve an anchor to its CURRENT line, so the region never publishes a number that rotted."""
        pos = src.find(needle)
        return src.count("\n", 0, pos) + 1 if pos != -1 else 0

    anchors = {
        "type_fields": line_of("fn type_fields_answer"),
        "input_fields": line_of("fn input_fields_answer"),
        "vec_emit": line_of("let mut names: Vec<&'static str> = fields.to_vec();"),
        "ref_answer": line_of("fn introspected_type_ref_answer"),
        "schema_answer": line_of("fn introspection_schema_answer"),
        "include_dep": line_of("let keep = include_deprecated(selection);"),
    }
    missing_anchors = [k for k, v in anchors.items() if not v]

    def const_span(decl):
        """(first_line, last_line) of a const array literal, or None if the declaration moved."""
        i = src.find(decl)
        if i < 0:
            return None
        close = src.find("\n];", i)
        if close < 0:
            return None
        return (src.count("\n", 0, i) + 1, src.count("\n", 0, close) + 1)

    def newest_order_touch(spans):
        """The newest commit that changed a line INSIDE one of `spans`, as (sha, epoch, method).

        `git log -L<start>,<end>` is the precise question; if it errors (no such range, or the toolchain
        refuses it) fall back to the newest commit touching the file and label the row `file` so the ledger
        says which authority produced it. The fallback over-reports staleness, never under-reports it.
        """
        best = None
        for start, stop in spans:
            try:
                res = subprocess.run(["git", "-C", str(REPO), "log", "-1", "--format=%H %ct",
                                      f"-L{start},{stop}:{SELECTION}"],
                                     capture_output=True, text=True, timeout=180)
            except (OSError, subprocess.SubprocessError):
                return None
            if res.returncode == 0:
                # `git log -L` prints the patch too, so read the header line only.
                parts = res.stdout.splitlines()[0].split() if res.stdout.strip() else []
                if len(parts) >= 2 and parts[1].isdigit():
                    if best is None or int(parts[1]) > best[1]:
                        best = (parts[0], int(parts[1]), "-L")
        if best is None:
            try:
                res = subprocess.run(["git", "-C", str(REPO), "log", "-1", "--format=%H %ct", "--", SELECTION],
                                     capture_output=True, text=True, timeout=180)
            except (OSError, subprocess.SubprocessError):
                return None
            if res.returncode == 0 and res.stdout.strip():
                parts = res.stdout.strip().split()
                best = (parts[0], int(parts[1]), "file")
        return best

    def authored_lists():
        """{(type_name, plane): [field names]} read out of the arrays the emission path returns verbatim."""
        out = {}
        for decl, plane in (("const TYPE_REGISTRY: &[RegistryEntry] = &[", "fields"),
                            ("const INPUT_TYPES: &[InputEntry] = &[", "inputFields")):
            i = src.find(decl)
            if i < 0:
                continue
            close = src.find("\n];", i)
            body = src[i:close] if close > i else src[i:]
            for m in re.finditer(r'\(\s*"([A-Za-z0-9_]+)",\s*&\[', body):
                # Scan to the MATCHING bracket: an input entry is `("name", "Type", true, "", None)`, and a
                # non-greedy `[^\]]*` would stop at the first nested `]` and silently shorten the list.
                depth, k = 1, m.end()
                while k < len(body) and depth:
                    if body[k] == "[":
                        depth += 1
                    elif body[k] == "]":
                        depth -= 1
                    k += 1
                inner_text = body[m.end():k - 1]
                inner = re.findall(r'"([^"]+)"', inner_text) if plane == "fields" \
                    else re.findall(r'\(\s*"([^"]+)"', inner_text)
                if inner:
                    out[(m.group(1), plane)] = inner
        return out

    authored = authored_lists()
    projection = {}
    for (type_name, plane), a in authored.items():
        r = names(ref, type_name, plane)
        if not r:
            continue
        b = projection.setdefault(plane, {"comparable": 0, "equal": 0, "still_alpha": 0})
        b["comparable"] += 1
        if list(a) == list(r):
            b["equal"] += 1
        elif list(a) == sorted(a):
            b["still_alpha"] += 1
    next_id = max([0] + [int(v) for v in ids.values()]) + 1
    new_keys = []

    def rid(key):
        nonlocal next_id
        if key not in ids:
            ids[key] = next_id
            new_keys.append(key)
            next_id += 1
        return f"FO-{ids[key]}"

    shared = sorted(set(ref["types"]) & set(port["types"]))
    divergent, setdiffs = [], []
    for n in shared:
        for plane in ("fields", "inputFields"):
            r, p = names(ref, n, plane), names(port, n, plane)
            if not r or not p:
                continue
            if sorted(r) == sorted(p):
                if r != p:
                    divergent.append((n, plane, ref["types"][n]["kind"], p == sorted(p), len(p)))
            elif set(r) != set(p):
                setdiffs.append((n, plane, sorted(set(p) - set(r)), sorted(set(r) - set(p))))
    # One bucket per (kind, plane) pair the walk can actually decide on both sides. `total` counts a type
    # whose list resolves on BOTH planes - a type the port returns null for is not an agreement, so it must
    # not silently lower the divergence rate.
    by_plane = {}
    for n in shared:
        kind = ref["types"][n].get("kind") or port["types"][n].get("kind")
        for plane in ("fields", "inputFields"):
            r, p = names(ref, n, plane), names(port, n, plane)
            if not r or not p:
                continue
            b = by_plane.setdefault(f"{kind}|{plane}", {"total": 0, "div": 0, "order": 0, "members": 0})
            b["total"] += 1
            if r != p:
                b["div"] += 1
                # A list that disagrees because a name is missing is NOT an order divergence, and counting
                # it as one makes the plane row say "different order" while the tier row says zero.
                if sorted(r) == sorted(p):
                    b["order"] += 1
                else:
                    b["members"] += 1

    rows = []
    compared = sum(b["total"] for b in by_plane.values())
    alpha = sum(1 for x in divergent if x[3])
    rows.append({
        "id": rid("tier"), "key": "tier", "state": "CLOSED" if not divergent else "OPEN",
        "note": f"{len(divergent)} of {compared} type/plane field lists come back in a different ORDER than "
                f"the reference ({alpha} of them are the port answering alphabetically), and the TYPE "
                f"emission path carries {field_sort_sites} runtime sort(s) - so a type's order is the order "
                f"the registry arrays are written in (the ROOT lists are separate: {root_path_sort_sites} "
                f"runtime sort at `operation_kind:{roots_sort_line}`)"
                + ("" if field_path else " (anchor missing, so the mechanism is UNVERIFIED this run)"),
        "reference": f"{len(shared)} shared names walked, {head(names(ref, 'User', 'fields'))}",
        "port": f"{port['entryCount']} of {ref['entryCount']} names resolve on the port, "
                f"{head(names(port, 'User', 'fields'))}",
        "anchor": f"{SELECTION}:{anchors['vec_emit']} `type_fields_answer` emits `fields.to_vec()` "
                f"(registry array order), {sort_sites} `.sort` sites elsewhere in the file",
    })
    for bucket in ("OBJECT|fields", "INPUT_OBJECT|inputFields"):
        kind, plane = bucket.split("|")
        b = by_plane.get(bucket, {"total": 0, "div": 0, "order": 0, "members": 0})
        rows.append({
            "id": rid(f"plane:{bucket}"), "key": f"plane:{bucket}",
            "state": "CLOSED" if b["div"] == 0 else "OPEN",
            "note": f"every {kind} `{plane}` list that both planes resolve agrees with the reference, in "
                    f"members and in order (a member-set disagreement counts here too and is pinned "
                    f"individually by its own id below, so it is never reported as an order gap)",
            "reference": f"{b['total']} {kind} types resolvable on both sides",
            "port": f"{b['order']} of {b['total']} differ by ORDER, {b['members']} by MEMBERS",
            "anchor": f"{SELECTION}:{anchors['type_fields']} `type_fields_answer` / "
                    f":{anchors['input_fields']} `input_fields_answer`",
        })
    for type_name, plane in PINNED:
        r, p = names(ref, type_name, plane), names(port, type_name, plane)
        if not r or not p:
            rows.append({"id": rid(f"type:{type_name}|{plane}"), "key": f"type:{type_name}|{plane}",
                         "state": "CEILING",
                         "note": f"`{type_name}.{plane}` is not resolved in both tracked halves, so the "
                                 f"comparison cannot be asked this run",
                         "reference": f"{len(r)} names" if r else "(absent from the reference half)",
                         "port": f"{len(p)} names" if p else "(absent from the port half)",
                         "anchor": f"{SELECTION}:{anchors['ref_answer']} `introspection_type_answer` path"})
            continue
        same = r == p
        if type_name in ROOT_NAMES:
            # The roots have their own emission path, and whether a registry edit can close the row depends on
            # what that path returns: an authored declaration table, or the sorted merge of the two tables.
            cause = (f"the published list is authored by `root_declaration_order` "
                     f"(`{OPERATION_KIND}:{root_authored_line}`) filtered by the tables' membership, so the "
                     f"surviving `{roots_sort_stmt}` at `:{roots_sort_line}` only orders the tail the table "
                     f"does not name" if root_authored_ref else
                     f"this function consults no authored declaration table, so `{roots_sort_stmt}` at "
                     f":{roots_sort_line} IS the answer and no registry edit can close this row")
            rows.append({
                "id": rid(f"type:{type_name}|{plane}"), "key": f"type:{type_name}|{plane}",
                "state": "CLOSED" if same else "OPEN",
                "note": f"`{type_name}.{plane}` order - first differing index {first_diff(r, p)} of {len(r)}; "
                        f"members agree ({len(set(r) & set(p))} of {len(r)} shared, {len(p)} served); {cause} "
                        f"- port list alphabetical={p == sorted(p)}, reference alphabetical={r == sorted(r)}",
                "reference": head(r), "port": head(p),
                "anchor": f"{OPERATION_KIND}:{roots_sort_line} `roots_of_kind` merges `ROOT_KINDS` + "
                          f"`service::STUB_ROOTS` then `{roots_sort_stmt}` ({root_path_sort_sites} runtime "
                          f"sort(s) in the function)",
            })
            continue
        rows.append({
            "id": rid(f"type:{type_name}|{plane}"), "key": f"type:{type_name}|{plane}",
            "state": "CLOSED" if same else "OPEN",
            "note": f"`{type_name}.{plane}` order - first differing index {first_diff(r, p)} of {len(r)}",
            "reference": head(r), "port": head(p),
            "anchor": f"{SELECTION}:{anchors['vec_emit']} (object emission) / "
                    f":{anchors['input_fields']} (input emission)",
        })
    divergent_pairs = {(n, pl) for n, pl, *_ in divergent}
    pinned_div = sum(1 for t, pl in PINNED if (t, pl) in divergent_pairs)
    rest = len(divergent) - pinned_div
    rows.append({
        "id": rid("residue"), "key": "residue",
        "state": "CLOSED" if rest <= 0 else "OPEN",
        "note": f"the remaining {max(rest, 0)} divergent pairs, not individually pinned",
        "reference": f"{len(shared)} shared names walked",
        "port": f"{len(divergent)} divergent pairs in total",
        "anchor": f"field-order/ref-field-order.json + port-field-order.json",
    })
    non_alpha = [x for x in divergent if not x[3]]
    for n, plane, kind, _is_alpha, cnt in non_alpha:
        rows.append({
            "id": rid(f"non-alphabetical:{n}|{plane}"), "key": f"non-alphabetical:{n}|{plane}",
            "state": "OPEN",
            "note": f"`{n}.{plane}` is the one divergent list on the port that is not even alphabetical, so "
                    f"fixing the authored order alone does not close it - a second mechanism",
            "reference": head(names(ref, n, plane)), "port": head(names(port, n, plane)),
            "anchor": f"{SELECTION}:{anchors['type_fields']} `TYPE_REGISTRY` entry for `{n}`",
        })
    for n, plane, extra, missing in setdiffs:
        rows.append({
            "id": rid(f"set-diff:{n}|{plane}"), "key": f"set-diff:{n}|{plane}", "state": "OPEN",
            "note": f"`{n}.{plane}` differs by MEMBERS, not order (port +{len(extra)} / -{len(missing)})",
            "reference": f"ref_only={' '.join(missing[:4]) or '(none)'} ({len(names(ref, n, plane))} fields)",
            "port": f"port_only={' '.join(extra[:4]) or '(none)'} ({len(names(port, n, plane))} fields)",
            "anchor": f"{SELECTION}:{anchors['input_fields']} `INPUT_TYPES` entry for `{n}`",
        })
    rf, pf = ref["schemaNestedAggregate"], port["schemaNestedAggregate"]
    agg_open = pf["entriesWithResolvedFields"] < rf["entriesWithResolvedFields"]
    rows.append({
        "id": rid("aggregate-path"), "key": "aggregate-path",
        "state": "OPEN" if agg_open else "CLOSED",
        "note": "the aggregate `__schema{types{fields}}` walk resolves nothing on the port, so this tier is "
                "only measurable as one `__type(name:)` round-trip per type",
        "reference": f"{rf['entriesWithResolvedFields']}/{rf['typesListed']} types list fields, "
                     f"{rf['entriesWithResolvedInputFields']} list inputFields",
        "port": f"{pf['entriesWithResolvedFields']}/{pf['typesListed']} types list fields, "
                f"{pf['entriesWithResolvedInputFields']} list inputFields",
        "anchor": f"{SELECTION}:{anchors['schema_answer']} `introspection_schema_answer`",
    })
    delta = abs((parse_stamp(ref["capturedAt"]) - parse_stamp(port["capturedAt"])).total_seconds())
    rows.append({
        "id": rid("capture-window"), "key": "capture-window",
        "state": "CLOSED" if delta <= WINDOW_SECONDS else "OPEN",
        "note": "instrument property: the two halves are contemporaneous, so a row here is a two-sided "
                "reading and not a port answer compared against last week's reference",
        "reference": f"capturedAt {ref['capturedAt']}", "port": f"capturedAt {port['capturedAt']}",
        "anchor": "field-order/README.md capture recipe",
    })
    # The halves are a snapshot of an AUTHORED array. A lane that reorders `TYPE_REGISTRY` converges this
    # tier without touching either capture, so the capture's own age against `git` is the only thing that
    # tells a real closure from a stale reading.
    tr_span = const_span("const TYPE_REGISTRY: &[RegistryEntry] = &[")
    it_span = const_span("const INPUT_TYPES: &[InputEntry] = &[")
    touch = newest_order_touch([s for s in (tr_span, it_span) if s])
    cap_epoch = max(calendar.timegm(parse_stamp(ref["capturedAt"]).timetuple()),
                    calendar.timegm(parse_stamp(port["capturedAt"]).timetuple()))
    oj = projection.get("fields", {"comparable": 0, "equal": 0, "still_alpha": 0})
    ip = projection.get("inputFields", {"comparable": 0, "equal": 0, "still_alpha": 0})
    projection_line = (f"projection objects {oj['equal']}/{oj['comparable']} equal "
                       f"({oj['still_alpha']} still alphabetical), inputs {ip['equal']}/{ip['comparable']} "
                       f"equal ({ip['still_alpha']} still alphabetical)")
    if not touch:
        rows.append({
            "id": rid("halves-vs-registry"), "key": "halves-vs-registry", "state": "CEILING",
            "note": "the tier cannot ask when the authored arrays last moved, so it cannot tell a converged "
                    "order from a stale capture - reason: `git log -L` returned nothing and no const span "
                    f"resolved (TYPE_REGISTRY {tr_span}, INPUT_TYPES {it_span})",
            "reference": f"halves captured {ref['capturedAt']} / {port['capturedAt']}",
            "port": f"{len(authored)} authored lists parsed; {projection_line}",
            "anchor": f"{SELECTION} const declarations (span unresolved)",
        })
    else:
        stale = cap_epoch < touch[1]
        rows.append({
            "id": rid("halves-vs-registry"), "key": "halves-vs-registry",
            "state": "OPEN-EVIDENCE" if stale else "CLOSED",
            "note": ("the tracked halves predate the newest change inside the authored field lists "
                     f"(`{touch[0][:8]}`, {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime(touch[1]))}, read "
                     f"by `git log {touch[2]}`) by {(touch[1] - cap_epoch) // 60} min, so the order rows here "
                     "describe a tree that has since been reordered - the projection below says how far it "
                     "moved and is DERIVED, so it closes nothing") if stale else
                    ("instrument property: both halves are newer than the last change inside the authored "
                     f"field lists (`{touch[0][:8]}` via `git log {touch[2]}`), so an order row here is a "
                     "reading of this tree and not of a superseded one"),
            "reference": f"halves captured {ref['capturedAt']} / {port['capturedAt']}",
            "port": f"authored order last changed {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime(touch[1]))}; "
                    f"{projection_line}",
            "anchor": f"{SELECTION}:{tr_span[0] if tr_span else 0} `TYPE_REGISTRY` / "
                      f":{it_span[0] if it_span else 0} `INPUT_TYPES`",
        })
    roots = sorted(set(ref["rootFieldCounts"]) | set(port["rootFieldCounts"]))
    asym = [r for r in roots if ref["rootFieldCounts"].get(r) != port["rootFieldCounts"].get(r)]
    rows.append({
        "id": rid("deprecated-symmetry"), "key": "deprecated-symmetry",
        "state": "CLOSED" if not asym else "OPEN",
        "note": "instrument property: `includeDeprecated` moves the same number of root fields on both "
                "planes, so the order comparison is not filtered on one side only",
        "reference": ", ".join(f"{r} {ref['rootFieldCounts'].get(r, {}).get('withoutDeprecated')}->"
                               f"{ref['rootFieldCounts'].get(r, {}).get('withDeprecated')}" for r in roots),
        "port": ", ".join(f"{r} {port['rootFieldCounts'].get(r, {}).get('withoutDeprecated')}->"
                          f"{port['rootFieldCounts'].get(r, {}).get('withDeprecated')}" for r in roots),
        "anchor": f"{SELECTION}:{anchors['include_dep']} `include_deprecated(selection)`",
    })
    # A CONDITIONAL row (`non-alphabetical:*`, `set-diff:*`) stops being emitted the moment its mechanism
    # disappears, and then it vanishes from the published ledger with no movement line at all: the contract
    # compares against the lane region, which the previous splice already dropped it from, so `tracked_absent`
    # reads 0 while an id the map still holds stops scoring. Measured on `d59ff449`: `FO-11` left the region,
    # the map kept `non-alphabetical:UserWorkspace|fields` -> 11, and `FO_MOVEMENT` printed 0 for everything.
    # The mechanism is still answerable from the same two halves, so the row is kept and ANSWERED instead of
    # deleted - CLOSED when the pair now agrees, OPEN when it still does not, CEILING when this window cannot
    # resolve the pair (a lost reading, never a pass).
    emitted_keys = {r["key"] for r in rows}
    re_emitted = []
    for key, num in sorted(ids.items(), key=lambda kv: kv[1]):
        if key in emitted_keys:
            continue
        fam, sep, pair = key.partition(":")
        if not sep or fam not in ("non-alphabetical", "set-diff") or "|" not in pair:
            continue
        n, pl = pair.split("|", 1)
        r, p = names(ref, n, pl), names(port, n, pl)
        re_emitted.append(f"FO-{num}")
        if not r or not p:
            rows.append({
                "id": rid(key), "key": key, "state": "CEILING",
                "note": f"this id was filed for `{n}.{pl}` diverging by {'MEMBERS' if fam == 'set-diff' else 'ORDER'}; "
                        f"the pair is no longer resolved on both planes, so the divergence can be neither "
                        f"re-observed nor dismissed this window",
                "reference": f"{len(r)} names" if r else "(absent from the reference half)",
                "port": f"{len(p)} names" if p else "(absent from the port half)",
                "anchor": f"{SELECTION}:{anchors['type_fields'] or 0} `type_fields_answer`",
            })
            continue
        agree = set(r) == set(p) if fam == "set-diff" else r == p
        rows.append({
            "id": rid(key), "key": key, "state": "CLOSED" if agree else "OPEN",
            "note": (f"`{n}.{pl}` was filed as the divergence that an authored-order fix alone would not clear; "
                     + (f"this window measures the member SETS equal ({len(r)} ref / {len(p)} port, "
                         f"{len(set(r) & set(p))} shared) and the order equal (first differing index "
                         f"{first_diff(r, p)} of {len(r)}) - the second mechanism is gone, measured"
                        if fam == "set-diff" else
                        f"this window measures the lists order-equal (first differing index {first_diff(r, p)} "
                        f"of {len(r)}, members {len(set(r) & set(p))} shared of {len(r)}) - the second "
                        "mechanism is gone, measured")
                    if agree else
                    f"`{n}.{pl}` still diverges after the registry reorder, so this id stays open on its own "
                    f"mechanism"),
            "reference": head(r), "port": head(p),
            "anchor": f"{SELECTION}:{anchors['vec_emit'] or 0} (object emission) / "
                      f":{anchors['input_fields'] or 0} (input emission)",
        })
    rows.sort(key=lambda r: int(r["id"].split("-")[1]))
    for r in rows:
        print(f"| {r['id']} | {r['state']} | {r['note']} | {r['reference']} | {r['port']} | {r['anchor']} |")
    open_n = sum(1 for r in rows if r["state"].startswith("OPEN"))
    print(f"FO_TALLY rows={len(rows)} CLOSED={sum(1 for r in rows if r['state'] == 'CLOSED')} OPEN={open_n} "
          f"CEILING={sum(1 for r in rows if r['state'] == 'CEILING')} pairs_divergent={len(divergent)} "
          f"pairs_walked={len(shared)} member_set_diffs={len(setdiffs)} non_alphabetical={len(non_alpha)} "
          f"selection_sort_sites={sort_sites} field_path_sort_sites={field_sort_sites} "
          f"root_path_sort_sites={root_path_sort_sites} roots_sort_at={OPERATION_KIND}:{roots_sort_line} "
          f"root_authored_table={int(root_authored_ref)}@{root_authored_line}")
    # A missing anchor is not a code verdict: it means `selection.rs` renamed the emission path this tier
    # quotes, so every anchor line number in the region would be a guess.
    print(f"FO_XCHECK shared={len(shared)} ref_only={len(set(ref['types']) - set(port['types']))} "
          f"port_only={len(set(port['types']) - set(ref['types']))} "
          f"window_delta_s={int(delta)} aggregate_resolved_port={pf['entriesWithResolvedFields']} "
          f'anchors_missing={" ".join(missing_anchors) or "(none)"}')
    print(f"FO_IDS map={'would_create' if new_keys and check else 'created'} new={len(new_keys)} "
          f"path={ID_MAP.relative_to(REPO)}")
    # Named so the batch log shows WHY the row count moved: a vanished conditional row used to leave no trace.
    print(f"FO_RETIREMENT re_emitted={len(re_emitted)} ids={','.join(re_emitted) or '(none)'} "
          "note=conditional ids the map still holds are re-emitted with a measured state instead of "
          "dropping out of the tally")
    # The freshness reading belongs in the batch log next to the tally: a tier whose rows were closed against
    # a superseded capture must not be judged without saying so.
    print(f"FO_FRESHNESS authored_lists={len(authored)} const_spans={tr_span}+{it_span} "
          f"touch={'none' if not touch else touch[0][:8]} touch_method={touch[2] if touch else '-'} "
          f"touch_utc={'-' if not touch else time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime(touch[1]))} "
          f"halves_utc={ref['capturedAt']}/{port['capturedAt']} "
          f"halves_stale={int(bool(touch and cap_epoch < touch[1]))} "
          f"object_equal={oj['equal']}/{oj['comparable']} object_alpha_remaining={oj['still_alpha']} "
          f"input_equal={ip['equal']}/{ip['comparable']} input_alpha_remaining={ip['still_alpha']}")
    if new_keys and not check:
        json.dump(ids, open(ID_MAP, "w", encoding="utf8"), indent=2, sort_keys=True)
    if out_json:
        json.dump({"reference": str(REF_ART.relative_to(REPO)), "port": str(PORT_ART.relative_to(REPO)),
                   "capturedAt": {"ref": ref["capturedAt"], "port": port["capturedAt"]},
                   "pairs_divergent": len(divergent), "rows": rows},
                  open(out_json, "w", encoding="utf8"), indent=2)
    return contract.exit_code(rows, "FO", LEDGER, sys.stderr,
                              owned={f"FO-{v}" for v in ids.values()})


sys.exit(main())
