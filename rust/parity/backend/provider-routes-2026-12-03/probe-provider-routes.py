#!/usr/bin/env python3
"""Two-sided live capture for the 22 provider route-missing paths."""

import json
import ssl
import sys
import urllib.error
import urllib.request


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


OPENER = urllib.request.build_opener(NoRedirect)

# (case_id, method, path_template, body, query, note)
CASES = [
    ("stripe_empty", "POST", "/webhooks/stripe", "", "", "empty body"),
    ("stripe_body", "POST", "/webhooks/stripe", '{"type":"x"}', "", "with body"),
    ("google_calendar", "POST", "/webhooks/google/calendar", '{"a":1}', "", "pubsub push"),
    ("google_messaging", "POST", "/webhooks/google/messaging", '{"a":1}', "", "gmail push"),
    ("microsoft_calendar", "POST", "/webhooks/microsoft/calendar", '{"value":[]}', "", "graph notification body"),
    ("microsoft_calendar_handshake", "POST", "/webhooks/microsoft/calendar", "", "?validationToken=ping-123", "validationToken handshake"),
    ("microsoft_calendar_empty", "POST", "/webhooks/microsoft/calendar", "", "", "empty body"),
    ("microsoft_messaging", "POST", "/webhooks/microsoft/messaging", '{"value":[]}', "", "graph notification body"),
    ("resend", "POST", "/webhooks/messaging/resend", '{"type":"x"}', "", "resend webhook"),
    ("ses_inbound", "POST", "/webhooks/messaging/ses/inbound", '{"Type":"Notification"}', "", "ses inbound"),
    ("ses_outbound", "POST", "/webhooks/messaging/ses/outbound", '{"Type":"Notification"}', "", "ses outbound"),
    ("workflows_get", "GET", "/webhooks/workflows/{WS}/{WF}", "", "", "trigger get"),
    ("workflows_post", "POST", "/webhooks/workflows/{WS}/{WF}", '{"x":1}', "", "trigger post"),
    ("apps_authorize", "GET", "/auth/apps/authorize", "", "", "missing params"),
    ("apps_callback", "GET", "/auth/apps/callback", "", "", "missing code/state"),
    ("custom_callback_get", "GET", "/auth/apps/custom/callback", "", "", "missing state"),
    ("custom_callback_post", "POST", "/auth/apps/custom/callback", "{}", "", "missing state"),
    ("google_apis", "GET", "/auth/google-apis", "", "", "no connection"),
    ("google_apis_token", "GET", "/auth/google-apis/get-access-token", "", "", "undefined id"),
    ("microsoft_apis", "GET", "/auth/microsoft-apis", "", "", "not enabled"),
    ("oauth_propagator", "GET", "/auth/oauth-propagator/callback", "", "", "missing state"),
    ("oauth_token_nogrant", "POST", "/oauth/token", "{}", "", "no grant_type"),
    ("oauth_token_authcode", "POST", "/oauth/token", '{"grant_type":"authorization_code"}', "", "auth code, no code"),
    ("oauth_token_cc", "POST", "/oauth/token", '{"grant_type":"client_credentials"}', "", "client credentials"),
    ("oauth_token_badgrant", "POST", "/oauth/token", '{"grant_type":"password"}', "", "unsupported grant"),
    ("oauth_revoke_notoken", "POST", "/oauth/revoke", "{}", "", "no token field"),
    ("oauth_revoke_token", "POST", "/oauth/revoke", '{"token":"abc"}', "", "token, client unknown"),
    ("oauth_introspect_notoken", "POST", "/oauth/introspect", "{}", "", "no token field"),
    ("oauth_introspect_noclient", "POST", "/oauth/introspect", '{"token":"abc"}', "", "token, no client_id"),
    ("oauth_register_empty", "POST", "/oauth/register", "{}", "", "missing fields"),
    ("oauth_register_badredirect", "POST", "/oauth/register", '{"client_name":"t","redirect_uris":["http://evil"]}', "", "bad redirect"),
    ("oauth_register_read", "GET", "/oauth/register/{CLIENT}", "", "", "unknown client"),
]

FAKE_WORKFLOW = "00000000-0000-4000-8000-000000000000"
CAPTURED = ("content-type", "location", "cache-control", "pragma")


def probe(base, ws, client, method, path, body, query, token):
    url = base + path.replace("{WS}", ws).replace("{WF}", FAKE_WORKFLOW).replace("{CLIENT}", client) + query
    headers = {}
    if method in ("POST", "PUT"):
        headers["content-type"] = "application/json"
    if token:
        headers["authorization"] = "Bearer " + token
    data = body.encode() if method in ("POST", "PUT") else None
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with OPENER.open(req, timeout=30) as resp:
            raw = resp.read().decode("utf8", "replace")
            status = resp.status
            hdrs = resp.headers
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf8", "replace")
        status = err.code
        hdrs = err.headers
    except Exception as exc:  # noqa: BLE001
        return {"status": "ERR", "error": repr(exc)}
    out = {"status": status, "body": raw[:2000]}
    for name in CAPTURED:
        value = hdrs.get(name)
        if value is not None:
            out[name] = value
    return out


def main():
    base = sys.argv[1]
    ws = sys.argv[2]
    client = sys.argv[3]
    ref_token_file = sys.argv[4]
    out = sys.argv[5]
    token = ""
    if ref_token_file and ref_token_file != "-":
        token = json.load(open(ref_token_file))["token"]
    rows = []
    for case_id, method, path, body, query, note in CASES:
        unauth = probe(base, ws, client, method, path, body, query, None)
        authed = probe(base, ws, client, method, path, body, query, token) if token else None
        rows.append({"case": case_id, "method": method, "path": path, "query": query,
                     "body": body, "note": note, "unauth": unauth, "authed": authed})
    json.dump({"base": base, "workspace": ws, "rows": rows}, open(out, "w"), indent=2)
    print("wrote", out, "rows", len(rows))


if __name__ == "__main__":
    main()
