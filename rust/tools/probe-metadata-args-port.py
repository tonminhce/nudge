#!/usr/bin/env python3
"""Live argument-shape battery for the port's /metadata plane.

Usage: python3 rust/tools/probe-metadata-args-port.py <origin> <token-file> <out-json>

Reads the port contract document set, discovers real identifiers with read-only
SELECTs on the parity database, and records the verbatim answers so the same
battery can be run against a pre-change build and the branch build.
"""
import json
import os
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request

ENV_PATH = os.environ.get("NUDGE_SERVER_ENV", "/tmp/nudge-server.env")
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"


def env_value(key):
    for line in open(ENV_PATH):
        line = line.strip()
        if line.startswith(key + "="):
            return line.split("=", 1)[1].strip().strip('"')
    return None


def sql(query):
    url = urllib.parse.urlparse(env_value("PG_DATABASE_URL"))
    env = dict(os.environ, PGPASSWORD=url.password or "")
    out = subprocess.run(
        [
            f"{PG_BIN}/psql",
            "-h",
            url.hostname,
            "-p",
            str(url.port),
            "-U",
            url.username,
            "-d",
            url.path.lstrip("/"),
            "-Atc",
            query,
        ],
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    return out.stdout.strip().splitlines()


def edge_count(node):
    if isinstance(node, dict) and isinstance(node.get("edges"), list):
        return len(node["edges"])
    return None


def walk(value, acc, path=""):
    if isinstance(value, dict):
        count = edge_count(value)
        if count is not None:
            acc[path or "root"] = count
        for key, child in value.items():
            walk(child, acc, "%s.%s" % (path, key) if path else key)
    elif isinstance(value, list):
        acc[path or "root"] = len(value)


def main():
    origin, token_file, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
    token = json.load(open(token_file))["token"]
    workspace = sql("select id from core.workspace order by \"createdAt\" limit 1;")[0]
    object_id = sql(
        "select id from core.\"objectMetadata\" where \"workspaceId\"='%s' order by id limit 1;"
        % workspace
    )
    field_id = sql(
        "select id from core.\"fieldMetadata\" where \"workspaceId\"='%s' order by id limit 1;"
        % workspace
    )
    role_id = sql("select id from core.role where \"workspaceId\"='%s' order by id limit 1;" % workspace)
    webhook_id = sql(
        "select id from core.webhook where \"workspaceId\"='%s' order by id limit 1;" % workspace
    )
    menu_id = sql(
        "select id from core.\"commandMenuItem\" where \"workspaceId\"='%s' order by id limit 1;"
        % workspace
    )
    nav_id = sql(
        "select id from core.\"navigationMenuItem\" where \"workspaceId\"='%s' order by id limit 1;"
        % workspace
    )
    group_id = sql(
        "select id from core.\"viewFilterGroup\" where \"workspaceId\"='%s' order by id limit 1;"
        % workspace
    )
    view_id = sql("select id from core.view where \"workspaceId\"='%s' order by id limit 1;" % workspace)
    nil = "00000000-0000-0000-0000-000000000000"
    first_object = object_id[0] if object_id else nil
    ids = {
        "object": first_object,
        "field": field_id[0] if field_id else nil,
        "role": role_id[0] if role_id else nil,
        "webhook": webhook_id[0] if webhook_id else nil,
        "menu": menu_id[0] if menu_id else nil,
        "nav": nav_id[0] if nav_id else nil,
        "group": group_id[0] if group_id else nil,
        "view": view_id[0] if view_id else nil,
        "nil": nil,
    }

    shapes = [
        ("query{ getRole{ id } }", {}),
        ("query{ getRole(nope:1){ id } }", {}),
        ("query{ webhook{ url } }", {}),
        ("query{ webhook(nope:1){ url } }", {}),
        ("query{ commandMenuItem{ id } }", {}),
        ("query{ navigationMenuItem{ id } }", {}),
        ("query{ validationRules{ id } }", {}),
        ("query{ validationRulesReadingField{ id } }", {}),
        ("mutation{ deleteOneRole{ id } }", {}),
        ("mutation{ createOneRole{ id } }", {}),
        ("mutation{ updateOneRole{ id } }", {}),
        ("mutation{ updateWorkspaceMemberRole(workspaceMemberId:\"%s\"){ id } }" % ids["nil"], {}),
        ("mutation{ updateManyObjects{ id } }", {}),
        ("mutation{ upsertPermissionFlags{ id } }", {}),
        ("mutation{ createViewGroup{ id } }", {}),
        ("mutation{ deleteView{ id } }", {}),
        ("mutation{ destroyView{ id } }", {}),
        ("mutation{ deleteViewFilterGroup{ id } }", {}),
        ("mutation{ destroyViewFilterGroup{ id } }", {}),
        ("mutation{ updateViewFilterGroup{ id } }", {}),
        ("mutation{ deleteManyNavigationMenuItems{ id } }", {}),
        ("query{ agentRuns{ id } }", {}),
        ("query{ appKeyValue{ value } }", {}),
        ("query{ exportApplication{ result } }", {}),
        ("query{ objects(nonsense:1){ edges{ node{ id } } } }", {}),
        ("query{ fields(filter:null){ edges{ node{ id } } } }", {}),
        ("query{ objects(paging:5){ edges{ node{ id } } } }", {}),
        ("query{ objects(filter:{nope:1}){ edges{ node{ id } } } }", {}),
        ('mutation D($id: UUID!){ deleteView(id:$id) }', {"id": ids["nil"]}),
        ('mutation{ destroyView(id:"not-a-view") }', {}),
        ('mutation{ deleteOneRole(roleId:"%s"){ id } }' % nil, {}),
        ('query{ getRole(id:"%s"){ id label } }' % ids["role"], {}),
        ('query{ getRole(id:"%s"){ id label } }' % nil, {}),
        ('query{ webhook(id:"%s"){ url } }' % ids["webhook"], {}),
        ('query{ commandMenuItem(id:"%s"){ id } }' % ids["menu"], {}),
        ('query{ navigationMenuItem(id:"%s"){ id } }' % ids["nav"], {}),
        ('query{ validationRules(objectMetadataId:"%s"){ id } }' % first_object, {}),
        ('query{ fields(filter:{objectMetadataId:{eq:"%s"}}){ edges{ node{ id } } totalCount } }'
         % first_object, {}),
        ('query{ fields{ edges{ node{ id } } totalCount } }', {}),
        ('query{ objects(filter:{isActive:{is:true}}){ edges{ node{ id } } } }', {}),
        ('query{ objects(filter:{isActive:{is:false}}){ edges{ node{ id } } } }', {}),
        ('query{ objects{ edges{ node{ id } } } }', {}),
        ('query{ objects(paging:{first:1}){ edges{ node{ id } } } }', {}),
        ('query{ fields(paging:{first:1}){ edges{ node{ id } } } }', {}),
        ('query{ fields{ edges{ node{ id } } } }', {}),
    ]

    results = []
    for query, variables in shapes:
        body = json.dumps({"query": query, "variables": variables}).encode()
        request = urllib.request.Request(
            origin.rstrip("/") + "/metadata",
            data=body,
            headers={"content-type": "application/json", "authorization": "Bearer " + token},
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                status, payload = response.status, json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            raw = error.read().decode()
            try:
                payload = json.loads(raw)
            except ValueError:
                payload = {"raw": raw[:400]}
            status = error.code
        except Exception as error:  # noqa: BLE001 - the battery records transport failures too
            status, payload = None, {"transportError": str(error)}
        errors = payload.get("errors") or []
        counts = {}
        walk(payload.get("data") or {}, counts)
        results.append(
            {
                "name": query[:120],
                "request": {"query": query, "variables": variables},
                "http": status,
                "messages": [e.get("message") for e in errors],
                "codes": [(e.get("extensions") or {}).get("code") for e in errors],
                "subCodes": [(e.get("extensions") or {}).get("subCode") for e in errors],
                "edgeCounts": counts,
            }
        )
        print(
            "%-4s %-58s %s"
            % (
                status,
                query[:58],
                json.dumps([e.get("message") for e in errors], ensure_ascii=False)[:150]
                or json.dumps(counts)[:150],
            ),
            flush=True,
        )

    with open(out_path, "w") as handle:
        json.dump(
            {
                "origin": origin,
                "workspaceId": workspace,
                "ids": ids,
                "results": results,
            },
            handle,
            indent=1,
            sort_keys=True,
        )
        handle.write("\n")
    print("artifact: %s" % out_path)


if __name__ == "__main__":
    main()
