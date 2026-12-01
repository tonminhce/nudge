"""POST every GraphQL document the frontend actually ships and compare the two sides.

Reads GraphQL documents out of the frontend crates (or an explicit JSON list of them), builds
variables from the reference introspection registry, then posts each document to the live
reference and to the port. A document the port rejects and the reference accepts is a validation
regression introduced by the metadata/api validator.
"""

import json
import os
import re
import sys
import urllib.error
import urllib.request

DOC_START = re.compile(r"^\s*(query|mutation|subscription|fragment)\b")
RAW_RE = re.compile(r'r#"(?P<body>.*?)"#', re.S)
PLAIN_RE = re.compile(r'"(?P<body>(?:query|mutation|subscription|fragment)\s[^"]*)"')
FORMAT_ARG_RE = re.compile(r"\{[a-z_][a-z0-9_]*\}")
VAR_DECL_RE = re.compile(r"\$(?P<name>\w+)\s*:\s*(?P<type>[\w!\[\] ]+?)(?=\s*[!,)]|\s*\))")
OP_NAME_RE = re.compile(r"^\s*(query|mutation|subscription)\s+(?P<name>\w+)")


def bare(type_ref):
    return type_ref.replace("!", "").replace("[", "").replace("]", "").strip()


def value_for(named, registry, depth):
    if named in registry["enums"]:
        return registry["enums"][named][0]
    if named in registry["inputs"] and depth <= 3:
        return {
            field: value_for(bare(spec[0]), registry, depth + 1)
            for field, spec in registry["inputs"][named].items()
        }
    if named in ("UUID", "ID"):
        return "00000000-0000-4000-8000-000000000001"
    if named == "DateTime":
        return "2026-01-01T00:00:00.000Z"
    if named in ("Int", "Float"):
        return 1
    if named == "Boolean":
        return True
    if named == "JSON":
        return {}
    if named == "ConnectionCursor":
        return "MQ=="
    if named.endswith("Input") or named.endswith("Input!"):
        return {}
    return "probe"


def variables_for(document, registry):
    head = document.split("{", 1)[0]
    return {
        match.group("name"): value_for(bare(match.group("type")), registry, 0)
        for match in VAR_DECL_RE.finditer(head)
    }


def entry(name, operation, path, document, registry, variables=None, endpoint=None):
    return (
        name,
        operation,
        path,
        document,
        variables or variables_for(document, registry),
        endpoint or "/metadata",
    )


def split_endpoint(spec):
    path, _, endpoint = spec.partition("@")
    return path, ("/" + endpoint.lstrip("/")) if endpoint else None


def from_source(spec, registry):
    path, endpoint = split_endpoint(spec)
    source = open(path).read()
    found = []
    seen = set()
    for pattern in (RAW_RE, PLAIN_RE):
        for match in pattern.finditer(source):
            body = FORMAT_ARG_RE.sub("FrontProbe", " ".join(match.group("body").split()))
            if not DOC_START.match(body) or body in seen:
                continue
            seen.add(body)
            name = OP_NAME_RE.match(body)
            operation = name.group("name") if name else None
            found.append(entry(operation or "Anon", operation, path, body, registry, None, endpoint))
    return found


def from_list(spec, registry):
    path, endpoint = split_endpoint(spec)
    entries = []
    for item in json.load(open(path)):
        document = " ".join(item["document"].split())
        name = OP_NAME_RE.match(document)
        operation = name.group("name") if name else None
        entries.append(
            entry(
                operation or item["name"],
                operation,
                path,
                document,
                registry,
                item.get("variables"),
                endpoint or item.get("endpoint"),
            )
        )
    return entries


def post(url, host, token, document, variables, operation):
    body = json.dumps({"query": document, "variables": variables, "operationName": operation})
    request = urllib.request.Request(url, data=body.encode(), method="POST")
    request.add_header("Content-Type", "application/json")
    if token:
        request.add_header("Authorization", "Bearer " + token)
    if host:
        request.add_header("Host", host)
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            status, payload = response.status, response.read().decode()
    except urllib.error.HTTPError as error:
        status, payload = error.code, error.read().decode()
    except Exception as error:
        return {"http": None, "codes": [], "messages": [str(error)]}
    try:
        parsed = json.loads(payload)
    except Exception:
        return {"http": status, "codes": [], "messages": [payload[:200]]}
    errors = parsed.get("errors") or []
    return {
        "http": status,
        "codes": [(error.get("extensions") or {}).get("code", "?") for error in errors],
        "messages": [error.get("message", "") for error in errors],
        "hasData": bool(parsed.get("data")),
    }


VALIDATION_CODES = ("GRAPHQL_VALIDATION_FAILED", "BAD_USER_INPUT")


def rejects_validation(result):
    return any(code in VALIDATION_CODES for code in result.get("codes", [])) or result.get("http") == 400


def accepts(result):
    return not rejects_validation(result)


def verdict(reference, port):
    if accepts(reference) and accepts(port):
        return "both-accept"
    if accepts(reference):
        return "PORT-ONLY-REJECT"
    if accepts(port):
        return "REF-ONLY-REJECT"
    ref = [m for m in reference["messages"] if any(c in m for c in VALIDATION_CODES)] or reference["messages"]
    ported = [m for m in port["messages"] if any(c in m for c in VALIDATION_CODES)] or port["messages"]
    if ref == ported:
        return "both-reject-identical"
    return "both-reject-different"


def base_of(side):
    url = side["url"]
    for tail in ("/metadata", "/graphql", "/rest"):
        if url.endswith(tail):
            return url[: -len(tail)]
    return url.rstrip("/")


def main():
    registry = json.load(open(sys.argv[1]))
    reference = json.load(open(sys.argv[2]))
    port = json.load(open(sys.argv[3]))
    args = sys.argv[4:]
    ref_base, port_base = base_of(reference), base_of(port)
    if args and args[0] == "--docs":
        entries = [item for path in args[1:] for item in from_list(path, registry)]
    else:
        entries = [item for path in args for item in from_source(path, registry)]
    artifact = {}
    for name, operation, path, document, variables, endpoint in entries:
        ref = post(ref_base + endpoint, reference.get("host"), reference["token"], document, variables, operation)
        ported = post(port_base + endpoint, port.get("host"), port["token"], document, variables, operation)
        key = "%s %s%s" % (operation or name, endpoint, os.path.basename(path))
        key = key if key not in artifact else "%s#%d" % (key, len(artifact))
        artifact[key] = {
            "endpoint": endpoint,
            "document": document,
            "variables": variables,
            "reference": ref,
            "port": ported,
            "verdict": verdict(ref, ported),
        }
    out = os.environ.get("OUT", "/tmp/blr/front-doc-sweep.json")
    json.dump(artifact, open(out, "w"), indent=1)
    counts = {}
    for row in artifact.values():
        counts[row["verdict"]] = counts.get(row["verdict"], 0) + 1
    print("checked %d documents -> %s: %s" % (len(artifact), out, counts))
    for key, row in sorted(artifact.items()):
        if row["verdict"] in ("PORT-ONLY-REJECT", "both-reject-different", "REF-ONLY-REJECT"):
            print(
                "%-20s %s\n  ref  %s %s\n  port %s %s"
                % (
                    row["verdict"],
                    key,
                    row["reference"]["http"],
                    row["reference"]["messages"][:2],
                    row["port"]["http"],
                    row["port"]["messages"][:2],
                )
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
