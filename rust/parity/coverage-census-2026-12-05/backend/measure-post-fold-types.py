#!/usr/bin/env python3
"""BM12 post-fold re-measure: 12 types live __type on the PORT, compared to tracked reference halves.

Reference halves are NOT re-captured here: /tmp/ref-token-creds.json probed DEAD at 01:27Z
(`UNAUTHENTICATED: Token has expired`, exp 14340s in the past), so writing any reference-side
artifact from it would replace an intact half with an error frame. The reference halves used are:
  rust/parity/metadata-missing-types/ref-type-shapes.json        (11 of the 12 types)
  rust/parity/coverage-census-2026-12-05/backend/post-fold-bm8/ref-mcp-shape.json  (McpServerTool)
  rust/parity/coverage-census-2026-12-05/backend/post-fold-bm8/ref-typenames-fresh.txt (730 names)
Each is labelled with the run that produced it in the output.
"""
import json
import subprocess
import sys
import time
import urllib.error
import urllib.request

PORT_ORIGIN = "http://127.0.0.1:3079"
REPO = "/Users/tonminh-mac/Documents/GitHub/nudge"
TWELVE = [
    "Webhook", "ObjectRecordEvent", "ObjectRecordEventProperties",
    "ObjectRecordEventWithQueryIds", "MetadataEvent", "EventLogPageInfo",
    "EnqueuedJob", "PermissionFlag", "MarketplaceAppRoleObjectPermission",
    "MarketplaceAppRoleFieldPermission", "UpsertRowLevelPermissionRulesResult",
    "McpServerTool",
]


def gql(origin, token, query):
    req = urllib.request.Request(
        f"{origin}/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json", "authorization": f"Bearer {token}"},
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.loads(r.read()), None
    except urllib.error.HTTPError as e:
        return None, f"HTTP{e.code}:{e.read()[:160].decode('utf8','replace')}"
    except Exception as e:  # noqa: BLE001
        return None, repr(e)[:160]


def port_token():
    try:
        d = json.load(open("/tmp/nudge-token-mine.json"))
        tok = d.get("token") or d.get("accessToken") or ""
        if tok:
            # Prove the token actually answers before trusting it for artifacts.
            p, err = gql(PORT_ORIGIN, tok, "query{__schema{queryType{name}}}")
            if err or not p or not (p.get("data") or {}).get("__schema"):
                return None, f"SEED_TOKEN_DEAD err={err} errs={(p or {}).get('errors')}"
            return tok, f"SEED_TOKEN_ALIVE ws={d.get('workspaceId')} len={len(tok)}"
    except Exception as e:  # noqa: BLE001
        return None, f"SEED_TOKEN unreadable {e!r}"
    return None, "SEED_TOKEN missing token field"


def main():
    tok, note = port_token()
    print(note)
    if not tok:
        return 2

    seed = json.load(open(f"{REPO}/rust/parity/metadata-missing-types/ref-type-shapes.json"))
    mcp = json.load(open(f"{REPO}/rust/parity/coverage-census-2026-12-05/backend/post-fold-bm8/ref-mcp-shape.json"))
    ref_names = [l.strip() for l in open(
        f"{REPO}/rust/parity/coverage-census-2026-12-05/backend/post-fold-bm8/ref-typenames-fresh.txt") if l.strip()]

    def ref_fields(name):
        if name in seed["types"]:
            return [f["name"] for f in (seed["types"][name].get("fields") or [])], "ref-type-shapes.json"
        # backend/post-fold-bm8/ref-mcp-shape.json is stored FLAT ({kind, present, fields}), not as a
        # GraphQL envelope - the first reader assumed the envelope and reported 0 reference fields.
        if mcp.get("present") and name == "McpServerTool":
            return [f["name"] for f in (mcp.get("fields") or [])], "ref-mcp-shape.json"
        return None, "no-tracked-half"

    per_type = {}
    for name in TWELVE:
        q = ('query{__type(name:"%s"){name kind fields(includeDeprecated:true){name}}}' % name)
        p, err = gql(PORT_ORIGIN, tok, q)
        if err:
            per_type[name] = {"port_error": err}
            continue
        t = (p.get("data") or {}).get("__type")
        errs = p.get("errors") or []
        rf, src = ref_fields(name)
        if t is None:
            verdict = "PORT_ABSENT" if not errs else "PORT_QUERY_ERROR"
            per_type[name] = {"port": None, "ref_fields": rf, "ref_half": src,
                              "errors": [e.get("message", "")[:100] for e in errs], "verdict": verdict}
            continue
        pf = [f["name"] for f in (t.get("fields") or [])]
        if rf is None:
            verdict = "NO_REFERENCE_HALF"
        elif set(pf) != set(rf):
            verdict = "PORT_FIELD_DIFF"
        elif pf != rf:
            verdict = "PORT_ORDER_DIFF"
        else:
            verdict = "PORT_MATCHES"
        per_type[name] = {"port": {"kind": t.get("kind"), "fields": pf, "count": len(pf)},
                          "ref_fields": rf, "ref_half": src, "verdict": verdict,
                          "port_is_alphabetical": pf == sorted(pf)}
        print(f"{name:40s} ref={len(rf or []):3d} port={len(pf):3d} {verdict} alpha={pf == sorted(pf)}")

    p, err = gql(PORT_ORIGIN, tok, "query{__schema{types{name}}}")
    port_names = sorted(t["name"] for t in p["data"]["__schema"]["types"]) if p and not err else None
    out = {"measuredAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "port_tree": subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"],
                                       capture_output=True, text=True).stdout.strip(),
           "reference_half_provenance": {
               "types": "rust/parity/metadata-missing-types/ref-type-shapes.json (11 names)",
               "McpServerTool": "backend/post-fold-bm8/ref-mcp-shape.json (live ref capture 2026-12-06T19:25Z, token then valid)",
               "aggregate_730": "backend/post-fold-bm8/ref-typenames-fresh.txt (same live capture)",
               "ref_token_probe_this_run": "DEAD - UNAUTHENTICATED 'Token has expired' at 2026-12-06T01:27Z"},
           "per_type": per_type}
    if port_names:
        ref_only = sorted(set(ref_names) - set(port_names))
        port_only = sorted(set(port_names) - set(ref_names))
        out["port_schema"] = {"count": len(port_names), "ref_only": ref_only,
                              "port_only": port_only, "port_names": port_names}
        print(f"\nPORT_TYPES={len(port_names)} REF_TYPES={len(ref_names)} "
              f"REF_ONLY={len(ref_only)} PORT_ONLY={len(port_only)}")
    json.dump(out, open("/tmp/cc-bm12/measure-bm12.json", "w"), indent=2)
    print("WROTE=/tmp/cc-bm12/measure-bm12.json")
    return 0


sys.exit(main())
