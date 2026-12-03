import json
import sys
import urllib.parse

import probe

CAPS = {}


def capture(base, origin, token, label, ids):
    nil = "00000000-0000-0000-0000-000000000000"
    real = ids.get("realApplicationId", nil)
    sha = ids.get("metadataChecksum", "deadbeef")
    long_message = "x" * 2001
    rows = {}

    def both(method, path, body=None, ctype=None):
        return {
            "authed": probe.probe(base, origin, token, method, path, body, ctype, False),
            "credentialLess": probe.probe(
                base, origin, None, method, path, body, ctype, False
            ),
        }

    legs = {
        "GET /rest/front-components/{nonUuid}": (
            "GET",
            "/rest/front-components/not-a-uuid",
            None,
            None,
        ),
        "GET /rest/front-component-shared-dependencies/{nonUuid}": (
            "GET",
            "/rest/front-component-shared-dependencies/not-a-uuid",
            None,
            None,
        ),
        "GET /rest/sdk-client/{nonUuid}/core": (
            "GET",
            "/rest/sdk-client/not-a-uuid/core",
            None,
            None,
        ),
        "GET /rest/sdk-client/metadata/metadata": (
            "GET",
            "/rest/sdk-client/metadata/metadata",
            None,
            None,
        ),
        "GET /rest/sdk-client/{realApp}/metadata": (
            "GET",
            "/rest/sdk-client/%s/metadata" % real,
            None,
            None,
        ),
        "GET /rest/sdk-client/{realApp}/core": (
            "GET",
            "/rest/sdk-client/%s/core" % real,
            None,
            None,
        ),
        "POST /rest/sdk-client/metadata": (
            "POST",
            "/rest/sdk-client/metadata",
            {},
            None,
        ),
        "PUT /rest/front-components/{id}": (
            "PUT",
            "/rest/front-components/%s" % nil,
            {},
            None,
        ),
        "DELETE /rest/ai-front-components/drafts/{id}": (
            "DELETE",
            "/rest/ai-front-components/drafts/%s" % nil,
            None,
            None,
        ),
        "GET /rest/ai-front-components/drafts/{id}/preview-error": (
            "GET",
            "/rest/ai-front-components/drafts/%s/preview-error" % nil,
            None,
            None,
        ),
        "GET /rest/front-components": ("GET", "/rest/front-components", None, None),
        "GET /rest/sdk-client": ("GET", "/rest/sdk-client", None, None),
        "GET /application-registration-claim": (
            "GET",
            "/application-registration-claim",
            None,
            None,
        ),
        "GET /application-registration-claim/nope": (
            "GET",
            "/application-registration-claim/nope",
            None,
            None,
        ),
        "GET /application-registration-claim/github": (
            "GET",
            "/application-registration-claim/github",
            None,
            None,
        ),
        "GET /application-registration-claim/github/callback?state={accessToken}": (
            "GET",
            "/application-registration-claim/github/callback?"
            + urllib.parse.urlencode({"state": token or "", "code": "x"}),
            None,
            None,
        ),
        "GET /application-registration-claim/github/callback?state=empty": (
            "GET",
            "/application-registration-claim/github/callback?"
            + urllib.parse.urlencode({"state": "", "code": "x"}),
            None,
            None,
        ),
        "GET /rest/sdk-client/metadata/{sha256}": (
            "GET",
            "/rest/sdk-client/metadata/%s" % sha,
            None,
            None,
        ),
        "GET /rest/sdk-client/metadata/deadbeef": (
            "GET",
            "/rest/sdk-client/metadata/deadbeef",
            None,
            None,
        ),
        "GET /rest/sdk-client/{nonUuid}/metadata": (
            "GET",
            "/rest/sdk-client/not-a-uuid/metadata",
            None,
            None,
        ),
        "GET /rest/sdk-client/{nil}/metadata": (
            "GET",
            "/rest/sdk-client/%s/metadata" % nil,
            None,
            None,
        ),
        "GET /rest/sdk-client/{realApp}/nope": (
            "GET",
            "/rest/sdk-client/%s/nope" % real,
            None,
            None,
        ),
        "GET /rest/sdk-client/{realApp}/metadata/{sha256}": (
            "GET",
            "/rest/sdk-client/%s/metadata/%s" % (real, sha),
            None,
            None,
        ),
        "GET /rest/front-component-shared-dependencies/{realApp}": (
            "GET",
            "/rest/front-component-shared-dependencies/%s" % real,
            None,
            None,
        ),
        "GET /rest/front-component-shared-dependencies/{realApp}/{cacheKey}": (
            "GET",
            "/rest/front-component-shared-dependencies/%s/ck" % real,
            None,
            None,
        ),
        "GET /rest/front-component-shared-dependencies/{nil}/{sha256}": (
            "GET",
            "/rest/front-component-shared-dependencies/%s/%s" % (nil, sha),
            None,
            None,
        ),
        "GET /rest/front-components/{realApp}": (
            "GET",
            "/rest/front-components/%s" % real,
            None,
            None,
        ),
        "GET /rest/front-components/{realApp}/{sha256}": (
            "GET",
            "/rest/front-components/%s/%s" % (real, sha),
            None,
            None,
        ),
        "POST /application-registration-claim/github/callback": (
            "POST",
            "/application-registration-claim/github/callback",
            None,
            None,
        ),
        "POST /rest/ai-front-components/drafts/{nonUuid}/preview-error": (
            "POST",
            "/rest/ai-front-components/drafts/not-a-uuid/preview-error",
            {"message": "lane preview error probe"},
            None,
        ),
        "POST /rest/ai-front-components/drafts/{id}/preview-error (2001 chars)": (
            "POST",
            "/rest/ai-front-components/drafts/%s/preview-error" % nil,
            {"message": long_message},
            None,
        ),
        "POST /rest/ai-front-components/drafts/{id}/preview-error (number message)": (
            "POST",
            "/rest/ai-front-components/drafts/%s/preview-error" % nil,
            {"message": 12},
            None,
        ),
    }
    for name, (method, path, body, ctype) in legs.items():
        rows[name] = both(method, path, body, ctype)
        print(
            label,
            "|",
            name,
            "|authed",
            rows[name]["authed"]["status"],
            rows[name]["authed"].get("contentType"),
            "|cl",
            rows[name]["credentialLess"]["status"],
            flush=True,
        )
    return {"label": label, "base": base, "origin": origin, "rows": rows}


def main():
    side, base, origin, token_file, ids_file, out_file = sys.argv[1:7]
    token = None
    if token_file != "-":
        d = json.load(open(token_file))
        token = d.get("token") or d.get("accessToken")
    ids = json.load(open(ids_file))
    cap = capture(base, origin, token, side, ids)
    json.dump(cap, open(out_file, "w"), indent=1, sort_keys=True)
    print("wrote", out_file)


if __name__ == "__main__":
    main()
