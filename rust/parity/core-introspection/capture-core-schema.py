#!/usr/bin/env python3
"""Two-sided capture of the CORE-plane introspection contract (ledger #276/#277/#278).

Every request is a read: only ``__schema`` and ``__type`` documents go on the wire, and the
reference database is never written.

  python3 capture-core-schema.py <ref-token> <port-token> <port-base> <build-label> <out-json>

The reference answers on 127.0.0.1:3001 behind the app-origin Host header. The port answers on
``<port-base>``, and ``<build-label>`` names the binary serving it so the artifact records which
tree was scored (rule #262: the port git sha travels inside the artifact).
"""

import datetime
import json
import subprocess
import sys
import urllib.error
import urllib.request

REF_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
META_TYPES = [
    "__Schema",
    "__Type",
    "__TypeKind",
    "__Field",
    "__InputValue",
    "__EnumValue",
    "__Directive",
    "__DirectiveLocation",
]
BUILTIN_SCALARS = ["String", "Boolean", "Int", "Float", "ID"]
TYPE_REF = "type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"


def documents():
    docs = {
        "core-schema-types": "{ __schema { types { kind name } } }",
        "core-schema-directives": "{ __schema { directives { name } } }",
        "core-schema-root-types": (
            "{ __schema { queryType { name } mutationType { name } subscriptionType { name } } }"
        ),
        "workflow-run-shape": (
            '{ __type(name: "WorkflowRun") { kind name fields { name %s } } }' % TYPE_REF
        ),
    }
    for name in META_TYPES:
        docs["meta-" + name] = (
            '{ __type(name: "%s") { kind name specifiedByURL isOneOf fields(includeDeprecated: '
            "true) { name args(includeDeprecated: true) { name defaultValue isDeprecated %s } %s "
            "} inputFields { name } enumValues { name } interfaces { name } ofType { name } } }"
            % (name, TYPE_REF, TYPE_REF)
        )
    for name in BUILTIN_SCALARS + ["Date", "RawJson"]:
        docs["scalar-" + name] = (
            '{ __type(name: "%s") { kind name fields(includeDeprecated: true) { name } '
            "inputFields { name } enumValues { name } } }" % name
        )
    return docs


def send(base, token, query, host=None):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    request = urllib.request.Request(
        base + "/graphql",
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return {"status": response.status, "body": json.loads(response.read().decode())}
    except urllib.error.HTTPError as error:
        return {"status": error.code, "body": error.read()[:400].decode("utf8", "replace")}
    except Exception as error:  # reachability is part of the measurement
        return {"status": None, "error": repr(error)}


def token_of(path):
    data = json.load(open(path))
    return data.get("token") or data.get("accessToken")


def unwrap(response, key):
    body = response.get("body")
    if not isinstance(body, dict):
        return None
    data = body.get("data") or {}
    if key == "__schema":
        return (data.get("__schema") or {})
    return data.get("__type")


def names(types):
    if not isinstance(types, list):
        return []
    return [t.get("name") for t in types if isinstance(t, dict) and t.get("name")]


def main():
    ref_token_file, port_token_file, port_base, label, out_path = sys.argv[1:6]
    ref_token, port_token = token_of(ref_token_file), token_of(port_token_file)
    repo = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
    ).stdout.strip() or "."
    port_sha = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True
    ).stdout.strip()
    sides = {}
    for side, (base, token, host) in {
        "reference": ("http://127.0.0.1:3001", ref_token, REF_HOST),
        "port": (port_base, port_token, None),
    }.items():
        sides[side] = {
            name: send(base, token, query, host) for name, query in sorted(documents().items())
        }

    artifact = {
        "measuredAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "portGitSha": port_sha,
        "portBuildLabel": label,
        "portBase": port_base,
        "referenceBase": "http://127.0.0.1:3001",
        "referenceHostHeader": REF_HOST,
        "readsOnly": True,
        "sides": sides,
    }
    json.dump(artifact, open(out_path, "w"), indent=2, sort_keys=True)

    port_schema = unwrap(sides["port"]["core-schema-types"], "__schema") or {}
    ref_schema = unwrap(sides["reference"]["core-schema-types"], "__schema") or {}
    port_types = names(port_schema.get("types"))
    ref_types = names(ref_schema.get("types"))
    pset, rset = set(port_types), set(ref_types)
    port_meta = [n for n in port_types if n.startswith("__")]
    ref_meta = [n for n in ref_types if n.startswith("__")]

    print("CAPTURE %s" % out_path)
    print("PORT_SHA=%s BUILD=%s" % (port_sha[:8], label))
    print("port_types=%d ref_types=%d common=%d port_only=%d ref_only=%d"
          % (len(port_types), len(ref_types), len(pset & rset), len(pset - rset), len(rset - pset)))
    print("port_meta=%d ref_meta=%d meta_missing=%s"
          % (len(port_meta), len(ref_meta), sorted(set(ref_meta) - set(port_meta))))
    print("builtin_scalar_missing=%s" % sorted(set(BUILTIN_SCALARS) - pset))
    print("port_only_names=%s" % sorted(pset - rset))
    print("ref_only_names=%s" % sorted(rset - pset)[:60])
    print("port_duplicate_names=%d" % (len(port_types) - len(pset)))
    for side in ("port", "reference"):
        schema = unwrap(sides[side]["core-schema-root-types"], "__schema")
        direct = unwrap(sides[side]["core-schema-directives"], "__schema")
        print("%s roots=%s directives=%s"
              % (side,
                 {k: (schema or {}).get(k) for k in ("queryType", "mutationType",
                                                     "subscriptionType")},
                 names((direct or {}).get("directives"))))
        shape = unwrap(sides[side]["workflow-run-shape"], "__type")
        status = [f for f in (shape or {}).get("fields") or [] if f.get("name") == "status"]
        print("%s workflowRun.status=%s" % (side, json.dumps(status[0]["type"] if status else None)))


main()
