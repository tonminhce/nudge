#!/usr/bin/env python3
"""Behavioural leg for the DTO-field block: what does the port DO with a root it cannot name?

The live introspection half (`--side port-live`) shows 52 root fields whose return type the port
does not publish. Only behaviour separates "the port does not serve the surface" from "the port
serves it and cannot describe it", and this decides it without writing a row:

    python3 rust/tools/dto-field-parity-behavior.py            # port legs
    python3 rust/tools/dto-field-parity-behavior.py --both     # plus the reference contrast

A mutation is never sent with arguments that could resolve: either an argument name the reference
does not declare, or an id literal that names no record. The reference leg matters because the port
answers a bogus subfield with silence; without the same-document contrast on the reference that
silence would be unprovable either way. Writes the artifact under
rust/parity/dto-field-parity/ and prints only counts.
"""

import importlib.util
import json
import os
import sys
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", ".."))
DIR = os.path.join(REPO, "rust/parity/dto-field-parity")
RUN_DATE = os.environ.get("RUN_DATE", time.strftime("%Y-%m-%d"))
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3077")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-dto-field-parity.json")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
NIL = "00000000-0000-0000-0000-000000000000"
BOGUS = "definitelyNotAFieldXyz"


def differ():
    path = os.path.join(REPO, "rust/tools/api-surface-diff.py")
    spec = importlib.util.spec_from_file_location("api_surface_diff", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def post(mod, url, token, host, doc):
    status, body = mod.post(url, token, host, doc)
    errs = [e.get("message") or "" for e in (body.get("errors") or [])]
    data = body.get("data")
    return {"http": status, "errors": errs, "dataKeys": sorted(data or {}),
            "payload": json.dumps(data)[:400]}


def doc_for(kind, root, subfields, mode):
    body = " ".join(subfields)
    if mode == "bogus-arg":
        return "%s q { %s(thisArgumentDoesNotExist: 1) { %s } }" % (kind.lower(), root, body)
    if mode == "nil-id":
        return "%s q { %s(id: \"%s\") { %s } }" % (kind.lower(), root, NIL, body)
    return "%s q { %s { %s } }" % (kind.lower(), root, body)


def main():
    mod = differ()
    verdicts = json.load(open(os.path.join(DIR, "dto-live-verdicts-%s.json" % RUN_DATE),
                              encoding="utf-8"))["pairs"]
    ref = json.load(open(os.path.join(DIR, "dto-reference-metadata-%s.json" % RUN_DATE),
                         encoding="utf-8"))
    port_token = json.load(open(PORT_TOKEN_FILE, encoding="utf-8"))["token"]
    sides = [("port", PORT_ORIGIN + "/metadata", port_token,
              mod.loopback(PORT_ORIGIN.replace("127.0.0.1", "localhost"))[1])]
    if "--both" in sys.argv and os.path.exists(REF_TOKEN_FILE):
        creds = json.load(open(REF_TOKEN_FILE, encoding="utf-8"))
        url, host = mod.loopback(creds["origin"])
        sides.append(("reference", url + "/metadata", creds["token"], host))

    rows = []
    for pair in verdicts:
        kind, root, ref_type = pair["kind"], pair["root"], pair["refType"]
        subfields = list((ref["types"].get(ref_type) or {}).get("fields") or {})[:3]
        if not subfields:
            continue
        # Write-safe by construction: a Query is read-only, and a Mutation is only ever sent with an
        # argument the reference does not declare, so it cannot pass validation and resolve.
        modes = ("bare", "bogus-arg") if kind == "Query" else ("bogus-arg",)
        entry = {"kind": kind, "root": root, "refType": ref_type, "subfields": subfields,
                 "verdict": pair["verdict"], "legs": {}}
        for side, url, token, host in sides:
            for mode in modes:
                doc = doc_for(kind, root, subfields + [BOGUS], mode)
                got = post(mod, url, token, host, doc)
                got["document"] = doc
                got["bogusRejected"] = any(BOGUS in e for e in got["errors"])
                got["subfieldRejected"] = [e for e in got["errors"]
                                           if any('Cannot query field "%s"' % f in e
                                                  for f in subfields)]
                entry["legs"].setdefault(side, {})[mode] = got
        rows.append(entry)

    out = {"measuredAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
           "portOrigin": PORT_ORIGIN, "runDate": RUN_DATE,
           "census": _census(rows), "legs": rows}
    name = os.path.join(DIR, "dto-behavior-probes-%s.json" % RUN_DATE)
    json.dump(out, open(name, "w", encoding="utf-8"), indent=1)
    print("wrote %s (%d B) legs=%d" % (os.path.relpath(name, REPO), os.path.getsize(name), len(rows)))
    print("census: %s" % json.dumps(out["census"]))


def _census(rows):
    out = {}
    for row in rows:
        for side, legs in row["legs"].items():
            for mode, got in legs.items():
                key = "%s/%s/%s" % (side, mode,
                                    "bogus-accepted" if not got["bogusRejected"] and not got["errors"]
                                    else "bogus-rejected" if got["bogusRejected"]
                                    else "errored" if got["errors"] else "silent")
                out[key] = out.get(key, 0) + 1
    return dict(sorted(out.items()))


if __name__ == "__main__":
    main()
