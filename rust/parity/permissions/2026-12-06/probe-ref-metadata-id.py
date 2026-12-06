#!/usr/bin/env python3
"""Decide whether the re-captured `objectMetadataId` is the reference's own answer or a token/workspace swap.

The leg files moved from `bb0555ba-…` to `e63e3503-…` on BOTH sides between 13:35Z and 13:59Z. The reference is
read-only, so an id change there is only possible if the earlier token resolved to a different workspace (or a
different user's parity workspace). This asks the reference, under a freshly minted token, what id `person`
has right now, and prints the countable read. Nothing is written.
"""
import json
import subprocess
import sys
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

REPO = Path(__file__).resolve().parents[4]
CREDS = Path("/tmp/nudge-ref-creds.json")
TOKEN_OUT = Path("/tmp/ref-token-pr-check.json")


def post(url, body, token, origin=None):
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    if origin:
        headers["origin"] = origin
        headers["host"] = "localhost:3001"
    req = Request(url, data=json.dumps(body).encode(), headers=headers, method="POST")
    try:
        with urlopen(req, timeout=25) as r:
            return r.status, json.loads(r.read().decode())
    except HTTPError as e:
        return e.code, json.loads(e.read().decode() or "{}")
    except (URLError, TimeoutError) as e:
        return 0, {"err": str(e)}


def main():
    subprocess.run([sys.executable, str(REPO / "rust/tools/mint-reference-token.py"),
                    str(CREDS), str(TOKEN_OUT)], capture_output=True, text=True)
    doc = json.load(open(TOKEN_OUT, encoding="utf8")) if TOKEN_OUT.exists() else {}
    tok = doc.get("token") or (doc.get("data") or {}).get("token") or ""
    origin = doc.get("origin") or (doc.get("data") or {}).get("origin") or ""
    print("MINTED=%s token_len=%d origin=%s" % (TOKEN_OUT.exists(), len(tok), origin or "none"))
    if not tok:
        print("REF_MINT=FAILED keys=%s" % sorted(doc)[:8])
        return 1

    q = {"query": "query { objects(paging: { first: 200 }) { edges { node { id } } } }"}
    OLD = {"3d044232-cc85-477c-910a-23bf2503af0c", "bb0555ba-99d5-4b9d-8f67-961875d0f782"}
    NEW = {"3ea59916-c160-45ee-aeb6-55f7f827ce53", "e63e3503-386f-4e3c-af2f-e7ee33d52a9f"}
    meta = set()
    for plane in ("metadata", "graphql"):
        st, body = post("http://127.0.0.1:3001/" + plane, q, tok, origin)
        errs = body.get("errors") or []
        data = (body.get("data") or {})
        objs = data.get("objects")
        objs = objs.get("edges", []) if isinstance(objs, dict) else (objs or [])
        ids = {(o.get("node", o) or {}).get("id") for o in objs if isinstance(o, dict)} - {None}
        if plane == "metadata":
            meta = ids
        print("PROBE plane=%s http=%s n=%d old_hits=%d new_hits=%d err0=%s" % (
            plane, st, len(ids), len(ids & OLD), len(ids & NEW),
            (errs[0].get("message", "")[:70] if errs else "none")))
    verdict = "NEW-capture" if meta & NEW else ("OLD-capture" if meta & OLD else "neither")
    print("REF_OBJECT_IDS=%d VERDICT=%s" % (len(meta), verdict))
    return 0


if __name__ == "__main__":
    sys.exit(main())
