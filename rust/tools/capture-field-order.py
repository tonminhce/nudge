#!/usr/bin/env python3
"""Re-capture the FO tier's two halves from a live reference and a live port server.

The FO ledger rows are emitted from
rust/parity/coverage-census-2026-12-05/field-order/{ref,port}-field-order.json, so a source-side
field-order fix moves nothing in the ledger until these halves are re-walked. FO-15 scores the
distance between the two capturedAt stamps, so both sides are walked in ONE run.

    python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-fo.json
    python3 rust/tools/dto-field-parity-token.py --origin http://127.0.0.1:3077 \
        --out /tmp/nudge-token-fo.json
    REF_TOKEN_FILE=/tmp/ref-token-fo.json PORT_TOKEN_FILE=/tmp/nudge-token-fo.json \
    PORT_ORIGIN=http://127.0.0.1:3077 \
      python3 rust/tools/capture-field-order.py

Writes the halves into --dir (default the tracked field-order directory) and prints a countable
summary, never token material. A side whose probe returns no field names aborts the run before
anything is written: a dead token answers a well-formed frame whose every list is empty, and that
would silently erase an intact half.
"""

import argparse
import datetime
import json
import os
import pathlib
import urllib.error
import urllib.request

TYPE_QUERY = (
    "query T($n: String!) { __type(name: $n) { kind name "
    "fields(includeDeprecated: true) { name } inputFields { name } } }"
)
ROOT_QUERY = (
    "query R($n: String!, $d: Boolean!) { __type(name: $n) { "
    "fields(includeDeprecated: $d) { name } } }"
)
SCHEMA_QUERY = (
    "query S { __schema { types { kind name "
    "fields(includeDeprecated: true) { name } inputFields { name } } } }"
)
# `Person`/`Company` are metadata types only for a workspace that has those objects, and the FO walk set
# is the tracked shape pair, which never contained them - so the probe asks for names both planes answer.
PROBE_TYPES = ("Workspace", "User", "View")
DEPRECATION_ASYMPTOTE = 0.9


def now():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def post(url, token, query, variables=None):
    body = {"query": query}
    if variables:
        body["variables"] = variables
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return json.loads(resp.read())
    except urllib.error.HTTPError as err:
        return {"_http": err.code, "_body": err.read()[:200].decode("utf8", "replace")}
    except Exception as err:  # connection-level failure: no frame at all
        return {"_error": type(err).__name__}


def read_token(path):
    raw = json.load(open(path, encoding="utf-8"))
    if isinstance(raw, str):
        return raw.strip()
    for key in ("token", "accessToken", "access_token", "jwt"):
        if key in raw:
            return raw[key]
    raise SystemExit("no token field in %s (keys: %s)" % (path, sorted(raw)))


def member_names(entry, key):
    rows = entry.get(key) or []
    return [r["name"] if isinstance(r, dict) else r for r in rows]


def walk_types(url, token, names):
    out = {}
    nulls = 0
    for name in names:
        frame = post(url, token, TYPE_QUERY, {"n": name})
        entry = (frame.get("data") or {}).get("__type")
        if entry is None:
            nulls += 1
            continue
        out[name] = {
            "kind": entry.get("kind"),
            "fields": member_names(entry, "fields"),
            "inputFields": member_names(entry, "inputFields"),
        }
    return out, nulls


def root_counts(url, token):
    counts = {}
    for root in ("Query", "Mutation", "Subscription"):
        frame = post(url, token, ROOT_QUERY, {"n": root, "d": False})
        plain = ((frame.get("data") or {}).get("__type") or {}).get("fields") or []
        frame = post(url, token, ROOT_QUERY, {"n": root, "d": True})
        asked = ((frame.get("data") or {}).get("__type") or {}).get("fields") or []
        counts[root] = {"withoutDeprecated": len(plain), "withDeprecated": len(asked)}
    return counts


def nested_aggregate(url, token):
    frame = post(url, token, SCHEMA_QUERY)
    types = (((frame.get("data") or {}).get("__schema") or {}).get("types")) or []
    names = [t.get("name") for t in types if t.get("name")]
    dupes = sorted({n for n in names if names.count(n) > 1})
    return {
        "typesListed": len(types),
        "uniqueNames": len(set(names)),
        "duplicatedNames": dupes,
        "entriesWithResolvedFields": sum(1 for t in types if t.get("fields")),
        "entriesWithResolvedInputFields": sum(1 for t in types if t.get("inputFields")),
    }


def side(url, token, names, label, keep):
    probe_names, frames = [], []
    for probe_type in PROBE_TYPES:
        probe = post(url, token, TYPE_QUERY, {"n": probe_type})
        frames.append(probe)
        entry = (probe.get("data") or {}).get("__type") or {}
        probe_names = member_names(entry, "fields")
        if probe_names:
            break
    codes = sorted({(frame.get("errors") or [{}])[0].get("message", "")[:60]
                    for frame in frames if frame.get("errors")})
    if not probe_names:
        raise SystemExit(
            "%s probe of %s returned no field names - the token is dead or the server is not "
            "answering; refusing to write. errors=%s http=%s"
            % (label, "/".join('__type(name:"%s")' % t for t in PROBE_TYPES), codes,
               [f.get("_http") or f.get("_error") for f in frames])
        )
    stamp = now()
    types, nulls = walk_types(url, token, names)
    empty = sum(1 for e in types.values() if not e["fields"] and not e["inputFields"])
    if types and empty / len(types) >= DEPRECATION_ASYMPTOTE:
        raise SystemExit(
            "%s: %d of %d walked types resolved no members at all - this is a dead-token frame, "
            "not a schema" % (label, empty, len(types))
        )
    doc = dict(keep)
    doc.update({
        "capturedAt": stamp,
        "writtenAt": now(),
        "origin": url,
        "schemaNestedAggregate": nested_aggregate(url, token),
        "rootFieldCounts": root_counts(url, token),
        "entryCount": len(types),
        "types": types,
    })
    print("%s: names=%d resolved=%d answered_null=%d member_less=%d roots=%s listed=%s" % (
        label, len(names), len(types), nulls, empty,
        doc["rootFieldCounts"], doc["schemaNestedAggregate"]["typesListed"]))
    return doc


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", default="rust/parity/coverage-census-2026-12-05/field-order")
    ap.add_argument("--ref-url", default=os.environ.get("REF_METADATA", "http://127.0.0.1:3001/metadata"))
    ap.add_argument("--port-url", default=os.environ.get(
        "PORT_METADATA",
        os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3077").rstrip("/").removesuffix("/metadata") + "/metadata",
    ))
    ap.add_argument("--ref-token", default=os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-fo.json"))
    ap.add_argument("--port-token", default=os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-fo.json"))
    args = ap.parse_args()

    out_dir = pathlib.Path(args.dir)
    halves = {}
    for label, fname in (("reference", "ref-field-order.json"), ("port", "port-field-order.json")):
        path = out_dir / fname
        halves[label] = json.load(open(path, encoding="utf-8")) if path.exists() else {}

    names = sorted(halves["reference"].get("types", {}))
    if not names:
        raise SystemExit("no name list to reuse: %s has no types block" % (out_dir / "ref-field-order.json"))

    ref = side(args.ref_url, read_token(args.ref_token), names, "reference", {
        "side": halves["reference"].get("side", "reference (twenty-ref, read-only)"),
        "plane": halves["reference"].get("plane", "/metadata"),
        "queryShape": halves["reference"].get("queryShape", ""),
        "walkSet": halves["reference"].get("walkSet", ""),
    })
    port = side(args.port_url, read_token(args.port_token), names, "port", {
        "side": halves["port"].get("side", "port (lane build on nudge_ui_parity)"),
        "plane": halves["port"].get("plane", "/metadata"),
        "queryShape": halves["port"].get("queryShape", ""),
        "walkSet": halves["port"].get("walkSet", ""),
    })
    if ref["capturedAt"] != port["capturedAt"]:
        print("WINDOW|%s|%s|both stamps taken inside one run" % (ref["capturedAt"], port["capturedAt"]))

    backup = pathlib.Path("/tmp/fo/backup")
    backup.mkdir(parents=True, exist_ok=True)
    for label, fname, doc in (("reference", "ref-field-order.json", ref), ("port", "port-field-order.json", port)):
        (backup / fname).write_text(json.dumps(halves[label], indent=1, sort_keys=True), encoding="utf-8")
        (out_dir / fname).write_text(json.dumps(doc, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    print("WROTE dir=%s names=%d ref_resolved=%d port_resolved=%s backup=%s" % (
        out_dir, len(names), ref["entryCount"], port["entryCount"], backup))


if __name__ == "__main__":
    main()
