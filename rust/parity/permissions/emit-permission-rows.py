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

States. Each row is judged against the reference frame taken off the SAME plane: untagged `ref` lines come
from `/metadata`, and only `legs-record-permissions-raw.txt` also captured `ref/core`.
  CLOSED        the ref frame and the port frame agree on (http status, resolved-row count, error codes)
  OPEN-WORDING  the envelope matches and the quoted identifiers in `msgs=` do not
  OPEN-PLANE    this plane diverges while the port's other plane agrees - the stub-root story, a plane
                move rather than a behaviour gap
  OPEN          no scored port plane reproduces the reference frame
  CEILING       the artifact cannot decide: one-sided capture, a leg no capture covers, or a port plane the
                reference was never asked on

Usage: python3 .../permissions/emit-permission-rows.py [--json OUT] [--check] [--live] [--ledger PATH]

`--json` writes the scored rows; without `--live` it may not name the tracked `pr-rows.json`, because that file is
the published live reading and an offline pass would replace it with a preview (see `PR_JSON_WRITE_REFUSED`).
Exit (see ../parity_row_contract.py): 0 = no CLOSED -> OPEN movement against the published PR-* rows,
1 = such a regression, 2 = the ledger could not be read. `--check` only suppresses writing the id map and
never changes the verdict.
"""
import datetime
import hashlib
import json
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(REPO / "rust" / "parity" / "coverage-census-2026-12-05"))  # the shared contract module, unmodified
import parity_row_contract as contract  # noqa: E402  (not a package import: these run by path)
LEDGER = REPO / "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
if "--ledger" in sys.argv:  # author-only: point the comparison at another copy, used to prove rc 1 is reachable
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
SRC = REPO / "rust" / "parity" / "permissions" / "2026-12-06"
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
# The contract capture's own entry counter, printed outside the 420-char body slice. See frame_sig.
RCOUNT_RE = re.compile(r"\brcount=(\d+)")
PKEYS_RE = re.compile(r"\bpkeys=([A-Za-z,]+)")
# `msgs=` is the part of a validation frame the ledger actually claims: the reference's SCALAR_FIELD_TYPES
# rows exist to reproduce a wording, so two sides that both answer 200-with-one-error are NOT in agreement if
# one says `Did you mean "canRead"?` and the other names a different field.
MSGS_RE = re.compile(r"\bmsgs=(.*)$")
QUOTED_RE = re.compile(r'"([^"]{1,80})"')
# The nesting capture scores both of the port's planes, so its rows carry a plane suffix (that is what
# PR-23..PR-26 are). Every other file is scored on the reference's own plane, where the root lives, and keeps
# the leg-level id: re-keying a published row just because a second plane was queried would retire it instead
# of resolving it. The rule is read off the PUBLISHED id map rather than a hardcoded list, so a file that was
# published per-plane stays per-plane and one that was published per-leg never silently re-keys.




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
    """(status, resolved row count, error codes, error count, quoted wording) - what a parity reader compares.

    A leg that answers 200 with one error and a leg that answers 200 with an empty list are NOT the same
    frame, so the error count is part of the signature, not just the code. The quoted tokens in `msgs=` are
    carried separately because an envelope match is not a message match: `eq` below treats them as a second,
    stricter test, and a leg that agrees on the envelope alone is reported as a wording divergence.
    """

    codes = sorted(set(CODE_RE.findall(text or "")) | {f"sub:{c}" for c in SUBCODE_RE.findall(text or "")})
    for grp in CODES_SUMMARY_RE.findall(text or ""):
        for part in grp.split("/"):
            p = part.strip()
            if p and p.lower() != "none":
                codes.append(p)
    codes = sorted(set(codes))
    rows = None
    # An explicit `rcount=` from the capture is the entry count of the whole frame. Prefer it over the body-slice
    # tally below: that slice is 420 chars long, so counting `"objectMetadataId"` inside it reports 2 for a frame
    # that served 100 entries, and both sides then look divergent for a reason that lives in the printer.
    stamped = RCOUNT_RE.search(text or "")
    if stamped:
        rows = int(stamped.group(1))
    m = re.search(r'"recordPermissions"\s*:\s*(\[|\{)', text or "")
    if rows is None and m:
        rows = 0 if m.group(1) == "{" else len(re.findall(r'"objectMetadataId"\s*:', text))
    if rows is None:
        rm = RP_ROWS_RE.search(text or "")
        if rm:
            rows = int(rm.group(1))
    err_n = 0
    if re.search(r'"errors"\s*:\s*\[', text or ""):
        err_n = len(CODE_RE.findall(text)) or 1
    en = ERR_N_RE.findall(text or "")
    if en:
        err_n = max(int(x) for x in en)
    mm = MSGS_RE.findall(text or "")
    words = sorted(set(QUOTED_RE.findall(" ".join(mm)))) if mm else None
    # The permission key set of every entry, counted over the whole frame rather than the sliced body. A port
    # that serves 100 entries while dropping `canSoftDelete` matches status, rows, codes and errors exactly, so
    # without this the DTO gap would close on the envelope alone.
    pk = PKEYS_RE.findall(text or "")
    pkeys = sorted({k for grp in pk for k in grp.split(",") if k}) or None
    return {"status": http, "rows": rows, "codes": codes, "errors": err_n, "words": words, "pkeys": pkeys}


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


def shape_half(path):
    """One `TYPE ...` capture as {name: kind/members/absent}, last reading per name winning.

    Both tracked dialects collapse into one shape: `legs-record-permissions-dto.txt` puts the member list on
    the TYPE line (`fields=[a:UUID b:Boolean]`), `legs-record-permissions-typerefs.txt` on indented
    `FIELD`/`INPUT` lines carrying the nullability chain. Members keep their served order so a pure ordering
    difference stays visible separately from a real member or type gap.
    """
    out = {}
    cur = None
    if not path.exists():
        return out
    for line in path.read_text(encoding="utf8", errors="replace").splitlines():
        s = line.strip()
        m = re.match(r"^(?:PORT\s+)?TYPE (\S+)\s*(.*)$", s)
        if m:
            cur, decl = m.group(1), m.group(2)
            members = []
            for slot, grp in (("fields", re.search(r"fields=\[([^\]]*)\]", decl)),
                              ("inputFields", re.search(r"inputFields=\[([^\]]*)\]", decl))):
                for tok in (grp.group(1).split() if grp else []):
                    name, _, ty = tok.partition(":")
                    members.append((slot, name, ty))
            kind = (re.search(r"kind=(\S+)", decl) or ["", ""])[1]
            out[cur] = {"kind": kind, "members": members, "absent": decl.startswith("absent")}
            continue
        m = re.match(r"^(FIELD|INPUT) (\S+) -> (\S+) \((\S+)\)$", s)
        if m and cur:
            out[cur]["members"].append(("fields" if m.group(1) == "FIELD" else "inputFields",
                                        m.group(2), m.group(3)))
    return out


def main():
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    check, live = "--check" in sys.argv, "--live" in sys.argv
    # `pr-rows.json` holds the published LIVE reading. An offline pass scores the 22 root-surface rows CEILING that
    # the live port answers CLOSED, so a preview run pointed at the tracked path silently replaces the published
    # artifact with the preview - measured: a `--json <tracked>` offline pass left the file at CLOSED=37 CEILING=42
    # against the live 68/11. Refuse the tracked path unless --live; a scratch path is always allowed.
    if out_json and not live and Path(out_json).resolve() == (HERE / "pr-rows.json").resolve():
        print("PR_JSON_WRITE_REFUSED=1 - an offline pass may not overwrite the published live reading; write the"
              " preview to a scratch path or run the live pass", file=sys.stderr)
        return 2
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
        plane_keys = {k for k in ids if k.startswith(f"{f.name}|") and k.rsplit("|", 1)[-1] in ("metadata", "core")}
        for leg, sides in sorted(legs.items()):

            ref = sides.get("ref") or sides.get("ref-metadata") or sides.get("ref-core")
            ports = [k for k in sides if k.startswith("port")]
            base = f"{f.name}|{leg}"
            # Split by plane when the leg has no published plane-less row, or when its per-plane rows are
            # already published; otherwise the plane belongs in the note, not in the id.
            split = base not in ids or f"{base}|metadata" in plane_keys or f"{base}|core" in plane_keys

            if not ref:
                rows.append({"key": base, "state": "CEILING",
                             "note": f"{f.name} leg={leg}: captured on the port side only - the reference "
                                     f"frame for this leg is not in the tracked file, so parity is undecidable",
                             "reference": "—", "port": ",".join(sorted(sides)), "anchor": f"{rel}"})
                continue
            if not ports:
                rows.append({"key": base, "state": "CEILING",
                             "note": f"{f.name} leg={leg}: reference-only capture - no port frame tracked",
                             "reference": str(ref[0]), "port": "—", "anchor": f"{rel}:{ref[1]}"})
                continue

            def eq(a, b):
                return (a["status"] == b["status"] and a["rows"] == b["rows"]
                        and a["codes"] == b["codes"] and a["errors"] == b["errors"])

            def wording(a, b):
                """True when the two frames quote the same identifiers, or when neither frame carries a message.

                A validation leg's whole claim is the message, so an envelope match alone is not parity.
                """
                if a.get("words") is None or b.get("words") is None:
                    return True
                return a["words"] == b["words"]

            def agrees(a, b):
                if a.get("pkeys") is None or b.get("pkeys") is None:
                    return eq(a, b) and wording(a, b)
                # A leg with no `data.recordPermissions` list has no key set to compare, and the two sides are
                # judged by the envelope rules above in that case.
                return eq(a, b) and wording(a, b) and a["pkeys"] == b["pkeys"]

            # A leg is judged on the plane the reference frame was actually taken from. Untagged `ref` lines
            # come from `/metadata` (`capture-record-permissions-contract.py:65`, `capture-record-permissions-raw.py:134`),
            # and `raw.txt` is the only file that also captured `ref/core`, so a port-core answer has a
            # same-plane counterpart there and nowhere else. Scoring a port-core frame against a
            # metadata-plane reference is what made the landed plane move read as a regression.
            ref_by_plane = {"metadata": sides.get("ref-metadata") or sides.get("ref"),
                            "core": sides.get("ref-core")}

            def port_for(p):
                if p == "metadata":
                    return "port-metadata" if "port-metadata" in sides else ("port" if "port" in sides else None)
                return "port-core" if "port-core" in sides else None

            scored = ports
            if not split:
                scored = [sorted(ports, key=lambda k: (not k.endswith("metadata"), k))[0]]
            for pk in sorted(scored):
                plane = "core" if pk.endswith("core") else "metadata"
                key = f"{base}|{plane}" if split else base
                pv = sides[pk]
                ref = ref_by_plane[plane]
                folded = "" if ports == scored else (
                    "; the other plane is folded into this note rather than split into its own row: "
                    + ", ".join(f"{k.split('-')[-1]} {sides[k][0]}" for k in sorted(set(ports) - set(scored))))
                other_pk, other_ref = port_for("metadata" if plane == "core" else "core"), \
                    ref_by_plane.get("metadata" if plane == "core" else "core")
                other_agree = bool(other_pk and other_ref and agrees(other_ref[0], sides[other_pk][0]))
                if ref is None:
                    rows.append({"key": key, "state": "CEILING",
                                 "note": f"leg={leg}: the port's CORE plane answers {pv[0]} and this file "
                                         f"carries no reference frame taken off the core plane, so the pair "
                                         f"cannot decide the wording - the root-presence half IS settled "
                                         f"two-sided (`mcp-ai/ref-roots-full.json`: the reference's core plane "
                                         f"declares 116 query roots and `recordPermissions` is not one of them, "
                                         f"matching the port's 116)"
                                         + (f"; the metadata-plane row for this leg compares the reference "
                                            f"against the port's metadata answer {sides[other_pk][0]}"
                                            if other_pk else "")
                                         + folded,
                                 "reference": "—", "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})
                    continue

                frame = eq(ref[0], pv[0])
                if frame and agrees(ref[0], pv[0]):
                    rows.append({"key": key, "state": "CLOSED",
                                 "note": f"leg={leg}: the port's {plane.upper()} plane reproduces the "
                                         f"reference frame ({ref[0]['status']}, rows={ref[0]['rows']}, "
                                         f"codes={ref[0]['codes'] or 'none'}, same quoted wording)" + folded,
                                 "reference": str(ref[0]), "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})
                elif frame:
                    rows.append({"key": key, "state": "OPEN-WORDING",
                                 "note": f"leg={leg}: the port's {plane.upper()} plane matches the "
                                         f"reference's ENVELOPE ({ref[0]['status']}, errors={ref[0]['errors']}) "
                                         f"but not its wording - ref quotes "
                                         f"{sorted(set(ref[0]['words'] or ()))} against the port's "
                                         f"{sorted(set(pv[0]['words'] or ()))}, so a caller that matches on "
                                         f"the message does not see parity" + folded,
                                 "reference": str(ref[0]), "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})
                elif other_agree:
                    rows.append({"key": key, "state": "OPEN-PLANE",
                                 "note": f"leg={leg}: the port's {plane.upper()} plane answers {pv[0]} where "
                                         f"the reference answers {ref[0]} - the other plane agrees, so this is "
                                         f"the stub-root plane split, not a behaviour gap",
                                 "reference": str(ref[0]), "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})
                else:
                    has_meta = any(k in sides for k in ("port", "port-metadata"))
                    has_core = "port-core" in sides
                    missing = [p for p, ok in (("METADATA", has_meta), ("CORE", has_core)) if not ok]
                    rows.append({"key": key, "state": "OPEN",
                                 "note": f"leg={leg}: no port plane reproduces the reference - ref {ref[0]} "
                                         f"vs {plane} {pv[0]}"
                                         + (f"; the {'/'.join(missing)} plane is never captured for this leg, "
                                            f"so whether the move fixes it is unmeasured" if missing else "")
                                         + folded,
                                 "reference": str(ref[0]), "port": str(pv[0]), "anchor": f"{rel}:{pv[1]}"})


    # Context the leg rows cannot carry on their own, taken from the same file's census lines.
    nest = SRC / "legs-record-permissions-nesting.txt"
    if nest.exists():
        text = nest.read_text(encoding="utf8", errors="replace")
        rel = nest.relative_to(REPO)
        # The artifact is append-only history: a re-run appends its lines rather than editing the old ones, so
        # the LAST reading per key is the verdict. Reading every match is what kept `PR-36` in CEILING on an
        # `objects=0` census from a workspace that has since been seeded.
        cen = {}
        for k, v in re.findall(r"CENSUS_(\w+_(?:BEFORE|AFTER))=(.+)", text):
            cen[k] = v.strip()
        mech = (re.findall(r"CENSUS_PORT_MECH=(.+)", text) or [None])[-1]
        ref_head = cen.get("REF_BEFORE", "nothing tracked")
        lines = text.splitlines()
        cen_ref, cen_port = cen.get("REF_BEFORE"), cen.get("PORT_BEFORE")
        for side in ("REF", "PORT"):
            b, a = cen.get(f"{side}_BEFORE"), cen.get(f"{side}_AFTER")
            if b is None or a is None:
                continue
            empty = b.startswith("objects=0")
            counted = (f", counted by {mech} rather than by the reference's `objectRecordCounts`"
                       if side == "PORT" and mech and mech != "objectRecordCounts" else "")
            rows.append({"key": f"nesting|readonly|{side.lower()}",
                         "state": "CEILING" if empty else "CLOSED",
                         "note": (f"the {side.lower()} census reads {b} before and {a} after the legs, so the "
                                  f"probe wrote nothing - but {b.split()[0]} means there was nothing to "
                                  f"write either, so this is NOT evidence of write-safety on that side"
                                  if empty else
                                  f"the {side.lower()} census is unchanged across the legs ({b} -> {a}): "
                                  f"the probes are read-only, which is what lets this file be re-run in a "
                                  f"gate{counted}"),
                         # The columns name the SIDE, not the before/after order: a one-sided proof still has to
                         # say what each side counts, or `reference objects=38` gets published from the ref
                         # side's own AFTER line as if the port had answered it.
                         "reference": cen_ref or "—", "port": cen_port or "—", "anchor": f"{rel}:1"})
        resolved = {}
        for side, rec in re.findall(r"RESOLVE_(\w+)[^\n]*record=(\S+)", text):
            resolved[side.upper()] = rec
        for side, rec in sorted(resolved.items()):
            at = max((i for i, l in enumerate(lines, 1) if l.startswith(f"RESOLVE_{side}")), default=1)
            rows.append({"key": f"nesting|resolve|{side.lower()}",
                         "state": "CEILING" if rec == "unresolved" else "CLOSED",
                         "note": (f"RESOLVE_{side} never found a real record (`record=unresolved`), so the "
                                  f"`rp-real-pair-sub` leg on that side asked with the literal string "
                                  f"'unresolved' - it scores the UUID coercion phase split, not a real "
                                  f"object/record pair's nesting"
                                  if rec == "unresolved" else
                                  f"RESOLVE_{side} resolved a genuine pair (record={rec}), so that side's "
                                  f"`rp-real-pair-sub` leg asks with real ids and its verdict scores "
                                  f"nesting, not UUID coercion"),
                         "reference": resolved.get("REF", "—"), "port": resolved.get("PORT", "—"),
                         "anchor": f"{rel}:{at}"})
        # A shared instrument has to count the same way on both sides, and that is a scored fact rather than a
        # footnote: the port declares `objectRecordCounts` and answers the empty list for a workspace holding
        # objects and seeded records, so the port census falls back to another root.
        cr = census_root_evidence()
        verdict = (cr or {}).get("verdict")
        stub = (cr or {}).get("portStubDefault") or {}
        core_txt = " ".join(f"{k}:{v}" for k, v in sorted(((cr or {}).get("port") or {}).get("corePlaneRecords", {}).items()))
        unseen = " ".join(
            "%s counts=%s visible=%s" % (name, cell.get("countsRoot"), cell.get("corePlane"))
            for name, cell in sorted(((cr or {}).get("referenceCountsExceedVisibleRows") or {}).items()))
        ref = (cr or {}).get("reference") or {}
        if verdict == "closed":
            state, note = "CLOSED", (
                f"the port resolves `objectRecordCounts` itself now: {cr['port']['countsRows']} entries for "
                f"{cr['port']['objectsRows']} declared objects, one entry per object including the ones holding "
                f"no rows, and the count is the whole table rather than the API-visible list - which is what the "
                f"reference does ({ref.get('countsRows')} entries, {ref.get('zeroCountEntries')} of them zero, "
                f"{ref.get('records')} records, and {unseen} where its counts exceed the visible rows). Both "
                f"sides are counted by the same root, so the before/after census is a like-for-like read")
        elif verdict == "open":
            state, note = "OPEN", (
                f"the port declares `objectRecordCounts` but never implements it: it is registered as "
                f"a `StubRoot`, and `stub_root_value` answers every list-typed stub root with "
                f"`json!([])`, so the port returns {cr['port']['countsRows']} entries where the "
                f"reference returns {cr['reference']['countsRows']} - {cr['reference']['zeroCountEntries']} "
                f"of which carry `totalCount: 0`, so an entry is not conditioned on rows existing - "
                f"while the port's own core plane counts records ({core_txt}). "
                f"{stub.get('validation') or 'the metadata validation gate'} accepts the name as a root, so a "
                f"client sees a clean empty workspace instead of an error. The "
                f"port census therefore falls back to {mech}, which is not like-for-like with the "
                f"reference until a real resolver exists")
        elif mech == "objectRecordCounts":
            state, note = "CLOSED", (
                "the live census counted the port with `objectRecordCounts` itself, so the root answers "
                "entries rather than the stub default; the tracked two-sided artifact does not carry this "
                "window's reading, so the entry counts come from the census lines")
        else:
            state, note = "CEILING", (
                f"this batch asked no live port for `objectRecordCounts` (census mechanism "
                f"`{mech or 'never printed'}`), so the row cannot be judged from the offline legs alone - "
                f"the last measured reading said the port answered the empty list where the reference "
                f"answers one entry per declared object")
        rows.append({"key": "nesting|census-root|port", "state": state, "note": note,
                     # Cells name the SIDE, and with the live block they are measured from one window on both
                     # hosts instead of from the port's own (empty) root.
                     "reference": (f"objects={cr['reference']['objectsRows']} entries={cr['reference']['countsRows']} "
                                   f"records={cr['reference']['records']} "
                                   f"zeroEntries={cr['reference']['zeroCountEntries']}") if cr else (cen_ref or "—"),
                     "port": (f"objects={cr['port']['objectsRows']} entries={cr['port']['countsRows']} "
                              f"core={core_txt}") if cr else (cen_port or "—"),
                     "anchor": (stub.get("registration") or f"{rel}:1") if cr else f"{rel}:1"})


    # The role/permission ROOT SURFACE, scored from two tracked live `__schema` captures rather than from a
    # source grep: ci-schema-roots.json is the port's own introspection (metadata + core planes) and
    # ci-ref-census.json is the reference's. This is what `PR-1` was missing - a contract, not a search.
    rows.extend(roots_rows())

    # The declared-shape legs, from one tracked two-sided `__type` capture: they settle PR-90's premise and score
    # the mutation-payload validation gap the same window exposed. Offline on purpose - no token, no port.
    rows.extend(rls_schema_legs(check))

    # Shape artifacts: the reference halves were captured alone (`capture-record-permissions-dto.py:15` pins
    # one REF base url, no port leg). The port halves now sit beside them as `*-port.txt`, produced by
    # `capture-port-permission-shapes.py`, so the same `__type` legs are two-sided and this row carries a
    # verdict instead of a ceiling.
    for f in (SRC / "legs-record-permissions-dto.txt", SRC / "legs-record-permissions-typerefs.txt"):
        if not f.exists():
            continue
        ref_t = shape_half(f)
        names = list(ref_t)
        absent = [n for n, d in ref_t.items() if d["absent"]]
        port_t = shape_half(f.with_name(f.stem + "-port.txt"))
        if not port_t:
            rows.append({"key": f"{f.name}|shape", "state": "CEILING",
                         "note": f"{f.name}: {len(names)} reference DTO/typeref shapes declared"
                                 f"{' (' + ','.join(absent) + ' absent on the reference)' if absent else ''}, "
                                 f"reference-only capture - the same __type legs have never been taken on the "
                                 f"port, so nothing here scores parity yet",
                         "reference": ", ".join(names[:6]) + (" ..." if len(names) > 6 else ""),
                         "port": "—", "anchor": f"{f.relative_to(REPO)}"})
            continue
        both = sorted(set(ref_t) & set(port_t))
        name_gap = sorted(set(ref_t) ^ set(port_t))
        kind_gap = [n for n in both if ref_t[n]["kind"] != port_t[n]["kind"]]
        absent_gap = [n for n in both if ref_t[n]["absent"] != port_t[n]["absent"]]
        member_gap, type_gap, order_gap = [], [], []
        for n in both:
            rf, pf = ref_t[n]["members"], port_t[n]["members"]
            if {(s, x) for s, x, _ in rf} != {(s, x) for s, x, _ in pf}:
                member_gap.append(n)
                continue
            rmap = {x: t for _, x, t in rf}
            pmap = {x: t for _, x, t in pf}
            if rmap != pmap:
                type_gap.append(f"{n}({','.join(sorted(f'{k}:{rmap.get(k)}!={pmap.get(k)}' for k in set(rmap) | set(pmap) if rmap.get(k) != pmap.get(k)))})")
            elif rf != pf:
                order_gap.append(n)
        gaps = name_gap + kind_gap + absent_gap + member_gap + type_gap

        rows.append({"key": f"{f.name}|shape", "state": "OPEN" if gaps else "CLOSED",
                     "note": f"{f.name}: {len(names)} reference shapes vs {len(port_t)} port shapes - "
                             + (f"divergent: {'; '.join(gaps[:5])}" if gaps else
                                "the port declares the same types, kinds and field types as the reference")
                             + (f", declared in a different order on {'/'.join(order_gap)} (same members, "
                                f"different introspection order - not scored as a gap)" if order_gap else "")
                             + (f"; {','.join(absent)} is absent on both sides" if absent else ""),
                     "reference": ", ".join(names[:6]) + (" ..." if len(names) > 6 else ""),
                     "port": ", ".join(list(port_t)[:6]) + (" ..." if len(port_t) > 6 else ""),
                     "anchor": f"{f.relative_to(REPO)}"})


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
    # Offline-safe: it scores a tracked capture, so the region grows by the same rows whether or not a port is
    # booted, and a batch that loses its port does not silently lose the breadth finding.
    rows.extend(core_breadth_legs())
    # Offline-safe: scores the tracked four-side window (`legs-pr-frames.txt`), which is the only artifact in
    # this block that compares message SETS rather than error counts. Aggregated to two property rows because
    # 48 legs x 2 planes would score one validator defect 96 times.
    rows.extend(frame_plane_legs())
    # Offline-safe too: it scores two tracked captures (the four-side reflection window and the rls shape
    # window), so the label-set family is present whether or not a port is booted. The captures are what need a
    # live server, not the rows.
    rows.extend(rls_reflection_legs())
    # Offline-safe: it scores the tracked two-sided universe capture, so the closed name list the core fix rests
    # on is re-checked by the instrument on every batch, not only by the pins that assert the port's own output.
    rows.extend(universe_legs())

    for r in rows:
        if r["key"] not in ids:
            ids[r["key"]] = nxt
            nxt += 1
        r["id"] = f"PR-{ids[r['key']]}"
        # A cell containing a literal `|` splits the row into seven cells and the grammar checker counts it as
        # bad_cells, so a note that names another row by its key would quietly make the published region
        # non-countable. Nothing here needs the character, so the emitter substitutes the separator form.
        def cell(text):
            return str(text).replace("|", "/")
        print(f'| {r["id"]} | {r["state"]} | {cell(r["note"])} | reference {cell(r["reference"])} | '
              f'port {cell(r["port"])} | {cell(r["anchor"])} |')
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
    # The shared contract names a lost reading as `<PREFIX>_CEILINGED <id>` with one generic reason for every
    # row, and that module belongs to the census lane. The precondition that actually failed is already in each
    # row's own note, so this leg prints it beside the same id: without it a reader cannot tell "no booted port"
    # from "no live reference token" from "no tracked capture", and each needs a different fix.
    ceilings = [r for r in rows if r["state"] == "CEILING"]
    for r in ceilings:
        print("PR_PRECONDITION %s reason=%s" % (r["id"], " ".join(str(r.get("note", "")).split())[:240]),
              file=sys.stderr)
    print(f"PR_PRECONDITION_ROWS={len(ceilings)}", file=sys.stderr)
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


# The four declared-shape keys, scored from one tracked two-sided capture. The key set is constant: a run
# without the artifact or with a dead half emits the same four keys as CEILING with the reason, so the region
# never grows and shrinks with the environment.
RLS_SCHEMA_KEYS = ("result-shape", "payload-subfield-validation", "sibling-predicates-gate",
                   "payload-walk-coverage")
RLS_SCHEMA_ARTIFACT = HERE / "rls-schema-contract.json"
RLS_SCHEMA_ANCHOR = "rust/parity/coverage-census-2026-12-05/permissions/rls-schema-contract.json"
# The table the port's selection walk descends through, and the tracked reference introspection that supplies the
# root population. Both are offline inputs: the count of unvalidated roots is reproducible with no port and no token.
ROOT_FIELDS_TABLE = "rust/crates/server/src/metadata/api/selection.rs"
REF_SCHEMA_ARTIFACT = REPO / "rust/parity/coverage-census-2026-12-05/backend/cc-ref-schema-metadata.json"
# The 66-name fix list PR-100 sizes, published so the owning lane reads it instead of re-deriving it.
UNVALIDATED_ARTIFACT = HERE / "unvalidated-roots.json"
ROOT_FIELDS_MIN_ENTRIES = 300


def line_in(relpath, needle):
    """The CURRENT line of `needle`, or "?" - a machine-written row must never publish a number that rotted."""
    try:
        src = (REPO / relpath).read_text(encoding="utf8", errors="replace")
    except OSError:
        return "?"
    pos = src.find(needle)
    return str(src.count("\n", 0, pos) + 1) if pos != -1 else "?"  # a rename or re-shape must read as CEILING, never as "0 unvalidated roots"


def unvalidated_roots():
    """Port roots the declared-field walk never enters, or None when the parse is not trustworthy.

    `is_validated_root` (selection.rs:13709) accepts a name from ROOT_FIELDS or ARG_SPECS, but ARG_SPECS only feeds
    the argument rules - the subfield refusal needs the (root, type) entry in ROOT_FIELDS to know a parent type.
    Measured against that: `getViews` (in ROOT_FIELDS) answers `Cannot query field … on type "View"` on the port,
    while `getRoles`, `getPermissionFlags` and `webhooks` (absent) answer data, and the reference refuses all of
    them. So ROOT_FIELDS membership is the property the row asserts, and the live probes in `payloadWalk` are what
    tie the count to behaviour rather than to a regex.
    """
    try:
        src = (REPO / ROOT_FIELDS_TABLE).read_text(encoding="utf8")
        start = src.index("const ROOT_FIELDS:")
        body = src[start:src.index("];", start)]
        ref = json.load(open(REF_SCHEMA_ARTIFACT, encoding="utf8"))
    except Exception:  # noqa: BLE001
        return None
    names, depth, cur, started = set(), 0, None, False
    for match in re.finditer(r'[()]|"([^"\\]*)"', body):
        token = match.group(0)
        if token == "(":
            depth += 1
            if depth == 1:
                started, cur = True, None
        elif token == ")":
            depth -= 1
            if depth == 0 and started:
                if cur:
                    names.add(cur)
                started = False
        elif started and cur is None and depth == 1:
            cur = match.group(1)
    if len(names) < ROOT_FIELDS_MIN_ENTRIES:
        return None
    schema = ((ref.get("result") or {}).get("data") or {}).get("__schema") or {}
    out = {}
    for kind in ("queryType", "mutationType"):
        roots = [f["name"] for f in (schema.get(kind) or {}).get("fields") or []]
        if not roots:
            return None
        out[kind] = {"total": len(roots), "absent": [r for r in roots if r not in names]}
    out["parsedRootFields"] = len(names)
    # Both numbers the row quotes are resolved, not remembered: `selection.rs` shifts by tens of lines between
    # folds, and a machine-written region carrying a stale `:4323` is the class of defect the CC leg exists to catch.
    for key, needle in (("rootFieldsLine", "const ROOT_FIELDS:"), ("validatedRootLine", "pub fn is_validated_root(")):
        pos = src.find(needle)
        out[key] = src.count("\n", 0, pos) + 1 if pos != -1 else 0
    return out

PORT_PAYLOAD_VALIDATOR = "rust/crates/server/src/metadata/api.rs:1100 (`unknown_root_rejection` - root fields only)"


def census_root_evidence():
    """The two-sided `objectRecordCounts` reading from the same tracked capture, or None.
    `nesting|census-root|port` (PR-96) was written from `legs-record-permissions-nesting.txt`, an append-only log
    whose port line came from the empty root itself. The capture now carries the refutation: the reference emits one
    entry per declared object and 36 of 38 say `totalCount: 0`, so an entry is not conditioned on rows; and the port's
    core plane reports real records while its counts root answers `[]`. `verdict` is the capture's own judgement of
    the same two halves, so the row reads CLOSED from a measured `closed` rather than from a missing census stamp.
    """
    if not RLS_SCHEMA_ARTIFACT.exists():
        return None
    try:
        block = json.load(open(RLS_SCHEMA_ARTIFACT, encoding="utf8")).get("censusRoot")
    except Exception:  # noqa: BLE001
        return None
    if not block or not block.get("reference") or not block.get("port"):
        return None
    if block.get("verdict") not in ("open", "closed"):
        return None
    return block


def walk_projection_gap():
    """Every subfield the port's aggregate `__schema` walk drops, from the same tracked window, or None.

    The row this feeds was written when only `fields` was known to be missing. `enumValues` fails at the same
    node map, and filing it as its own row would double-count one fix site, so the counts are gathered here and
    named together: a reader of the row sees the whole size of the projection gap, and when the node map is
    fixed one row moves rather than two.
    """
    if not REFLECTION_ARTIFACT.exists():
        return None
    art = json.load(open(REFLECTION_ARTIFACT, encoding="utf8"))
    sides = art.get("sides") or {}
    ref, port = sides.get("reference") or {}, sides.get("port") or {}
    if not ref.get("walkTypes") or not port.get("walkTypes"):
        return None
    core_ref, core_port = sides.get("reference-core") or {}, sides.get("port-core") or {}
    return {
        "refEnums": ref.get("walkEnums"), "refEnumsWithLabels": ref.get("walkEnumsWithLabels"),
        "refLabels": ref.get("walkLabels"),
        "portEnums": port.get("walkEnums"), "portEnumsWithLabels": port.get("walkEnumsWithLabels"),
        "portLabels": port.get("walkLabels"),
        "coreEnums": (core_port.get("walkEnums"), core_port.get("walkLabels")),
        "coreRefEnums": (core_ref.get("walkEnums"), core_ref.get("walkLabels")),
        "at": art.get("at", "?"),
    }


def rls_schema_legs(check=False):
    """PR-90's premise, settled two-sided, plus the divergence the same window exposed and the class it belongs to.

    PR-90 was filed CEILING because no tracked artifact said whether the REFERENCE nests predicates under a
    rule. It does not, and neither does the port: `upsertRowLevelPermissionRules` answers three SIBLING lists
    (`rules`, `predicates`, `predicateGroups`) on both planes, with identical wrapper chains, and
    `RowLevelPermissionRule` carries the same seven fields on both sides. So `rules[].predicates = null` - the
    reading PR-90 was built on - is not a schema gap. The shape leg below is what makes that claim regress-
    able: if either side nests predicates under a rule, or the three sibling lists stop matching, it goes OPEN.

    The real divergence is one level up. The port accepts an undeclared subfield inside this root's payload
    selection: `rules{ notAFieldAtAll }` reaches execution and answers `Role not found`, where the reference answers
    `Cannot query field "notAFieldAtAll" on type "RowLevelPermissionRule"`. The capture carries the control that
    keeps this from being read as "the port validates nothing": the same unknown subfield under `__type` is
    refused by BOTH planes with the same message, and so is an unknown ROOT field. The fourth leg sizes the class:
    the walk only descends for roots with a `ROOT_FIELDS` entry, and 66 roots the reference declares have none, so
    this is per-root coverage rather than a missing validator - which is also why query roots (`getRoles`,
    `webhooks`, `getPermissionFlags`) show the same acceptance and the instance is not mutation-specific.

    The third leg stays CEILING on purpose. The reference answers the sibling `predicates{ id }` list with
    `Row level permission predicate feature is disabled`, and a read-only census of the reference's
    `core.featureFlag` (six rows, none naming RLS/predicates/permissions - recorded in the artifact as
    `referenceFeatureFlagCensus`) shows the gate is not workspace feature DATA I can read. The port answers
    `Role not found` instead, so the pair shows the gates differ but cannot say whether the port is missing a
    gate or simply has the feature on. Deciding it needs the reference engine's gate state, which a read-only
    reference cannot give.
    """
    def ceiling(key, why):
        return {"key": f"rls-schema|{key}", "state": "CEILING", "note": why,
                "reference": "not captured", "port": "not captured", "anchor": RLS_SCHEMA_ANCHOR}

    if not RLS_SCHEMA_ARTIFACT.exists():
        why = ("`permissions/rls-schema-contract.json` is absent - regenerate it with "
               "`python3 permissions/capture-rls-schema-contract.py` (needs a live reference token and a booted "
               "port; the script refuses to overwrite the artifact when either half is not verifiable)")
        return [ceiling(k, why) for k in RLS_SCHEMA_KEYS]
    art = json.load(open(RLS_SCHEMA_ARTIFACT, encoding="utf8"))
    sides = art.get("sides") or {}
    dead = [s for s in ("reference", "port") if not (sides.get(s) or {}).get("alive")]
    if dead:
        return [ceiling(k, f"the {','.join(dead)} half of the capture was not verifiable when it was taken "
                           f"(capturedAt={art.get('capturedAt')}), so no side may be judged against it")
                for k in RLS_SCHEMA_KEYS]
    ref, port = sides["reference"], sides["port"]
    out = []

    def fields(side, type_name):
        t = side["types"].get(type_name) or {}
        return {f["name"]: f for f in (t.get("fields") or [])} if t.get("resolved") else {}

    res_r, res_p = fields(ref, "UpsertRowLevelPermissionRulesResult"), fields(port, "UpsertRowLevelPermissionRulesResult")
    rule_r, rule_p = fields(ref, "RowLevelPermissionRule"), fields(port, "RowLevelPermissionRule")
    same_lists = set(res_r) == set(res_p) == {"rules", "predicates", "predicateGroups"}
    same_chains = all(res_r[k]["chain"] == res_p[k]["chain"] for k in res_r if k in res_p)
    rule_parity = set(rule_r) == set(rule_p) and "predicates" not in rule_r and "predicates" not in rule_p
    if same_lists and same_chains and rule_parity:
        out.append({"key": "rls-schema|result-shape", "state": "CLOSED",
                    "note": "the reference declares predicates as a SIBLING list, not under the rule, and the port "
                            "declares the same three lists with the same wrapper chains "
                            "(`NON_NULL->LIST->NON_NULL->OBJECT:RowLevelPermission*`), with the same seven fields on "
                            "`RowLevelPermissionRule`. PR-90's premise - that a null `rules[].predicates` is a "
                            "missing field - is withdrawn: neither schema carries that field, so the shape is "
                            "conformant and this leg is what keeps it that way",
                    "reference": f"{len(res_r)} result lists, rule type {len(rule_r)} fields, nested predicates=absent",
                    "port": f"{len(res_p)} result lists, rule type {len(rule_p)} fields, nested predicates=absent",
                    "anchor": RLS_SCHEMA_ANCHOR})
    else:
        out.append({"key": "rls-schema|result-shape", "state": "OPEN",
                    "note": f"REGRESSION: the result-type lists or the rule type no longer agree two-sided "
                            f"(ref {sorted(res_r)}/rule {sorted(rule_r)} vs port {sorted(res_p)}/rule "
                            f"{sorted(rule_p)}, chainsMatch={same_chains})",
                    "reference": f"{len(res_r)} lists, rule {len(rule_r)} fields",
                    "port": f"{len(res_p)} lists, rule {len(rule_p)} fields",
                    "anchor": RLS_SCHEMA_ANCHOR})

    def frame(side, tag):
        leg = side.get(tag) or {}
        return leg.get("http"), "; ".join(e["message"][:90] for e in (leg.get("errors") or [])) or "(no errors)"

    ref_bogus = frame(ref, "bogusSubfieldInPayload")
    port_bogus = frame(port, "bogusSubfieldInPayload")
    ref_ctrl = frame(ref, "typeBogusSubfield")
    port_ctrl = frame(port, "typeBogusSubfield")
    ref_refuses = "Cannot query field" in ref_bogus[1]
    port_refuses = "Cannot query field" in port_bogus[1]
    both_validate = "Cannot query field" in ref_ctrl[1] and "Cannot query field" in port_ctrl[1]
    if ref_refuses and port_refuses and ref_bogus[1] == port_bogus[1]:
        out.append({"key": "rls-schema|payload-subfield-validation", "state": "CLOSED",
                    "note": "both planes refuse an undeclared subfield inside the mutation payload with the same "
                            "message, so the payload position is schema-validated on the port too",
                    "reference": f"http={ref_bogus[0]} {ref_bogus[1]}",
                    "port": f"http={port_bogus[0]} {port_bogus[1]}",
                    "anchor": f"{RLS_SCHEMA_ANCHOR} + {PORT_PAYLOAD_VALIDATOR}"})
    elif ref_refuses and not port_refuses:
        out.append({"key": "rls-schema|payload-subfield-validation", "state": "OPEN",
                    "note": "this root accepts an undeclared payload subfield: "
                            f"`rules{{ notAFieldAtAll }}` reaches execution and answers `{port_bogus[1]}`, while the "
                            f"reference answers `{ref_bogus[1]}`. This is not a validator that checks nothing - the "
                            f"same unknown subfield under `__type` is refused by both sides (`ref: {ref_ctrl[1]}` / "
                            f"`port: {port_ctrl[1]}`) and so is an unknown root, and the port refuses "
                            "`notAFieldAtAll` under `getViews` - so the gap is per root, and it is not mutation "
                            "specific: `getRoles`, `getPermissionFlags` and `webhooks` (queries) answer data for "
                            "the same bogus field. The property that predicts it is ROOT_FIELDS membership, scored "
                            "by the `payload-walk-coverage` leg below (PR-100): `unknown_root_rejection` is only "
                            "the root-name guard, and a root with no (root, type) entry never gets a parent type to "
                            "refuse against",
                    "reference": f"http={ref_bogus[0]} {ref_bogus[1]}",
                    "port": f"http={port_bogus[0]} {port_bogus[1]} (control: __type subfield refused on both)",
                    "anchor": f"{ROOT_FIELDS_TABLE}:{line_in(ROOT_FIELDS_TABLE, 'const ROOT_FIELDS:')} "
                              "(`ROOT_FIELDS` - the entry "
                              f"`upsertRowLevelPermissionRules` lacks); {RLS_SCHEMA_ANCHOR}"})
    else:
        out.append({"key": "rls-schema|payload-subfield-validation", "state": "CEILING",
                    "note": f"the reference did not answer the expectation this leg asserts "
                            f"(ref `{ref_bogus[1]}`, port `{port_bogus[1]}`), so neither side can be judged",
                    "reference": f"http={ref_bogus[0]} {ref_bogus[1]}",
                    "port": f"http={port_bogus[0]} {port_bogus[1]}",
                    "anchor": RLS_SCHEMA_ANCHOR})

    ref_sib = frame(ref, "siblingPredicatesList")
    port_sib = frame(port, "siblingPredicatesList")
    flags = art.get("referenceFeatureFlagCensus") or {}
    out.append({"key": "rls-schema|sibling-predicates-gate", "state": "CEILING",
                "note": f"the reference refuses the list it declares: `{ref_sib[1]}` where the port answers "
                        f"`{port_sib[1]}`. The gates differ but the difference is not scoreable as a divergence: "
                        f"the refusal is not workspace feature DATA - a read-only SELECT of the reference's "
                        f"core.featureFlag returns {flags.get('count', '?')} rows "
                        f"({', '.join(flags.get('keys') or [])[:120]}) and none names RLS or predicates, so the "
                        "flag lives in the reference engine's code/env and cannot be read from a read-only "
                        "reference. Until its state is known, `port serves predicates without the gate` and "
                        "`port has the gate on` are the same observation",
                "reference": f"http={ref_sib[0]} {ref_sib[1]}",
                "port": f"http={port_sib[0]} {port_sib[1]}",
                "anchor": f"{RLS_SCHEMA_ANCHOR} (`referenceFeatureFlagCensus`)"})
    # The class the RLS instance belongs to. `payload-subfield-validation` scores one root; this scores how many
    # roots the walk never enters, so the fix is sized rather than guessed.
    cov = unvalidated_roots()
    ref_pw, port_pw = ref.get("payloadWalk") or {}, port.get("payloadWalk") or {}
    probes = [k for k in ref_pw if k in port_pw]
    ref_yes = [k for k in probes if ref_pw[k].get("refused")]
    port_yes = [k for k in probes if port_pw[k].get("refused")]
    if cov is None or not probes:
        out.append({"key": "rls-schema|payload-walk-coverage", "state": "CEILING",
                    "note": "either the `ROOT_FIELDS` parse did not reach the tracked minimum "
                            f"(root_fields_table={ROOT_FIELDS_TABLE}, want >= {ROOT_FIELDS_MIN_ENTRIES} entries, "
                            "which means the table moved rather than the gap closing) or the capture has no "
                            "`payloadWalk` block - regenerate it with capture-rls-schema-contract.py",
                    "reference": "not parsed", "port": "not parsed", "anchor": f"{ROOT_FIELDS_TABLE}:4323"})
    else:
        mut_absent, qry_absent = cov["mutationType"]["absent"], cov["queryType"]["absent"]
        unwalked = len(mut_absent) + len(qry_absent)
        # The row publishes the SIZE of the gap; the owning lane needs the NAMES. Writing them here keeps the list
        # a measurement (regenerated from `ROOT_FIELDS` + the tracked reference introspection on every pass) rather
        # than a hand-copied table that silently rots when a root is added.
        if not check:
            json.dump({"derivedAt": datetime.datetime.utcnow().strftime("%Y-%m-%dT%H:%M:%SZ"),
                       "rootFieldsTable": ROOT_FIELDS_TABLE, "parsedEntries": cov["parsedRootFields"],
                       "query": {"declared": cov["queryType"]["total"], "absent": qry_absent},
                       "mutation": {"declared": cov["mutationType"]["total"], "absent": mut_absent},
                       "rootFieldsLine": cov["rootFieldsLine"], "validatedRootLine": cov["validatedRootLine"]},
                      open(UNVALIDATED_ARTIFACT, "w", encoding="utf8"), indent=2)
        print(f"PR_FIELDS names={unwalked} query_absent={len(qry_absent)} mutation_absent={len(mut_absent)} "
              f"parsed_root_fields={cov['parsedRootFields']} root_fields_line={cov['rootFieldsLine']} "
              f"artifact={UNVALIDATED_ARTIFACT.relative_to(REPO)}")
        out.append({"key": "rls-schema|payload-walk-coverage",
                    "state": "CLOSED" if len(port_yes) == len(probes) else "OPEN",
                    "note": f"the port's declared-field walk descends through `ROOT_FIELDS` "
                            f"(selection.rs:{cov['rootFieldsLine']}), and {unwalked} roots the reference declares are not in it "
                            f"({len(mut_absent)} of {cov['mutationType']['total']} mutations, "
                            f"{len(qry_absent)} of {cov['queryType']['total']} queries). `is_validated_root` "
                            f"(selection.rs:{cov['validatedRootLine']}) also accepts ARG_SPECS names, but that only feeds the argument "
                            f"rules - with no (root, type) entry the walk has no parent type to refuse against, so "
                            f"an undeclared subfield reaches execution. Live witness from one window: the reference "
                            f"refuses the bogus subfield on {len(ref_yes)}/{len(probes)} probes, the port on "
                            f"{len(port_yes)}/{len(probes)}, and the one the port does refuse is getViews - the "
                            f"only probed root in ROOT_FIELDS, which is what makes this a coverage gap rather than "
                            f"a missing validator. The names are published in "
                            f"`permissions/unvalidated-roots.json` (regenerated by this leg); the first six are "
                            f"{', '.join((qry_absent + mut_absent)[:6])}",
                    "reference": f"declares {cov['queryType']['total']} query + {cov['mutationType']['total']} "
                                 f"mutation roots; refuses {len(ref_yes)}/{len(probes)} probes",
                    "port": f"refuses {len(port_yes)}/{len(probes)} probes; {unwalked} roots absent from "
                            f"ROOT_FIELDS",
                    "anchor": f"{ROOT_FIELDS_TABLE}:{cov['rootFieldsLine']} (`ROOT_FIELDS`), "
                            f":{cov['validatedRootLine']} (`is_validated_root`)"})

    # Two introspection projections on the same plane, from the same window. They are separate rows because they
    # have separate fix sites: the `__schema.types` walk builds its own node map and answers only `name`/`kind`,
    # while the per-type path renders field names from a table that carries no types. Closing one leaves the other.
    ti = art.get("typeIntrospection") or {}
    walk, resolve = ti.get("walk") or {}, ti.get("typeResolve") or {}
    wref, wport = walk.get("reference") or {}, walk.get("port") or {}
    gap = walk_projection_gap()
    if walk.get("verdict") == "closed":
        out.append({"key": "rls-schema|schema-walk-fields", "state": "CLOSED",
                    "note": f"the `__schema{{types{{... fields}}}}` walk projects fields on both sides "
                            f"(port {wport.get('objectsWithFields')}/{wport.get('objectsTotal')} object types, "
                            f"{wport.get('namedFields')} named fields, {wport.get('fieldsWithNullType')} with an "
                            f"unresolvable type)",
                    "reference": f"objects={wref.get('objectsWithFields')}/{wref.get('objectsTotal')} "
                                 f"fields={wref.get('namedFields')} nullType={wref.get('fieldsWithNullType')}",
                    "port": f"objects={wport.get('objectsWithFields')}/{wport.get('objectsTotal')} "
                            f"fields={wport.get('namedFields')} nullType={wport.get('fieldsWithNullType')}",
                    "anchor": walk.get("anchor") or RLS_SCHEMA_ANCHOR})
    elif wport and wref:
        out.append({"key": "rls-schema|schema-walk-fields", "state": "OPEN",
                    "note": "a codegen that introspects through `__schema` sees an object type with NO fields: the "
                            f"port answers `fields: null` for all {wport.get('objectsTotal')} OBJECT types "
                            f"({wport.get('objectsWithFields')} populated), where the reference populates "
                            f"{wref.get('objectsWithFields')}/{wref.get('objectsTotal')} and names "
                            f"{wref.get('namedFields')} fields. This is not the registry - the same port answers "
                            "`__type(name:\"ObjectRecordCount\"){fields{name}}` with both field names, and the same "
                            "walk resolves `kind` and `name` for every type - it is the walk's own node map, which "
                            "matches only `name` and `kind` and writes Null for anything else. Depth is not the "
                            "cause either: `fields{name}`, `fields{name type{kind}}` and a four-level `ofType` "
                            "chain all come back null, so no selection shape recovers them"
                            + (
                                f". The same node map drops `enumValues` with them: the port's metadata walk "
                                f"answers labels for {gap['portEnumsWithLabels']}/{gap['portEnums']} ENUM types "
                                f"({gap['portLabels']} labels total) where the reference answers "
                                f"{gap['refEnumsWithLabels']}/{gap['refEnums']} ({gap['refLabels']}). The port's "
                                f"CORE-plane walk is not affected - {gap['coreEnums'][1]} labels over "
                                f"{gap['coreEnums'][0]} enums, identical to the reference's core reading of "
                                f"{gap['coreRefEnums'][1]} over {gap['coreRefEnums'][0]} - so this is the metadata "
                                f"node map rather than introspection as a whole, and one fix site closes both "
                                f"projections. Captured {gap['at']}"
                                if gap else
                                ". `enumValues` is dropped by the same node map; the label counts are scored by "
                                "`rls-reflection|label-set-*` when "
                                "permissions/capture-permission-reflection-eligibility.py has been run, and are "
                                "not repeated here because that artifact is not in the tree this batch"
                            ),
                    "reference": f"objects={wref.get('objectsWithFields')}/{wref.get('objectsTotal')} "
                                 f"fields={wref.get('namedFields')} nullType={wref.get('fieldsWithNullType')}",
                    "port": f"objects={wport.get('objectsWithFields')}/{wport.get('objectsTotal')} "
                            f"fields={wport.get('namedFields')} nullType={wport.get('fieldsWithNullType')}",
                    "anchor": f"{walk.get('anchor')} (the walk emits name/kind only; the per-type path at "
                              "selection.rs:13337 does answer fields)"})
    else:
        out.append({"key": "rls-schema|schema-walk-fields", "state": "CEILING",
                    "note": "the tracked capture has no `typeIntrospection.walk` block, so neither side's object "
                            "field projection was read this window - regenerate with "
                            "capture-rls-schema-contract.py",
                    "reference": "not captured", "port": "not captured", "anchor": RLS_SCHEMA_ANCHOR})

    rref, rport = resolve.get("reference") or {}, resolve.get("port") or {}
    # The same failure on the two fields that matter for the label rows: `operand` and `logicalOperator` are
    # ENUM-typed on the reference and type-null on the port, so a client sees the field name but cannot reach
    # the enum it points at - even though `__type(name:"RowLevelPermissionPredicateOperand")` answers the label
    # set on the same window. Naming them here keeps the class size in one row instead of filing a twin.
    enum_leaves = []
    for tname in ("RowLevelPermissionPredicate", "RowLevelPermissionPredicateGroup"):
        pfields = fields(port, tname)
        for fname, f in fields(ref, tname).items():
            p = pfields.get(fname)
            if f.get("leafKind") == "ENUM" and p is not None and p.get("typeNull"):
                enum_leaves.append(f"{tname}.{fname}:{f.get('leaf')}")
    if resolve.get("verdict") == "closed":
        out.append({"key": "rls-schema|type-field-resolve", "state": "CLOSED",
                    "note": f"`__type(name:\"ObjectRecordCount\")` resolves every field type on both sides "
                            f"(port `{rport.get('shape')}`)",
                    "reference": rref.get("shape") or "—", "port": rport.get("shape") or "—",
                    "anchor": resolve.get("anchor") or RLS_SCHEMA_ANCHOR})
    elif rport.get("shape") and rref.get("shape"):
        out.append({"key": "rls-schema|type-field-resolve", "state": "OPEN",
                    "note": "closing PR-96 put a real resolver behind `objectRecordCounts`, but the type it returns "
                            f"is still declared by name only: the port names both fields and resolves "
                            f"`type: null` for both of them (port `{rport.get('shape')}`) "
                            f"where the reference resolves `{rref.get('shape')}`. The object-type table carries "
                            "`(name, [fieldNames], [inputNames])` with no per-field type, so a client that builds "
                            "from `__type` gets two fields it cannot type. The same failure is measured on two "
                            "unrelated types in the same window - `RowLevelPermissionPredicate.operand` and four "
                            "of sixteen `WorkspaceMember` fields - so this is the table, not this root"
                            + (f". The class includes the two enum leaves the rls legs answer through: "
                               f"{', '.join(enum_leaves)} are ENUM-typed on the reference and type-null on the "
                               "port, while `__type(name:)` on those same enums returns the full label set on "
                               "both sides - the name is registered, the field's link to it is not"
                               if enum_leaves else
                               ". No enum leaf is currently affected, so the gap is confined to the scalar "
                               "fields this root was found on"),
                    "reference": rref.get("shape"), "port": rport.get("shape"),
                    "anchor": f"{resolve.get('anchor')} -> the declared shape lives in the object-type table at "
                              "rust/crates/server/src/metadata/api/selection.rs:2344"})
    else:
        out.append({"key": "rls-schema|type-field-resolve", "state": "CEILING",
                    "note": "`ObjectRecordCount` was not resolved through `__type` on one or both sides this window "
                            f"(ref resolved={rref.get('resolved')}, port resolved={rport.get('resolved')}), so the "
                            "field-type shape is unjudged",
                    "reference": rref.get("shape") or "not captured",
                    "port": rport.get("shape") or "not captured", "anchor": RLS_SCHEMA_ANCHOR})
    return out


REFLECTION_ARTIFACT = REPO / "rust" / "parity" / "coverage-census-2026-12-05" / "workflow" / "reflection-eligibility.json"
REFLECTION_ANCHOR = "rust/parity/coverage-census-2026-12-05/workflow/reflection-eligibility.json"
# The enum names the rls and workflow tiers need a label set for, and the plane each was found on. `Enum`-suffix
# spellings are tried by the capture, so a name that only exists as `WorkflowRunStatusEnum` still scores.
REFLECTION_ENUMS = ("PermissionFlagType", "RowLevelPermissionPredicateGroupLogicalOperator",
                    "RowLevelPermissionPredicateOperand", "WorkflowActionType", "WorkflowRunStatus",
                    "WorkflowStepStatus")
# The five types the rls round-trip answers through. Their field-NAME sets are what makes PR-90's "no nesting
# gap" claim regressable: if a field appears on one side only, the shape claim is false whatever the nesting does.
REFLECTION_TYPES = ("ObjectRecordCount", "RowLevelPermissionPredicate", "RowLevelPermissionPredicateGroup",
                    "RowLevelPermissionRule", "UpsertRowLevelPermissionRulesResult")


def rls_reflection_legs():
    """Whether a label set is enumerable at all, and through which projection - measured on four sides.

    Three of this tier's rows (the operand label set, the group operator, the run-status value) name "enumerate
    the labels and compare" as their closure condition and then record CEILING, with no artifact behind either
    half. The condition was never tested; it was assumed unavailable because `measure-batch-ledger.sh` gates
    `--live` behind a build and the differ's `__type(name:)` requests were never tracked. `capture-permission-
    reflection-eligibility.py` closes that gap in one window on four sides (reference and port, `/metadata` and
    `/graphql`), and each leg below reads the projection it needs:

      per-type  `__type(name: "<Enum>") { enumValues { name } }` - what a codegen asks for one name,
      walk      `__schema { types { kind name enumValues { name } } }` - what the batch measure asks for all.

    A label set that matches per-type but is empty in the port's walk is NOT filed as a second divergence: the
    walk node map at selection.rs:13392 is one fix site already scored by `rls-schema|schema-walk-fields`, so
    these legs say which projection holds and leave the count of dropped projections in that row. A name the
    reference also refuses (null `__type`, no errors, both planes) is CEILING with the reason being that neither
    side publishes it, which is a different statement from "we did not ask".
    """
    out = []
    if not REFLECTION_ARTIFACT.exists():
        return [{"key": f"rls-reflection|label-set-{name.lower()}", "state": "CEILING",
                 "note": "`workflow/reflection-eligibility.json` is not in the tree, so no side's label set was "
                         "read this batch - regenerate it with "
                         "permissions/capture-permission-reflection-eligibility.py",
                 "reference": "—", "port": "—", "anchor": REFLECTION_ANCHOR}
                for name in REFLECTION_ENUMS]
    art = json.load(open(REFLECTION_ARTIFACT, encoding="utf8"))
    sides = art.get("sides") or {}
    stale = art.get("at", "")
    for name in REFLECTION_ENUMS:
        planes = {}
        for side in ("reference", "port"):
            for suffix in ("", "-core"):
                key = side + suffix
                entry = ((sides.get(key) or {}).get("named") or {}).get(name)
                if entry:
                    planes[f"{side}{'/core' if suffix else '/metadata'}"] = entry
        ref_pt = [e for k, e in planes.items() if k.startswith("reference") and e.get("present")]
        port_pt = [e for k, e in planes.items() if k.startswith("port") and e.get("present")]
        ref_any = ref_pt[0] if ref_pt else None
        port_any = port_pt[0] if port_pt else None
        cells = {
            "reference": ", ".join(
                f"{k.split('/')[1]} {'per-type' if v['present'] else 'absent'}({len(v['labels'] or [])})"
                for k, v in sorted(planes.items()) if k.startswith("reference")) or "not captured",
            "port": ", ".join(
                f"{k.split('/')[1]} {'per-type' if v['present'] else 'absent'}({len(v['labels'] or [])})"
                for k, v in sorted(planes.items()) if k.startswith("port")) or "not captured",
        }
        if not ref_any or not port_any:
            absent = [k for k, v in sorted(planes.items()) if not v.get("present")]
            out.append({"key": f"rls-reflection|label-set-{name.lower()}", "state": "CEILING",
                        "note": f"`{name}` answers `__type: null` with no errors on {len(absent)} of "
                                f"{len(planes)} sides ({', '.join(absent)}) - so the label set is not public on "
                                "either implementation, and parity of the VALUES is unscoreable through "
                                "reflection on this window. That is the measured reason, not the earlier "
                                "unprobed one; captured " + stale,
                        "reference": cells["reference"], "port": cells["port"],
                        "anchor": f"{REFLECTION_ANCHOR} (`named.{name}`)"})
            continue
        same = sorted(ref_any["labels"]) == sorted(port_any["labels"])
        where = next(k for k, v in sorted(planes.items()) if v is port_any).split("/")[1]
        out.append({"key": f"rls-reflection|label-set-{name.lower()}",
                    "state": "CLOSED" if same and port_any["labels"] else "OPEN",
                    "note": (f"`{name}` label sets compared per-type on the {where} plane in one window: "
                             f"reference {len(ref_any['labels'])} labels, port {len(port_any['labels'])}, "
                             + ("the sets are equal" if same else
                                f"the sets differ (ref-only "
                                f"{sorted(set(ref_any['labels']) - set(port_any['labels']))[:6]}, port-only "
                                f"{sorted(set(port_any['labels']) - set(ref_any['labels']))[:6]})")
                             + ". The same name's labels in the aggregate `__schema` walk are "
                             f"ref {len(((sides.get('reference') or {}).get('walkEnumLabels') or {}).get(name) or [])}"
                             f" / port {len(((sides.get('port') or {}).get('walkEnumLabels') or {}).get(name) or [])}"
                             " - the walk half is scored once, in `rls-schema|schema-walk-fields`, because both "
                             "projections fail or hold at the same node map"),
                    "reference": cells["reference"], "port": cells["port"],
                    "anchor": f"{REFLECTION_ANCHOR} (`named.{name}.labels`); walk node map "
                              "rust/crates/server/src/metadata/api/selection.rs:13392"})

    # The field-NAME sets of the five rls types. The per-field TYPE resolution is already scored by
    # `rls-schema|type-field-resolve`; this leg is the name sets, which nothing else compares, and which is what
    # makes PR-90's "neither side nests predicates under a rule" claim regressable rather than a reading.
    schema = json.load(open(RLS_SCHEMA_ARTIFACT, encoding="utf8")) if RLS_SCHEMA_ARTIFACT.exists() else {}
    tref = (schema.get("sides") or {}).get("reference", {}).get("types") or {}
    tport = (schema.get("sides") or {}).get("port", {}).get("types") or {}
    if not tref or not tport:
        out.append({"key": "rls-reflection|rls-type-name-sets", "state": "CEILING",
                    "note": "`rls-schema-contract.json` carries no `types` block for one or both sides, so the "
                            "field-name sets of the rls types were not read this batch",
                    "reference": "not captured", "port": "not captured", "anchor": RLS_SCHEMA_ANCHOR})
    else:
        ref_only, port_only, name_pairs, unresolved = [], [], [], []
        for tname in REFLECTION_TYPES:
            r = tref.get(tname) or {}
            p = tport.get(tname) or {}
            rn = {f.get("name") for f in (r.get("fields") or []) if f.get("name")}
            pn = {f.get("name") for f in (p.get("fields") or []) if f.get("name")}
            if not rn or not pn:
                continue
            name_pairs.append((tname, len(rn), len(pn)))
            ref_only += [f"{tname}.{x}" for x in sorted(rn - pn)]
            port_only += [f"{tname}.{x}" for x in sorted(pn - rn)]
            unresolved += [f"{tname}.{f.get('name')}" for f in (p.get("fields") or [])
                           if f.get("typeNull") and f.get("name") in rn]
        summary = ", ".join(f"{t} {rc}/{pc}" for t, rc, pc in name_pairs)
        out.append({"key": "rls-reflection|rls-type-name-sets",
                    "state": "CLOSED" if name_pairs and not ref_only and not port_only else "OPEN",
                    "note": (f"the field-name sets of the {len(name_pairs)} rls types match on both sides "
                             f"(count ref/port, same window): {summary}"
                             + ("; no field name is side-only" if not (ref_only or port_only) else
                                f"; ref-only {ref_only[:5]} port-only {port_only[:5]}")
                             + ". `operand` and `logicalOperator` are ENUM-typed on both sides by NAME, so the "
                               "label sets above and this leg together are what a client needs; the per-field "
                               f"TYPE still fails to resolve for {len(unresolved)} port fields "
                               f"({', '.join(unresolved[:4])}), which is `rls-schema|type-field-resolve`, not a "
                               "new row. Captured " + schema.get("capturedAt", "?")),
                    "reference": f"{len(name_pairs)} types, names {summary}",
                    "port": f"side-only names: {(ref_only + port_only)[:4] or 'none'}; unresolved field types "
                            f"{len(unresolved)}",
                    "anchor": f"{RLS_SCHEMA_ANCHOR} (`sides.*.types`)"})
    return out


CORE_BREADTH = SRC / "legs-core-validation-breadth.txt"
# `"message":"..."` inside the printed frame, with the JSON escapes kept so the unescape below is total.
MSG_BODY_RE = re.compile(r'"message"\s*:\s*"((?:[^"\\]|\\.)*)"')


PR_FRAMES = SRC / "legs-pr-frames.txt"
# One line per side per leg, four sides per leg: `RAW side=ref/metadata leg=x http=200 bytes=213 errors=1
# codes=[GRAPHQL_VALIDATION_FAILED] msgs=[...]`. The message array is captured whole, so a comparison of the
# message SETS is decisive where an error COUNT is not - the two frames this block argues about both report
# `errors=1`, and only the messages say which rule ran.
FRAME_LINE = re.compile(r"^RAW side=(\w+)/(\w+) leg=(\S+) http=(\d+) bytes=(\d+) errors=(\d+) "
                        r"codes=(\[[^\]]*\])(.*)$")
FRAME_MSGS = re.compile(r"msgs=(\[.*?\])(?:\s|$)")
FRAME_RCOUNT = re.compile(r"\brcount=(\d+)")


def frame_planes():
    """`{leg: {(side, plane): frame}}` from the four-sided artifact, or None when it is not in the tree."""
    if not PR_FRAMES.exists():
        return None
    out = {}
    for line in PR_FRAMES.read_text(encoding="utf8", errors="replace").splitlines():
        m = FRAME_LINE.match(line.strip())
        if not m:
            continue
        side, plane, leg, http, _byt, errs, codes, rest = m.groups()
        mm = FRAME_MSGS.search(rest)
        rc = FRAME_RCOUNT.search(rest)
        try:
            msgs = json.loads(mm.group(1)) if mm else None
        except ValueError:
            msgs = None
        out.setdefault(leg, {})[(side, plane)] = {
            "http": http, "errs": int(errs), "codes": codes, "msgs": msgs,
            "rcount": rc.group(1) if rc else None,
        }
    return out


def frame_plane_legs():
    """Two property rows over the four-sided window: the missing-unknown-type family, and the refusal wording.

    These are the only two claims the artifact settles for every leg at once, which is why they are aggregated
    rather than emitted per leg: 48 legs x 2 planes would double the region and score the same defect 96 times.
    An instrument asserts a property, so each row states the count it measured and the legs that broke it, and
    both flip CLOSED on their own evidence rather than on a snapshot of the tree.
    """
    frames = frame_planes()
    if frames is None:
        return [{"key": "frames|capture-missing", "state": "CEILING",
                 "note": "`legs-pr-frames.txt` is not in the tree, so the four-sided window this block argues "
                         "from was never captured and neither property below is decidable",
                 "reference": "—", "port": "—", "anchor": "rust/parity/permissions/capture-pr-frames.py"}]
    rel = PR_FRAMES.relative_to(REPO)

    def shape(f):
        return (f["http"], f["errs"], f["codes"], f["msgs"], f["rcount"])

    # `unknown type` family: legs whose ONLY difference is a missing `Unknown type "<X>".` message. One root
    # cause (the variable-type rule never ran) is what makes 21 core legs and 5 metadata legs one row.
    missing = {}
    for plane in ("metadata", "core"):
        legs = []
        for leg in sorted(frames):
            a, b = frames[leg].get(("ref", plane)), frames[leg].get(("port", plane))
            if not a or not b or shape(a) == shape(b):
                continue
            ref_only = [x for x in (a["msgs"] or []) if x not in (b["msgs"] or [])]
            port_only = [x for x in (b["msgs"] or []) if x not in (a["msgs"] or [])]
            if len(ref_only) == 1 and ref_only[0].startswith("Unknown type") and not port_only:
                legs.append((leg, ref_only[0]))
        missing[plane] = legs
    tot = sum(len(v) for v in missing.values())
    types = sorted({re.search(r'Unknown type "([^"]+)"', m).group(1) for _l, m in
                    missing["metadata"] + missing["core"] if re.search(r'Unknown type "([^"]+)"', m)})
    rows = [{
        "key": "frames|unknown-type-rule-never-runs",
        "state": "CLOSED" if tot == 0 else "OPEN",
        "note": (f"no same-plane leg differs only by a missing `Unknown type` message any more, so the "
                 f"variable-type rule ran everywhere it is owed" if tot == 0 else
                 f"{tot} legs across both planes differ from the reference by exactly ONE validation message - "
                 f"the `Unknown type \"<X>\".` that the variable-type rule would emit - and nothing else: "
                 f"metadata {len(missing['metadata'])} legs, core {len(missing['core'])} legs. The names the "
                 f"reference reports and the port never says: {', '.join(types)}. One rule site, so this is "
                 f"counted as a single defect rather than one row per leg; the legs are "
                 f"{', '.join(l for l, _ in (missing['core'] + missing['metadata'])[:8])}"
                 + (" ..." if tot > 8 else "")),
        "reference": f"{tot} legs report an Unknown type message the port omits",
        "port": f"{tot} legs answer one error fewer",
        "anchor": f"{rel}",
    }]

    # `Did you mean` wording on refusals the port DOES emit: the frame's envelope matches and only the
    # suggestion suffix is absent, which a message-count row structurally cannot see.
    suffix = []
    for plane in ("metadata", "core"):
        for leg in sorted(frames):
            a, b = frames[leg].get(("ref", plane)), frames[leg].get(("port", plane))
            if not a or not b or shape(a) == shape(b):
                continue
            for x in (a["msgs"] or []):
                if "Did you mean" not in x:
                    continue
                stem = x.split(" Did you mean")[0]
                if stem in (b["msgs"] or []):
                    suffix.append((plane, leg, x, stem))
    rows.append({
        "key": "frames|refusal-suggestion-suffix",
        "state": "CLOSED" if not suffix else "OPEN-WORDING",
        "note": (f"every refusal the port emits carries the reference's `Did you mean` suffix on both planes"
                 if not suffix else
                 f"{len(suffix)} legs where the port answers the SAME refusal stem as the reference and drops "
                 f"only the suggestion suffix: "
                 + "; ".join(f"{plane}/{leg} ref={x[:78]} / port={stem}" for plane, leg, x, stem in suffix[:3])
                 + (" ..." if len(suffix) > 3 else "")
                 + ". An envelope-and-count comparison scores these EQUAL, so the suffix is the divergence and "
                   "not the frame: the frontend renders the suggestion text. The port's "
                   "`did_you_mean` candidate order also differs from the reference's on the legs where both "
                   "suggest, which is why this row is wording rather than a closed match once the suffix lands"),
        "reference": "refusals carry `Did you mean \"A\", \"B\", or \"C\"?`",
        "port": f"{len(suffix)} refusals answer the stem with no suffix",
        "anchor": f"{rel}",
    })
    return rows


PR_UNIVERSE = SRC / "legs-universe.txt"
# `LEG plane=graphql name=UUID  ref=ACCEPT | port=UNKNOWN -> DIVERGE` - one line per name per plane per SIDE,
# produced by `probe-universe-both-sides.py` inside the capture window, so the reference half carries a live
# token and the port half is the same document against the booted lane server. `ref=`/`port=` are verdict
# classes (ACCEPT / UNKNOWN / NON_INPUT), not message dumps: the question this artifact answers is which names
# a validation rule knows, and a closed list of names is only evidence when something re-measures the whole
# list after every change to it.
UNIVERSE_LEG = re.compile(r"^LEG plane=(\S+) name=(\S+)\s+ref=(\S+) \| port=(\S+) -> (\S+)$")
UNIVERSE_SCHEMA = re.compile(r"^SCHEMA side=(\S+) plane=(\S+) http=(\d+) types=(\d+) scalars=(\[[^\]]*\])")


def universe_legs():
    """Three property rows over the variable-type name universe: the accept/refuse sets per plane, and the rule.

    Aggregated rather than one row per name for the same reason `frame_plane_legs` aggregates: the defect is a
    set membership, so 29 names x 2 planes would score two root causes 58 times. Each row states the counts it
    measured and names the diverging members, and the split is by CAUSE - the CORE accept/refuse set is what
    `CORE_VARIABLE_TYPE_NAMES` decides, the `NON_INPUT` class is the missing `cannot be non-input type` rule
    (no such string in the crate), and the METADATA set belongs to the metadata name universe. Without the
    split, a fix to one of them could never flip the others, and the row that stays open says nothing about
    which gap it is.
    """
    if not PR_UNIVERSE.exists():
        return [{"key": "universe|capture-missing", "state": "CEILING",
                 "note": "`legs-universe.txt` is not in the tree, so the closed name list the core fix rests on "
                         "was never re-measured two-sided and no row in this family is decidable",
                 "reference": "—", "port": "—",
                 "anchor": "rust/parity/permissions/2026-12-06/capture-universe-legs.sh"}]
    rel = PR_UNIVERSE.relative_to(REPO)
    legs, schema = {}, {}
    for line in PR_UNIVERSE.read_text(encoding="utf8", errors="replace").splitlines():
        m = UNIVERSE_LEG.match(line.strip())
        if m:
            legs[(m.group(1), m.group(2))] = (m.group(3), m.group(4))
            continue
        s = UNIVERSE_SCHEMA.match(line.strip())
        if s:
            schema[(s.group(1), s.group(2))] = (s.group(3), s.group(4), s.group(5))
    if not legs:
        return [{"key": "universe|capture-missing", "state": "CEILING",
                 "note": f"`{rel}` exists but carries no `LEG plane= name= ref= port=` lines, so the window "
                         "captured nothing countable and the name universe is undetermined",
                 "reference": "—", "port": "—", "anchor": f"{rel}"}]

    def group(plane, ref_classes):
        agree, broken = [], []
        for (p, name), (ref, port) in sorted(legs.items()):
            if p == plane and ref in ref_classes:
                (agree if ref == port else broken).append((name, ref, port))
        return agree, broken

    def fmt(items):
        return ", ".join(f"{n}(ref={r}/port={p})" for n, r, p in items[:8]) + (" ..." if len(items) > 8 else "")

    def types(side, plane):
        g = schema.get((side, plane))
        return f"{g[1]} types" if g else "no schema leg"

    rows = []
    # 1. The core plane's accept/refuse membership - the claim `CORE_VARIABLE_TYPE_NAMES` exists to satisfy.
    agree, broken = group("graphql", {"ACCEPT", "UNKNOWN"})
    rows.append({
        "key": "universe|core-accept-set",
        "state": "CLOSED" if not broken else "OPEN",
        "note": (f"all {len(agree) + len(broken)} names the reference core path either accepts or reports "
                 "unknown are answered the same way by the port, so the closed list in "
                 "`CORE_VARIABLE_TYPE_NAMES` is the reference's own set and not a narrower one the pins "
                 "green-locked" if not broken else
                 f"{len(broken)} of {len(agree) + len(broken)} core-plane names disagree on accept-vs-unknown "
                 f"with the reference: {fmt(broken)}. The list is a compile-time array, so a name missing from "
                 "it makes the port refuse a document the reference executes - a regression the pins cannot "
                 "see when they only assert the port's own behaviour"),
        "reference": f"core plane {types('ref', 'graphql')}; {len(agree) + len(broken)} names classified",
        "port": f"core plane {types('port', 'graphql')}; {len(broken)} of them answered differently",
        "anchor": f"{rel}; rust/crates/server/src/query/entry/graphql.rs (CORE_VARIABLE_TYPE_NAMES)",
    })
    # 2. The non-input rule: a name that IS declared but is not an input type. Both planes, one cause.
    ni = {}
    for plane in ("graphql", "metadata"):
        ni[plane] = group(plane, {"NON_INPUT"})
    tot_ni = len(ni["graphql"][1]) + len(ni["metadata"][1])
    rows.append({
        "key": "universe|noninput-rule",
        "state": "CEILING" if tot_ni == 0 else "OPEN",
        "note": ("no leg reached the NON_INPUT class on either side, so this artifact cannot decide the rule"
                 if tot_ni == 0 else
                 f"{tot_ni} legs where the reference distinguishes a declared-but-not-input type from an "
                 f"unknown one and the port does not: core {fmt(ni['graphql'][1])}; metadata "
                 f"{fmt(ni['metadata'][1])}. The reference emits `Variable \"$x\" cannot be non-input type "
                 "\"T\".`; that sentence and the rule name `VariablesAreInputTypes` are both absent from the "
                 "crate, so the port collapses the class into `Unknown type` or accepts the declaration. Routed "
                 "in ROUTED-findings.md item 1 - a separate rule site from the core name list above"),
        "reference": "declared non-input names answer `cannot be non-input type`",
        "port": f"{tot_ni} names answered as unknown or accepted instead",
        "anchor": f"{rel}; rust/parity/permissions/2026-12-06/ROUTED-findings.md",
    })
    # 3. The metadata plane's accept/refuse membership - a different name universe, a different owner.
    ma, mb = group("metadata", {"ACCEPT", "UNKNOWN"})
    rows.append({
        "key": "universe|metadata-accept-set",
        "state": "CLOSED" if not mb else "OPEN",
        "note": (f"all {len(ma) + len(mb)} accept-or-unknown names agree on the metadata plane" if not mb else
                 f"{len(mb)} of {len(ma) + len(mb)} metadata-plane names disagree on accept-vs-unknown: "
                 f"{fmt(mb)}. This is not the core fix - the metadata plane resolves names through the "
                 f"metadata schema, whose type set differs from the reference's ({types('ref', 'metadata')} vs "
                 f"{types('port', 'metadata')} here), so the gap belongs to the metadata name universe, not to "
                 "CORE_VARIABLE_TYPE_NAMES"),
        "reference": f"metadata plane {types('ref', 'metadata')}; {len(ma) + len(mb)} names classified",
        "port": f"metadata plane {types('port', 'metadata')}; {len(mb)} of them answered differently",
        "anchor": f"{rel}; rust/crates/server/src/metadata/api/selection.rs",
    })
    return rows


def core_breadth_legs():
    """The port omits one validation diagnostic the reference reports, on both planes, measured not asserted.

    `legs-record-permissions-contract.txt` shows the reference's core plane answering `recordPermissions` with two
    GRAPHQL_VALIDATION_FAILED errors where the port answers one, which reads as a count until something names the
    missing message. This scores `legs-core-validation-breadth.txt` instead: the message SETS per plane, the
    difference between them stated verbatim, and the two `type-absence` controls that decide whether the gap is a
    leaked type registration (the type is declared, so there is nothing to report) or validator breadth (the type
    is absent on both planes and the port still says nothing). A leg whose message count does not match the frame's
    own `errors=` stamp is scored CEILING: that means the printed slice cut the frame, which is the failure mode the
    contract file's `rcount=` counter exists to prevent.
    """
    out = []
    if not CORE_BREADTH.exists():
        return [{"key": "core-breadth|capture-missing", "state": "CEILING",
                 "note": "`legs-core-validation-breadth.txt` is not in the tree, so the missing-diagnostic question "
                         "has no two-sided evidence this batch", "reference": "—", "port": "—",
                 "anchor": "rust/parity/metadata-op-extra-2026-12-04/capture-core-validation-breadth.py"}]
    frames = {}
    for line in CORE_BREADTH.read_text(encoding="utf8", errors="replace").splitlines():
        m = re.match(r"^RAW side=(\S+) leg=(\S+) http=(\d+) bytes=\d+ errors=(\d+)(.*)$", line.strip())
        if not m:
            continue
        side, leg, http, errs, rest = m.groups()
        msgs = [json.loads('"%s"' % t) for t in MSG_BODY_RE.findall(rest)]
        stamped = re.search(r"\btypeLookup=(\w+)", rest)
        frames.setdefault(leg, {})[side] = {
            "http": http, "errs": int(errs), "msgs": set(msgs),
            "truncated": len(msgs) != int(errs), "typeLookup": stamped.group(1) if stamped else None,
            "anchor": f"{CORE_BREADTH.relative_to(REPO)}",
        }

    def pair(leg, plane, claim):
        f = frames.get(leg) or {}
        a, b = f.get(f"ref-{plane}"), f.get(f"port-{plane}")
        key = f"core-breadth|{leg}-{plane}"
        if not a or not b:
            return {"key": key, "state": "CEILING",
                    "note": f"leg={leg} plane={plane.upper()}: only {'/'.join(sorted(f)) or 'no'} side is in the "
                            f"tracked capture, so {claim} is undecidable",
                    "reference": str(a and sorted(a["msgs"])), "port": str(b and sorted(b["msgs"])),
                    "anchor": f"{CORE_BREADTH.relative_to(REPO)}"}
        if a["truncated"] or b["truncated"]:
            return {"key": key, "state": "CEILING",
                    "note": f"leg={leg} plane={plane.upper()}: a frame carries {a['errs'] if a['truncated'] else b['errs']} "
                            "stamped errors but fewer quoted messages survived the printed slice, so the message set "
                            "is not the frame's - the count would be a property of the printer",
                    "reference": str(sorted(a["msgs"])), "port": str(sorted(b["msgs"])),
                    "anchor": f"{CORE_BREADTH.relative_to(REPO)}"}
        missing = sorted(a["msgs"] - b["msgs"])
        extra = sorted(b["msgs"] - a["msgs"])
        if not missing and not extra and a["http"] == b["http"]:
            return {"key": key, "state": "CLOSED",
                    "note": f"leg={leg} plane={plane.upper()}: both planes emit the same "
                            f"{a['errs']} validation message(s) at http {a['http']} - no breadth gap on this pair",
                    "reference": str(sorted(a["msgs"])), "port": str(sorted(b["msgs"])),
                    "anchor": f"{CORE_BREADTH.relative_to(REPO)}"}
        return {"key": key, "state": "OPEN",
                "note": f"leg={leg} plane={plane.upper()}: the reference emits "
                        f"{a['errs']} validation errors and the port {b['errs']}. The message the port is missing is "
                        + "; ".join(f"`{m}`" for m in (missing or extra))
                        + (f" (and the port adds {'; '.join(f'`{m}`' for m in extra)})" if missing and extra else "")
                        + " - a name the error-count rows could not carry, and the same omission on the "
                          f"{plane.upper()} plane means it is the validator, not the stub root",
                "reference": str(sorted(a["msgs"])), "port": str(sorted(b["msgs"])),
                "anchor": f"{CORE_BREADTH.relative_to(REPO)}"}

    for leg, plane in (("vartype-nonsense", "core"), ("vartype-nonsense", "metadata"),
                       ("vartype-metadata-input", "core"), ("vartype-metadata-input", "metadata"),
                       ("vartype-in-root", "core")):
        out.append(pair(leg, plane, "the unknown-variable-type diagnostic"))

    # The two controls. `vartype-in-root` on the metadata plane is deliberately NOT scored here: the same pair of
    # frames is already scored entry-by-entry by `legs-record-permissions-contract.txt`, and one claim scored twice
    # is how two copies of a row end up disagreeing.
    for plane in ("core", "metadata"):
        f = frames.get("type-absence") or {}
        a, b = f.get(f"ref-{plane}"), f.get(f"port-{plane}")
        key = f"core-breadth|type-absence-{plane}"
        if not a or not b or a["typeLookup"] is None or b["typeLookup"] is None:
            out.append({"key": key, "state": "CEILING",
                        "note": f"the {plane.upper()}-plane `__type(name:\"RecordTargetInput\")` lookup is missing "
                                f"from one side of the capture (ref={a and a['typeLookup']}, "
                                f"port={b and b['typeLookup']}), so the leaked-registration alternative is unjudged",
                        "reference": str(a and a["typeLookup"]), "port": str(b and b["typeLookup"]),
                        "anchor": f"{CORE_BREADTH.relative_to(REPO)}"})
            continue
        same = a["typeLookup"] == b["typeLookup"]
        if not same:
            why = (f"the type is {a['typeLookup']} on the reference and {b['typeLookup']} on the port, so the "
                   "breadth reading above has to be re-derived against a genuinely different type map")
        elif a["typeLookup"] == "null":
            why = ("neither plane declares it, so the port's silence cannot be explained by a leaked registration - "
                   "there is no local type for the validator to have found")
        else:
            why = ("both planes declare it here, so an `Unknown type` diagnostic on this plane can only come from a "
                   "name absent on both - and the `vartype-nonsense`/`vartype-metadata-input` legs above use exactly "
                   "such names and still get silence from the port")
        out.append({"key": key, "state": "CLOSED" if same else "OPEN",
                    "note": f"plane={plane.upper()}: `__type(name:\"RecordTargetInput\")` is `{a['typeLookup']}` on "
                            f"the reference and `{b['typeLookup']}` on the port - " + why,
                    "reference": a["typeLookup"], "port": b["typeLookup"],
                    "anchor": f"{CORE_BREADTH.relative_to(REPO)}"})
    return out


ROOT_PROBE = 'query{__schema{mutationType{fields{name}} queryType{fields{name}}}}'
# One mint per origin per process: `live_legs` and `rls_legs` both need a token, and without this the second
# caller re-mints and names its sibling off the FIRST sibling, so a run leaves `port-token-pr-pr.json` behind.
_LEG_MINTED_TOKENS = {}


def _root_counts(origin, token):
    """(mutation_roots, query_roots) for a token, or (None, None) when the port did not answer.

    This is the countable probe: a dead token and an unauthenticated /metadata both produce a well-formed
    frame with zero names, which is exactly the reading that made a batch report an absent surface it had
    never asked about."""
    if not token:
        return None, None
    try:
        doc = _http(origin, "/metadata", token, payload={"query": ROOT_PROBE})[1]
    except Exception as e:  # noqa: BLE001
        print(f"PR_TOKEN_PROBE_ERROR={e!r}", file=sys.stderr)
        return None, None
    schema = (doc.get("data") or {}).get("__schema") or {}
    muts = [f["name"] for f in (schema.get("mutationType") or {}).get("fields", [])]
    qrys = [f["name"] for f in (schema.get("queryType") or {}).get("fields", [])]
    if not muts and not qrys:
        return None, None
    return len(muts), len(qrys)


def _ensure_live_token(origin, token_file):
    """Return the token file this leg may ask with, minting one inside the leg when handed a dead one.

    A batch outlives the ~30-minute token, so a leg that only reads what the caller prepared silently loses its
    voice halfway through a run: the frame stays well formed, every name list is empty, and the rows read as
    evidence. Minting here cannot fix a port that is down, so the outcome is a stamp naming WHICH precondition
    failed (no creds file, sign-in refused, port silent) - never an old state left standing. The caller's file is
    never overwritten; a fresh token goes to a sibling path this leg owns.
    """
    stamp = {"initial": "absent", "minted": "no", "reused": "-", "used": "handed", "verdict": "not_judged_yet"}
    mine = Path(token_file)
    handed_alive = None
    if mine.exists():
        try:
            tok = json.load(open(mine, encoding="utf8")).get("token")
        except Exception as e:  # noqa: BLE001
            tok = None
            stamp["initial"] = f"unreadable({e!r})"
        counts = _root_counts(origin, tok)
        # The handed file is a FALLBACK, never the answer: a batch outlives the ~30-minute token, so this leg
        # mints its own below regardless. The probe is still stamped so a reader can tell whether the fallback
        # would have been usable had the mint failed.
        stamp["initial"] = "alive" if counts[0] is not None else "dead"
        handed_alive = counts[0] is not None
        if handed_alive:
            stamp["reused"] = f"{counts[0]}/{counts[1]}"
    minted_once = _LEG_MINTED_TOKENS.get(origin)
    if minted_once and Path(minted_once).exists():
        stamp.update(initial="alive", minted="yes", used="minted", token_file=minted_once,
                     verdict="reuses_this_runs_own_mint",
                     token_fp=hashlib.sha256(str(json.load(open(minted_once, encoding="utf8")).get("token"))
                                             .encode()).hexdigest()[:10])
        print("PR_LIVE_TOKEN " + " ".join(f"{k}={v}" for k, v in stamp.items()), file=sys.stderr)
        return minted_once
    creds_path = Path(__import__("os").environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json"))
    if not creds_path.exists():
        stamp.update(minted="no", verdict="cannot_mint_no_creds",
                     used="handed" if handed_alive else "none",
                     why=f"creds file {creds_path} is absent - the leg cannot sign in"
                         + (", so it measures with the handed token, which the probe above shows is alive"
                            if handed_alive else " and no live handed token exists to fall back on"))
        print("PR_LIVE_TOKEN " + " ".join(f"{k}={v}" for k, v in stamp.items()), file=sys.stderr)
        return token_file
    stem = mine.stem[:-3] if mine.stem.endswith("-pr") else mine.stem
    out = mine.with_name(stem + "-pr" + mine.suffix)
    if out.exists():
        out.unlink()
    # The PORT token comes from mint-port-token.py (signIn -> getAuthTokensFromLoginToken against the running
    # server, workspace resolved from the parity database); mint-reference-token.py is the reference's sign-in
    # shape and cannot sign against a lane port.
    rc = subprocess.run([sys.executable, str(REPO / "rust" / "tools" / "mint-port-token.py"), origin, str(out)],
                        capture_output=True, text=True)
    minted = out.exists() and rc.returncode == 0
    new_tok = json.load(open(out, encoding="utf8")).get("token") if minted else None
    counts = _root_counts(origin, new_tok)
    mint_ok = bool(minted and counts[0] is not None)
    stamp.update(minted="yes" if minted else f"no(rc={rc.returncode})",
                 reask="-" if counts[0] is None else f"{counts[0]}/{counts[1]}",
                 token_file=str(out) if mint_ok else str(mine),
                 used="minted" if mint_ok else ("handed" if handed_alive else "none"),
                 token_fp="-" if not new_tok else hashlib.sha256(str(new_tok).encode()).hexdigest()[:10])
    stamp["verdict"] = ("minted_countable" if mint_ok else
                        "minted_but_port_names_no_roots" if minted else
                        "mint_refused_fallback_handed_alive" if handed_alive else "mint_refused_no_usable_token")
    stamp["why"] = (f"the leg minted a token but the port still named no root field (mint rc="
                    f"{rc.returncode}, tail: {(rc.stdout + rc.stderr).strip()[-120:] or 'none'}) - a port "
                    "up without an authenticated schema is not an absence of the surface"
                    if minted and counts[0] is None else
                    f"mint refused (rc={rc.returncode}, tail: {(rc.stdout + rc.stderr).strip()[-120:] or 'none'})"
                    if not minted else "")
    if not stamp.get("why"):
        stamp.pop("why", None)
    if mint_ok:
        _LEG_MINTED_TOKENS[origin] = str(out)
    print("PR_LIVE_TOKEN " + " ".join(f"{k}={v}" for k, v in stamp.items()), file=sys.stderr)
    return str(out) if mint_ok else token_file


def live_legs(asked_live):
    """The legs no tracked capture covers: the port's role/permission root surface, RLS behaviour, and
    field-level read/write masks.

    Reads the port origin and token from the environment the batch already exports; never writes to the
    reference. `rls_legs()` below drives the row-level enforcement round-trip against the seeded port and
    restores everything it wrote, and it refuses to run while a canonical leg is live because that leg needs
    `nudge_ui_parity` - a lane taking that database away mid-gate is an environment event, not a verdict.
    `field_legs()` adds the same round-trip for the per-field permissions.

    The KEY SET IS CONSTANT: 15 mutations + 7 queries + the five RLS legs + the five field-permission legs,
    whether or not a port answered.
    A row whose answer is unavailable is `CEILING` with the reason, never a missing row. This is deliberate
    (batch rule 5 - assert a property, not a snapshot): an earlier shape returned the two `live|schema`
    placeholders when no origin was set and 22 per-name rows when one was, so the region would grow and
    shrink with the environment and a run without a booted port would read as 20 deleted rows.
    """
    origin = __import__("os").environ.get("NUDGE_PORT_ORIGIN") if asked_live else None
    token_file = __import__("os").environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
    anchor_ref = "rust/parity/coverage-census-2026-12-05/backend/cc-ref-schema-metadata.json"
    muts = None
    qrys = None
    why = ""
    if not origin:
        why = ("--live was not passed, so the root surface was not queried" if not asked_live else
               "NUDGE_PORT_ORIGIN unset - no port booted for this run, and a source grep of selection.rs "
               "is not a contract")
    else:
        token_file = _ensure_live_token(origin, token_file)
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
    out.extend(rls_legs(asked_live, origin, token_file))
    out.extend(field_legs(asked_live, origin, token_file))
    return out


RLS_MARK = "PR-LEG-MARK"          # the jobTitle this leg owns; nothing else in the fixture carries it
RLS_UNMATCHED = "PR-LEG-NO-SUCH-VALUE"
RLS_LEGS = ("deny", "narrow", "control", "restore", "predicate-echo")
RLS_ANCHOR = "rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py"


def _pg(db, statement):
    """One SQL call through the tracked resolver. The URL is never retyped here: AGENTS.md keeps one Postgres
    on one port and `pg-shared.sh` is the only place that knows it. `-tAc` keeps the reading a bare string."""
    proc = subprocess.run(["sh", "-c", '. "$1" && nudge_psql "$2" -tAc "$3"', "sh",
                           str(REPO / "rust/tools/pg-shared.sh"), db, statement],
                          capture_output=True, text=True)
    return (proc.stdout or "").strip(), (proc.stderr or "").strip()


TAG_RE = re.compile(r"^(DELETE|UPDATE|INSERT|SELECT) \d+$")


def _rows(text):
    """Real returned rows only. `psql -tA -c 'delete ... returning id'` still prints the command tag when the
    statement matched nothing, so a naive `splitlines()` counted `DELETE 0` as one swept row - which made a
    clean run look like it was quietly removing residue it had not left."""
    return [line.strip() for line in (text or "").splitlines()
            if line.strip() and not TAG_RE.match(line.strip())]


def _http(origin, path, token, method="POST", payload=None):
    """(status, parsed body) - and an HTTPError body is a FRAME, not a failure. The deny leg's whole verdict is
    the 403's `code`, so dropping it into an exception path is what made v3 read `-1` instead of PERMISSION_DENIED."""
    body = json.dumps(payload).encode() if payload is not None else None
    req = urllib.request.Request(origin + path, data=body, method=method,
                                 headers={"content-type": "application/json", "authorization": "Bearer " + token})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read().decode())
        except Exception:  # noqa: BLE001
            return e.code, {}
    except Exception as e:  # noqa: BLE001
        return -1, {"__error": repr(e)}


def _frame_err(body):
    """The refusal a mutation frame carries, or "" when it answered data.

    A refused write and a landed one look the same from the record census alone - both leave the workspace
    unrestricted - so the leg keeps the port's own message. That string is what turns an enforcement FAIL into a
    named precondition."""
    if not isinstance(body, dict):
        return str(body)[:120]
    errs = body.get("errors") or []
    if errs and isinstance(errs[0], dict):
        code = ((errs[0].get("extensions") or {}).get("code") or "")
        return (errs[0].get("message", "") or "")[:110] + (f"/{code}" if code else "")
    return str((body.get("extensions") or {}).get("code") or body.get("code") or "")


def _rls_run(origin, token):
    """The enforcement round-trip, and the restore that makes it gate-safe.

    Every number comes from the port or from a SQL census of the table the port reads - the two are compared to
    each other, which is what turns "the API returned 2" into "2 of 4 live rows are visible under this rule".
    """
    import base64
    env = __import__("os").environ
    db = env.get("NUDGE_PARITY_DB", "nudge_ui_parity")
    claims = json.loads(base64.b64decode(token.split(".")[1] + "=="))
    ws = claims["workspaceId"]
    schema, err = _pg(db, f'select "databaseSchema" from core.workspace where id::text=\'{ws}\';')
    if not schema:
        raise RuntimeError(f"the token's workspace {ws} has no schema row ({err}) - the leg cannot census")
    uw, _ = _pg(db, f'select id from core."userWorkspace" where "workspaceId"::text=\'{ws}\' limit 1;')
    role, _ = _pg(db, f'select r.id from core.role r where r."workspaceId"::text=\'{ws}\' and exists (select 1 '
                      f'from core."roleTarget" t where t."roleId"=r.id and t."userWorkspaceId"::text=\'{uw}\');')
    obj, _ = _pg(db, f'select id from core."objectMetadata" where "workspaceId"::text=\'{ws}\''
                     f' and "nameSingular"=\'person\';')
    field, _ = _pg(db, f'select id from core."fieldMetadata" where "objectMetadataId"::text=\'{obj}\''
                       f' and "name"=\'jobTitle\';')
    if not (uw and role and obj and field):
        raise RuntimeError(f"incomplete identity: userWorkspace={uw} role={role} personObject={obj} jobField={field}")

    def census():
        live, _ = _pg(db, f'select count(*) from "{schema}".person where "deletedAt" is null;')
        marked, _ = _pg(db, f'select count(*) from "{schema}".person where "deletedAt" is null'
                            f' and "jobTitle"=\'{RLS_MARK}\';')
        st, body = _http(origin, "/rest/people?limit=200", token, method="GET")
        data = body.get("data") if isinstance(body, dict) else None
        rows = -1
        if isinstance(data, list):
            rows = len(data)
        elif isinstance(data, dict) and data:
            first = next(iter(data.values()))
            rows = len(first) if isinstance(first, list) else -1
        code = ""
        if isinstance(body, dict):
            msgs = body.get("messages")
            code = str(body.get("code") or (msgs[0] if isinstance(msgs, list) and msgs else ""))
        return {"live": live, "marked": marked, "http": st, "rows": rows,
                "total": body.get("totalCount") if isinstance(body, dict) else None, "code": code}

    # Sweep only the residue THIS leg is identifiable by: its own marker values, and the exact four-false
    # object-permission signature it writes. Anything else belongs to someone else and is reported, never
    # deleted - an instrument that guesses at cleanup is how v2 un-provisioned the workspace it measures.
    # The rule sweep is not optional decoration: a run that died between add_rule and the restore leaves a
    # rule whose predicate matches RLS_MARK, and the NEXT run's deny census then answers 200 with the two
    # seeded rows - the leg reads as an enforcement failure when it is really the previous run's residue.
    stale_rows, _ = _pg(db, f'delete from "{schema}".person where "jobTitle"=\'{RLS_MARK}\''
                            f' returning id||\'@\'||coalesce("createdAt"::text,\'-\');')
    stale_pred, _ = _pg(db, f'select coalesce(string_agg("rowLevelPermissionRuleId"::text,\',\'),\'-\') from'
                            f' core."rowLevelPermissionPredicate" where "workspaceId"::text=\'{ws}\' and'
                            f' "value"::text like \'%{RLS_MARK}%\' or "value"::text like \'%{RLS_UNMATCHED}%\';')
    rule_ids = [r for r in ((_rows(stale_pred) or ["-"])[0]).split(",") if r and r != "-"]
    swept_rules = 0
    for rid in rule_ids:
        _pg(db, f'delete from core."rowLevelPermissionPredicate" where "rowLevelPermissionRuleId"::text=\'{rid}\';')
        _pg(db, f'delete from core."rowLevelPermissionRule" where id::text=\'{rid}\' and "workspaceId"::text=\'{ws}\';')
        swept_rules += 1
    stale_perm, perm_err = _pg(db, 'delete from core."objectPermission" where "roleId"::text=\'%s\' and'
                                  ' "objectMetadataId"::text=\'%s\' and "canReadObjectRecords"=false and'
                                  ' "canUpdateObjectRecords"=false and "canSoftDeleteObjectRecords"=false and'
                                  ' "canDestroyObjectRecords"=false'
                                  ' returning id||\'@\'||coalesce("createdAt"::text,\'-\');' % (role, obj))
    foreign = _rows(stale_perm)
    other_restricted, _ = _pg(db, 'select count(*) from core."objectPermission" where "roleId"::text=\'%s\''
                                  ' and "objectMetadataId"::text=\'%s\' and "canReadObjectRecords"=false;'
                              % (role, obj))
    other_rules, _ = _pg(db, 'select count(*) from core."rowLevelPermissionRule" where "workspaceId"::text=\'%s\''
                             ' and "objectMetadataId"::text=\'%s\';' % (ws, obj))
    base = census()
    res = {"schema": schema, "role": role, "base": base,
           "swept_persons": len(_rows(stale_rows)), "swept_perm": len(foreign),
           "swept_rules": swept_rules, "other_restricted": other_restricted, "other_rules": other_rules,
           "swept_detail": ("persons=[%s] perms=[%s] pred_rules=[%s] perm_sql_err=[%s]"
                            % (",".join(_rows(stale_rows)) or "-", ",".join(foreign) or "-",
                               ",".join(rule_ids) or "-", (perm_err or "")[:60]))}
    if other_restricted != "0" or other_rules != "0":
        res["aborted"] = (f"the acting role already carries permission state this leg did not write"
                          f" ({other_restricted} restricted permission rows, {other_rules} rules on the person"
                          " object) - flipping on top of it would hide a real setting and its census would not be"
                          " the leg's own, so the tier stays unjudged until that state is accounted for")
        return res
    ids = []
    for i in (1, 2):
        st, body = _http(origin, "/rest/people", token,
                         payload={"jobTitle": RLS_MARK, "name": {"firstName": "Leg", "lastName": "Mark%d" % i}})
        rec = ((body or {}).get("data") or {}).get("createPerson") or {}
        if rec.get("id"):
            ids.append(rec["id"])
    seeded = census()
    res["seeded"] = seeded
    if seeded["marked"] != "2":
        res["aborted"] = f"the port seeded {seeded['marked']} marker rows through POST /rest/people, not 2"
        return res

    flip = _http(origin, "/metadata", token, payload={
        "query": "mutation($i:UpsertObjectPermissionsInput!){ upsertObjectPermissions"
                 "(upsertObjectPermissionsInput:$i){ objectMetadataId canReadObjectRecords } }",
        "variables": {"i": {"roleId": role, "objectPermissions": [{
            "objectMetadataId": obj, "canReadObjectRecords": False, "canUpdateObjectRecords": False,
            "canSoftDeleteObjectRecords": False, "canDestroyObjectRecords": False}]}}})
    # `id` is deliberately NOT in the selection: the reference's `ObjectPermission` declares nine fields and
    # `id` is not one of them (measured 2026-12-06, `ref-object-permission-type.txt`). Asking for it makes the
    # whole document fail validation, so the read-off never landed and every enforcement census below described
    # an unrestricted workspace - which is how PR-86/87/88 published a product-looking OPEN
    # (`err=Cannot query field "id" on type "ObjectPermission".`, `perm_write rows=0`). Persistence is proven
    # from SQL instead, the same witness the rule leg already uses for its predicate value.
    perm_landed, perm_landed_err = _pg(db, 'select count(*) from core."objectPermission" where "roleId"::text'
                                           '=\'%s\' and "objectMetadataId"::text=\'%s\''
                                           ' and "canReadObjectRecords"=false;' % (role, obj))
    denied = census()
    res["denied"] = denied
    res["perm_landed"] = perm_landed
    res["perm_landed_sql_err"] = (perm_landed_err or "")[:60]
    # The refusal text is part of the measurement. Every enforcement assertion below presupposes this row exists,
    # so a leg that silently continued after a refused write reported a filter regression that was never set up.
    res["perm_leg"] = {"http": flip[0], "rows": perm_landed or "0", "err": _frame_err(flip[1])}

    def add_rule(value):
        # `predicates{}` is deliberately NOT in the response selection. The port now refuses that subfield exactly
        # as the reference does (`legs-pr-frames.txt`, leg `rls-rule-predicates-sub`), so a document carrying it is
        # rejected before execution and the rule persisted nothing - which is what made three enforcement rows
        # read as a filter regression. The predicate's own value is proven from SQL instead (`pred_sql` below),
        # which is the stronger witness: it shows the value reached the row, not just the echo.
        st, body = _http(origin, "/metadata", token, payload={
            "query": "mutation($i:UpsertRowLevelPermissionRulesInput!){ upsertRowLevelPermissionRules(input:$i)"
                     "{ rules{ id canReadRecords } } }",
            "variables": {"i": {"roleId": role, "objectMetadataId": obj,
                                "rules": [{"canReadRecords": True, "predicates": [
                                    {"fieldMetadataId": field, "operand": "IS", "value": value}]}]}}})
        rules = ((body or {}).get("data") or {}).get("upsertRowLevelPermissionRules") or {}
        return {"http": st, "rules": len(rules.get("rules") or []), "echoed": None,
                "err": _frame_err(body)}

    def persisted(value):
        """(rule rows on this object, predicate rows carrying this value) read from SQL.

        Counted at the moment each census runs, not once at the end: the census alone cannot tell a refused
        write from an engine that serves everything, and each `add_rule` upsert REPLACES this role+object's rule
        set, so a single tail count would describe the allow rule only and leave the control census unproven."""
        rules, _ = _pg(db, 'select count(*) from core."rowLevelPermissionRule" where "workspaceId"::text=\'%s\''
                             ' and "objectMetadataId"::text=\'%s\';' % (ws, obj))
        # An f-string, not %-formatting: the LIKE pattern is full of literal `%`, which %-formatting reads as a
        # conversion (that is exactly what made this leg raise ValueError instead of answering).
        preds, _ = _pg(db, f'select count(*) from core."rowLevelPermissionPredicate" where "workspaceId"::text'
                           f'=\'{ws}\' and "value"::text like \'%{value}%\';')
        return rules, preds

    ctrl = add_rule(RLS_UNMATCHED)
    res["control_leg"] = ctrl
    res["ctrl_rule_sql"], res["ctrl_pred_sql"] = persisted(RLS_UNMATCHED)
    res["control"] = census()
    alw = add_rule(RLS_MARK)
    res["allow_leg"] = alw
    res["allow_rule_sql"], res["pred_sql"] = persisted(RLS_MARK)
    res["allow"] = census()
    res["rule_sql"], _ = _pg(db, 'select count(*) from core."rowLevelPermissionRule" where "workspaceId"::text'
                                 '=\'%s\';' % ws)
    tgt_before, _ = _pg(db, 'select count(*) from core."roleTarget" where "userWorkspaceId"::text=\'%s\';' % uw)
    _http(origin, "/metadata", token, payload={
        "query": "mutation($i:UpsertRowLevelPermissionRulesInput!){ upsertRowLevelPermissionRules(input:$i)"
                 "{ rules{ id canReadRecords } } }",
        "variables": {"i": {"roleId": role, "objectMetadataId": obj, "rules": []}}})
    # Undo by identity, not by echoed id: the reference declares no `id` on `ObjectPermission`, so the leg has no
    # id to carry. The triple (role, object, all-four-flags-false) is exactly what this leg wrote, and the
    # pre-flight `other_restricted` guard above proves no one else's row matches it.
    undo_perm, _ = _pg(db, 'delete from core."objectPermission" where "roleId"::text=\'%s\' and'
                           ' "objectMetadataId"::text=\'%s\' and "canReadObjectRecords"=false'
                           ' and "canUpdateObjectRecords"=false and "canSoftDeleteObjectRecords"=false'
                           ' and "canDestroyObjectRecords"=false returning id;' % (role, obj))
    res["perm_undone"] = str(len(_rows(undo_perm)))
    for pid in ids:
        _http(origin, "/rest/people/" + pid, token, method="DELETE")
    _pg(db, f'delete from "{schema}".person where "jobTitle"=\'{RLS_MARK}\';')
    left_rules, _ = _pg(db, 'select count(*) from core."rowLevelPermissionRule" where "workspaceId"::text=\'%s\';' % ws)
    left_pred, _ = _pg(db, 'select count(*) from core."rowLevelPermissionPredicate" where "workspaceId"::text=\'%s\';' % ws)
    left_perm, _ = _pg(db, 'select count(*) from core."objectPermission" where "workspaceId"::text=\'%s\''
                           ' and "canReadObjectRecords"=false;' % ws)
    tgt_after, _ = _pg(db, 'select count(*) from core."roleTarget" where "userWorkspaceId"::text=\'%s\';' % uw)
    done = census()
    res.update({"restored": done, "left_rules": left_rules, "left_pred": left_pred, "left_perm": left_perm,
                "target": f"{tgt_before}->{tgt_after}"})
    return res


def predicate_subfield_row(res):
    """Whether `rules{ predicates }` is refused identically on both sides - what this row can actually decide.

    The echo it used to score no longer exists on either plane: the reference never declares the subfield, and the
    port now refuses it with the same validation message. So the decidable claim is the agreement of the two
    refusals, taken from the four-sided frames window, and predicate persistence is proven from SQL instead."""
    frames = frame_planes() or {}
    leg = frames.get("rls-rule-predicates-sub") or {}
    ref, port = leg.get(("ref", "metadata")), leg.get(("port", "metadata"))
    anchor = "rust/parity/permissions/2026-12-06/legs-pr-frames.txt (leg rls-rule-predicates-sub)"
    key = "live|rls-behaviour|predicate-echo"
    if not ref or not port:
        return {"key": key, "state": "CEILING",
                "note": "the four-sided frames window has no `rls-rule-predicates-sub` leg, so neither side's "
                        "answer to `rules{ predicates }` was observed this run",
                "reference": "-", "port": f"rule_rows_in_sql={res.get('rule_sql')}", "anchor": anchor}
    ref_msg = (ref.get("msgs") or ["-"])[0]
    port_msg = (port.get("msgs") or ["-"])[0]
    agree = ref["codes"] == port["codes"] and ref_msg == port_msg
    return {"key": key, "state": "CLOSED" if agree else "OPEN",
            "note": ("the port refuses `rules{ predicates }` with the reference's own validation message, so the "
                     "rule payload is schema-validated on this root; the enforcement leg therefore proves the "
                     "predicate through the SQL census rather than through an echo neither plane declares"
                     if agree else
                     f"the refusals differ - ref: {ref_msg} | port: {port_msg}"),
            "reference": f"http={ref['http']} codes={ref['codes']} msgs=[{ref_msg}]",
            "port": f"http={port['http']} codes={port['codes']} msgs=[{port_msg}]"
                    f" rule_rows_in_sql={res.get('rule_sql')}",
            "anchor": anchor}


def rls_legs(asked_live, origin, token_file):
    """The five row-level-permission behaviour rows - the tier PR-1 said had no behavioural leg.

    What each assertion means, and what it does NOT claim:
      deny    - the acting role's `canReadAllObjectRecords` is TRUE, yet one object-level read-off row makes the
                port refuse the record list. So object permissions narrow a role that can read everything,
                which is the half of the model the Rust pins never exercise (rls.rs only asserts rendered SQL).
      narrow  - with a rule `jobTitle IS <mark>`, the port serves exactly the marked rows out of a larger live
                table. visible == marked < live.
      control - the same rule pointed at a value no row carries serves NOTHING. Without this, `narrow` cannot
                be told apart from a filter the engine ignores and the fixture happens to satisfy.
      restore - every row the leg wrote is gone, verified by a second census plus rule/predicate/permission
                counts and the membership's roleTarget cardinality. This is the property that makes the leg
                safe to run inside a gate: v2 deleted the fixture's own Admin roleTarget and the workspace then
                answered PERMISSION_DENIED for batches after it.
      predicate-echo - now scores the AGREEMENT of the two refusals rather than an echo. The port used to answer
                `rules[].predicates = null` because payload subfields were not schema-validated on this root; it
                now refuses the subfield with the reference's own message (`legs-pr-frames.txt`, leg
                `rls-rule-predicates-sub`), so neither plane has an echo to compare and the row is decided by
                whether the two refusals match. The predicate's effect is proven from SQL by the four legs above.

    Four assertions score CLOSED/OPEN on the PORT alone: scoring the reference half needs a permission WRITE to
    the read-only `twenty_ref`, which AGENTS.md forbids. The tier's parity claim is therefore PR-1's CEILING,
    and these rows are what makes an enforcement regression in the port fail a gate.
    """
    def ceiling(key, why):
        return {"key": f"live|rls-behaviour|{key}", "state": "CEILING",
                "note": f"the row-level-permission behaviour leg did not answer this batch: {why}",
                "reference": "unaskable without a permission write to twenty_ref (read-only)",
                "port": "not queried", "anchor": RLS_ANCHOR}

    if not origin:
        why = ("--live was not passed, so no port was asked" if not asked_live else
               "NUDGE_PORT_ORIGIN is unset - the root-surface pass runs inside the seeded window, and outside it"
               " there is no port to drive the enforcement round-trip through")
        return [ceiling(k, why) for k in RLS_LEGS]
    # The enforcement legs mint their OWN token rather than trusting the file they were handed: a batch outlives
    # the ~30-minute token, and a silent-dead token makes every census read as "the port serves rows". The stamp
    # names the token the leg actually asked with (`PR_LIVE_TOKEN ... used=minted token_fp=...`).
    token_file = _ensure_live_token(origin, token_file)
    try:
        token = json.load(open(token_file, encoding="utf8")).get("token")
        res = _rls_run(origin, token)
    except Exception as exc:  # noqa: BLE001
        print(f"PR_RLS_RUN_FAILED={exc!r}", file=sys.stderr)
        return [ceiling(k, f"the leg raised {exc!r}") for k in RLS_LEGS]
    if res.get("aborted"):
        print(f"PR_RLS_ABORTED={res['aborted']}", file=sys.stderr)
        # The abort is a nothing-to-measure reading, so it gets the same stamps a judged run prints: a log
        # reader must be able to see WHY the family is unjudged without re-deriving it from the row text.
        print("PR_RLS_MATERIAL live_rows=%s marked_rows=%s rule_rows=%s pred_rows=%s perm_rows=%s"
              " has_material=no" % (res.get("seeded", {}).get("live", "-"),
                                    res.get("seeded", {}).get("marked", "-"), "-", "-",
                                    res.get("perm_landed", "-")), file=sys.stderr)
        print("PR_RLS_LEGS planned=5 judged=0 unjudged=deny/control/narrow/restore reason=no_material",
              file=sys.stderr)
        print("PR_RLS_CAUSE=nothing_to_measure", file=sys.stderr)
        return [ceiling(k, res["aborted"]) for k in RLS_LEGS]

    base, seeded, dn, ct, al, rs = (res["base"], res["seeded"], res["denied"], res["control"],
                                    res["allow"], res["restored"])
    deny_ok = (dn["http"] != 200 and dn["live"] == seeded["live"]) or (dn["http"] == 200 and dn["rows"] == 0)
    control_ok = ct["http"] == 200 and ct["rows"] == 0 and int(ct["live"] or 0) > 0
    narrow_ok = (al["http"] == 200 and str(al["rows"]) == al["marked"] and al["marked"] not in ("0", "")
                 and int(al["rows"]) < int(al["live"] or 0))
    restore_ok = (rs["live"] == base["live"] and rs["rows"] == base["rows"] and res["left_rules"] == "0"
                  and res["left_pred"] == "0" and res["left_perm"] == "0"
                  and len(set(res["target"].split("->"))) == 1)
    echo = res["allow_leg"].get("echoed")
    pl, alw = res.get("perm_leg") or {}, res["allow_leg"]

    def excluded(c):
        """Live rows in SQL minus rows the record list actually served - the enforcement's own output."""
        try:
            return int(int(c["live"]) - int(c["rows"]))
        except (TypeError, ValueError):
            return "n/a"
    excl_ctrl, excl_narrow = excluded(ct), excluded(al)
    # The record censuses cannot tell a refused write from a workspace that simply allows everything - both serve
    # every row - so the SQL counts are the precondition for all four enforcement assertions, and the port's own
    # refusal text is what names it. Without this a refused write scored as a filter regression. The read-off is
    # part of the precondition: with `canReadObjectRecords` still true the engine returns NO filter at all
    # (`rls.rs:368`, `object.operation_allowed`), so every rule census below would describe an unrestricted
    # workspace and the row would read as a product verdict when the setup never applied.
    missing = [name for name, val in (("object read-off row", res.get("perm_landed")),
                                      ("control rule row", res.get("ctrl_rule_sql")),
                                      ("control predicate row", res.get("ctrl_pred_sql")),
                                      ("allow rule row", res.get("allow_rule_sql")),
                                      ("allow predicate row", res.get("pred_sql")))
               if str(val) in ("0", "", "None") or val is None]
    setup_landed = not missing

    # The coordinator's rule: a leg with nothing to filter must not print a regression. The persisted counts above
    # prove the RULE exists; this proves there are ROWS for it to act on. `swept_*` cannot carry that meaning -
    # they are the pre-flight residue sweep taken before the fixture is written, so 0 is the clean-start reading.
    def _n(v):
        try:
            return int(str(v))
        except (TypeError, ValueError):
            return -1
    material = {"live_rows": _n(seeded.get("live")), "marked_rows": _n(seeded.get("marked")),
                "rule_rows": _n(res.get("ctrl_rule_sql")) + _n(res.get("allow_rule_sql")),
                "pred_rows": _n(res.get("ctrl_pred_sql")) + _n(res.get("pred_sql")),
                "perm_rows": _n(res.get("perm_landed"))}
    has_material = material["live_rows"] >= 2 and material["marked_rows"] >= 1 and material["rule_rows"] >= 1
    no_material = (f"the fixture has no material to filter ({material['live_rows']} live person rows,"
                   f" {material['marked_rows']} carrying the marker value, {material['rule_rows']} rule rows in SQL)"
                   " - with no row the narrow and control censuses describe the same empty set, so neither"
                   " assertion is testable and the leg reports nothing-to-measure instead of a verdict")
    judged = 4 if (setup_landed and has_material) else 0
    print("PR_RLS_MATERIAL live_rows=%s marked_rows=%s rule_rows=%s pred_rows=%s perm_rows=%s"
          " has_material=%s" % (material["live_rows"], material["marked_rows"], material["rule_rows"],
                                material["pred_rows"], material["perm_rows"], "yes" if has_material else "no"),
          file=sys.stderr)
    print("PR_RLS_LEGS planned=5 judged=%s unjudged=%s reason=%s"
          % (judged, "none" if judged == 4 else "deny/control/narrow/restore",
             "ok" if judged == 4 else ("setup_not_landed" if not setup_landed else "no_material")),
          file=sys.stderr)
    refused_txt = " and ".join(
        f"{name} http={frame.get('http')} rows={frame.get('rules', frame.get('rows'))}"
        f"{' err=' + frame['err'] if frame.get('err') else ''}"
        for name, frame in (("upsertObjectPermissions", pl), ("upsertRowLevelPermissionRules", alw))
        if not frame.get("rules", frame.get("rows"))) or "both writes answered rows"
    print("PR_RLS legs_planned=5 census_base/seeded=%s/%s marked=%s/%s denied=%s(%s) control=%s narrow=%s/%s"
          " restore=%s/%s"
          " rule_sql=%s pred_sql=%s preflight_swept_persons=%s preflight_swept_perm=%s preflight_swept_rules=%s"
          " target=%s echo=%s"
          " perm_write=http=%s rows=%s err=%s rule_write=http=%s rules=%s err=%s setup_landed=%s verdicts=deny:%s"
          " control:%s narrow:%s restore:%s"
          % (base["live"], seeded["live"], seeded["marked"], al["marked"], dn["http"], dn["code"] or "-",
             ct["rows"], al["rows"], al["live"], rs["live"], rs["rows"], res["rule_sql"], res["pred_sql"],
             res["swept_persons"], res["swept_perm"], res["swept_rules"], res["target"], echo,
             pl.get("http"), pl.get("rows"), pl.get("err") or "-",
             alw.get("http"), alw.get("rules"), alw.get("err") or "-", setup_landed,
             "PASS" if deny_ok else "FAIL", "PASS" if control_ok else "FAIL",
             "PASS" if narrow_ok else "FAIL", "PASS" if restore_ok else "FAIL"), file=sys.stderr)
    # The two numbers that separate the coordinator's two causes, on their own line so a log reader cannot miss
    # them: what the setup PERSISTED and what the enforcement EXCLUDED.
    print("PR_RLS_PERSISTED obj_perm_read_off=%s ctrl_rules=%s ctrl_preds=%s allow_rules=%s allow_preds=%s"
          " sql_err=%s" % (res.get("perm_landed"), res.get("ctrl_rule_sql"), res.get("ctrl_pred_sql"),
                           res.get("allow_rule_sql"), res.get("pred_sql"), res.get("perm_landed_sql_err") or "-"),
          file=sys.stderr)
    print("PR_RLS_EXCLUDED control=%s narrow=%s served=%s/%s live=%s"
          % (excl_ctrl, excl_narrow, ct["rows"], al["rows"], al["live"]), file=sys.stderr)
    print("PR_RLS_CAUSE=%s" % ("setup_write_did_not_persist:" + ",".join(missing) if missing else
                               ("nothing_to_measure" if not has_material else
                                ("runtime_admits_what_the_rule_excludes"
                                 if (excl_ctrl == 0 or excl_narrow == 0) and not (control_ok and narrow_ok)
                                 else "enforcement_answers"))), file=sys.stderr)
    if res.get("swept_detail"):
        # A clean end-state census followed by a non-empty sweep on the NEXT run is the signature of residue the
        # leg does not account for, so the ids and their timestamps are printed rather than silently removed.
        print(f"PR_RLS_SWEPT {res['swept_detail']}", file=sys.stderr)
    measured = {
        "deny": ({"state": "CLOSED" if deny_ok else "OPEN",
                  "port": f"http={dn['http']} code={dn['code'] or '-'} while {dn['live']} rows are live in SQL",
                  "note": "object-level read-off with no rules: the port refuses the record list even though the"
                          " same role carries canReadAllObjectRecords=true, so the RLS filter is applied and not"
                          " short-circuited by the role flag"},
                 {"state": "OPEN", "port": f"http={dn['http']} code={dn['code'] or '-'}, rows={dn['rows']}",
                  "note": "REGRESSION: the port served records that its own object permission says are unreadable"
                          " - the read-off no longer reaches the record path"}),
        "control": ({"state": "CLOSED" if control_ok else "OPEN",
                     "port": f"served={ct['rows']} of live={ct['live']} with value={RLS_UNMATCHED}",
                     "note": "a rule matching no row serves nothing, which is the control that makes the narrow"
                             " leg decisive: the predicate VALUE reaches SQL rather than the rule's mere presence"},
                    {"state": "OPEN", "port": f"served={ct['rows']} http={ct['http']} of live={ct['live']}",
                     "note": "REGRESSION: an unmatched row-level predicate no longer filters, so the engine is"
                             " treating the rule as allow-all"}),
        "narrow": ({"state": "CLOSED" if narrow_ok else "OPEN",
                    "port": f"served={al['rows']} == marked={al['marked']} of live={al['live']}",
                    "note": "row-level permission rules filter records at read time: `jobTitle IS <mark>`"
                            " narrows the served set to exactly the matching rows"},
                   {"state": "OPEN", "port": f"served={al['rows']} marked={al['marked']} live={al['live']}",
                    "note": "REGRESSION: the marked rows and the served rows no longer agree, so the rule is not"
                            " being compiled into the record query"}),
        "restore": ({"state": "CLOSED" if restore_ok else "OPEN",
                     "port": f"{rs['live']} live rows back to baseline {base['live']}, rule_rows={res['left_rules']},"
                             f" predicate_rows={res['left_pred']}, denied_perm_rows={res['left_perm']},"
                             f" roleTarget={res['target']}",
                     "note": "the leg undoes itself and proves it - this is what makes an enforcement leg safe to"
                             " run inside a gate (v2 left the fixture without its Admin roleTarget)"},
                    {"state": "OPEN", "port": f"{rs['live']}/{base['live']} rows, rules={res['left_rules']},"
                                              f" preds={res['left_pred']}, perms={res['left_perm']},"
                                              f" roleTarget={res['target']}",
                     "note": "DIRTY: the enforcement leg left residue in the workspace the ledger identity owns,"
                             " so the next batch measures a restricted workspace"}),
    }
    out = []
    blocked = (f"the permission state this leg depends on never reached SQL - missing [{', '.join(missing)}]"
               f" | frames: {refused_txt}. With no rule row or no read-off row in SQL every record census"
               " describes an unrestricted workspace (`rls.rs:368` returns no filter when the object read is"
               " allowed), so this assertion was not actually tested; the refusal is scored by its own"
               " `setup-refused` row")
    for key in RLS_LEGS:
        if key == "predicate-echo":
            out.append(predicate_subfield_row(res))
            continue
        passed = {"deny": deny_ok, "control": control_ok, "narrow": narrow_ok, "restore": restore_ok}[key]
        if not setup_landed or not has_material:
            # Including `restore`: an undo of nothing is not the property the row claims to prove. Same reasoning
            # applies to an empty fixture - every census would describe the same zero rows.
            out.append(ceiling(key, no_material if setup_landed else blocked))
            continue
        chosen = measured[key][0 if passed else 1]
        out.append({"key": f"live|rls-behaviour|{key}", "state": chosen["state"], "note": chosen["note"],
                    "reference": "unaskable without a permission write to twenty_ref (read-only)",
                    "port": chosen["port"], "anchor": RLS_ANCHOR})
    out.append({"key": "live|rls-behaviour|setup-refused", "state": "CLOSED" if setup_landed else "OPEN",
                "note": ("both permission writes land: the object read-off row and the row-level rule row exist in"
                         " SQL after their mutations, which is what makes the four enforcement assertions above"
                         " decidable rather than vacuous"
                         if setup_landed else
                         "the port refuses to persist its own permission state: the mutations answer but no rule row"
                         " and no predicate row appear, so no enforcement state can be set through the API the"
                         " ledger identity uses and the enforcement legs are blocked behind this. The refusal is a"
                         " write-path defect, not an engine result - `roles.rs:1343` inserts with"
                         " `\"workspaceId\" = ctx.workspace_id`, so either the role the token resolves is not the"
                         " one the insert can name, or the frame carries an error the row below prints verbatim"),
                "reference": "unaskable - the reference is read-only, so only the port's write behaviour is observed",
                "port": f"rule_rows_in_sql={res['ctrl_rule_sql']}/{res['allow_rule_sql']}"
                        f" predicate_rows={res['ctrl_pred_sql']}/{res['pred_sql']}"
                        f" object_permission_read_off_rows={res.get('perm_landed')}"
                        f" material_live_rows={material['live_rows']}"
                        f" material_marked_rows={material['marked_rows']}"
                        f" undone={res.get('perm_undone')} | {refused_txt}",
                "anchor": "rust/crates/server/src/metadata/api/roles.rs:1343 (upsert_row_level_permission_rules)"})
    return out


FIELD_LEGS = ("field-read-mask", "field-explicit-reject", "field-write-mask", "field-label-identifier",
              "field-restore")
FIELD_ANCHOR = RLS_ANCHOR


def _field_run(origin, token):
    """The per-field permission round-trip: hide one field for the acting role, read it four ways, undo it.

    Same safety contract as `_rls_run`: the leg writes only rows it can name afterwards (field-permission rows
    carrying its own role/object/field triple with both flags false, plus one marker person), it refuses to
    flip on top of permission state it did not write, and every patch targets that marker record so no fixture
    row is ever written.

    What the legs learned the first time they were driven (probe v2/v3, 2026-12-06): the record list is masked
    rather than denied (the hidden KEY disappears, its siblings and the row count stay), the explicit
    `?fields=` path answers 400 with the unreadable field named, `PATCH` answers 403 PERMISSION_DENIED with
    `no permission to write field "jobTitle" on "person"`, and the read flag and the write flag are
    independent - a field with read back on and write off is still refused for writing.
    """
    import base64
    env = __import__("os").environ
    db = env.get("NUDGE_PARITY_DB", "nudge_ui_parity")
    claims = json.loads(base64.b64decode(token.split(".")[1] + "=="))
    ws = claims["workspaceId"]
    schema, err = _pg(db, f'select "databaseSchema" from core.workspace where id::text=\'{ws}\';')
    if not schema:
        raise RuntimeError(f"the token's workspace {ws} has no schema row ({err}) - the leg cannot census")
    uw, _ = _pg(db, f'select id from core."userWorkspace" where "workspaceId"::text=\'{ws}\' limit 1;')
    role, _ = _pg(db, f'select r.id from core.role r where r."workspaceId"::text=\'{ws}\' and exists (select 1 '
                      f'from core."roleTarget" t where t."roleId"=r.id and t."userWorkspaceId"::text=\'{uw}\');')
    line, _ = _pg(db, f'select id||\'|\'||coalesce("labelIdentifierFieldMetadataId"::text,\'-\')'
                      f' from core."objectMetadata" where "workspaceId"::text=\'{ws}\' and "nameSingular"=\'person\';')
    obj, label_id = (line.split("|") + ["-"])[:2]
    job, _ = _pg(db, f'select id from core."fieldMetadata" where "objectMetadataId"::text=\'{obj}\''
                     f' and "name"=\'jobTitle\';')
    label_name, _ = _pg(db, f'select "name" from core."fieldMetadata" where id::text=\'{label_id}\';')
    if not (uw and role and obj and job and label_name):
        raise RuntimeError(f"incomplete identity: userWorkspace={uw} role={role} personObject={obj}"
                           f" jobField={job} labelField={label_id}/{label_name}")

    def read(query="?limit=200"):
        st, body = _http(origin, "/rest/people" + query, token, method="GET")
        data = body.get("data") if isinstance(body, dict) else None
        recs = data if isinstance(data, list) else (
            next(iter(data.values())) if isinstance(data, dict) and data else [])
        recs = [r for r in recs if isinstance(r, dict)] if isinstance(recs, list) else []
        msgs = (body or {}).get("messages") or []
        frame = str((msgs[0] if msgs else (body or {}).get("code") or ""))[:120]
        return {"st": st, "rows": len(recs), "keys": len(recs[0]) if recs else 0,
                "job_n": sum(1 for r in recs if "jobTitle" in r),
                "label_n": sum(1 for r in recs if label_name in r), "frame": frame}

    def patch(rec_id, data):
        st, body = _http(origin, "/rest/people/" + rec_id, token, method="PATCH", payload={"data": data})
        msgs = (body or {}).get("messages") or []
        errs = (body or {}).get("errors") or []
        code = str((body or {}).get("code") or "")
        if not code and errs:
            code = str(((errs[0] or {}).get("extensions") or {}).get("code") or "")
        return {"st": st, "code": code or (errs[0].get("message", "") if errs else ""),
                "frame": str((msgs[0] if msgs else code))[:120]}

    def flip(field_id, can_read, can_write):
        st, body = _http(origin, "/metadata", token, payload={
            "query": "mutation($i:UpsertFieldPermissionsInput!){ upsertFieldPermissions"
                     "(upsertFieldPermissionsInput:$i){ id canReadFieldValue canUpdateFieldValue } }",
            "variables": {"i": {"roleId": role, "fieldPermissions": [{
                "objectMetadataId": obj, "fieldMetadataId": field_id,
                "canReadFieldValue": can_read, "canUpdateFieldValue": can_write}]}}})
        ids = [p.get("id") for p in ((body or {}).get("data") or {}).get("upsertFieldPermissions") or []
               if p.get("id")]
        errs = (body or {}).get("errors") or []
        return {"http": st, "ids": ids, "err": (errs[0].get("message", "") if errs else "")[:110]}

    # Residue with the legs' own signature only. The marker person is swept by its jobTitle because a run that
    # died after the create would otherwise leave a row every later baseline census counts.
    swept_rows, _ = _pg(db, f'delete from core."fieldPermission" where "roleId"::text=\'{role}\' and'
                            f' "objectMetadataId"::text=\'{obj}\' and "fieldMetadataId"::text in'
                            f' (\'{job}\',\'{label_id}\') and "canReadFieldValue"=false and'
                            f' "canUpdateFieldValue"=false returning id||\'@\'||coalesce("updatedAt"::text,\'-\');')
    swept_persons, _ = _pg(db, f'delete from "{schema}".person where "jobTitle"=\'{RLS_MARK}\' returning id;')
    foreign, _ = _pg(db, f'select count(*) from core."fieldPermission" where "roleId"::text=\'{role}\' and'
                         f' "objectMetadataId"::text=\'{obj}\';')
    tgt_before, _ = _pg(db, f'select count(*) from core."roleTarget" where "userWorkspaceId"::text=\'{uw}\';')
    base = read()
    res = {"schema": schema, "role": role, "base": base, "label_name": label_name,
           "swept_perms": len(_rows(swept_rows)), "swept_persons": len(_rows(swept_persons)),
           "swept_detail": "perms=[%s]" % (",".join(_rows(swept_rows)) or "-"),
           "target": f"{tgt_before}->{tgt_before}"}
    if foreign != "0":
        res["aborted"] = (f"the acting role already carries {foreign} field-permission row(s) on the person"
                          " object that this leg did not write - masking on top of them would hide a real"
                          " setting and the restore census would not be the leg's own, so the tier stays"
                          " unjudged until that state is accounted for")
        return res

    st, body = _http(origin, "/rest/people", token,
                     payload={"jobTitle": RLS_MARK, "name": {"firstName": "Leg", "lastName": "Field"}})
    marker = ((body or {}).get("data") or {}).get("createPerson", {}).get("id")
    seeded = read()
    res["seeded"] = seeded
    if not marker or seeded["job_n"] < 1:
        res["aborted"] = f"the port did not create the marker record the write legs patch (id={marker})"
        return res
    res["ask_before"] = read("?limit=200&fields=id,jobTitle,position")
    res["patch_before"] = patch(marker, {"jobTitle": RLS_MARK})

    f1 = flip(job, False, False)
    res["flip"] = f1
    if f1["http"] != 200 or not f1["ids"]:
        res["aborted"] = f"upsertFieldPermissions did not answer ({f1['http']} {f1['err'] or 'no ids'})"
        return res
    res["mask"] = read()
    res["ask_hidden"] = read("?limit=200&fields=id,jobTitle,position")
    res["ask_clean"] = read("?limit=200&fields=id,position")
    res["w_hidden"] = patch(marker, {"jobTitle": RLS_MARK})
    res["w_sibling"] = patch(marker, {"position": 3})

    # Read back ON, write still OFF: if the field reappears while the patch stays refused, the two flags are
    # genuinely separate controls rather than one mask wearing two hats.
    f2 = flip(job, True, False)
    res["flip_read_on"] = f2
    res["read_on"] = read()
    res["w_read_on"] = patch(marker, {"jobTitle": RLS_MARK})

    f3 = flip(label_id, False, False)
    res["flip_label"] = f3
    res["label"] = read()
    res["label_ask"] = read("?limit=200&fields=id," + label_name)
    res["w_label"] = patch(marker, {"name": {"firstName": "Leg", "lastName": "Field"}})

    # Undo through the MUTATION, not SQL: the permission cache is version-keyed and a bare row delete does not
    # bump it, so a SQL-only restore leaves the mask answering for the rest of the run (measured on probe v1).
    f4 = flip(job, True, True)
    f5 = flip(label_id, True, True)
    ids = []
    for f in (f1, f2, f3, f4, f5):
        ids += [i for i in f["ids"] if i not in ids]
    for pid in ids:
        _pg(db, f'delete from core."fieldPermission" where id::text=\'{pid}\' and "roleId"::text=\'{role}\';')
    _http(origin, "/rest/people/" + marker, token, method="DELETE")
    _pg(db, f'delete from "{schema}".person where "jobTitle"=\'{RLS_MARK}\';')
    left_perm, _ = _pg(db, f'select count(*) from core."fieldPermission" where "roleId"::text=\'{role}\' and'
                           f' "objectMetadataId"::text=\'{obj}\';')
    tgt_after, _ = _pg(db, f'select count(*) from core."roleTarget" where "userWorkspaceId"::text=\'{uw}\';')
    done = read()
    res.update({"restored": done, "left_perm": left_perm, "perm_ids": ids,
                "target": f"{tgt_before}->{tgt_after}"})
    return res


def field_legs(asked_live, origin, token_file):
    """The five field-level permission behaviour rows.

      field-read-mask      one `canReadFieldValue=false` row removes the KEY from every served record while
                           the row count and all siblings stay - so it is a field mask, not an object denial.
      field-explicit-reject naming the hidden field in `?fields=` answers 400 with the field named in the
                           message, and the same request without it answers 200 - the mask is enforced at
                           selection time too, and the message separates "unreadable" from "unknown".
      field-write-mask     `canUpdateFieldValue=false` makes PATCH of that field a 403 PERMISSION_DENIED that
                           names the field, while PATCH of a sibling on the same record succeeds; with read
                           back on and write off the field is served again and STILL refused for writing, which
                           is what makes this a separate control rather than a side effect of the read mask.
      field-label-identifier a read-off on the object's labelIdentifierFieldMetadataId does NOT hide it - the
                           port converts it into an update restriction (restrict.rs:67-71), measured as the
                           label key still served and PATCH of it refused.
      field-restore        every field-permission row and the marker person the legs wrote are gone, verified
                           by census, and the field is served again - the property that makes this safe to run
                           inside a gate.

    All five score on the PORT alone; the reference half needs a permission WRITE to the read-only
    `twenty_ref`, which AGENTS.md forbids.
    """
    def ceiling(key, why):
        return {"key": f"live|field-behaviour|{key}", "state": "CEILING",
                "note": f"the field-level permission leg did not answer this batch: {why}",
                "reference": "unaskable without a permission write to twenty_ref (read-only)",
                "port": "not queried", "anchor": FIELD_ANCHOR}

    if not origin:
        why = ("--live was not passed, so no port was asked" if not asked_live else
               "NUDGE_PORT_ORIGIN is unset - the field-mask pass runs inside the seeded window, and outside it"
               " there is no port to drive the round-trip through")
        return [ceiling(k, why) for k in FIELD_LEGS]
    try:
        token = json.load(open(token_file, encoding="utf8")).get("token")
        res = _field_run(origin, token)
    except Exception as exc:  # noqa: BLE001
        print(f"PR_FIELD_RUN_FAILED={exc!r}", file=sys.stderr)
        return [ceiling(k, f"the leg raised {exc!r}") for k in FIELD_LEGS]
    if res.get("aborted"):
        print(f"PR_FIELD_ABORTED={res['aborted']}", file=sys.stderr)
        return [ceiling(k, res["aborted"]) for k in FIELD_LEGS]

    base, seeded, mask = res["base"], res["seeded"], res["mask"]
    ask0, ask1, clean1 = res["ask_before"], res["ask_hidden"], res["ask_clean"]
    wh, wsib, ron, wre, done = (res["w_hidden"], res["w_sibling"], res["read_on"], res["w_read_on"],
                                res["restored"])
    lab, lab_ask, wlab = res["label"], res["label_ask"], res["w_label"]
    mask_ok = (mask["st"] == 200 and mask["job_n"] == 0 and mask["rows"] == seeded["rows"]
               and mask["label_n"] == seeded["label_n"] and mask["keys"] + 1 == seeded["keys"]
               and base["job_n"] == base["rows"])
    ask_ok = (ask0["st"] == 200 and ask1["st"] == 400 and "jobTitle" in ask1["frame"]
              and "unreadable" in ask1["frame"] and clean1["st"] == 200 and clean1["rows"] == seeded["rows"])
    write_ok = (wh["st"] == 403 and "jobTitle" in wh["frame"] and wsib["st"] == 200
                and ron["job_n"] == ron["rows"] and ron["rows"] == seeded["rows"] and wre["st"] == 403)
    label_ok = (lab["st"] == 200 and lab["rows"] == seeded["rows"] and lab["label_n"] == lab["rows"]
                and lab_ask["st"] == 200 and wlab["st"] == 403 and res["label_name"] in wlab["frame"])
    restore_ok = (done["st"] == 200 and done["job_n"] == done["rows"] and done["rows"] == base["rows"]
                  and done["keys"] == base["keys"] and res["left_perm"] == "0"
                  and len(set(res["target"].split("->"))) == 1)
    print("PR_FIELD legs=5 base=%s/%s mask=%s/%s ask=%s(%s) clean=%s write=%s(%s) sibling=%s"
          " read_on=%s/%s write_after_read_on=%s label=%s/%s label_ask=%s label_write=%s restore=%s/%s"
          " left_perm=%s swept_perms=%s swept_persons=%s target=%s verdicts=mask:%s reject:%s write:%s"
          " label:%s restore:%s"
          % (base["rows"], base["job_n"], mask["rows"], mask["job_n"], ask1["st"],
             (ask1["frame"] or "-")[:46], clean1["st"], wh["st"], (wh["code"] or "-"), wsib["st"],
             ron["rows"], ron["job_n"], wre["st"], lab["label_n"], lab["rows"], lab_ask["st"], wlab["st"],
             done["rows"], done["job_n"], res["left_perm"], res["swept_perms"], res["swept_persons"],
             res["target"], "PASS" if mask_ok else "FAIL", "PASS" if ask_ok else "FAIL",
             "PASS" if write_ok else "FAIL", "PASS" if label_ok else "FAIL",
             "PASS" if restore_ok else "FAIL"), file=sys.stderr)
    if res.get("swept_detail"):
        print(f"PR_FIELD_SWEPT {res['swept_detail']}", file=sys.stderr)
    measured = {
        "field-read-mask": (
            {"state": "CLOSED" if mask_ok else "OPEN",
             "port": f"{mask['rows']} records served with jobTitle on {mask['job_n']} of them (baseline"
                     f" {base['job_n']}/{base['rows']}), keys/record {mask['keys']} vs {seeded['keys']},"
                     f" label still on {mask['label_n']}",
             "note": "one canReadFieldValue=false row removes the field from the record list rather than"
                     " denying the list: every sibling key and the row count survive, so the mask is applied"
                     " per column at selection time"},
            {"state": "OPEN", "port": f"{mask['rows']} rows, jobTitle on {mask['job_n']}, keys={mask['keys']}",
             "note": "REGRESSION: the field permission no longer removes the column from a masked record read"
                     " (or the mask now takes the whole record with it), so canReadFieldValue is not reaching"
                     " the select path"}),
        "field-explicit-reject": (
            {"state": "CLOSED" if ask_ok else "OPEN",
             "port": f"?fields=id,jobTitle,position -> http={ask1['st']} \"{ask1['frame'][:70]}\" while"
                     f" ?fields=id,position -> {clean1['st']} ({clean1['rows']} rows); before the flip the"
                     f" hidden selection answered {ask0['st']}",
             "note": "asking for the hidden field by name is refused and the refusal NAMES the field: the port"
                     " folds unreadable into the same 400 as unknown, so a caller cannot tell a masked field"
                     " from a misspelled one - the shape the ledger has no row for until now"},
            {"state": "OPEN", "port": f"http={ask1['st']} frame=\"{ask1['frame'][:70]}\"",
             "note": "REGRESSION: an explicit selection of a field the role cannot read is no longer refused"
                     " by name, so the fields= path stopped consulting the mask"}),
        "field-write-mask": (
            {"state": "CLOSED" if write_ok else "OPEN",
             "port": f"PATCH jobTitle -> {wh['st']} {wh['code']} \"{wh['frame'][:70]}\", PATCH position on the"
                     f" same record -> {wsib['st']}; with read back ON and write OFF the field is served again"
                     f" ({ron['job_n']}/{ron['rows']}) and PATCH still -> {wre['st']}",
             "note": "canUpdateFieldValue=false is enforced per field on the write path, independently of the"
                     " read flag: the hidden write is refused with the field named, a sibling write on the same"
                     " record succeeds, and the read/write flags do not substitute for each other"},
            {"state": "OPEN", "port": f"PATCH hidden -> {wh['st']} {wh['code']}, sibling -> {wsib['st']},"
                                      f" read-on hidden write -> {wre['st']}",
             "note": "REGRESSION: the write mask no longer refuses a patch to the field whose"
                     " canUpdateFieldValue is false, so the flag is decorative on the update path"}),
        "field-label-identifier": (
            {"state": "CLOSED" if label_ok else "OPEN",
             "port": f"read-off on the label field {res['label_name']}: still served on"
                     f" {lab['label_n']}/{lab['rows']} records, ?fields=id,{res['label_name']} ->"
                     f" {lab_ask['st']}, PATCH {res['label_name']} -> {wlab['st']}",
             "note": "the object's label identifier field cannot be hidden from reads: the port turns a"
                     " read-off on it into an update restriction (restrict.rs:67-71), measured as the label"
                     " still served while the write to it is refused with the field named"},
            {"state": "OPEN", "port": f"label served on {lab['label_n']}/{lab['rows']}, ask -> {lab_ask['st']},"
                                      f" patch -> {wlab['st']} {wlab['code']}",
             "note": "REGRESSION: the label-identifier exemption no longer holds - either the label went"
                     " unreadable (records lose their display name) or the read-off stopped becoming a write"
                     " restriction"}),
        "field-restore": (
            {"state": "CLOSED" if restore_ok else "OPEN",
             "port": f"{done['rows']} records back to the {base['rows']}-row baseline with jobTitle on"
                     f" {done['job_n']}, fieldPermission rows for this role+object={res['left_perm']},"
                     f" roleTarget={res['target']}, swept at entry: {res['swept_perms']} perm(s),"
                     f" {res['swept_persons']} marker person(s)",
             "note": "the field legs undo themselves: the mask is lifted through the mutation (the permission"
                     " cache is version-keyed, so a bare row delete would leave the mask answering), the rows"
                     " are removed, and the census proves the workspace is back to what it was"},
            {"state": "OPEN", "port": f"{done['rows']}/{base['rows']} rows, jobTitle on {done['job_n']},"
                                      f" left_perm={res['left_perm']}, roleTarget={res['target']}",
             "note": "DIRTY: a field-permission row outlived its leg, so the next batch measures a workspace"
                     " with a field hidden"}),
    }
    out = []
    passed = {"field-read-mask": mask_ok, "field-explicit-reject": ask_ok, "field-write-mask": write_ok,
              "field-label-identifier": label_ok, "field-restore": restore_ok}
    for key in FIELD_LEGS:
        chosen = measured[key][0 if passed[key] else 1]
        out.append({"key": f"live|field-behaviour|{key}", "state": chosen["state"], "note": chosen["note"],
                    "reference": "unaskable without a permission write to twenty_ref (read-only)",
                    "port": chosen["port"], "anchor": FIELD_ANCHOR})
    return out


sys.exit(main())
