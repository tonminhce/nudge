#!/usr/bin/env python3
"""Measure the morph-head surface on every plane, both sides, read-only on the reference.

Legs: core record selection errors, core __type declarations, metadata __type declarations,
plus a port-only create/update probe so the write plane is measured rather than assumed.
"""
import json
import os
import sys
import urllib.error
import urllib.request

REF_TOKEN = os.environ.get("REF_TOKEN_FILE", "/tmp/corefk-ref-token.json")
PORT_TOKEN = os.environ.get("PORT_TOKEN_FILE", "/tmp/corefk-port3100.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3100")
OUT = os.environ.get("OUT", "/tmp/corefk-headprobe.json")


def post(url, token, host, document):
    body = json.dumps(document).encode()
    req = urllib.request.Request(url, data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    if host:
        req.add_header("Host", host)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as exc:
        raw = exc.read().decode()
        try:
            return exc.code, json.loads(raw)
        except ValueError:
            return exc.code, {"raw": raw[:400]}
    except Exception as exc:  # noqa: BLE001
        return 0, {"exception": str(exc)[:300]}


def side(name, origin, host, token):
    out = {"origin": origin}
    core = origin.rstrip("/") + "/graphql"
    meta = origin.rstrip("/") + "/metadata"

    def err_doc(field):
        return {"query": "query { noteTargets { edges { node { id %s } } } }" % field}

    for label, field in (
        ("head", "target"),
        ("child", "targetCompany"),
        ("unknown_name", "zzzNotAField"),
    ):
        status, body = post(core, token, host, err_doc(field))
        errors = body.get("errors") or []
        first = errors[0] if errors else {}
        out["core_select_" + label] = {
            "http": status,
            "data": body.get("data"),
            "message": first.get("message"),
            "extensions": first.get("extensions"),
            "errorCount": len(errors),
        }

    for plane, url in (("core", core), ("metadata", meta)):
        for type_name in (
            "NoteTarget",
            "NoteTargetConnection",
            "NoteTargetCreateInput",
            "NoteTargetUpdateInput",
        ):
            status, body = post(
                url,
                token,
                host,
                {
                    "query": 'query($n:String!){ __type(name:$n){ name kind '
                    "fields(includeDeprecated:true){ name } "
                    "inputFields(includeDeprecated:true){ name defaultValue } } }",
                    "variables": {"n": type_name},
                },
            )
            node = (body.get("data") or {}).get("__type")
            if node is None:
                first = (body.get("errors") or [{}])[0]
                out["%s_%s" % (plane, type_name)] = {
                    "http": status,
                    "error": first.get("message"),
                }
                continue
            out["%s_%s" % (plane, type_name)] = {
                "http": status,
                "declared": True,
                "fields": [f["name"] for f in node.get("fields") or []],
                "inputs": [f["name"] for f in node.get("inputFields") or []],
            }
    return out


def port_write_probe(token, host):
    core = PORT_ORIGIN.rstrip("/") + "/graphql"
    result = {}
    status, body = post(
        core,
        token,
        host,
        {
            "query": "query { noteTargets { edges { node { id targetCompany } } } }",
        },
    )
    rows = (((body.get("data") or {}).get("noteTargets") or {}).get("edges") or [])
    company = None
    for row in rows:
        company = (row.get("node") or {}).get("targetCompany")
        if company:
            break
    for label, document in (
        (
            "create_with_head",
            {
                "query": "mutation($data:NoteTargetCreateInput!){ createNoteTarget(data:$data){ "
                "node { id targetCompany } } }",
                "variables": {"data": {"target": "not-a-uuid"}},
            },
        ),
        (
            "update_with_head",
            {
                "query": "mutation($data:NoteTargetUpdateInput!){ updateNoteTarget(data:$data){ "
                "node { id } } }",
                "variables": {"data": {"id": "00000000-0000-0000-0000-000000000000",
                                       "target": "not-a-uuid"}},
            },
        ),
    ):
        status, body = post(core, token, host, document)
        errors = body.get("errors") or []
        first = errors[0] if errors else {}
        result[label] = {
            "http": status,
            "message": first.get("message"),
            "extensions": first.get("extensions"),
            "created": (body.get("data") or {}).get("createNoteTarget"),
            "updated": (body.get("data") or {}).get("updateNoteTarget"),
        }
    created = ((result.get("create_with_head") or {}).get("created") or {}).get("node") or {}
    if created.get("id"):
        status, body = post(
            core,
            token,
            host,
            {
                "query": "mutation($id:UUID!){ destroyNoteTarget(id:$id){ node { id } } }",
                "variables": {"id": created["id"]},
            },
        )
        result["cleanup"] = {"http": status, "body": body.get("data") or body.get("errors")}
    result["sampleTargetCompany"] = company
    return result


def main():
    ref = json.load(open(REF_TOKEN))
    port = json.load(open(PORT_TOKEN))
    host = (ref.get("origin") or "").split("//", 1)[-1]
    sides = {
        "reference": side("reference", "http://127.0.0.1:3001", host, ref["token"]),
        "port": side("port", PORT_ORIGIN, None, port["token"]),
    }
    sides["port"]["writeProbe"] = port_write_probe(port["token"], None)
    with open(OUT, "w") as handle:
        json.dump(sides, handle, indent=1, sort_keys=True)
    print("wrote", OUT)


if __name__ == "__main__":
    sys.exit(main())
