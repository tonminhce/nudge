import hashlib
import json
import sys
import urllib.error
import urllib.parse
import urllib.request

CAPS = {}


def shape(payload):
    if not isinstance(payload, dict):
        return None
    return ",".join(sorted(payload.keys()))


def probe(base, origin, token, method, path, body=None, ctype=None, follow=False):
    url = base + path
    headers = {"Origin": origin}
    sent = list(headers.keys())
    if token:
        headers["Authorization"] = "Bearer " + token
        sent.append("Authorization")
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = ctype or "application/json"
        sent.append("Content-Type")
    req = urllib.request.Request(url, data=data, headers=headers, method=method)

    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, r, i, s, n, h, b):
            return None

    opener = urllib.request.build_opener() if follow else urllib.request.build_opener(
        NoRedirect
    )
    entry = {"method": method, "path": path, "requestHeaders": sorted(sent)}
    try:
        with opener.open(req, timeout=30) as res:
            raw = res.read()
            entry["status"] = res.status
            entry["responseHeaders"] = {k.lower(): v for k, v in res.getheaders()}
    except urllib.error.HTTPError as e:
        raw = e.read()
        entry["status"] = e.code
        entry["responseHeaders"] = {k.lower(): v for k, v in e.headers.items()}
    entry["contentType"] = entry["responseHeaders"].get("content-type")
    entry["location"] = entry["responseHeaders"].get("location")
    entry["cacheControl"] = entry["responseHeaders"].get("cache-control")
    entry["xContentTypeOptions"] = entry["responseHeaders"].get("x-content-type-options")
    entry["bodyBytes"] = len(raw)
    entry["bodySha256"] = hashlib.sha256(raw).hexdigest()
    text = raw.decode("utf8", "replace")
    entry["bodyHead"] = text[:300]
    try:
        parsed = json.loads(text)
        entry["jsonShape"] = shape(parsed)
        entry["message"] = parsed.get("message") if isinstance(parsed, dict) else None
        entry["error"] = parsed.get("error") if isinstance(parsed, dict) else None
        entry["statusCode"] = (
            parsed.get("statusCode") if isinstance(parsed, dict) else None
        )
        entry["code"] = (
            parsed.get("extensions", {}).get("code")
            if isinstance(parsed, dict) and isinstance(parsed.get("extensions"), dict)
            else (parsed.get("code") if isinstance(parsed, dict) else None)
        )
        entry["messages"] = (
            parsed.get("messages") if isinstance(parsed, dict) else None
        )
    except Exception:
        entry["jsonShape"] = None
    return entry


def record(key, legs):
    CAPS[key] = legs


def capture(base, origin, token, label, ids):
    nil = "00000000-0000-0000-0000-000000000000"
    app = ids.get("applicationId", nil)
    fc = ids.get("frontComponentId", nil)
    draft = ids.get("draftId", nil)
    out = []

    def both(method, path, body=None, ctype=None, follow=False):
        return {
            "authed": probe(base, origin, token, method, path, body, ctype, follow),
            "credentialLess": probe(
                base, origin, None, method, path, body, ctype, follow
            ),
        }

    out.append(("GET /rest/sdk-client/metadata", both("GET", "/rest/sdk-client/metadata")))
    out.append(
        (
            "GET /rest/sdk-client/metadata/{checksum}",
            both(
                "GET",
                "/rest/sdk-client/metadata/" + (ids.get("metadataChecksum") or "deadbeef"),
            ),
        )
    )
    out.append(
        (
            "GET /rest/sdk-client/{applicationId}/{moduleName}",
            both("GET", "/rest/sdk-client/%s/core" % app),
        )
    )
    out.append(
        (
            "GET /rest/sdk-client/{applicationId}/{bogusModule}",
            both("GET", "/rest/sdk-client/%s/nope" % app),
        )
    )
    out.append(
        (
            "GET /rest/sdk-client/{applicationId}/{moduleName}/{checksum}",
            both("GET", "/rest/sdk-client/%s/core/deadbeef" % app),
        )
    )
    out.append(("GET /rest/front-components/{id}", both("GET", "/rest/front-components/%s" % fc)))
    out.append(
        (
            "GET /rest/front-components/{id}/{cacheKey}",
            both("GET", "/rest/front-components/%s/cachekey" % fc),
        )
    )
    out.append(
        (
            "GET /rest/front-component-shared-dependencies/{applicationId}",
            both("GET", "/rest/front-component-shared-dependencies/%s" % app),
        )
    )
    out.append(
        (
            "GET /rest/front-component-shared-dependencies/{applicationId}/{cacheKey}",
            both("GET", "/rest/front-component-shared-dependencies/%s/ck" % app),
        )
    )
    out.append(
        ("GET /rest/ai-front-components/drafts/{id}", both("GET", "/rest/ai-front-components/drafts/%s" % draft))
    )
    out.append(
        (
            "GET /rest/ai-front-components/drafts/{id} (non-uuid)",
            both("GET", "/rest/ai-front-components/drafts/not-a-uuid"),
        )
    )
    out.append(
        (
            "POST /rest/ai-front-components/drafts/{id}/preview-error (invalid message)",
            both("POST", "/rest/ai-front-components/drafts/%s/preview-error" % draft, {"message": ""}),
        )
    )
    out.append(
        (
            "POST /rest/ai-front-components/drafts/{id}/preview-error (no body field)",
            both("POST", "/rest/ai-front-components/drafts/%s/preview-error" % draft, {}),
        )
    )
    out.append(
        (
            "POST /rest/ai-front-components/drafts/{id}/preview-error (valid message)",
            both(
                "POST",
                "/rest/ai-front-components/drafts/%s/preview-error" % draft,
                {"message": "lane preview error probe"},
            ),
        )
    )
    out.append(
        (
            "POST /rest/ai-front-components/drafts/{id}/preview-error (plain ctype)",
            both(
                "POST",
                "/rest/ai-front-components/drafts/%s/preview-error" % draft,
                {"message": ""},
                "text/plain",
            ),
        )
    )
    out.append(
        (
            "GET /application-registration-claim/github/callback",
            both("GET", "/application-registration-claim/github/callback"),
        )
    )
    out.append(
        (
            "GET /application-registration-claim/github/callback?error=access_denied",
            both(
                "GET",
                "/application-registration-claim/github/callback?" + urllib.parse.urlencode({"error": "access_denied"}),
            ),
        )
    )
    out.append(
        (
            "GET /application-registration-claim/github/callback?code&state",
            both(
                "GET",
                "/application-registration-claim/github/callback?" + urllib.parse.urlencode({"code": "x", "state": "y"}),
            ),
        )
    )
    out.append(
        (
            "GET /rest/ai-front-components/preview-error (no draft)",
            both("GET", "/rest/ai-front-components/drafts"),
        )
    )

    regressions = [
        "/apps/connections/get",
        "/apps/connections/list",
        "/cloudflare/custom-hostname-webhooks",
        "/emailing/unsubscribe",
        "/emailing/unsubscribe/all",
        "/emailing/unsubscribe/preferences",
    ]
    for r in regressions:
        out.append(("REGRESSION GET " + r, both("GET", r)))
    out.append(("REGRESSION GET /emailing/o/{token}", both("GET", "/emailing/o/probe")))

    rows = {}
    for name, legs in out:
        rows[name] = legs
        print(label, "|", name, "|authed", legs["authed"]["status"], legs["authed"].get("contentType"), "|cl", legs["credentialLess"]["status"], flush=True)
    return {"label": label, "base": base, "origin": origin, "rows": rows}


def main():
    side = sys.argv[1]
    base = sys.argv[2]
    origin = sys.argv[3]
    token_file = sys.argv[4] if len(sys.argv) > 4 and sys.argv[4] != "-" else None
    ids_file = sys.argv[5] if len(sys.argv) > 5 else "/tmp/rest-app-routes-ids.json"
    out_file = sys.argv[6]
    token = None
    if token_file:
        d = json.load(open(token_file))
        token = d.get("token") or d.get("accessToken")
    ids = json.load(open(ids_file)) if ids_file else {}
    cap = capture(base, origin, token, side, ids)
    json.dump(cap, open(out_file, "w"), indent=1, sort_keys=True)
    print("wrote", out_file)


if __name__ == "__main__":
    main()
