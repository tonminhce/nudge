#!/usr/bin/env python3
"""Two-sided capture of the COMPLETE metadata-plane introspection document (#268).

Everything sent is a read. No mutation, and the reference database is never touched.
Tokens are read from token files and are never printed or written into the output.

  python3 capture-introspection-268.py <ref-token-file> <out-json> [port-token-file] [port-base]

Pass "-" (or omit) for the port side to capture the reference only; the pair is complete
only when both sides exist and the port leg carries the sha of the checkout that built it.
"""

import datetime
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request
from urllib.parse import urlparse

REF_BASE = "http://127.0.0.1:3001"
FALLBACK_REF_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"

FULL_QUERY = """query IntrospectionQuery {
  __schema {
    description
    queryType { name }
    mutationType { name }
    subscriptionType { name }
    types { ...FullType }
    directives { name description isRepeatable locations args { ...InputValue } }
  }
}

fragment FullType on __Type {
  kind
  name
  description
  specifiedByURL
  fields(includeDeprecated: true) {
    name
    description
    args { ...InputValue }
    type { ...TypeRef }
    isDeprecated
    deprecationReason
  }
  inputFields(includeDeprecated: true) { ...InputValue }
  interfaces { ...TypeRef }
  enumValues(includeDeprecated: true) { name description isDeprecated deprecationReason }
  possibleTypes { ...TypeRef }
}

fragment InputValue on __InputValue {
  name
  description
  type { ...TypeRef }
  defaultValue
  isDeprecated
  deprecationReason
}

fragment TypeRef on __Type {
  kind
  name
  ofType { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } }
}"""

DOCUMENTS = {
    "introspection-full": ("/metadata", FULL_QUERY),
    "schema-query-type-name": ("/metadata", 'query T { __schema { queryType { name } } }'),
    "action-type-enum-full": (
        "/metadata",
        'query T { __type(name: "WorkflowActionType") { name kind enumValues '
        '{ name isDeprecated deprecationReason } } }',
    ),
    "type-unknown-name": ("/metadata", 'query T { __type(name: "NotARealTypeZzz") { name kind } }'),
    "layout-mode-enum-default": (
        "/metadata",
        'query T { __type(name: "PageLayoutTabLayoutMode") { name kind enumValues { name } } }',
    ),
    "layout-mode-enum-included": (
        "/metadata",
        'query T { __type(name: "PageLayoutTabLayoutMode") { name kind enumValues(includeDeprecated: true) '
        '{ name isDeprecated deprecationReason } } }',
    ),
}


def port_sha():
    here = os.path.dirname(os.path.abspath(__file__))
    try:
        out = subprocess.run(
            ["git", "rev-parse", "--short=8", "HEAD"],
            cwd=here,
            capture_output=True,
            text=True,
            timeout=10,
        )
        if out.returncode == 0 and out.stdout.strip():
            return {"sha": out.stdout.strip(), "shaSource": "git:rev-parse"}
        return {"sha": None, "shaSource": "unresolved"}
    except Exception as error:
        return {"sha": None, "shaSource": "git-error:%s" % repr(error)}


def send(base, host, token, path, query):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    req = urllib.request.Request(
        base + path,
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    started = datetime.datetime.now(datetime.timezone.utc)
    try:
        with urllib.request.urlopen(req, timeout=120) as response:
            raw = response.read().decode()
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        status = error.code
    except Exception as error:
        return {
            "status": None,
            "error": repr(error),
            "meta": {"at": started.isoformat(timespec="seconds")},
        }
    ended = datetime.datetime.now(datetime.timezone.utc)
    try:
        body = json.loads(raw)
    except Exception:
        body = raw[:500]
    return {
        "status": locals().get("status", response.status if "response" in locals() else None),
        "body": body,
        "meta": {"at": started.isoformat(timespec="seconds"), "bytes": len(raw)},
    }


def token_of(token_file):
    data = json.load(open(token_file))
    return data.get("token") or data.get("accessToken")


def ref_host_of(token_file):
    data = json.load(open(token_file))
    origin = data.get("origin")
    if origin:
        netloc = urlparse(origin).netloc
        if netloc:
            return netloc
    return data.get("host") or FALLBACK_REF_HOST


def capture_side(base, host, token_file, with_sha):
    token = token_of(token_file)
    out = {}
    sha = port_sha() if with_sha else {"sha": None, "shaSource": "reference-side"}
    for name, (path, query) in DOCUMENTS.items():
        response = send(base, host, token, path, query)
        response["meta"]["sha"] = sha["sha"]
        response["meta"]["shaSource"] = sha["shaSource"]
        out[name] = response
    return out


def note_of(response):
    body = response.get("body")
    if not isinstance(body, dict):
        return repr(body)[:80]
    if body.get("errors"):
        return "errors=" + ";".join(e.get("message", "")[:60] for e in body["errors"][:2])
    data = body.get("data") or {}
    if "__schema" in data:
        schema = data["__schema"] or {}
        types = schema.get("types") or []
        directives = schema.get("directives") or []
        return "types=%d directives=%d" % (len(types), len(directives))
    if "__type" in data:
        probe = data["__type"]
        if probe:
            enums = probe.get("enumValues") or []
            return "type=%s kind=%s enumValues=%d" % (probe.get("name"), probe.get("kind"), len(enums))
        return "type=null"
    return "data-empty"


def main():
    ref_token, out_path = sys.argv[1], sys.argv[2]
    port_token = sys.argv[3] if len(sys.argv) > 3 else "-"
    port_base = sys.argv[4] if len(sys.argv) > 4 else "-"

    out = {"reference": capture_side(REF_BASE, ref_host_of(ref_token), ref_token, False)}
    if port_token != "-" and port_base != "-":
        out["port"] = capture_side(port_base, None, port_token, True)

    json.dump(out, open(out_path, "w"), indent=2, sort_keys=True)

    for label, results in out.items():
        meta = results["introspection-full"]["meta"]
        print("%s tip=%s shaSource=%s" % (label, meta.get("sha"), meta.get("shaSource")))
        for name, response in sorted(results.items()):
            print("  %-28s status=%s bytes=%s %s" % (
                name, response.get("status"), response["meta"].get("bytes"), note_of(response)))


main()
