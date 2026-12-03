#!/usr/bin/env python3
"""Two-sided error-transport battery for tasks #188 and #185.

  python3 rust/parity/error-transport/probe-error-transport.py \
      --target ref --token-file /tmp/et-ref-token.json --out rust/parity/error-transport/ref.json

  python3 rust/parity/error-transport/probe-error-transport.py \
      --target port --token-file /tmp/et-port-token.json --out rust/parity/error-transport/port-before.json

`--expired-token-file` adds an expired row. Neither side's expired token can be
minted on demand: both issue 30 minute access tokens, so the captured token is
replayed after its `exp` has passed (`token_exp` records the deadline). The
`expired` state is therefore a separate, later run than the five-state battery.

Bodies are scanned for every token value and redacted before they are written, so
no capture, diff, or report can carry a credential. `*.localhost` origins are
rewritten onto 127.0.0.1 with a Host header because macOS resolves that suffix for
curl but not for every getaddrinfo caller.
"""

import argparse
import base64
import json
import os
import stat
import sys
import time
import urllib.error
import urllib.request

PLANES = ("/graphql", "/metadata")

# Per plane: case -> (query, variables, operationName). Every query here is a read.
def deep_query(root_label, levels):
    """A schema-nesting query `levels` deep, brace-balanced by construction."""
    return (
        "query { __type(name: \"%s\") { " % root_label
        + "fields { type { " * levels
        + "name"
        + " } }" * levels
        + " } }"
    )


PROBES = {
    "/graphql": [
        ("read-baseline", "query CoreRead { people(first: 2) { id name { firstName lastName } } }", None, "CoreRead"),
        ("typename", "query { __typename }", None, None),
        ("unknown-root-field", "query { thisRootFieldDoesNotExist { id } }", None, None),
        (
            "bad-variable",
            "query BadVar($first: String!) { people(first: $first) { id } }",
            {"first": "not-a-number"},
            "BadVar",
        ),
        (
            "bad-variable-value",
            "query BadVarValue($first: Int) { people(first: $first) { id } }",
            {"first": "not-a-number"},
            "BadVarValue",
        ),
        ("bad-enum-literal", "query { people(orderBy: [{ title: NOT_A_DIRECTION }]) { id } }", None, None),
        ("bad-filter-operator", "query { people(filter: { name: { notARealOperator: \"a\" } }) { id } }", None, None),
        ("missing-required-arg", "query { task { id } }", None, None),
        ("deep-field", deep_query("Person", 8), None, None),
        ("syntax-error", "query { people(first: 1", None, None),
        ("unknown-arg", "query { people(notAnArg: 1) { id } }", None, None),
        (
            "unknown-input-field",
            "query { people(filter: { notAField: \"x\" }) { id } }",
            None,
            None,
        ),
        ("undeclared-variable", "query { people(first: $first) { id } }", None, None),
        (
            "unused-variable",
            "query Unused($first: Int) { people(first: 1) { id } }",
            {"first": 1},
            "Unused",
        ),
    ],
    "/metadata": [
        ("read-baseline", "query MetaRead { currentUser { id email } }", None, "MetaRead"),
        ("typename", "query { __typename }", None, None),
        ("unknown-root-field", "query { thisRootFieldDoesNotExist { id } }", None, None),
        (
            "bad-variable",
            "query BadVar($id: Int!) { getView(id: $id) { id } }",
            {"id": 5},
            "BadVar",
        ),
        (
            "bad-variable-value",
            "query BadVarValue($id: String) { getView(id: $id) { id } }",
            {"id": {"nested": True}},
            "BadVarValue",
        ),
        (
            "bad-enum-literal",
            "query { getPageLayouts(pageLayoutType: NOT_A_LAYOUT_TYPE) { id } }",
            None,
            None,
        ),
        ("bad-filter-operator", "query { objects(paging: { first: 1 }, filter: { notARealOperator: \"a\" }) { id } }", None, None),
        ("missing-required-arg", "query { getView { id } }", None, None),
        ("deep-field", deep_query("ObjectDTO", 8), None, None),
        ("syntax-error", "query { currentUser { id", None, None),
        ("unknown-arg", "query { getView(notAnArg: 1) { id } }", None, None),
        (
            "unknown-input-field",
            "query { objects(paging: { notAField: 1 }, filter: {}) { id } }",
            None,
            None,
        ),
        ("undeclared-variable", "query { getView(id: $id) { id } }", None, None),
        (
            "unused-variable",
            "query Unused($id: String) { currentUser { id } }",
            {"id": "x"},
            "Unused",
        ),
    ],
}

# The auth states the battery walks. `none`/`garbage`/`bad-signature` never need a secret.
TOKEN_STATES = ("valid", "none", "garbage", "garbage-jwt", "bad-signature")


def origin_to_request_target(base):
    scheme, _, rest = base.partition("://")
    host, _, port = rest.partition(":")
    if host.endswith(".localhost"):
        service = "80" if scheme == "http" else "443"
        return scheme, "127.0.0.1", port or service, "%s:%s" % (host, port) if port else host
    return scheme, host, port or ("80" if scheme == "http" else "443"), None


def post(base, plane, query, variables, operation_name, token):
    scheme, host, port, host_header = origin_to_request_target(base)
    url = "%s://%s:%s%s" % (scheme, host, port, plane)
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    if operation_name:
        body["operationName"] = operation_name
    headers = {"content-type": "application/json"}
    if host_header:
        headers["host"] = host_header
    if token:
        headers["authorization"] = "Bearer " + token
    request = urllib.request.Request(
        url, data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    started = time.monotonic()
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return (
                response.status,
                {k.lower(): v for k, v in response.headers.items()},
                response.read().decode("utf8", "replace"),
                round((time.monotonic() - started) * 1000),
                None,
            )
    except urllib.error.HTTPError as error:
        return (
            error.code,
            {k.lower(): v for k, v in error.headers.items()},
            error.read().decode("utf8", "replace"),
            round((time.monotonic() - started) * 1000),
            "HTTPError",
        )
    except Exception as error:
        return (
            None,
            {},
            "",
            round((time.monotonic() - started) * 1000),
            "%s: %s" % (type(error).__name__, error),
        )


def decode_claims(token):
    if not token:
        return None
    try:
        payload = token.split(".")[1]
        payload += "=" * (-len(payload) % 4)
        return json.loads(base64.urlsafe_b64decode(payload))
    except Exception:
        return None


def tamper_signature(token):
    if not token:
        return None
    parts = token.split(".")
    if len(parts) != 3:
        return None
    return ".".join([parts[0], parts[1], "a" * max(len(parts[2]), 1)])


# Two distinct "not a real token" shapes: the reference answers these differently,
# which is only visible if both are probed.
GARBAGE_TOKEN = "BearerNotAJwt"
GARBAGE_JWT = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.bm90LWEtcmVhbC1qd3Q.not-a-signature"


def token_for(state, valid_token, tampered, expired):
    if state == "valid":
        return valid_token
    if state == "none":
        return None
    if state == "garbage":
        return GARBAGE_TOKEN
    if state == "garbage-jwt":
        return GARBAGE_JWT
    if state == "bad-signature":
        return tampered
    if state == "expired":
        return expired
    raise ValueError(state)


def error_shapes(payload):
    """Record the wire shape: top-level key order, per-error key order, extensions key order."""
    if not isinstance(payload, dict):
        return None
    errors = payload.get("errors")
    shapes = {"top_level_keys": list(payload)}
    if isinstance(errors, list):
        shapes["errors"] = [
            {
                "keys": list(error) if isinstance(error, dict) else None,
                "extensions_keys": (
                    list(error.get("extensions"))
                    if isinstance(error, dict) and isinstance(error.get("extensions"), dict)
                    else None
                ),
                "has_path": isinstance(error, dict) and "path" in error,
            }
            for error in errors
        ]
    return shapes


def compact(payload):
    if not isinstance(payload, dict):
        return payload
    errors = payload.get("errors")
    if not isinstance(errors, list):
        return {"keys": list(payload), "data": payload.get("data")}
    return {
        "keys": list(payload),
        "error_count": len(errors),
        "errors": [
            {k: v for k, v in error.items() if k in ("message", "extensions", "path", "locations")}
            for error in errors[:4]
        ],
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", required=True, choices=("ref", "port"))
    parser.add_argument("--base", help="origin to probe; defaults to the token file origin")
    parser.add_argument("--token-file")
    parser.add_argument("--expired-token-file")
    parser.add_argument("--states", default=",".join(TOKEN_STATES))
    parser.add_argument("--out", required=True)
    parser.add_argument("--planes", default=",".join(PLANES))
    parser.add_argument(
        "--extra-queries",
        help="JSON list of {plane,case,query,variables,operationName}; replaces PROBES",
    )
    args = parser.parse_args()

    token = None
    workspace = None
    base = args.base
    if args.token_file:
        data = json.load(open(args.token_file))
        token = data.get("token") or data.get("accessToken")
        workspace = data.get("workspaceId")
        base = base or data.get("origin")
    if not base:
        raise SystemExit("--base or a token file with an origin is required")
    expired = None
    expired_claims = {}
    if args.expired_token_file:
        expired_data = json.load(open(args.expired_token_file))
        expired = expired_data.get("token")
        expired_claims = decode_claims(expired) or {}
    claim_cache = {}

    def exp_used(value):
        if value not in claim_cache:
            claim_cache[value] = (decode_claims(value) or {}).get("exp")
        return claim_cache[value]

    claims = decode_claims(token) or {}
    secrets = [value for value in (token, expired, GARBAGE_TOKEN, GARBAGE_JWT) if value]
    planes = [p.strip() for p in args.planes.split(",") if p.strip()]
    states = [s.strip() for s in args.states.split(",") if s.strip()]
    tampered = tamper_signature(token)
    results = []
    if args.extra_queries:
        extra = json.load(open(args.extra_queries))
        battery = {plane: [] for plane in planes}
        for row in extra:
            battery.setdefault(row["plane"], []).append(
                (
                    row["case"],
                    row["query"],
                    row.get("variables"),
                    row.get("operationName"),
                )
            )
    else:
        battery = {plane: PROBES[plane] for plane in planes}
    for plane in planes:
        for case, query, variables, operation_name in battery[plane]:
            for state in states:
                if state == "expired" and not expired:
                    continue
                tok = token_for(state, token, tampered, expired)
                status, headers, raw, elapsed, transport_error = post(
                    base, plane, query, variables, operation_name, tok
                )
                redacted = raw
                for secret in secrets:
                    if secret:
                        redacted = redacted.replace(secret, "<TOKEN>")
                try:
                    payload = json.loads(redacted)
                except Exception:
                    payload = None
                results.append(
                    {
                        "plane": plane,
                        "case": case,
                        "token_state": state,
                        "query": query,
                        "variables": variables,
                        "status": status,
                        "elapsed_ms": elapsed,
                        "transport_error": transport_error,
                        "content_type": headers.get("content-type"),
                        "token_exp_used": exp_used(tok),
                        "expired_by_seconds": (
                            int(time.time()) - exp_used(tok) if exp_used(tok) else None
                        ),
                        "raw_chars": len(raw),
                        "raw": redacted[:3000],
                        "summary": compact(payload),
                        "shape": error_shapes(payload),
                    }
                )
                codes = ""
                if isinstance(payload, dict) and isinstance(payload.get("errors"), list):
                    codes = " ".join(
                        "%s%s"
                        % (
                            (error.get("extensions") or {}).get("code", "?"),
                            "/" + (error.get("extensions") or {})["subCode"]
                            if isinstance(error, dict)
                            and (error.get("extensions") or {}).get("subCode")
                            else "",
                        )
                        for error in payload["errors"][:3]
                        if isinstance(error, dict)
                    )
                print(
                    "%-5s %-9s %-22s %-14s -> %-3s %s"
                    % (args.target, plane, case, state, status, codes or "(no errors)"),
                    file=sys.stderr,
                )

    capture = {
        "captured_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "target": args.target,
        "base": base,
        "workspace_id": workspace,
        "token_iat": claims.get("iat"),
        "token_exp": claims.get("exp"),
        "expired_token_iat": expired_claims.get("iat"),
        "expired_token_exp": expired_claims.get("exp"),
        "expired_token_age_seconds": (
            int(time.time()) - expired_claims["exp"]
            if expired_claims.get("exp")
            else None
        ),
        "token_ttl_seconds": (claims.get("exp") or 0) - (claims.get("iat") or 0)
        if claims
        else None,
        "row_count": len(results),
        "results": results,
    }
    with open(args.out, "w") as handle:
        json.dump(capture, handle, indent=2)
        handle.write("\n")
    os.chmod(args.out, stat.S_IRUSR | stat.S_IWUSR | stat.S_IRGRP)
    print("wrote %s (%d rows)" % (args.out, len(results)))


if __name__ == "__main__":
    main()
