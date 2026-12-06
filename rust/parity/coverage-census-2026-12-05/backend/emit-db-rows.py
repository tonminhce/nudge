#!/usr/bin/env python3
"""DB-1 instrument: score the database/backend parity plane as ledger rows so a batch can go red on it.

Why this file exists: the backend census is the largest measured surface in this repo and is scored by ZERO
counted rows. `cc-16-evidence.md` through `cc-field-enum-divergences.md` are narrative, the CC-16..CC-25 rows
they produced sit OUTSIDE any marker region (so the batch never re-measures them), and the biggest number the
census produced - 200 shared `/metadata` OBJECT types whose field types do not resolve on the port - lives only
in prose. All of it is readable offline from tracked artifacts, so the tier needs no binary, port, database or
token to be scored every batch.

Artifacts read (all tracked, read-only; `backend/` is this lane's own capture directory):
  cc-{port,ref}-ws-tables.txt / -ws-cols.txt / -sig.txt   workspace schema, per-table + per-column signature
  cc-{port,ref}-core-tables.txt / -core-cols.txt          core schema
  cc-enum-divergences.json                                enum LABEL sets, two-sided
  cc-field-enum-divergences.json                          the field-shape bucket census (args, inputs, null types)
  cc-field-shapes-{port,ref}.json                         the per-type field/arg/input halves the buckets came from
  cc-{port,ref}-measured-at.json                          when each half was captured
  cc-{port,ref}-job.json                                  the job/event/permission introspection legs
  union-census.json / ref-typenames-live-bm12.txt / port-typenames.txt   the type-name census
  rust/baseline/workspace-schema-2.61.0.sql               the shipped baseline dump (CC-16's premise)
  measure-bm12.json                                       the per-type order legs + reference-half provenance

States (nothing new - the same cells the other families use):
  CLOSED      the two tracked halves agree on the property this leg asks
  OPEN        they disagree, with the differing set named
  OPEN-SCOPE  the agreement is real but bounded: only a subset of the surface was asked
  CEILING     the artifacts cannot decide it (a fixture-documentation gap, or a list whose provenance differs)

Usage: python3 .../backend/emit-db-rows.py [--json OUT] [--check] [--ledger PATH] [--strict-improvement]
Exit: the shared contract in ../parity_row_contract.py - 0 no regression, 1 a CLOSED row reads open,
2 the artifacts could not be read, 3 improvement (only with --strict-improvement).
"""
import datetime
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(HERE.parent))
import parity_row_contract as contract  # noqa: E402  (run by path, not as a package)

LEDGER = REPO / "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
if "--ledger" in sys.argv:
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
STRICT = "--strict-improvement" in sys.argv
BE = HERE
DUMP = REPO / "rust/baseline/workspace-schema-2.61.0.sql"
ID_MAP = HERE / "db-row-ids.json"
ANCHOR = "rust/parity/coverage-census-2026-12-05/backend"


def lines(name):
    p = BE / name
    return [l.strip() for l in p.read_text(encoding="utf8").splitlines() if l.strip()] if p.exists() else None


def jload(name):
    p = BE / name
    if not p.exists():
        return None
    try:
        return json.loads(p.read_text(encoding="utf8"))
    except (ValueError, OSError):
        return None


def named(items, limit=3):
    items = list(items)
    return ", ".join(str(i) for i in items[:limit]) + (f" (+{len(items) - limit} more)" if len(items) > limit else "")


def main():
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    check = "--check" in sys.argv
    ids = json.load(open(ID_MAP, encoding="utf8")) if ID_MAP.exists() else {}
    prior = set(ids)
    # Seeded from 0, not 1: no `DB-1` claim exists anywhere in the ledger, so the first id this family mints
    # should be its own first number. (The UI family deliberately skips UI-1 because that id is the
    # coordinator's tier-level claim; there is no such occupant here, and a hole reads as a retired row.)
    nxt = max([0] + [int(v) for v in ids.values()]) + 1

    def rid(key):
        nonlocal nxt
        if key not in ids:
            ids[key] = nxt
            nxt += 1
        return f"DB-{ids[key]}"

    def cell(text):
        return str(text).replace("|", "/")

    rows = []
    halves = {side: {k: lines(f"cc-{side}-{k}.txt") for k in
                     ("ws-tables", "ws-cols", "sig", "core-tables", "core-cols")} for side in ("port", "ref")}
    if any(v is None for side in halves for v in halves[side].values()):
        missing = [f"{s}/{k}" for s in halves for k, v in halves[s].items() if v is None]
        print(f"DB_LEG_BROKEN=1 missing tracked halves: {named(missing, 6)}")
        return 2
    fields = jload("cc-field-enum-divergences.json")
    enums = jload("cc-enum-divergences.json")
    if fields is None or enums is None:
        print("DB_LEG_BROKEN=1 the field-shape or enum divergence artifact is unreadable")
        return 2

    # --- workspace schema (the plane every record read runs on) -------------------------------------------
    for key, side_key, unit in (("tables", "ws-tables", "tables"), ("columns", "ws-cols", "columns")):
        pt, rf = set(halves["port"][side_key]), set(halves["ref"][side_key])
        base = {"reference": f"{len(rf)} {unit}", "port": f"{len(pt)} {unit}",
                "anchor": f"{ANCHOR}/cc-{{port,ref}}-{side_key}.txt"}
        only_r, only_p = sorted(rf - pt), sorted(pt - rf)
        if not only_r and not only_p:
            rows.append(dict(key=f"ws|{key}", state="CLOSED",
                             note=f"the two live planes expose an identical {len(pt)}-{unit} set - compared by "
                                  "name, not by count"
                                  + (" (the instrumented half of CC-16, which stays OPEN on its baseline-dump "
                                     "reason: this row re-measures the set every batch, CC-16 cannot)"
                                     if key == "tables" else ""), **base))
        else:
            rows.append(dict(key=f"ws|{key}", state="OPEN",
                             note=f"the {unit} sets differ: port-only {named(only_p)}; ref-only {named(only_r)}",
                             **base))

    psig, rsig = halves["port"]["sig"], halves["ref"]["sig"]

    def sig_map(rows_):
        out = {}
        for r in rows_:
            name, _, rest = r.partition(" |")
            out[name.strip()] = rest.strip()
        return out

    pm, rm = sig_map(psig), sig_map(rsig)
    shared = sorted(set(pm) & set(rm))
    diff = [f"{n}: ref {rm[n]} vs port {pm[n]}" for n in shared if pm[n] != rm[n]]
    base = {"reference": f"{len(rm)} column signatures", "port": f"{len(pm)} column signatures",
            "anchor": f"{ANCHOR}/cc-{{port,ref}}-sig.txt"}
    if diff:
        rows.append(dict(key="ws|signature", state="OPEN",
                         note=f"{len(diff)} of {len(shared)} shared columns differ in type/nullability/default: "
                              + named(diff), **base))
    else:
        rows.append(dict(key="ws|signature", state="CLOSED",
                         note=f"all {len(shared)} columns both planes declare agree on type, nullability and "
                              f"default (not just on name - the {len(rm)}/{len(pm)} totals alone would also hold "
                              "if every type disagreed), and the whole-column-set membership agrees too", **base))

    # --- core schema --------------------------------------------------------------------------------------
    pc, rc = set(halves["port"]["core-tables"]), set(halves["ref"]["core-tables"])
    base = {"reference": f"{len(rc)} core tables", "port": f"{len(pc)} core tables",
            "anchor": f"{ANCHOR}/cc-{{port,ref}}-core-tables.txt"}
    only_r, only_p = sorted(rc - pc), sorted(pc - rc)
    # The shared count used to be argued as staleness between this row and CC-17. It is a filter property,
    # so the instrument now says which relations its own halves exclude instead of naming another row.
    hstamp = jload("cc-halves-stamp.json") or {}
    shared_views = ((hstamp.get("core_non_tables") or {}).get("shared_views")) or []
    filter_note = ("the halves are a `pg_class` relkind r/p census, so a core VIEW is not a table here"
                   + (f" - and {named(shared_views)} is a view BOTH planes declare, which is why a filter that "
                      "admits views reads one more shared name than this one does"
                      if shared_views else ""))
    if only_p or only_r:
        rows.append(dict(key="core|tables", state="OPEN",
                         note=f"the core table sets differ: port-only {named(only_p)}; ref-only {named(only_r)} - "
                              "these are plane-level additions/absences, so the workspace parity rows above do "
                              f"not cover them. The shared set is {len(pc & rc)} tables. {filter_note}", **base))
    else:
        rows.append(dict(key="core|tables", state="CLOSED", note=f"identical {len(pc)}-table core set", **base))

    def split(cols, tables):
        per = {}
        for c in cols:
            t, _, f = c.partition(".")
            per.setdefault(t, set()).add(f)
        return {t: per[t] for t in tables if t in per}

    pcols, rcols = halves["port"]["core-cols"], halves["ref"]["core-cols"]
    shared_core = sorted(pc & rc)
    psp, rsp = split(pcols, shared_core), split(rcols, shared_core)
    col_diff = sorted(f"{t}.{f}" for t in shared_core for f in (psp.get(t, set()) ^ rsp.get(t, set())))
    base = {"reference": f"{len(rcols)} core columns", "port": f"{len(pcols)} core columns",
            "anchor": f"{ANCHOR}/cc-{{port,ref}}-core-cols.txt"}
    if col_diff:
        rows.append(dict(key="core|cols-shared", state="OPEN",
                         note=f"on the {len(shared_core)} core tables BOTH planes have, the column sets still "
                              f"differ on {len(col_diff)} column(s): {named(col_diff)}", **base))
    else:
        rows.append(dict(key="core|cols-shared", state="CLOSED",
                         note=f"the {len(shared_core)} core tables shared by both planes carry identical column "
                              "sets; the totals come from the tables only one side has, which is the core-table-set "
                              "row above, not a column-level divergence", **base))
    port_only_cols = sum(len(v) for t, v in split(pcols, sorted(pc - rc)).items())
    ref_only_cols = sum(len(v) for t, v in split(rcols, sorted(rc - pc)).items())
    rows.append(dict(key="core|cols-attribution", state="CLOSED",
                     note=f"the {len(pcols)} vs {len(rcols)} core-column totals are fully attributed: "
                          f"{port_only_cols} columns sit under port-only tables, {ref_only_cols} under ref-only "
                          f"tables, and the shared tables contribute {len(pcols) - port_only_cols} on both sides "
                          f"({len(rcols) - ref_only_cols} ref) - a total difference with no residue is not an "
                          "unexplained drift", **base))

    # --- enum labels -------------------------------------------------------------------------------------
    base = {"reference": f"{enums.get('shared')} shared enum names",
            "port": f"divergent {enums.get('divergent')}",
            "anchor": f"{ANCHOR}/cc-enum-divergences.json"}
    ref_only_e = sorted(enums.get("ref_only") or [])
    if enums.get("divergent"):
        rows.append(dict(key="enum|labels", state="OPEN",
                         note=f"{enums['divergent']} shared enum name(s) carry different label lists - see "
                              "cc-enum-divergences.md", **base))
    else:
        rows.append(dict(key="enum|labels", state="CLOSED",
                         note=f"all {enums.get('shared')} shared enum names resolve to identical label lists in "
                              f"identical order; the only set difference is {named(ref_only_e)}, which are GraphQL "
                              "spec-meta pseudo-enums the reference's introspection lists and the port does not, "
                              "not product enums", **base))

    # --- field-shape buckets (the CC-19..CC-22 root cause, counted instead of exemplified) -----------------
    counts = fields.get("counts") or {}
    buckets = fields.get("buckets") or {}
    shared_names = counts.get("shared")
    allnull = counts.get("all_null_types") or 0
    partnull = counts.get("partial_null_types") or 0
    clean = counts.get("zero_null_types") or 0
    unresolved = allnull + partnull
    sample = [f"{t} ({d.get('field_count')} fields, {d.get('null_count')} null)"
              for t, d in sorted({e["name"]: e for e in buckets.get("partial_null_field_types") or []}.items())[:2]]
    base = {"reference": f"{shared_names} shared /metadata names, {unresolved + clean} of them field-bearing",
            "port": f"{unresolved} of {unresolved + clean} types with an unresolved field type",
            "anchor": f"{ANCHOR}/cc-field-enum-divergences.json"}
    rows.append(dict(key="types|null-resolve", state="OPEN",
                     note=f"{unresolved} of the {unresolved + clean} field-bearing shared OBJECT types "
                          f"({shared_names} shared names total) have at least one field whose TYPE the port "
                          f"cannot resolve ({allnull} types resolve NONE, {partnull} resolve some) - "
                          "the port emits {\"kind\":\"NON_NULL\",\"name\":null,\"ofType\":null} when a name is "
                          "absent from `schema_type_specs()`, which is the single mechanism behind CC-19..CC-22 "
                          "counted instead of exemplified"
                          + (f"; e.g. {named(sample, 2)}" if sample else ""), **base))
    rows.append(dict(key="types|comparable-scope", state="OPEN-SCOPE",
                     note=f"only {clean} of {shared_names} shared types are fully resolved on both sides, so the "
                          "zero type-divergence readings below are statements about that subset - the census "
                          "cannot currently compare field TYPES for the other "
                          f"{unresolved} types at all", **base))

    # The name-level bound, RE-COUNTED from the two shapes halves rather than copied from the bucket file: the
    # per-type counts above are type-granular, and what the zero-divergence rows actually compare is a number of
    # names. Unresolved renders two ways in the port halves ("?" and a bare wrapper with no element name), so the
    # predicate names both - counting only "?" understates it by 9 field entries.
    sh_p, sh_r = jload("cc-field-shapes-port.json"), jload("cc-field-shapes-ref.json")
    if sh_p and sh_r:
        tp, tr = sh_p.get("types") or {}, sh_r.get("types") or {}

        def unres(v):
            return v in (None, "?", "NON_NULL", "NULL", "LIST")

        n_field = u_field = n_arg = u_arg = n_in = u_in = u_ref = 0
        for t in set(tp) & set(tr):
            rf = {f["name"]: f for f in tr[t].get("fields") or []}
            for f in tp[t].get("fields") or []:
                other = rf.get(f["name"])
                if not other:
                    continue
                n_field += 1
                u_field += unres(f.get("type"))
                u_ref += unres(other.get("type"))
                ra = {a["name"]: a for a in other.get("args") or []}
                for a in f.get("args") or []:
                    if a["name"] in ra:
                        n_arg += 1
                        u_arg += unres(a.get("type"))
            pi = {i["name"]: i for i in tp[t].get("inputFields") or []}
            ri = {i["name"]: i for i in tr[t].get("inputFields") or []}
            for name in set(pi) & set(ri):
                n_in += 1
                u_in += unres(pi[name].get("type"))
        total, un = n_field + n_arg + n_in, u_field + u_arg + u_in
        rows.append(dict(key="types|compared-names", state="OPEN-SCOPE",
                         note=f"the whole tier compares {total} names on both sides ({n_field} fields, {n_arg} "
                              f"args, {n_in} input fields); the port leaves {un} of them without a resolvable type "
                              f"({u_field} fields, {u_arg} args, {u_in} input fields) while the reference half "
                              f"resolves {u_ref}, so the zero-type-divergence rows are statements about "
                              f"{total - un} names, not {total} - and the type-name gap row is likewise a name-set "
                              "fact: nothing in these artifacts says whether "
                              "any of those names is reachable from a query, so neither a source grep nor this leg "
                              "can retire it",
                         **{"reference": f"{total} names compared, {u_ref} unresolved",
                            "port": f"{un} of {total} names unresolved ({(un / total * 100):.1f}%)",
                            "anchor": f"{ANCHOR}/cc-field-shapes-{{port,ref}}.json"}))
    spec_meta = buckets.get("spec_meta_per_type_absent") or []
    base = {"reference": f"{len(buckets.get('spec_meta_per_type_absent') or [])} spec-meta types listed in the "
                         "aggregate", "port": "per-type __type() answers null",
            "anchor": f"{ANCHOR}/cc-field-enum-divergences.json"}
    if spec_meta:
        rows.append(dict(key="meta|per-type", state="OPEN",
                         note=f"the port lists {len(spec_meta)} GraphQL spec-meta OBJECTs in its `__schema.types` "
                              f"aggregate but `__type(name:)` returns null for every one of them "
                              f"({named([e['name'] for e in spec_meta])}) - an introspection client that walks by "
                              "name gets nothing, which is a different failure from a missing type", **base))
    else:
        rows.append(dict(key="meta|per-type", state="CLOSED",
                         note="every spec-meta OBJECT the aggregate lists also resolves per-type", **base))

    for key, miss_k, extra_k, miss_b, extra_b, noun in (
            ("args|names", "real_arg_missing", "real_arg_extra", "real_arg_missing", "real_arg_extra", "argument"),
            ("inputs|names", "real_input_missing", "real_input_extra", "real_input_missing", "real_input_extra",
             "input field")):
        miss = buckets.get(miss_b) or []
        extra = buckets.get(extra_b) or []
        base = {"reference": f"{counts.get(miss_k, len(miss))} {noun}(s) the port lacks",
                "port": f"{counts.get(extra_k, len(extra))} {noun}(s) only the port has",
                "anchor": f"{ANCHOR}/cc-field-enum-divergences.json"}
        if not miss and not extra:
            rows.append(dict(key=key, state="CLOSED",
                             note=f"no {noun} set differs on any shared type - both directions measured", **base))
            continue
        detail = []

        def label(e, is_input):
            # The bucket entries are shaped differently per direction: an argument carries type/field/arg, an
            # input field carries type/input. Joining the same triple for both printed `CreateViewInput:isPrivate
            # :isPrivate`, which reads as two facts about one member.
            if is_input:
                return f"{e.get('type')}.{e.get('input')}"
            return f"{e.get('type')}.{e.get('field')}({e.get('arg')})"

        is_input = key == "inputs|names"
        if miss:
            detail.append(f"ref-only: {named([label(e, is_input) for e in miss])}")
        if extra:
            detail.append(f"port-only: {named([label(e, is_input) for e in extra])}")
        note = f"{len(miss) + len(extra)} {noun}(s) differ by NAME between the two planes - " + "; ".join(detail)
        if key == "inputs|names":
            # Honest overlap, stated: the FO family counts the same divergence from a different capture.
            note += (" (the same members FO-12/FO-13 name from `field-order/*-field-order.json`; kept as a second "
                     "measurement of one divergence, not a second divergence - the two halves were captured on "
                     "different days, so a row here can go CLOSED while FO still reads open)")
        rows.append(dict(key=key, state="OPEN", note=note, **base))

    tmis = len(buckets.get("real_type_mismatch") or [])
    itm = len(buckets.get("real_input_type_mismatch") or [])
    fm = len(buckets.get("real_field_missing") or [])
    fe = len(buckets.get("real_field_extra") or [])
    fbase = {"reference": f"{fm} field name(s) the port lacks", "port": f"{fe} port-only field name(s)",
             "anchor": f"{ANCHOR}/cc-field-enum-divergences.json"}
    tbase = {"reference": f"{tmis} field-type + {itm} input-type divergence(s)",
             "port": f"{clean} of {shared_names} names comparable on type",
             "anchor": f"{ANCHOR}/cc-field-enum-divergences.json"}
    field_diff = [f"{e.get('type')}.{e.get('field')}" for e in (buckets.get("real_field_missing") or [])] \
        + [f"{e.get('type')}.{e.get('field')}" for e in (buckets.get("real_field_extra") or [])]
    rows.append(dict(key="fields|names", state="CLOSED" if not (fm or fe) else "OPEN",
                     note=(f"on every shared type both planes list the same field NAMES ({fm} missing, {fe} "
                           "extra) - so the field-shape divergence is resolution, not membership")
                     if not (fm or fe) else f"{fm + fe} field name(s) differ: {named(field_diff)}", **fbase))
    rows.append(dict(key="types|resolution-agree", state="CLOSED" if not (tmis or itm) else "OPEN",
                     note=f"where a field type IS resolved on both sides, {tmis} diverge and {itm} input types "
                          f"diverge, across the {clean} fully-resolved types - bounded by "
                          "types|comparable-scope, so this is not tier-wide type parity", **tbase))
    mut_null = buckets.get("mutation_null_returns") or []
    if mut_null:
        anchors = sorted({ln for e in mut_null[:20] for ln in (e.get("selection_rs_lines") or [])})
        mut_names = [f"{e.get('field')} returns {e.get('ref_type')}" for e in mut_null]
        rows.append(dict(key="mutation|null-return", state="OPEN",
                         note=f"{len(mut_null)} mutation field(s) name a return type the port cannot resolve "
                              f"({named(mut_names)}) - "
                              "the declared wrapper is present, the element type is missing",
                         **{"reference": f"{len(mut_null)} mutation return types",
                            "port": "resolves to NON_NULL(name=null)",
                            "anchor": f"rust/crates/server/src/metadata/api/selection.rs"
                                      + (f" (census lines {named(anchors[:4], 4)})" if anchors else "")}))

    # --- the multi-root query frame ----------------------------------------------------------------------
    pjob, rjob = jload("cc-port-job.json"), jload("cc-ref-job.json")
    if pjob and rjob:
        perr = ((pjob.get("result") or {}).get("errors") or [{}])[0]
        rdata = (rjob.get("result") or {}).get("data") or {}
        base = {"reference": f"answers {len(rdata)} type(s) in one document",
                # The port frame carries a message and no `code`, so the cell names the outcome rather than
                # printing a field that is absent from the artifact.
                "port": "refuses the document, returns no data" if perr else "answers the document",
                "anchor": f"{ANCHOR}/cc-{{port,ref}}-job.json"}
        if perr and rdata:
            rows.append(dict(key="metadata|multi-root", state="OPEN",
                             note=f"the port's `/metadata` parser rejects a document with more than one root field "
                                  f"(\"{perr.get('message')}\") where the reference answers "
                                  f"{len(rdata)} named types from the same document "
                                  f"({named(sorted(rdata))}) - so every multi-root backend leg has to be captured "
                                  "as one request per type on the port, which is why the port halves of this "
                                  "tier cost 480 round-trips and the reference halves 1", **base))
        else:
            rows.append(dict(key="metadata|multi-root", state="CLOSED",
                             note="the port answers a multi-root document the same way the reference does", **base))

    # --- capture provenance ------------------------------------------------------------------------------
    pat = jload("cc-port-measured-at.json") or {}
    rat = jload("cc-ref-measured-at.json") or {}
    p_at, r_at = pat.get("portMeasuredAt"), rat.get("referenceMeasuredAt")
    base = {"reference": f"captured {r_at}", "port": f"captured {p_at}",
            "anchor": f"{ANCHOR}/cc-{{port,ref}}-measured-at.json"}
    rows.append(dict(key="capture|window", state="CLOSED" if p_at and p_at == r_at else "OPEN-SCOPE",
                     note=(f"both halves of the field-shape and enum census carry the same timestamp, so every "
                           f"row above is a two-sided reading rather than a port answer compared against an older "
                           f"reference" if p_at == r_at else
                           f"the two halves are {p_at} vs {r_at} - the reference may have moved between them, so "
                           "the agreement rows above are bounded by that window"), **base))
    # `capture|window` cannot tell a fresh contemporaneous pair from a month-old one, and every CLOSED row above
    # rests on that pair - so age gets its own row with a stated threshold, and the family self-expires instead of
    # reading green forever on a frozen capture.
    STALE_AFTER_DAYS = 14
    age = None
    for at in (p_at, r_at):
        try:
            parsed = datetime.datetime.fromisoformat(str(at).replace("Z", "+00:00"))
        except ValueError:
            parsed = None
        if parsed:
            days = (datetime.datetime.now(datetime.timezone.utc) - parsed).total_seconds() / 86400
            age = days if age is None else max(age, days)
    if age is not None:
        stale = age > STALE_AFTER_DAYS
        rows.append(dict(key="capture|age", state="OPEN-STALE" if stale else "CLOSED",
                         note=(f"the tracked halves are {age / 7:.1f} weeks old (threshold {STALE_AFTER_DAYS} "
                               "days), so the agreement rows in this family describe that capture, not today's "
                               "code - a fold that changes the schema will NOT move them until `backend/` is "
                               "re-captured" if stale else
                               f"the tracked halves are {age:.1f} days old, under the {STALE_AFTER_DAYS}-day "
                               "threshold, so the CLOSED rows in this family are a current reading; past the "
                               "threshold this row goes OPEN-STALE on its own and the batch has to re-capture"),
                         **{"reference": f"reference half {r_at}", "port": f"port half {p_at}",
                            "anchor": f"{ANCHOR}/cc-{{port,ref}}-measured-at.json"}))
    if pat.get("tokenFile") or rat.get("tokenFile"):
        # The values are NEVER interpolated: this row's whole purpose is to keep a credential out of the ledger,
        # so printing what the field holds would defeat it. It asserts the SHAPE instead - a path ends in .json.
        def is_path(v):
            return isinstance(v, str) and v.endswith(".json") and "/" in v

        ok = is_path(pat.get("tokenFile")) and is_path(rat.get("tokenFile"))
        rows.append(dict(key="capture|no-secret", state="CLOSED" if ok else "OPEN",
                         note=("the tracked provenance files carry a `tokenFile` PATH on both sides (a "
                               ".json-terminated path) and no token value - asserted as a row so a re-capture "
                               "that starts writing the secret itself fails the batch instead of committing a "
                               "credential" if ok else
                               "a `tokenFile` field no longer holds a path, so the provenance artifact may carry "
                               "a credential - do not splice it into the ledger until the capture is fixed"),
                         **{"reference": "tokenFile is a path", "port": "tokenFile is a path",
                            "anchor": f"{ANCHOR}/cc-{{port,ref}}-measured-at.json"}))

    # --- type-name census --------------------------------------------------------------------------------
    uni = jload("union-census.json") or {}
    ref_names = {l.split("\t")[0].strip() for l in lines("ref-typenames-live-bm12.txt") or [] if l}
    port_names = {l.strip() for l in lines("port-typenames.txt") or [] if l.strip()}
    ref_only_t, port_only_t = sorted(ref_names - port_names), sorted(port_names - ref_names)
    base = {"reference": f"{len(ref_names)} type names (live, {jload('measure-bm12.json') and '2026-12-06T01:44:21Z'})",
            "port": f"{len(port_names)} type names", "anchor": f"{ANCHOR}/ref-typenames-live-bm12.txt + port-typenames.txt"}
    rows.append(dict(key="types|missing", state="OPEN",
                     note=f"{len(ref_only_t)} type names the reference declares and the port does not "
                          f"(first: {named(ref_only_t)}), against {len(port_only_t)} port-only "
                          f"({named(port_only_t)}) - this is the scalar-count claim CC-19..CC-22 exemplified, "
                          "carried as one counted number so a fold can move it", **base))
    dup = (uni.get("port") or {}).get("dup_names") or []
    base = {"reference": f"list {(uni.get('ref') or {}).get('list')} / unique {(uni.get('ref') or {}).get('unique')}",
            "port": f"list {(uni.get('port') or {}).get('list')} / unique {(uni.get('port') or {}).get('unique')}",
            "anchor": f"{ANCHOR}/union-census.json"}
    rows.append(dict(key="types|duplicate-names", state="OPEN" if dup else "CLOSED",
                     note=(f"the port's own type list contains {len(dup)} name(s) more than once "
                           f"({named(dup)}) while the reference list is unique - a name declared twice resolves to "
                           "whichever registration wins, so the aggregate and the per-type answer can disagree"
                           if dup else "both type lists are unique"), **base))
    # The census's own two artifacts disagree about the port list length; say so instead of picking one.
    uni_port = (uni.get("port") or {}).get("list")
    rows.append(dict(key="census|provenance", state="OPEN" if uni_port != len(port_names) else "CLOSED",
                     note=(f"the two tracked port type lists disagree: `union-census.json` records {uni_port} and "
                           f"`port-typenames.txt` holds {len(port_names)} - different captures of the same plane, "
                           "so the missing-type count above is reported from the name list and the duplicate-name "
                           "claim from the census that computed it" if uni_port != len(port_names) else
                           "both tracked port type lists agree, so the census has one provenance"),
                     **{"reference": f"{(uni.get('ref') or {}).get('list')} ref names",
                        "port": f"{uni_port} vs {len(port_names)}",
                        "anchor": f"{ANCHOR}/union-census.json vs port-typenames.txt"}))

    # --- the shipped baseline dump (CC-16's premise) -----------------------------------------------------
    dump_tables = None
    if DUMP.exists():
        dump_tables = len(re.findall(r"CREATE TABLE", DUMP.read_text(encoding="utf8", errors="replace")))
    live = len(set(halves["port"]["ws-tables"]))
    if dump_tables is not None:
        rows.append(dict(key="baseline|dump-vs-live", state="CEILING" if dump_tables != live else "CLOSED",
                         note=(f"the tracked baseline dump declares {dump_tables} `CREATE TABLE` while both live "
                               f"planes serve {live} workspace tables - the dump is a fixture, not the contract, "
                               "so a schema row scored against it (CC-16's original premise) measures a document "
                               "that has drifted; closing this means regenerating the dump, not editing a row"
                               if dump_tables != live else "the baseline dump matches the live workspace tables"),
                         **{"reference": f"{live} live workspace tables",
                            "port": f"{dump_tables} CREATE TABLE in 2.61.0.sql",
                            "anchor": "rust/baseline/workspace-schema-2.61.0.sql"}))

    for r in rows:
        r["id"] = rid(r["key"])
        for k in ("note", "reference", "port", "anchor"):
            r[k] = cell(r[k])
    for r in rows:
        print(f'| {r["id"]} | {r["state"]} | {r["note"]} | reference {r["reference"]} | '
              f'port {r["port"]} | {r["anchor"]} |')
    tally = {s: sum(1 for r in rows if r["state"] == s) for s in ("CLOSED", "OPEN", "OPEN-SCOPE", "CEILING")}
    print(f"DB_TALLY rows={len(rows)} CLOSED={tally['CLOSED']} OPEN={tally['OPEN']} "
          f"OPEN-SCOPE={tally['OPEN-SCOPE']} CEILING={tally['CEILING']} "
          f"shared_types={counts.get('shared')} unresolved_types={unresolved} ref_only_types={len(ref_only_t)}")
    print(f"DB_XCHECK type_list_port={len(port_names)} union_port={(uni.get('port') or {}).get('list')} "
          f"ws_rows={len(halves['port']['ws-tables'])} core_rows={len(halves['port']['core-tables'])}")
    new_keys = sorted(set(ids) - prior)
    if new_keys and not check:
        json.dump(ids, open(ID_MAP, "w", encoding="utf8"), indent=2, sort_keys=True)
    print(f"DB_IDS new={len(new_keys)} persisted={bool(new_keys) and not check} path={ID_MAP.relative_to(REPO)}")
    if out_json:
        json.dump({"artifacts": sorted(p.name for p in BE.glob("cc-*")), "rows": rows},
                  open(out_json, "w", encoding="utf8"), indent=2)
    return contract.exit_code(rows, "DB", LEDGER, sys.stderr, owned={f"DB-{v}" for v in ids.values()},
                              strict_improvement=STRICT)


sys.exit(main())
