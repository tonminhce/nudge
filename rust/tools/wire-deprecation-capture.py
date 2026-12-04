#!/usr/bin/env python3
"""Capture what the port's own /metadata responder publishes for @deprecated, on a port instance.

Port half only: never point this at the reference. It starts this worktree's binary on a free port,
mints a workspace token through the existing login-token tools, runs one leg per introspection class,
and writes a projection artifact (per-leg counts plus every member the responder flagged or withheld,
with reason strings verbatim) so the tracked file stays small. Full response bodies go to
RAW_OUT for re-derivation. Records no credential.

Usage: CAPTURE_BIN=<nudge-server> CAPTURE_PORT=<free port> \
         CAPTURE_OUT=<repo path> python3 rust/tools/wire-deprecation-capture.py
"""
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/deprecation"
BIN = os.environ.get("CAPTURE_BIN") or os.path.join(WT, "rust", "target", "debug", "nudge-server")
ENV_FILE = os.environ.get("NUDGE_MEASURE_ENV", "/tmp/nudge-server.env")
DIST = os.path.join(WT, "rust", "crates", "front-app", "dist")
PORT = int(os.environ.get("CAPTURE_PORT", "3038"))
WS = os.environ.get("CAPTURE_WS", "225e7928-607e-438c-b6c2-950a7b675206")
DB = os.environ.get("CAPTURE_DB", "nudge_ui_parity")
OUT = os.environ.get("CAPTURE_OUT", os.path.join(
    WT, "rust", "parity", "deprecation", "port-live-2026-12-04.json"))
RAW_OUT = os.environ.get("CAPTURE_RAW", "/tmp/dp-lane/port-live-full.json")
ORIGIN = "http://localhost:%d" % PORT

MEMBERS = "name isDeprecated deprecationReason"
QUERIES = [
    ("objectFields", 'query Q { __type(name: "View") { kind name fields(includeDeprecated: true) { %s } } }' % MEMBERS),
    ("rootFields", 'query Q { __type(name: "Mutation") { kind name fields(includeDeprecated: true) { %s } } }' % MEMBERS),
    ("rootFieldsQuery", 'query Q { __type(name: "Query") { kind name fields(includeDeprecated: true) { %s } } }' % MEMBERS),
    ("arguments", 'query Q { __type(name: "Mutation") { fields(includeDeprecated: true) { name args(includeDeprecated: true) { %s } } } }' % MEMBERS),
    ("inputFields", 'query Q { __type(name: "RunAgentInput") { kind name inputFields(includeDeprecated: true) { %s } } }' % MEMBERS),
    ("enumValues", 'query Q { __type(name: "PageLayoutTabLayoutMode") { kind name enumValues(includeDeprecated: true) { %s } } }' % MEMBERS),
    ("defaultObjectFields", 'query Q { __type(name: "View") { fields { name isDeprecated deprecationReason } } }'),
    ("defaultInputFields", 'query Q { __type(name: "RunAgentInput") { inputFields { name isDeprecated deprecationReason } } }'),
    ("defaultRootFields", 'query Q { __type(name: "Mutation") { fields { name isDeprecated deprecationReason } } }'),
    ("defaultEnumValues", 'query Q { __type(name: "PageLayoutTabLayoutMode") { enumValues { name isDeprecated deprecationReason } } }'),
    ("unionMemberDeprecated", 'query Q { __type(name: "ObjectMetadataCommandMenuItemPayload") { kind name fields(includeDeprecated: true) { %s } } }' % MEMBERS),
    ("unionMemberPlain", 'query Q { __type(name: "ObjectMetadataCommandMenuItemPayload") { kind name fields { name isDeprecated deprecationReason } } }'),
    ("unionParent", 'query Q { __type(name: "CommandMenuItemPayload") { kind name possibleTypes { name } } }'),
    ("schemaRefusal", 'query Q { __schema { mutationType { fields { name isDeprecated deprecationReason } } } }'),
]

LIST_LEGS = ("objectFields", "rootFields", "rootFieldsQuery", "inputFields", "enumValues",
             "unionMemberDeprecated")
PAIRS = (("objectFields", "defaultObjectFields"), ("inputFields", "defaultInputFields"),
         ("enumValues", "defaultEnumValues"), ("rootFields", "defaultRootFields"),
         ("unionMemberDeprecated", "unionMemberPlain"))


def post(url, payload, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer %s" % token
    req = urllib.request.Request(url, data=json.dumps(payload).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=25) as resp:
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as err:
        raw = err.read()
        try:
            return err.code, json.loads(raw)
        except Exception:
            return err.code, {"raw": raw[:400].decode("utf-8", "replace")}
    except Exception as exc:
        return 0, {"error": str(exc)[:300]}


def list_key(label):
    if "enumValues" in label:
        return "enumValues"
    if "inputFields" in label:
        return "inputFields"
    return "fields"


def type_of(body):
    return ((body.get("data") or {}).get("__type")) or {}


def members(t, key):
    return t.get(key) or []


def flagged_count(label, body):
    t = type_of(body)
    if label == "arguments":
        return sum(1 for f in members(t, "fields") for a in (f.get("args") or []) if a.get("isDeprecated"))
    return sum(1 for m in members(t, list_key(label)) if m.get("isDeprecated"))


def project(answers):
    legs = {}
    for label, entry in answers.items():
        body = entry["body"]
        t = type_of(body)
        rec = {"http": entry["http"]}
        errors = body.get("errors") or []
        if errors:
            rec["errorMessages"] = [e.get("message", "") for e in errors]
        if not t:
            rec["data"] = body.get("data") or {}
            legs[label] = rec
            continue
        key = list_key(label)
        lst = members(t, key)
        rec.update({"kind": t.get("kind"), "name": t.get("name")})
        if key in t:
            rec["memberKey"] = key
            rec["count"] = len(lst)
            rec["deprecated"] = [{"name": m["name"], "deprecationReason": m.get("deprecationReason")}
                                 for m in lst if m.get("isDeprecated")]
        if label == "arguments":
            rec["deprecatedArgs"] = [{"field": f["name"], "arg": a["name"],
                                      "deprecationReason": a.get("deprecationReason")}
                                     for f in lst for a in (f.get("args") or []) if a.get("isDeprecated")]
        if "possibleTypes" in t:
            rec["possibleTypes"] = t["possibleTypes"]
        legs[label] = rec
    for gated, plain in PAIRS:
        ti = type_of(answers[gated]["body"])
        td = type_of(answers[plain]["body"])
        key = list_key(gated)
        names_gated = [m["name"] for m in members(ti, key)]
        names_plain = [m["name"] for m in members(td, key)]
        legs[gated]["defaultCount"] = len(names_plain)
        legs[gated]["withheldFromDefault"] = [n for n in names_gated if n not in names_plain]
    return legs


def main():
    tip = subprocess.run(["git", "-C", WT, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    env = {}
    for line in open(ENV_FILE):
        line = line.strip()
        if line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        env[k.strip()] = v.strip().strip('"')
    env.update({
        "NODE_PORT": str(PORT),
        "SERVER_URL": "http://127.0.0.1:%d" % PORT,
        "FRONTEND_URL": ORIGIN,
        "NUDGE_FRONTEND_DIST": DIST,
        "SKIP_MIGRATIONS": "true",
    })
    proc = subprocess.Popen([BIN], cwd=WT, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    raw = {
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "portOrigin": ORIGIN,
        "workspaceId": WS,
        "database": DB,
        "tip": tip,
        "binaryMtime": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(os.path.getmtime(BIN))),
        "queries": {},
        "answers": {},
    }
    try:
        for _ in range(45):
            code, _ = post("%s/metadata" % ORIGIN, {"query": "query Q { __typename }"})
            if code:
                break
            time.sleep(2)
        subprocess.run([sys.executable, os.path.join(WT, "rust", "tools", "perf-mint-token.py"),
                        "--origin", ORIGIN, "--workspace-id", WS, "--out", "/tmp/dp-lane-token.json"],
                       check=True, capture_output=True)
        token = json.load(open("/tmp/dp-lane-token.json"))["token"]
        for label, query in QUERIES:
            code, body = post("%s/metadata" % ORIGIN, {"query": query}, token)
            raw["queries"][label] = query
            raw["answers"][label] = {"http": code, "body": body}
        raw["flaggedCounts"] = {label: flagged_count(label, raw["answers"][label]["body"])
                                for label in LIST_LEGS + ("arguments",)}
        os.makedirs(os.path.dirname(RAW_OUT), exist_ok=True)
        json.dump(raw, open(RAW_OUT, "w"), indent=1, sort_keys=True)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=15)
        except Exception:
            proc.kill()
    artifact = {
        "capturedAt": raw["capturedAt"],
        "tip": raw["tip"],
        "binaryMtime": raw["binaryMtime"],
        "portOrigin": raw["portOrigin"],
        "workspaceId": raw["workspaceId"],
        "database": raw["database"],
        "queries": raw["queries"],
        "flaggedCounts": raw.get("flaggedCounts", {}),
        "legs": project(raw["answers"]),
        "projection": ("Per-leg responder counts plus the members it flagged or withheld, copied out of "
                       "the live bodies. Full bodies are not tracked; they are at rawRetainedAt when this "
                       "script runs from a lane that kept /tmp."),
        "rawRetainedAt": RAW_OUT,
    }
    json.dump(artifact, open(OUT, "w"), indent=1, sort_keys=True)
    print("CAPTURED=%s flagged=%s" % (os.path.relpath(OUT, WT), json.dumps(artifact["flaggedCounts"], sort_keys=True)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
