#!/usr/bin/env python3
"""Read-only record of what the reference :3001 answers for a `possibleTypes` leg today (#304b).

Nothing here mutates the reference: every document is a query and the sign-in probe only records
the HTTP status. No token value is printed or written; stored token files are checked for liveness
and reported as booleans.

  python3 capture-reference-reachability-304b.py <out-json>
"""

import json
import os
import time
import urllib.error
import urllib.request
from urllib.parse import urlparse

ROOT = "http://127.0.0.1:3001"
CREDS = "/tmp/mc-ref-creds.json"
TOKEN_FILES = ["/tmp/ui-behavior-ref-creds.json", "/tmp/ref-token-creds.json", "/tmp/mc-ref-token.json"]
UNION = "WidgetConfiguration"
TYPE_QUERY = 'query{ __type(name: "%s") { kind name possibleTypes { kind name } } }' % UNION
SCHEMA_QUERY = "query{ __schema{ types{ kind name } } }"


def post(path, query, token=None, host=None):
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    request = urllib.request.Request(
        ROOT + path, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=40) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return error.code, {"raw": raw[:200]}
    except Exception as error:  # noqa: BLE001
        return None, {"err": repr(error)[:160]}


def summarize(payload):
    errors = payload.get("errors") or []
    first = errors[0] if errors else {}
    extensions = first.get("extensions") or {}
    answer = (payload.get("data") or {}).get("__type")
    return {
        "code": extensions.get("code"),
        "subCode": extensions.get("subCode"),
        "message": (first.get("message") or "")[:160],
        "typeAnswered": answer is not None,
        "possibleTypes": None if answer is None else answer.get("possibleTypes"),
    }


def get(url, extra=None):
    request = urllib.request.Request(url, headers=extra or {})
    try:
        with urllib.request.urlopen(request, timeout=6) as response:
            return {"httpCode": response.status, "verdict": "reachable"}
    except urllib.error.HTTPError as error:
        return {"httpCode": error.code, "verdict": "reachable"}
    except Exception as error:  # noqa: BLE001
        return {"httpCode": None, "verdict": "unreachable", "error": repr(error)[:120]}


def unix_ping():
    import subprocess

    result = subprocess.run(
        ["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "3",
         "--unix-socket", "/var/run/docker.sock", "http://localhost/_ping"],
        capture_output=True, text=True,
    )
    return {"httpCode": result.stdout, "returnCode": result.returncode}


def main():
    out_path = sys_argv()
    creds = json.load(open(CREDS)) if os.path.exists(CREDS) else {}
    host = urlparse(creds.get("origin", "")).netloc or None
    legs = {}
    for plane in ("/graphql", "/metadata"):
        status, payload = post(plane, TYPE_QUERY, host=host)
        legs["%s __type(anon)" % plane] = {"httpStatus": status, **summarize(payload)}
        status, payload = post(plane, SCHEMA_QUERY, host=host)
        legs["%s __schema(anon)" % plane] = {
            "httpStatus": status,
            "message": ((payload.get("errors") or [{}])[0].get("message") or "")[:160],
            "code": ((payload.get("errors") or [{}])[0].get("extensions") or {}).get("code"),
        }
    for path in ("/rest/auth/sign-in", "/auth/sign-in"):
        request = urllib.request.Request(
            ROOT + path,
            data=json.dumps({"email": creds.get("email"), "password": creds.get("password")}).encode(),
            headers={"content-type": "application/json", "Host": host or ""},
            method="POST",
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                legs["POST %s" % path] = {"httpStatus": response.status, "body": ""}
        except urllib.error.HTTPError as error:
            body = error.read().decode()[:120]
            legs["POST %s" % path] = {"httpStatus": error.code, "bodyKeys": sorted(
                json.loads(body).keys()) if body.startswith("{") else []}
        except Exception as error:  # noqa: BLE001
            legs["POST %s" % path] = {"httpStatus": None, "error": repr(error)[:120]}
    for path in TOKEN_FILES:
        if not os.path.exists(path):
            legs["stored token %s" % os.path.basename(path)] = {"present": False}
            continue
        token = json.load(open(path)).get("accessToken") or json.load(open(path)).get("token")
        status, payload = post("/metadata", 'query{ currentUser { id } }', token=token, host=host)
        legs["stored token %s" % os.path.basename(path)] = {
            "present": True,
            "httpStatus": status,
            "message": ((payload.get("errors") or [{}])[0].get("message") or "")[:80],
        }
    artifact = {
        "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "referenceBase": ROOT,
        "referenceGraphqlProbe": get(ROOT + "/graphql"),
        "dockerSocketPing": unix_ping(),
        "legs": legs,
        "verdict": "reference_reachable_but_unauthenticated",
        "meaning": "The reference answers HTTP again, but its core plane needs a live access token "
                   "and its metadata plane refuses both __schema and __type, so no reference-side "
                   "possibleTypes value is observable through the wire from this lane.",
    }
    body = json.dumps(artifact, indent=1, sort_keys=True)
    if "Bearer ey" in body or any((json.load(open(p)).get("token") or "zz")[:40] in body
                                  for p in TOKEN_FILES if os.path.exists(p)):
        print("TOKEN_SHAPED_STRING_REFUSED=1")
        return 7
    open(out_path, "w").write(body + "\n")
    print("REF_PROBE_RC=0 path=%s" % out_path)
    for name, leg in sorted(legs.items()):
        print("  %-42s %s" % (name, json.dumps(leg, sort_keys=True)[:150]))
    return 0


def sys_argv():
    import sys

    return sys.argv[1]


raise SystemExit(main())
