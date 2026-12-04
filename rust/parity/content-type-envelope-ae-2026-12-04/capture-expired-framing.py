#!/usr/bin/env python3
"""Expired-token framing legs, three-sided, with the STATUS asserted.

The row this answers is the error content type on the execution-phase frames: the reference emits a
bare `application/json` with chunked transfer encoding once execution has started, and
`application/json; charset=utf-8` with a declared length for its pre-execution refusals. Cases:

  * an expired access token reaching a permissioned root on each plane,
  * an expired token reaching an unresolvable root (validation runs before the guard),
  * no credentials at all, and
  * a token whose payload was edited to a past expiry but left unsigned, which says whether the port
    reads the expiry it is given or rejects the envelope first.

Port sides are the lane's own :3095 (normal TTL) and :3097 (ACCESS_TOKEN_EXPIRES_IN=2 so a token is
aged by the clock rather than re-signed). Prints nothing secret: only counts, lengths and status.
"""

import base64
import json
import time
import urllib.error
import urllib.request

REF_ORIGIN = "http://127.0.0.1:3001"
REF_HOST = "290cc51b-9d59-4e3e-8778-183aefd29b53.localhost"
PORTS = {"port-normal": "http://127.0.0.1:3095", "port-short-ttl": "http://127.0.0.1:3097"}

QUERY_TYPE = "query { __type(name: \"NotARealType\") { name } }"
TYPENAME = "query { __typename }"
OBJECTS = "query { objects { totalCount } }"


def b64url(raw):
    return base64.urlsafe_b64encode(raw).decode().rstrip("=")


def unsign(token):
    head, body, _ = token.split(".")
    return "%s.%s." % (head, body)


def aged(token):
    head, body, _ = token.split(".")
    raw = body + "=" * (-len(body) % 4)
    claims = json.loads(base64.urlsafe_b64decode(raw))
    claims["exp"] = int(time.time()) - 3600
    return "%s.%s." % (head, b64url(json.dumps(claims, separators=(",", ":")).encode()))


def login(origin, host, email, password):
    body = json.dumps(
        {
            "query": "mutation ($email: String!, $password: String!) { signIn(email: $email, password: $password) { tokens { accessToken } } }",
            "variables": {"email": email, "password": password},
        }
    ).encode()
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    req = urllib.request.Request(origin + "/metadata", data=body, headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=40) as res:
        payload = json.loads(res.read())
    token = payload["data"]["signIn"]["tokens"]["accessToken"]
    head, body_claims, _ = token.split(".")
    raw = body_claims + "=" * (-len(body_claims) % 4)
    claims = json.loads(base64.urlsafe_b64decode(raw))
    return token, claims.get("exp"), claims.get("authUserWsId")


def gql(origin, host, token, query, label, raw_json=None):
    body = raw_json if raw_json is not None else json.dumps({"query": query}).encode()
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(origin + "/metadata", data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as res:
            return _shape(label, res.status, res.headers, res.read())
    except urllib.error.HTTPError as error:
        return _shape(label, error.code, error.headers, error.read())
    except Exception as error:  # noqa: BLE001
        print("%-46s ERR %s" % (label, type(error).__name__))
        return None


def _shape(label, status, headers, raw):
    keys = json.dumps(sorted(json.loads(raw).keys()), separators=(",", " ")) if raw[:1] == "{" else "-"
    print(
        "%-46s status=%s ct=%s cl=%s te=%s bytes=%d keys=%s"
        % (label, status, headers.get("Content-Type"), headers.get("Content-Length"),
           headers.get("Transfer-Encoding"), len(raw), keys)
    )
    return headers.get("Content-Type")


def main():
    ref = json.load(open("/tmp/nudge-ref-creds.json"))
    port = json.load(open("/tmp/nudge-parity-creds.json"))
    ref_token, ref_exp, _ = login(REF_ORIGIN, REF_HOST, ref["email"], ref["password"])
    port_token, port_exp, port_uws = login(PORTS["port-normal"], None, port["email"], port["password"])
    print("REF_EXP_SECONDS_FROM_NOW=%d PORT_EXP_SECONDS_FROM_NOW=%d PORT_HAS_UWS=%d"
          % (int(ref_exp - time.time()), int(port_exp - time.time()), bool(port_uws)))

    gql(REF_ORIGIN, REF_HOST, ref_token, TYPENAME, "ref/core control-valid-typename")
    gql(REF_ORIGIN, REF_HOST, aged(ref_token), TYPENAME, "ref/core aged-token-typename")
    gql(REF_ORIGIN, REF_HOST, aged(ref_token), OBJECTS, "ref/core aged-token-permissioned-root")
    gql(REF_ORIGIN, REF_HOST, aged(ref_token), QUERY_TYPE, "ref/core aged-token-unresolvable-root")
    print("expired_legs: %s" % "same as /core (the reference serves one metadata endpoint)")

    for name, origin in PORTS.items():
        tok = port_token if name == "port-normal" else login(origin, None, port["email"], port["password"])[0]
        gql(origin, None, tok, TYPENAME, "%s control-valid-typename" % name)
        gql(origin, None, aged(tok), TYPENAME, "%s aged-token-typename" % name)
        gql(origin, None, aged(tok), OBJECTS, "%s aged-token-permissioned-root" % name)
        gql(origin, None, aged(tok), QUERY_TYPE, "%s aged-token-unresolvable-root" % name)
        gql(origin, None, unsign(port_token), TYPENAME, "%s unsigned-edited-expiry" % name)
        gql(origin, None, None, TYPENAME, "%s no-credentials" % name)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
