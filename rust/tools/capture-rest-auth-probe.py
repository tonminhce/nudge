#!/usr/bin/env python3
"""Authenticated re-probe of the differ's REST route rows.

The differ's REST leg calls get() without an Authorization header, so every pair of 403s it
records is the auth gate answering before path validation, and its port-route collector drops
any `.route()` path containing "*" -- which is exactly the shape of the port's /rest mount
(crates/server/src/query/entry/rest.rs:78). This probe re-runs each row with a live token on
both sides and records what the handler actually answers.

Read-only: GET only, against the reference and one port instance.

Usage:
  python3 rust/tools/capture-rest-auth-probe.py <ledger.json> <ref-token.json> \
      <port-token.json> <out.json>
"""

import collections
import json
import os
import re
import sys
import urllib.error
import urllib.request

NIL_UUID = "00000000-0000-0000-0000-000000000000"
PARAM_SUBSTITUTIONS = {
    ":draftId": NIL_UUID,
    ":id": NIL_UUID,
    ":applicationId": NIL_UUID,
    ":moduleName": "core",
    ":frontComponentId": NIL_UUID,
    ":token": "probe-token",
}
SPA_SHELL_MARKERS = ("<!doctype html", "<html")
REST_ENGINE_MARKERS = (
    "INVALID_ARGS_DATA",
    "OBJECT_NOT_FOUND",
    "INVALID_INPUT",
    "VALIDATION_FAILED",
    "GRAPHQL_VALIDATION_FAILED",
    "not found",
    "invalid. Valid examples",
    "UNAUTHENTICATED",
    "Forbidden resource",
)
CONTROLS = ("/rest/people?page=1", "/rest/companies?page=1", "/rest/probes?page=1")


def get(url, host, token):
    headers = {"accept": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    if host:
        headers["host"] = host
    request = urllib.request.Request(url, headers=headers, method="GET")
    try:
        with urllib.request.urlopen(request, timeout=45) as response:
            body = response.read().decode("utf8", "replace")
            return response.status, body, dict(response.headers)
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode("utf8", "replace"), dict(error.headers)
    except Exception as error:  # connection-level failure is a measurement result too
        return "conn-error", repr(error)[:200], {}


def loopback(origin):
    # mirrors api-surface-diff.py:51 but leaves a plain localhost origin untouched, so the
    # port probe reaches the same origin the token was minted for
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        return "http://127.0.0.1" + host.split(".localhost", 1)[1], host
    return origin, None


def is_spa_shell(body):
    head = (body or "").lstrip().lower()
    return head.startswith(SPA_SHELL_MARKERS)


def summary(body):
    text = (body or "").strip()
    if is_spa_shell(text):
        return "spa-shell"
    try:
        parsed = json.loads(text)
    except ValueError:
        return text[:120]
    if isinstance(parsed, dict):
        if parsed.get("errors"):
            first = parsed["errors"][0]
            code = first.get("extensions", {}).get("code") or first.get("code") or "-"
            return "errors[%s]: %s" % (code, str(first.get("message"))[:110])
        for key in ("statusCode", "code", "message"):
            if key in parsed:
                return "%s=%s %s" % (key, parsed[key], str(parsed.get("message"))[:90])
        return "json-keys:" + ",".join(sorted(parsed)[:6])
    return "json-array"


def concretize(path):
    out = path
    for param, value in PARAM_SUBSTITUTIONS.items():
        if param and param in out and value:
            out = out.replace(param, value)
    return out


def row_paths(ledger):
    paths = []
    for row in ledger["rows"]:
        if row["kind"] not in ("route-missing", "route-extra"):
            continue
        match = re.match(r"(missing|extra)-route:(\S+)", row["case"] or "")
        if match:
            paths.append((match.group(1), match.group(2), row))
    return paths


def shape(body):
    # a 200 collection is compared by envelope keys, not by rows: the two instances hold
    # different workspaces, so identical content is not achievable and not the contract
    try:
        parsed = json.loads((body or "").strip())
    except ValueError:
        return None
    if not isinstance(parsed, dict):
        return "non-object"
    keys = sorted(parsed)
    data = parsed.get("data")
    if isinstance(data, dict):
        inner = sorted(data)
        first = next((data[k] for k in inner if isinstance(data[k], list)), None)
        if isinstance(first, list) and first and isinstance(first[0], dict):
            inner.append("item:" + ",".join(sorted(first[0])[:12]))
        return "object:" + ",".join(keys) + "|data:" + ",".join(inner)
    if isinstance(data, list):
        return "object:" + ",".join(keys) + "|data:array"
    return "object:" + ",".join(keys)


def classify(kind, ref_status, ref_body, port_status, port_body):
    if is_spa_shell(port_body) and kind == "extra":
        return "instrument-artifact-not-a-registered-route"
    if is_spa_shell(port_body) and not is_spa_shell(ref_body):
        return "port-answers-spa-shell"
    if is_spa_shell(port_body) and (ref_status != port_status or
                                   (ref_body or "").strip() != (port_body or "").strip()):
        return "port-answers-different-html"
    if ref_status == port_status:
        if (ref_body or "").strip() == (port_body or "").strip():
            return "identical-body"
        if shape(ref_body) and shape(ref_body) == shape(port_body):
            return "same-status-same-shape-different-content"
        return "same-status-different-shape"
    if port_status == 405:
        return "port-method-gated"
    if port_status == 200 and ref_status == 404:
        return "port-serves-a-get-the-reference-does-not"
    if ref_status in (200, 404) and port_status == 400:
        return "reference-serves-an-alias-the-port-parses-as-an-object-name"
    return "differs"


def main():
    ledger_file, ref_token_file, port_token_file, out_file = sys.argv[1:5]
    ledger = json.load(open(ledger_file))
    ref = json.load(open(ref_token_file))
    port = json.load(open(port_token_file))
    ref_base, ref_host = loopback(ref["origin"])
    port_base, port_host = loopback(port["origin"])

    results = []
    for kind, path, row in row_paths(ledger):
        probe_path = concretize(path)
        ref_status, ref_body, _ = get(ref_base + probe_path, ref_host, ref["token"])
        port_status, port_body, _ = get(port_base + probe_path, port_host, port["token"])
        ref_plain, _, _ = get(ref_base + probe_path, ref_host, None)
        port_plain, _, _ = get(port_base + probe_path, port_host, None)
        results.append(
            {
                "kind": kind,
                "ledgerPath": path,
                "probePath": probe_path,
                "templated": ":" in path,
                "classification": classify(
                    kind, ref_status, ref_body, port_status, port_body
                ),
                "shapes": [shape(ref_body), shape(port_body)],
                "reference": {
                    "authed": [ref_status, summary(ref_body)],
                    "credentialLess": ref_plain,
                },
                "port": {
                    "authed": [port_status, summary(port_body)],
                    "credentialLess": port_plain,
                    "restEngineMarker": any(
                        marker.lower() in (port_body or "").lower()
                        for marker in REST_ENGINE_MARKERS
                    ),
                },
                "ledgerReference": row["reference"],
                "ledgerPort": row["port"],
            }
        )

    controls = []
    for path in CONTROLS:
        ref_status, ref_body, _ = get(ref_base + path, ref_host, ref["token"])
        port_status, port_body, _ = get(port_base + path, port_host, port["token"])
        controls.append(
            {
                "path": path,
                "reference": [ref_status, summary(ref_body)],
                "port": [port_status, summary(port_body)],
            }
        )

    counts = collections.Counter(item["classification"] for item in results)
    out = {
        "readOnly": True,
        "method": "GET",
        "referenceOrigin": ref["origin"],
        "referenceWorkspaceId": ref.get("workspaceId"),
        "portOrigin": port["origin"],
        "portWorkspaceId": port.get("workspaceId"),
        "portBinary": os.environ.get("PORT_BINARY", "not recorded"),
        "staticAnchors": {
            "portRestMount": "crates/server/src/query/entry/rest.rs:78 "
                             "(Router::new().route(\"/{*path}\", any(rest_endpoint)))",
            "portSpaFallback": "crates/server/src/routes/mod.rs:57,64 (.fallback(not_found_fallback))",
            "differSkipsWildcardPaths": "rust/tools/api-surface-diff.py:2347-2348 "
                                        "(if \"*\" in path: continue)",
            "differRestLegIsCredentialLess": "rust/tools/api-surface-diff.py:2210 "
                                             "(run_rest_surface receives no token)",
        },
        "ledgerRowsClassified": len(results),
        "classificationCounts": dict(sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))),
        "controls": controls,
        "rows": results,
    }
    json.dump(out, open(out_file, "w"), indent=1, sort_keys=True)
    print("rows", len(results))
    for name, count in out["classificationCounts"].items():
        print("  %4d  %s" % (count, name))
    print("controls")
    for item in controls:
        print(" ", item["path"], "ref", item["reference"][0], "port", item["port"][0],
              "|", item["port"][1][:70])
    return 0


if __name__ == "__main__":
    sys.exit(main())
