"""Learn the reference metadata plane's DTO field sets for the four duplicated upload roots.

The six `op-extra` rows are not port-only roots: the reference declares these four on `/metadata` only,
and the port declares them on both planes (see README.md section 1). The row can only be folded by
deleting the port's core registration, and that needs evidence that the metadata plane answers the same
shape. So step one is the reference's own contract, read from the introspection it serves on that plane:
the argument type names and the returned object's field names, which the paired-answer script then
selects literally on both sides.

Read-only: `__schema` introspection cannot write, and no mutation is sent here.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-aw-ref-token.json")))
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

TYPES = ("Workspace", "FileUploadTarget", "FileWithSignedUrl", "RecordPermissionsResult")
ROOTS = ("currentWorkspace", "createFileUpload", "completeFileUpload", "recordPermissions")


def ask(query, variables=None):
    raw = json.dumps({"query": query, "variables": variables or {}}).encode()
    request = urllib.request.Request(
        REF + "/metadata",
        data=raw,
        headers={
            "Content-Type": "application/json",
            "Origin": REF,
            "Host": REF_HOST,
            "Authorization": "Bearer " + REF_TOKEN["token"],
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=180) as resp:
            return json.loads(resp.read())
    except urllib.error.HTTPError as err:
        return {"httpError": err.code, "body": err.read(4000).decode("utf-8", "replace")}


def full_fields(name):
    return ask(
        "query($n:String!){ __type(name:$n){ name kind possibleTypes{ name }"
        " inputFields{ name type{ kind name ofType{ kind name ofType{ name } } } }"
        " fields{ name args{ name type{ kind name ofType{ kind name ofType{ name } } } }"
        ' type{ kind name ofType{ kind name ofType{ name } } } } } }',
        {"n": name},
    )


def type_name(node):
    if not node:
        return "?"
    if node.get("name"):
        return node["name"]
    return type_name(node.get("ofType"))


print("REF_TOKEN_ORIGIN=%s workspaceId=%s" % (REF_TOKEN["origin"], REF_TOKEN["workspaceId"]))
probe = ask("query{ __schema{ queryType{ name } mutationType{ name } types{ name } } }")
if "data" not in probe or not (probe.get("data") or {}).get("__schema"):
    print("SCHEMA_PROBE=%s" % json.dumps(probe)[:300])
    raise SystemExit(2)
schema = probe["data"]["__schema"]
names = [t["name"] for t in schema["types"] if not (t["name"] or "").startswith("__")]
print("SCHEMA queryType=%s mutationType=%s types=%d" % (
    (schema["queryType"] or {}).get("name"), (schema["mutationType"] or {}).get("name"), len(names)))
for wanted in TYPES + ("RecordPermissionsTargetInput", "FileFolder"):
    print("TYPE_PRESENT %s=%s" % (wanted, wanted in names))

roots = ask(
    "query{ __schema{ queryType{ fields{ name args{ name type{ kind name ofType{ kind name"
    " ofType{ name } } } defaultValue } } } mutationType{ fields{ name args{ name type{ kind name"
    " ofType{ kind name ofType{ name } } } defaultValue } } } } }"
)
data = roots.get("data") or {}
for plane in ("queryType", "mutationType"):
    for field in (data.get("__schema", {}).get(plane) or {}).get("fields") or []:
        if field["name"] in ROOTS:
            args = ", ".join(
                "%s:%s" % (a["name"], type_name(a.get("type"))) for a in field.get("args") or []
            )
            print("ROOT %s(%s) on %s" % (field["name"], args, plane))

for name in TYPES:
    got = full_fields(name)
    node = (got.get("data") or {}).get("__type")
    if not node:
        print("FIELDS %s unavailable %s" % (name, json.dumps(got)[:200]))
        continue
    print(
        "FIELDS %s kind=%s n=%d %s"
        % (
            name,
            node.get("kind"),
            len(node.get("fields") or []),
            " ".join(f["name"] for f in node.get("fields") or []),
        )
    )
    if node.get("possibleTypes"):
        print("MEMBERS %s %s" % (name, " ".join(t["name"] for t in node["possibleTypes"])))

folder = full_fields("FileFolder")
fnode = (folder.get("data") or {}).get("__type")
print(
    "ENUM FileFolder kind=%s values=%s"
    % ((fnode or {}).get("kind"), " ".join(f["name"] for f in (fnode or {}).get("enumValues") or []) if fnode else "-")
)
if fnode and fnode.get("kind") == "ENUM":
    enum = ask(
        "query($n:String!){ __type(name:$n){ enumValues(includeDeprecated:true){ name isDeprecated"
        " deprecationReason } } }",
        {"n": "FileFolder"},
    )
    values = ((enum.get("data") or {}).get("__type") or {}).get("enumValues") or []
    print("ENUM_VALUES FileFolder " + " ".join(v["name"] for v in values))
