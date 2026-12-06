#!/usr/bin/env python3
"""Score every penalised root in the two-sided artifact against the LIVE port /metadata plane.

Why this file exists: `root-type-edges-missing-2026-12-06.md` is a fix list, and the coordinator's rule for
this tier is that the live `__type(name:)` answer is the contract - a source grep of `ROOT_TYPE_TEXTS` proves
what the table says, not what the server serves. Two requests (one per root) cover all 52 rows, so the whole
list is re-measured instead of sampled.

Comparison is on the NAMED type (wrappers stripped) because the artifact's `refNamed` is the reference's
named type while the table stores the full type text; requiring the wrappers to match would score a correct
edge as a divergence.

Usage: python3 rust/parity/coverage-census-2026-12-05/census/probe-root-edges-live.py <capturedAt-ISO>
Env: CCS_PORT_ORIGIN (default http://127.0.0.1:3079), CCS_PORT_TOKEN (default /tmp/ccs-port-token.json)
"""
import json
import os
import re
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", "..", ".."))
ART = os.path.join(REPO, "rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json")
SELECTION = os.path.join(REPO, "rust/crates/server/src/metadata/api/selection.rs")
OUT = os.path.join(HERE, "root-edges-live-recheck-2026-12-06.json")
ORIGIN = os.environ.get("CCS_PORT_ORIGIN", "http://127.0.0.1:3079")
TOKEN_FILE = os.environ.get("CCS_PORT_TOKEN", "/tmp/ccs-port-token.json")


def core(t):
    return re.sub(r"[\[\]!]", "", str(t or "")).strip()


def table_entries():
    """{root: {named type}} from ROOT_TYPE_TEXTS.

    The `,?` in the pattern is load-bearing: rustfmt writes a wrapped entry with a trailing comma after the
    second string, and a regex without it silently drops every multi-line row - measured, that read 469 as
    406 and reported two closed edges as still missing.
    """
    lines = open(SELECTION, encoding="utf8").read().splitlines()
    start = next(i for i, l in enumerate(lines) if l.startswith("const ROOT_TYPE_TEXTS"))
    stop = next(i for i in range(start + 1, len(lines)) if lines[i] == "];")
    out = {}
    for root, text in re.findall(r'\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,?\s*\)', "\n".join(lines[start:stop])):
        out.setdefault(root, set()).add(core(text))
    return out, stop - start


def gql(query, tok):
    req = urllib.request.Request(
        f"{ORIGIN}/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json", "authorization": f"Bearer {tok}",
                 "host": "twenty.localhost"},
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.load(r)
    except Exception as exc:  # noqa: BLE001 - the probe reports the failure class, never raises
        return {"transportError": f"{type(exc).__name__}: {exc}"}


def type_text(t):
    """Rebuild GraphQL typeRef text like `[ViewGroup!]!`.

    Recursive on purpose: a loop that appends wrappers cannot place a name inside its own brackets, and the
    truncated text it produced for `[T!]!` read as an absent edge for every list-returning root.
    """
    if not t:
        return ""
    kind = t.get("kind")
    if kind == "NON_NULL":
        return type_text(t.get("ofType")) + "!"
    if kind == "LIST":
        return f"[{type_text(t.get('ofType'))}]"
    return t.get("name") or kind or ""


def root_fields(root, tok):
    # Five levels of ofType: the reference nests `[T!]!` four deep (NON_NULL > LIST > NON_NULL > named), and a
    # shallower selection silently returns "[!!" - a truncated text that cannot match any type name.
    q = ('{ __type(name: "%s") { fields { name type { kind name ofType { kind name ofType { kind name '
         'ofType { kind name ofType { kind name } } } } } } } }' % root)
    ans = gql(q, tok)
    if ans.get("errors") or ans.get("transportError"):
        return None, ans
    t = (ans.get("data") or {}).get("__type")
    if not t or t.get("fields") is None:
        return None, ans
    return {f["name"]: type_text(f["type"]) for f in t["fields"]}, None


def main():
    captured_at = sys.argv[1] if len(sys.argv) > 1 else ""
    art = json.load(open(ART, encoding="utf8"))
    table, block_lines = table_entries()
    tok = None
    try:
        raw = json.load(open(TOKEN_FILE, encoding="utf8"))
        for k in ("token", "accessToken", "jwt"):
            tok = tok or raw.get(k)
        tok = tok or (raw.get("data") or {}).get("token")
    except OSError as exc:
        print(f"CCS_RTE_TOKEN_UNREADABLE {exc}")
    print(f"CCS_RTE_SOURCE entries={len(table)} unique_roots={len(table)} block_lines={block_lines} "
          f"table={os.path.relpath(SELECTION, REPO)}")
    if not tok:
        print("CCS_RTE_LIVE=skipped no usable token - the source figures above stand, the live leg is UNJUDGED")
        live_ok = False
    else:
        print(f"CCS_RTE_TOKEN_LEN={len(tok)} origin={ORIGIN}")
        live_ok = True

    rows, roots_live = [], {}
    for row in sorted(art["rows"], key=lambda r: (r["kind"], r["root"])):
        # `kind` is the ROOT TYPE (Query/Mutation) and `root` is the field name - the artifact spells them the
        # other way round from what a reader expects, so the names here are pinned to avoid a false zero.
        rtype, field, want = row["kind"], row["root"], core(row["refNamed"])
        src_hit = want in table.get(field, set())
        live_hit = None
        live_text = None
        if live_ok:
            if rtype not in roots_live:
                fields, err = root_fields(rtype, tok)
                if err is not None:
                    print(f"CCS_RTE_ROOT_UNJUDGED {rtype} {str(err)[:160]}")
                    live_ok = False
                    fields = {}
                roots_live[rtype] = fields
            live_text = roots_live[rtype].get(field)
            live_hit = core(live_text) == want if live_text else False
        verdict = ("OPEN" if not src_hit else ("CLOSED" if live_hit else
                   ("UNJUDGED" if live_hit is None else "OPEN-LIVE")))
        rows.append({"rootType": rtype, "field": field, "refNamed": want, "sourceEdge": src_hit,
                     "liveText": live_text, "liveEdge": live_hit, "state": verdict})
        if verdict != "CLOSED":
            print(f"CCS_RTE_ROW {rtype}.{field} ref={want} source={'y' if src_hit else 'n'} "
                  f"live={live_text or '(none)'} -> {verdict}")

    closed = sum(1 for r in rows if r["state"] == "CLOSED")
    src_only = sum(1 for r in rows if r["sourceEdge"])
    print(f"CCS_RTE_TALLY rows={len(rows)} source_edges={src_only} live_closed={closed} "
          f"live_leg={'judged' if live_ok else 'unjudged'}")
    json.dump({"capturedAt": captured_at, "origin": ORIGIN, "artifact": os.path.relpath(ART, REPO),
               "source": {"entries": len(table), "blockLines": block_lines},
               "liveLeg": "judged" if live_ok else "unjudged",
               "rows": rows}, open(OUT, "w", encoding="utf8"), indent=2)
    print(f"CCS_RTE_ARTIFACT={os.path.relpath(OUT, REPO)}")
    return 0 if (live_ok and closed == len(rows)) else (0 if not live_ok else 1)


sys.exit(main())
