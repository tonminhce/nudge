#!/usr/bin/env python3
"""Re-measure the reference's extensions key-set per error class, with a live token.

Read surfaces and invalid-by-construction payloads only: no id used here names a real invitation, and the
workspace invitation count is read before and after the two mutation legs. The token is never printed.
"""
import json
import urllib.request

FRESH = "/tmp/ref-token-creds.json"
EXPIRED = "/tmp/aa310-ref-token.json"
DEAD = "00000000-dead-4000-8000-000000000000"
RESEND = 'mutation { resendWorkspaceInvitation(appTokenId: "%s") { success errors } }'

LEGS = [
    ("alive-proof", "fresh", 'query { __type(name: "Webhook") { name kind } }'),
    ("expired-token-meta", "expired", 'query { __type(name: "Webhook") { name kind } }'),
    ("expired-token-typename", "expired", "query { __typename }"),
    ("validation-unknown-field", "fresh", "query { zzzq }"),
    ("validation-missing-arg", "fresh", "mutation { resendWorkspaceInvitation { success errors } }"),
    ("resend-dead-literal", "fresh", RESEND % DEAD),
    ("resend-non-uuid", "fresh", RESEND % "not-a-uuid"),
    ("filter-unknown-key", "fresh", "query { findUsers(filter: {zzzq: true}) { edges { node { id } } } }"),
    ("bad-enum-literal", "fresh", "query { findFolders(filter: {isInWorkspace: \"yes\"}) { edges { node { id } } } }"),
]


def load(path):
    with open(path) as handle:
        data = json.load(handle)
    return data["origin"], data["token"]


def split_origin(origin):
    """The reference is keyed by its subdomain, but `*.localhost` does not resolve from python here, so
    the connection goes to the loopback port and the authority travels in the Host header."""
    scheme, _, rest = origin.partition("://")
    netloc, _, _ = rest.partition("/")
    host, _, port = netloc.partition(":")
    return "%s://127.0.0.1:%s" % (scheme, port or "80"), netloc


def post(origin, token, query):
    base, authority = split_origin(origin)
    req = urllib.request.Request(
        base + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + token,
            "host": authority,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as resp:
            raw = resp.read().decode("utf-8", "replace")
            status = resp.status
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        status = err.code
    except Exception as err:  # noqa: BLE001
        return {"TRANSPORT": "%s: %s" % (type(err).__name__, err)}
    try:
        return json.loads(raw)
    except Exception:  # noqa: BLE001
        return {"NON_JSON": raw[:160]}


def render(label, body):
    if not isinstance(body, dict) or "TRANSPORT" in body or "NON_JSON" in body:
        return "%-26s %s" % (label, body)
    errs = body.get("errors") or []
    data = body.get("data")
    if not errs:
        return "%-26s no-errors data_keys=%s" % (
            label, list(data) if isinstance(data, dict) else str(data)[:40])
    ext = errs[0].get("extensions") or {}
    keys = sorted(ext)
    shapes = {k: type(ext[k]).__name__ for k in keys}
    return "%-26s http_ok n=%d keys=%s vals=%s shapes=%s msg=%s data=%s" % (
        label, len(errs), keys,
        {k: (json.dumps(ext[k])[:46]) for k in keys},
        shapes, str(errs[0].get("message"))[:60], str(data)[:24])


def main():
    fresh_origin, fresh = load(FRESH)
    exp_origin, expired = load(EXPIRED)
    print("TOKENS fresh_len=%d expired_len=%d same_origin=%s" % (
        len(fresh), len(expired), fresh_origin == exp_origin))
    print("ORIGIN=%s" % fresh_origin)

    def count(which, tok):
        body = post(which, tok, "query { findWorkspaceInvitations { id email } }")
        if isinstance(body, dict) and not body.get("errors"):
            rows = (body.get("data") or {}).get("findWorkspaceInvitations")
            return "rows=%s" % (len(rows) if isinstance(rows, list) else str(rows)[:40])
        return "err=%s" % render("", body)[:110]

    print("COUNT-before %s" % count(fresh_origin, fresh))
    for label, which, query in LEGS:
        tok = fresh if which == "fresh" else expired
        print(render(label, post(fresh_origin, tok, query)))
    print("COUNT-after  %s" % count(fresh_origin, fresh))


if __name__ == "__main__":
    main()
