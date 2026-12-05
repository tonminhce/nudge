"""Pair the four duplicated roots on the metadata plane, reference against port.

The six `op-extra` rows say the port's CORE plane carries roots the reference's core plane does not
(README.md section 1). Four of them are not port inventions at all: the reference declares them on
`/metadata`, and the port declares them on both planes. The fold is therefore "delete the core
registration and move the caller", which needs proof that the port's metadata plane answers the same
shape the reference's does - not just the same missing-argument refusal.

Every leg here selects the reference's own field names, read from its `/metadata` introspection
(`legs-reference-upload-dtos.txt`): `Workspace` 61 fields, `FileUploadTarget` 4, `FileWithSignedUrl` 5,
`RecordPermissionsResult` 3.

Non-writing by construction: `currentWorkspace` and `recordPermissions` are queries; the two upload
mutations carry identifiers that cannot resolve, so they fail a lookup rather than persist, and
`createFileUpload` is sent to the reference with an enum value the reference's own `FileFolder` does not
declare. `objectRecordCounts` is stamped before and after on both sides.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = "http://127.0.0.1:3001"
PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3097")
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-ay-ref-token.json")))
PORT_TOKEN = json.load(open(os.environ.get("MC_PORT_TOKEN_FILE", "/tmp/mc-ay-port-token.json")))
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc
PORT_HOST = urllib.parse.urlsplit(PORT_TOKEN["origin"]).netloc

MISSING = str(uuid.uuid4())
MISSING2 = str(uuid.uuid4())

WS_FIELDS = (
    "id displayName subdomain customDomain databaseSchema activationStatus "
    "trashRetentionDays eventLogRetentionDays allowImpersonation isPublicInviteLinkEnabled "
    "isTwoFactorAuthenticationEnforced isPasswordAuthEnabled isGoogleAuthEnabled "
    "workspaceMembersCount isCustomDomainEnabled featureFlags { id }"
)

LEGS = (
    (
        "currentWorkspace-leaf-set",
        "query",
        "query{ currentWorkspace { %s } }" % WS_FIELDS,
    ),
    (
        "recordPermissions-no-args",
        "query",
        "query{ recordPermissions { objectMetadataId recordId permissions } }",
    ),
    (
        "recordPermissions-empty-list",
        "query",
        "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions } }",
    ),
    (
        "recordPermissions-target-guess",
        "query",
        "query{ recordPermissions(targets: [{objectNamePlural: \"companies\","
        " recordIds: [\"%s\"]}]) { objectMetadataId recordId permissions } }" % MISSING,
    ),
    (
        "completeFileUpload-unknown-id",
        "mutation",
        'mutation{ completeFileUpload(fileId: "%s") { id path size createdAt url } }' % MISSING,
    ),
    (
        "createFileUpload-unknown-enum",
        "mutation",
        'mutation{ createFileUpload(filename: "p.txt", size: 12,'
        ' fileFolder: NOT_A_FOLDER) { fileId uploadUrl contentType expiresAt } }',
    ),
    (
        "abortFileUpload-on-metadata",
        "mutation",
        'mutation{ abortFileUpload(fileId: "%s") }' % MISSING,
    ),
)


def headers(token, origin, host):
    return {
        "Content-Type": "application/json",
        "Origin": origin,
        "Host": host,
        "Authorization": "Bearer " + token["token"],
    }


def ask(url, query, hdrs):
    raw = json.dumps({"query": query}).encode()
    request = urllib.request.Request(url + "/metadata", data=raw, headers=hdrs, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=180) as resp:
            return resp.status, lower(resp.headers), resp.read(60_000)
    except urllib.error.HTTPError as err:
        return err.code, lower(err.headers), err.read(60_000)


def lower(hdrs):
    return {k.lower(): v for k, v in hdrs.items()}


def shape(doc):
    """Reduce an answer to what the row scores: data keys, error codes, first message."""
    try:
        parsed = json.loads(doc)
    except Exception:
        return "unparsable=%r" % doc[:60]
    data = parsed.get("data")
    errors = parsed.get("errors") or []
    codes = ",".join(
        str(((e.get("extensions") or {}).get("code")), )
        + "/"
        + str((e.get("extensions") or {}).get("subCode"))
        for e in errors
    )
    msgs = " || ".join(str(e.get("message"))[:120] for e in errors)
    if isinstance(data, dict):
        keys = []
        for key, value in data.items():
            if isinstance(value, dict):
                keys.append("%s{%s}" % (key, ",".join(sorted(value))))
            elif isinstance(value, list):
                inner = sorted(value[0]) if value and isinstance(value[0], dict) else ""
                keys.append("%s[%d]{%s}" % (key, len(value), inner))
            else:
                keys.append("%s=%s" % (key, type(value).__name__))
        data_shape = " ".join(keys)
    else:
        data_shape = "data=%r" % (data,)
    return "data:%s errors=%d codes=[%s] msgs=%s" % (data_shape, len(errors), codes, msgs)


def census(url, hdrs):
    _, _, doc = ask(
        url,
        "query{ objectRecordCounts{ objectNamePlural totalCount } }",
        hdrs,
    )
    try:
        rows = (json.loads(doc).get("data") or {}).get("objectRecordCounts")
    except Exception:
        return "unparsable"
    if not isinstance(rows, list):
        return "unavailable"
    files = sum(int(r["totalCount"]) for r in rows if "ile" in r["objectNamePlural"])
    return "objects=%d records=%d file_family=%d" % (
        len(rows),
        sum(int(r["totalCount"]) for r in rows),
        files,
    )


for label, url, hdrs in (
    ("ref", REF, headers(REF_TOKEN, REF, REF_HOST)),
    ("port", PORT, headers(PORT_TOKEN, PORT, PORT_HOST)),
):
    print("CENSUS_%s_BEFORE=%s" % (label.upper(), census(url, hdrs)))
    for name, kind, query in LEGS:
        status, hdr, doc = ask(url, query, hdrs)
        print(
            "side=%s leg=%s kind=%s http=%s ct=%s len=%s %s"
            % (
                label,
                name,
                kind,
                status,
                hdr.get("content-type", "-"),
                len(doc),
                shape(doc),
            )
        )
    print("CENSUS_%s_AFTER=%s" % (label.upper(), census(url, hdrs)))
