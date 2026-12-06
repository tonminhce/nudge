#!/usr/bin/env python3
"""PR-1 instrument: score the permissions tier as ledger rows from the tracked leg captures.

Why this file exists: `PR-1` lives in `rust/UI_PARITY.md` as a HEADING (`### PR-1 | OPEN - row-level
permission rules...`), and headings are invisible to the batch tally, which only counts a `| (PR|CC|...)-
<digits> | STATE |` table row. Meanwhile the tier already has six two-sided behavioural captures under
`rust/parity/metadata-op-extra-2026-12-04/legs-record-permissions-*.txt` - real HTTP frames per leg, with
census lines proving nothing was written - and none of them produce a countable row. So a permission
resolution regression cannot fail a gate today, even though the evidence to score it is already committed.
Confirm the wiring gap: `grep -icE 'permission' rust/tools/measure-batch-ledger.sh` -> 0.

This script is deliberately OFFLINE: it reads committed captures, so a batch can run it with no server, no
reference token and no database. `--live` adds the two legs the captures cannot show (the port's
`__schema` role/permission surface and the row-level-rules BEHAVIOUR, which writes rows); it refuses to run
while a canonical leg is live because that leg needs `nudge_ui_parity`, and a lane taking that database
away mid-gate is an environment event, not a verdict.

States:
  CLOSED       the ref frame and the port frame agree on (http status, resolved-row count, error codes)
  OPEN-PLANE   the port's METADATA plane diverges while its CORE plane agrees - the stub-root story,
               a plane move, not a behaviour gap; still an open row until the move lands
  OPEN         neither port plane reproduces the reference frame
  CEILING      the artifact cannot decide: one-sided capture, or a leg no capture covers

Usage: python3 .../permissions/emit-permission-rows.py [--json OUT] [--check] [--live] [--ledger PATH]
Exit (see ../parity_row_contract.py): 0 = no CLOSED -> OPEN movement against the published PR-* rows,
1 = such a regression, 2 = the ledger could not be read. `--check` only suppresses writing the id map and
never changes the verdict.
"""
import json
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(HERE.parent))  # the contract module sits one level up, beside ledger-rows.md
import parity_row_contract as contract  # noqa: E402  (not a package import: these run by path)
LEDGER = REPO / "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
if "--ledger" in sys.argv:  # author-only: point the comparison at another copy, used to prove rc 1 is reachable
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
SRC = REPO / "rust" / "parity" / "metadata-op-extra-2026-12-04"
ID_MAP = HERE / "permission-row-ids.json"
# The reference's role/permission mutation surface, taken from the tracked reference introspection in
# rust/parity/coverage-census-2026-12-05/backend/cc-ref-schema-metadata.json (see --live below).
REF_MUTATIONS = ["createOneRole", "deleteOneRole", "updateOneRole", "updateWorkspaceMemberRole",
                 "updateWorkspaceMemberSettings", "upsertRowLevelPermissionRules",
                 "upsertObjectPermissions", "upsertFieldPermissions", "upsertPermissionFlags",
                 "assignRoleToAgent", "assignRoleToApiKey", "removeRoleFromAgent",
                 "approveApplicationIframeMediaPermissions", "updateWorkspaceIframeMediaPermissions",
                 "completeWorkspaceMemberProfilePictureUpload"]
REF_QUERIES = ["getRole", "getRoles", "getPermissionFlags", "recordPermissions", "agentChatChannelRoles",
               "getApiKeyRoles", "workspaceApplicationConnectedMemberCounts"]

SIDE_RE = re.compile(r"^(?:RAW\s+)?(?:side=(?P<side>\S+)|(?P<side2>REF|PORT))\s*(?:plane=(?P<plane>\S+)\s+)?"
                     r"(?:leg=(?P<leg>\S+)\s+)?(?P<rest>.*)$")
CODE_RE = re.compile(r'"code"\s*:\s*"([A-Z_0-9]+)"')
SUBCODE_RE = re.compile(r'"subCode"\s*:\s*"([A-Z_0-9]+)"')
# The nesting capture prints a SUMMARY dialect instead of a body: `errors=1 codes=[GRAPHQL_VALIDATION_FAILED
# /None] data:recordPermissions[1]{...}`. Ignoring it is what made a validation-error leg read as equal, so
# both dialects are parsed into the same signature.
CODES_SUMMARY_RE = re.compile(r"codes=\[([^\]]*)\]")
ERR_N_RE = re.compile(r"\berrors=(\d+)")
RP_ROWS_RE = re.compile(r"recordPermissions\[(\d+)\]")


def norm_side(raw, legacy=None, plane=None):
    """One grammar for three dialects: `side=port-core`, `side=port plane=core`, `PORT leg=...`.

    The plane stays IN the key on purpose: the PR-1 finding is that the port's metadata plane answers one
    thing and its core plane another, so collapsing them would erase the result.
    """
    s = (raw or legacy or "").strip().replace("/", "-").lower()
    if plane and s in ("ref", "port") and plane.strip().lower() in ("core", "metadata"):
        return f"{s}-{plane.strip().lower()}"
    return s


def frame_sig(text, http):
    """(status, resolved row count, error codes, error count) - what a parity reader actually compares.

    A leg that answers 200 with one error and a leg that answers 200 with an empty list are NOT the same
    frame, so the error count is part of the signature, not just the code.
    """
    codes = sorted(set(CODE_RE.findall(text or "")) | {f"sub:{c}" for c in SUBCODE_RE.findall(text or "")})
    for grp in CODES_SUMMARY_RE.findall(text or ""):
        for part in grp.split("/"):
            p = part.strip()
            if p and p.lower() != "none":
                codes.append(p)
    codes = sorted(set(codes))
    rows = None
    m = re.search(r'"recordPermissions"\s*:\s*(\[|\{)', text or "")
    if m:
        rows = 0 if m.group(1) == "{" else len(re.findall(r'"objectMetadataId"\s*:', text))
    else:
        rm = RP_ROWS_RE.search(text or "")
        if rm:
            rows = int(rm.group(1))
    err_n = 0
    if re.search(r'"errors"\s*:\s*\[', text or ""):
        err_n = len(CODE_RE.findall(text)) or 1
    en = ERR_N_RE.findall(text or "")
    if en:
        err_n = max(int(x) for x in en)
    return {"status": http, "rows": rows, "codes": codes, "errors": err_n}


def parse(path):
    """Yield (side, leg, sig, line_no, raw_line) from one tracked leg file, tolerant of its three dialects."""
    out = []
    if not path.exists():
        return out
    for i, line in enumerate(path.read_text(encoding="utf8", errors="replace").splitlines(), 1):
        m = SIDE_RE.match(line.strip())
        if not m or not m.group("leg"):
            continue  # census/resolve lines carry no leg
        side = norm_side(m.group("side"), m.group("side2"), m.group("plane"))
        leg = m.group("leg")
        rest = m.group("rest") or ""
        hm = re.search(r"http=(\d+)", rest)
        bm = re.search(r"bytes=(\d+)", rest)
        lm = re.search(r"\blen=(\d+)", rest)
        out.append((side, leg, frame_sig(rest, hm.group(1) if hm else "?"),
                    i, (bm.group(1) if bm else lm.group(1)) if (bm or lm) else "?", line.strip()))
    return out


def main():
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    check, live = "--check" in sys.argv, "--live" in sys.argv
    files = sorted(SRC.glob("legs-record-permissions-*.txt"))
    ids = json.load(open(ID_MAP, encoding="utf8")) if ID_MAP.exists() else {}
    prior = set(ids)
    # PR-1 is the tier row in ledger-rows.md (it mirrors the heading in rust/UI_PARITY.md), so these
    # scored rows start at PR-2 and never reuse a published id.
    nxt = max([1] + [int(v) for v in ids.values()]) + 1
    rows = []

    for f in files:
        legs = {}
        for side, leg, sig, ln, size, raw in parse(f):
            legs.setdefault(leg, {})[side] = (sig, ln, size, raw)
        rel = f.relative_to(REPO)
        for leg, sides in sorted(legs.items()):
            ref = sides.get("ref") or sides.get("ref-metadata") or sides.get("ref-core")
            ports = [k for k in sides if k.startswith("port")]
            key = f"{f.name}|{leg}"
            if not ref:
                rows.append({"key": key, "state": "CEILING",
                             "note": f"{f.name} leg={leg}: captured on the port side only - the reference "
                                     f"frame for this leg is not in the tracked file, so parity is undecidable",
                             "reference": "—", "port": ",".join(sorted(sides)), "anchor": f"{rel}"})
                continue
            if not ports:
                rows.append({"key": key, "state": "CEILING",
                             "note": f"{f.name} leg={leg}: reference-only capture - no port frame tracked",
                             "reference": str(ref[0]), "port": "—", "anchor": f"{rel}:{ref[1]}"})
                continue

            def eq(a, b):
                return (a["status"] == b["status"] and a["rows"] == b["rows"]
                        and a["codes"] == b["codes"] and a["errors"] == b["errors"])

            # The reference's `recordPermissions` root lives on its METADATA plane, so every ref frame here
            # is the metadata-plane contract. Each port plane is scored on its own: scoring only the agreeing
            # plane is how a leg can read CLOSED while the plane the root is MOVING to answers something else
            # (`empty-entry`: metadata 400 like the reference, core 200 with a different code).
            for pk in sorted(ports):
                plane = "core" if pk.endswith("core") else "metadata"
                pv = sides[pk]
                agree = eq(ref[0], pv[0])
                other_agree = any(eq(ref[0], sides[k][0]) for k in ports if k != pk)
                if agree:
                    rows.append({"key": f"{key}|{plane}", "state": "CLOSED",
                                 "note": f"leg={leg}: the port's {plane.upper()} plane reproduces the "
                                         f"reference frame ({ref[0]['status']}, rows={ref[0]['rows']}, "
                                         f"codes={ref[0]['codes'] or 'none'})",
                                 "reference": str(ref[0]), "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})
                elif other_agree:
                    rows.append({"key": f"{key}|{plane}", "state": "OPEN-PLANE",
                                 "note": f"leg={leg}: the port's {plane.upper()} plane answers {pv[0]} where "
                                         f"the reference answers {ref[0]} - the other plane agrees, so this is "
                                         f"the stub-root plane split, not a behaviour gap",
                                 "reference": str(ref[0]), "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})
                else:
                    has_meta = any(k in sides for k in ("port", "port-metadata"))
                    has_core = "port-core" in sides
                    missing = [p for p, ok in (("METADATA", has_meta), ("CORE", has_core)) if not ok]
                    rows.append({"key": f"{key}|{plane}", "state": "OPEN",
                                 "note": f"leg={leg}: no port plane reproduces the reference - ref {ref[0]} "
                                         f"vs {plane} {pv[0]}"
                                         + (f"; the {'/'.join(missing)} plane is never captured for this leg, "
                                            f"so whether the move fixes it is unmeasured" if missing else ""),
                                 "reference": str(ref[0]), "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})

    # Context the leg rows cannot carry on their own, taken from the same file's census lines.
    nest = SRC / "legs-record-permissions-nesting.txt"
    if nest.exists():
        text = nest.read_text(encoding="utf8", errors="replace")
        rel = nest.relative_to(REPO)
        cen = dict(re.findall(r"CENSUS_(\w+_(?:BEFORE|AFTER))=(.+)", text))
        lines = text.splitlines()
        for side in ("REF", "PORT"):
            b, a = cen.get(f"{side}_BEFORE"), cen.get(f"{side}_AFTER")
            if b is None or a is None:
                continue
            empty = b.startswith("objects=0")
            rows.append({"key": f"nesting|readonly|{side.lower()}",
                         "state": "CEILING" if empty else "CLOSED",
                         "note": (f"the {side.lower()} census reads {b} before and {a} after the legs, so the "
                                  f"probe wrote nothing - but {b.split()[0]} means there was nothing to "
                                  f"write either, so this is NOT evidence of write-safety on that side"
                                  if empty else
                                  f"the {side.lower()} census is unchanged across the legs ({b} -> {a}): "
                                  f"the probes are read-only, which is what lets this file be re-run in a gate"),
                         "reference": b, "port": a, "anchor": f"{rel}:1"})
        unresolved = re.findall(r"RESOLVE_(\w+)[^\n]*record=(\S+)", text)
        for side, rec in unresolved:
            if rec != "unresolved":
                continue
            at = next((i for i, l in enumerate(lines, 1) if l.startswith(f"RESOLVE_{side}")), 1)
            rows.append({"key": f"nesting|resolve|{side.lower()}", "state": "CEILING",
                         "note": f"RESOLVE_{side} never found a real record (`record=unresolved`), so the "
                                 f"`rp-real-pair-sub` leg on that side asked with the literal string "
                                 f"'unresolved' - it scores the UUID coercion phase split, not a real "
                                 f"object/record pair's nesting",
                         "reference": "record=unresolved" if side == "REF" else "see note",
                         "port": "record=unresolved" if side == "PORT" else "see note",
                         "anchor": f"{rel}:{at}"})

    # The role/permission ROOT SURFACE, scored from two tracked live `__schema` captures rather than from a
    # source grep: ci-schema-roots.json is the port's own introspection (metadata + core planes) and
    # ci-ref-census.json is the reference's. This is what `PR-1` was missing - a contract, not a search.
    rows.extend(roots_rows())

    # Shape artifacts: these two files carry `TYPE ...` lines and were captured against the reference only
    # (see capture-record-permissions-dto.py:15-32 - a single REF base url, no port leg).
    for f in (SRC / "legs-record-permissions-dto.txt", SRC / "legs-record-permissions-typerefs.txt"):
        if not f.exists():
            continue
        names = re.findall(r"^TYPE (\S+)", f.read_text(encoding="utf8", errors="replace"), re.M)
        absent = re.findall(r"^TYPE (\S+) absent", f.read_text(encoding="utf8", errors="replace"), re.M)
        rows.append({"key": f"{f.name}|shape", "state": "CEILING",
                     "note": f"{f.name}: {len(names)} reference DTO/typeref shapes declared"
                             f"{' (' + ','.join(absent) + ' absent on the reference)' if absent else ''}, "
                             f"reference-only capture - the same __type legs have never been taken on the "
                             f"port, so nothing here scores parity yet",
                     "reference": ", ".join(names[:6]) + (" ..." if len(names) > 6 else ""),
                     "port": "—", "anchor": f"{f.relative_to(REPO)}"})

    if live:
        harness = subprocess.run(["pgrep", "-f", "test-workspac[e].sh"], capture_output=True, text=True).stdout.strip()
        gate = subprocess.run(["pgrep", "-f", "gate-batc[h].sh"], capture_output=True, text=True).stdout.strip()
        if harness or gate:
            print(f"PR_LIVE=REFUSED harness={harness or 'none'} gate={gate or 'none'} - a canonical leg is "
                  f"live and this leg needs nudge_ui_parity; the offline rows above still stand.")
            return 2
    # Emitted on EVERY run, live or not: the key set is constant, so the region does not change size when the
    # batch gains or loses a booted port. `--live` only decides whether the answers are real or CEILING.
    rows.extend(live_legs(live))

    for r in rows:
        if r["key"] not in ids:
            ids[r["key"]] = nxt
            nxt += 1
        r["id"] = f"PR-{ids[r['key']]}"
        print(f'| {r["id"]} | {r["state"]} | {r["note"]} | reference {r["reference"]} | port {r["port"]} | '
              f'{r["anchor"]} |')
    opens = [r for r in rows if r["state"].startswith("OPEN")]
    print(f"PR_TALLY rows={len(rows)} CLOSED={sum(1 for r in rows if r['state'] == 'CLOSED')} "
          f"OPEN={sum(1 for r in rows if r['state'] == 'OPEN')} "
          f"OPEN-PLANE={sum(1 for r in rows if r['state'] == 'OPEN-PLANE')} "
          f"CEILING={sum(1 for r in rows if r['state'] == 'CEILING')} "
          f"leg_files={len(files)} live={int(live)}")
    new = sorted(set(ids) - prior)
    if new and not check:
        json.dump(ids, open(ID_MAP, "w", encoding="utf8"), indent=2, sort_keys=True)
    print(f"PR_IDS new={len(new)} persisted={bool(new) and not check} path={ID_MAP.relative_to(REPO)}")
    if out_json:
        json.dump({"sources": [str(f.relative_to(REPO)) for f in files], "rows": rows},
                  open(out_json, "w", encoding="utf8"), indent=2)
    # Same contract as the KS/MO legs: rc 1 only for a CLOSED -> OPEN regression against the
    # published ledger. `--check` never enters this decision.
    return contract.exit_code(rows, "PR", LEDGER, sys.stderr,
                              owned={f"PR-{v}" for v in ids.values()})


def roots_rows():
    """Score the role/permission root surface from the two tracked live `__schema` captures.

    Port: rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json (keys `metadata/Mutation`,
    `core/Query`, ...). Reference: .../ci-ref-census.json (`planes.<plane>.mutationRootNames`). Both were
    taken against a running server, so this is the introspection contract rather than a source grep. A name
    the REFERENCE half does not declare is reported as CEILING, never as a port divergence - the list
    `REF_MUTATIONS` is a claim too, and this is the leg that checks it.
    """
    port_p = REPO / "rust/parity/core/verb-allowance-2026-12-05/ci-schema-roots.json"
    ref_p = REPO / "rust/parity/core/verb-allowance-2026-12-05/ci-ref-census.json"
    if not (port_p.exists() and ref_p.exists()):
        return [{"key": "roots|available", "state": "CEILING",
                 "note": "the two tracked __schema captures are missing, so the role surface cannot be "
                         "scored offline - run the capture scripts under rust/parity/core/"
                         "verb-allowance-2026-12-05/ (a gate-safe leg needs no reference token)",
                 "reference": "—", "port": "—", "anchor": str(port_p.relative_to(REPO))}]
    port = json.load(open(port_p, encoding="utf8"))
    ref = json.load(open(ref_p, encoding="utf8"))["planes"]
    out = []
    for kind, names in (("mutation", REF_MUTATIONS), ("query", REF_QUERIES)):
        cap = "mutationRootNames" if kind == "mutation" else "queryRootNames"
        port_key = "Mutation" if kind == "mutation" else "Query"
        ref_planes = {p: set(ref.get(p, {}).get(cap) or []) for p in ("metadata", "core")}
        port_planes = {p: set((port.get(f"{p}/{port_key}") or {}).get("names") or [])
                       for p in ("metadata", "core")}
        for name in names:
            in_ref = [p for p, s in ref_planes.items() if name in s]
            in_port = [p for p, s in port_planes.items() if name in s]
            key = f"roots|{kind}|{name}"
            anchor = (f"{ref_p.relative_to(REPO)} (ref) + {port_p.relative_to(REPO)} (port)")
            cell_r = f"declared on {'/'.join(in_ref)}" if in_ref else "NOT declared"
            cell_p = f"declared on {'/'.join(in_port)}" if in_port else "absent"
            if not in_ref:
                out.append({"key": key, "state": "CEILING",
                            "note": f"`{name}`: the tracked reference capture does not declare this {kind} on "
                                    f"either plane, so the expectation list itself is unverified here",
                            "reference": cell_r, "port": cell_p, "anchor": anchor})
            elif not in_port:
                out.append({"key": key, "state": "OPEN",
                            "note": f"root-{kind}-missing: the reference declares `{name}` on "
                                    f"{'/'.join(in_ref)}, the port declares it on neither plane",
                            "reference": cell_r, "port": cell_p, "anchor": anchor})
            elif set(in_ref) == set(in_port):
                out.append({"key": key, "state": "CLOSED",
                            "note": f"`{name}`: declared on the SAME plane ({'/'.join(in_ref)}) by both sides",
                            "reference": cell_r, "port": cell_p, "anchor": anchor})
            else:
                out.append({"key": key, "state": "OPEN-PLANE",
                            "note": f"`{name}`: the port declares it on {'/'.join(in_port)} where the "
                                    f"reference declares it on {'/'.join(in_ref)} - present, wrong plane",
                            "reference": cell_r, "port": cell_p, "anchor": anchor})
    return out


def live_legs(asked_live):
    """The legs no tracked capture covers: the port's role/permission root surface, and RLS behaviour.

    Reads the port origin and token from the environment the batch already exports; never writes to the
    reference. The RLS leg is intentionally NOT automated here - upsertRowLevelPermissionRules persists
    rows, so it needs its own seeded workspace plus a before/after record census and a restore, which is
    the thing PR-1 says is missing. It is emitted as a CEILING naming exactly that.

    The KEY SET IS CONSTANT: 15 mutations + 7 queries + the RLS ceiling, whether or not a port answered.
    A row whose answer is unavailable is `CEILING` with the reason, never a missing row. This is deliberate
    (batch rule 5 - assert a property, not a snapshot): an earlier shape returned the two `live|schema`
    placeholders when no origin was set and 22 per-name rows when one was, so the region would grow and
    shrink with the environment and a run without a booted port would read as 20 deleted rows.
    """
    origin = __import__("os").environ.get("NUDGE_PORT_ORIGIN") if asked_live else None
    token_file = __import__("os").environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
    rls = {"key": "live|rls-behaviour", "state": "CEILING",
           "note": "no row-level-rule BEHAVIOUR leg exists: upsertRowLevelPermissionRules writes, so "
                   "it needs a seeded workspace, a record census before/after, and a restore",
           "reference": "measured shapes only", "port": "shapes pinned in tests, behaviour unrun",
           "anchor": "rust/UI_PARITY.md:10546"}
    anchor_ref = "rust/parity/coverage-census-2026-12-05/backend/cc-ref-schema-metadata.json"
    muts = None
    qrys = None
    why = ""
    if not origin:
        why = ("--live was not passed, so the root surface was not queried" if not asked_live else
               "NUDGE_PORT_ORIGIN unset - no port booted for this run, and a source grep of selection.rs "
               "is not a contract")
    else:
        try:
            tok = json.load(open(token_file, encoding="utf8")).get("token")
            body = json.dumps({"query": "query{__schema{mutationType{fields{name}} queryType{fields{name}}}}"})
            req = urllib.request.Request(f"{origin}/metadata", data=body.encode(),
                                         headers={"content-type": "application/json",
                                                  "authorization": f"Bearer {tok}"})
            doc = json.loads(urllib.request.urlopen(req, timeout=30).read())
            muts = {f["name"] for f in ((doc.get("data") or {}).get("__schema", {})
                                        .get("mutationType") or {}).get("fields", [])}
            qrys = {f["name"] for f in ((doc.get("data") or {}).get("__schema", {})
                                        .get("queryType") or {}).get("fields", [])}
            if not muts and not qrys:
                why = (f"{origin}/metadata answered but named no root fields - a dead token or an "
                       "unauthenticated /metadata is not an absence of the surface")
                muts = None
                qrys = None
        except Exception as e:  # noqa: BLE001
            why = f"live __schema failed: {e!r}"
    print(f"PR_LIVE origin={origin or 'none'} answered={'yes' if muts is not None else 'no'}"
          f" mutation_fields={len(muts) if muts is not None else '-'}"
          f" query_fields={len(qrys) if qrys is not None else '-'} reason={why or 'ok'}", file=sys.stderr)
    answered = muts is not None
    out = []
    for kind, names, got in (("mutation", REF_MUTATIONS, muts), ("query", REF_QUERIES, qrys)):
        for name in names:
            if not answered:
                out.append({"key": f"live|{kind}|{name}", "state": "CEILING",
                            "note": f"reference declares {kind} `{name}`; the port's answer is unasserted this "
                                    f"run ({why}). A source grep of selection.rs is not a contract.",
                            "reference": "declared", "port": "not queried", "anchor": anchor_ref})
                continue
            has = name in got
            out.append({"key": f"live|{kind}|{name}",
                        "state": "CLOSED" if has else "OPEN",
                        "note": f"reference declares {kind} `{name}`; port __schema "
                                f"{'serves it' if has else 'does not declare it'}",
                        "reference": "declared", "port": "declared" if has else "absent",
                        "anchor": "live __schema{%sType{fields{name}}}" % kind})
    out.append(rls)
    return out


sys.exit(main())
