#!/usr/bin/env python3
"""BM12 live reference halves: re-capture the 12 type shapes + the aggregate type census from the reference.

Why: the earlier BM12 pass used TRACKED reference halves because the token was dead. The token was
re-minted at 2026-12-06T01:43Z and verified with a countable read (`__schema.mutationType` = 299 fields,
no errors), so the reference side can now be measured rather than quoted.

Safety rules this script encodes (each is a bug that already happened once on this repo):
  * The reference origin in the creds file is `ws-<id>.localhost`, which does NOT resolve from here.
    Every request goes to 127.0.0.1:3001 with the workspace host in the `host` header.
  * A dead token answers HTTP 200 with an `UNAUTHENTICATED` error frame and `data: null` - exit code
    and status are both useless. Each half is validated on its own payload before it is written.
  * READ-ONLY: introspection queries only. Nothing here mutates the reference.
  * Output goes to a scratch dir, never on top of a tracked artifact. `--install` copies the two
    validated halves into the tracked dir only after the whole capture is good, so a half-failed run
    cannot replace an intact reference half.

Usage: python3 measure-ref-halves-live.py [--out DIR] [--install]
"""
import json
import shutil
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[4]
OUT_DIR = Path("/tmp/cc-bm12/ref-live")
TWELVE = [
    "Webhook", "ObjectRecordEvent", "ObjectRecordEventProperties",
    "ObjectRecordEventWithQueryIds", "MetadataEvent", "EventLogPageInfo",
    "EnqueuedJob", "PermissionFlag", "MarketplaceAppRoleObjectPermission",
    "MarketplaceAppRoleFieldPermission", "UpsertRowLevelPermissionRulesResult",
    "McpServerTool",
]
TRACKED_TYPES = REPO / "rust/parity/metadata-missing-types/ref-type-shapes.json"
TRACKED_NAMES = REPO / "rust/parity/coverage-census-2026-12-05/backend/post-fold-bm8/ref-typenames-fresh.txt"


def load_creds():
    d = json.load(open("/tmp/ref-token-creds.json", encoding="utf8"))
    tok = d["token"]
    host = d["origin"].split("//")[1].split("/")[0]
    return tok, host


def gql(tok, host, query):
    """POST /metadata on the reference. Returns (payload, transport_error)."""
    req = urllib.request.Request(
        "http://127.0.0.1:3001/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json", "authorization": f"Bearer {tok}", "host": host},
    )
    try:
        with urllib.request.urlopen(req, timeout=45) as r:
            return json.loads(r.read()), None
    except urllib.error.HTTPError as e:
        return None, f"HTTP{e.code}:{e.read()[:200].decode('utf8','replace')}"
    except Exception as e:  # noqa: BLE001
        return None, repr(e)[:200]


def main():
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else OUT_DIR
    install = "--install" in sys.argv
    out.mkdir(parents=True, exist_ok=True)
    tok, host = load_creds()

    # Gate the whole run on one countable read, per the token-hygiene rule.
    alive, err = gql(tok, host, "query{__schema{mutationType{fields{name}}}}")
    mt = (((alive or {}).get("data") or {}).get("__schema") or {}).get("mutationType") or {}
    n_mut = len(mt.get("fields") or [])
    errs = [e.get("message", "")[:80] for e in ((alive or {}).get("errors") or [])]
    print(f"REF_GATE mutation_fields={n_mut} err={err} errors={errs} at={time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}")
    if n_mut != 299 or errs or err:
        print("REF_GATE=DEAD refusing to capture - tracked reference halves are left untouched.")
        return 2

    shapes, missing = {}, []
    for name in TWELVE:
        p, e = gql(tok, host, f'query{{__type(name:"{name}"){{name kind fields(includeDeprecated:true){{name}}}}}}')
        if e or not p or p.get("errors"):
            missing.append(f"{name}:{e or [x.get('message','')[:40] for x in (p or {}).get('errors') or []]}")
            continue
        t = (p.get("data") or {}).get("__type")
        if t is None:
            missing.append(f"{name}:NULL_TYPE")
            continue
        shapes[name] = {"kind": t.get("kind"), "fields": [f["name"] for f in (t.get("fields") or [])]}
        print(f"{name:38s} ref_live_fields={len(shapes[name]['fields']):3d} kind={t.get('kind')}")

    p, e = gql(tok, host, "query{__schema{types{name kind}}}")
    types = ((p or {}).get("data") or {}).get("__schema", {}).get("types") if not e else None
    if not types:
        print(f"AGGREGATE=FAILED err={e}")
        return 2
    names = sorted(t["name"] for t in types)
    kinds = {t["name"]: t["kind"] for t in types}
    print(f"REF_TYPES_LIVE={len(names)}")

    cap = {"capturedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "origin": "http://127.0.0.1:3001/metadata", "host_header": host,
           "mutation_field_gate": n_mut, "types": shapes,
           "aggregate": {"count": len(names), "kinds": kinds, "names": names}}
    json.dump(cap, open(out / "ref-live-halves.json", "w", encoding="utf8"), indent=2)
    (out / "ref-typenames-live.txt").write_text("".join(f"{n}\t{kinds[n]}\n" for n in names), encoding="utf8")
    print(f"WROTE={out/'ref-live-halves.json'} twelve_captured={len(shapes)} missing={missing or 'none'}")

    # Cross-check against the tracked halves: agreement is what lets the BM12 rows cite a live number.
    tracked = json.load(open(TRACKED_TYPES, encoding="utf8"))["types"]
    for name in TWELVE:
        if name not in shapes:
            print(f"XCHECK {name:38s} no-live-half")
            continue
        old = [f["name"] for f in (tracked.get(name, {}).get("fields") or [])]
        if not old:
            print(f"XCHECK {name:38s} tracked_half=ABSENT")
        else:
            print(f"XCHECK {name:38s} {'SAME_SET' if set(old) == set(shapes[name]['fields']) else 'SET_DIFF'}"
                  f" {'SAME_ORDER' if old == shapes[name]['fields'] else 'ORDER_DIFF'}"
                  f" tracked={len(old)} live={len(shapes[name]['fields'])}")
    tnames = sorted(l.split("\t")[0].strip() for l in open(TRACKED_NAMES, encoding="utf8") if l.strip())
    print(f"AGG_XCHECK tracked={len(tnames)} live={len(names)} "
          f"closed_in_live={sorted(set(tnames) - set(names)) or 'none'} "
          f"new_in_live={sorted(set(names) - set(tnames)) or 'none'}")

    if install:
        if len(shapes) != 12 or missing:
            print("INSTALL=REFUSED capture incomplete - nothing overwritten.")
            return 3
        shutil.copyfile(TRACKED_TYPES, TRACKED_TYPES.with_suffix(".json.bak-pre-bm12-live"))
        merged = json.load(open(TRACKED_TYPES, encoding="utf8"))
        for name, v in shapes.items():
            merged["types"][name] = {"name": name, "kind": v["kind"],
                                     "fields": [{"name": f} for f in v["fields"]]}
        merged["bm12LiveCapture"] = cap["capturedAt"]
        json.dump(merged, open(TRACKED_TYPES, "w", encoding="utf8"), indent=2)
        shutil.copyfile(TRACKED_NAMES, TRACKED_NAMES.with_suffix(".txt.bak-pre-bm12-live"))
        shutil.copyfile(out / "ref-typenames-live.txt", TRACKED_NAMES)
        print(f"INSTALL=ok backups=.bak-pre-bm12-live for {TRACKED_TYPES.name} and {TRACKED_NAMES.name}")
    return 0


sys.exit(main())
