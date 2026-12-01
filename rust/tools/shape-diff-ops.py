"""Replay reference GraphQL documents against the live reference and Nudge, then diff shapes."""

import json
import os
import sys
import urllib.error
import urllib.request

REF = json.load(open(os.environ.get("REF_TARGET_FILE", "/tmp/ref-token-creds.json")))
NUDGE = json.load(open(os.environ.get("NUDGE_TARGET_FILE", "/tmp/nudge-token-mine.json")))
DOCS = json.load(open(os.environ.get("OPS_DOCS_FILE", "/tmp/ops-docs.json")))


def endpoint_url(target, endpoint):
    origin = target["origin"].rstrip("/")
    host = origin.split("://", 1)[1]
    if host.startswith("localhost:") or ".localhost" in host:
        rest = host.split(".localhost", 1)[1]
        return "http://127.0.0.1" + rest + endpoint, host
    return origin + endpoint, None


def call(target, endpoint, name, query, variables):
    body = json.dumps(
        {"operationName": name, "query": query, "variables": variables}
    ).encode()
    url, host = endpoint_url(target, endpoint)
    headers = {
        "Content-Type": "application/json",
        "Authorization": "Bearer " + target["token"],
    }
    if host:
        headers["Host"] = host
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        raw = e.read()
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, {"_nonjson": raw[:400].decode("utf8", "replace")}
    except Exception as e:  # transport level
        return 0, {"_transport": str(e)[:300]}


def shape(value):
    if value is None:
        return {"kind": "null"}
    if isinstance(value, bool):
        return {"kind": "boolean"}
    if isinstance(value, int):
        return {"kind": "integer"}
    if isinstance(value, float):
        return {"kind": "float"}
    if isinstance(value, str):
        return {"kind": "string"}
    if isinstance(value, list):
        members = [shape(v) for v in value]
        merged = []
        for m in members:
            if m not in merged:
                merged.append(m)
        return {"kind": "list", "members": merged, "length": len(value)}
    return {
        "kind": "object",
        "keys": {
            k: ({"kind": "string", "value": value[k]} if k == "__typename" else shape(value[k]))
            for k in sorted(value)
        },
    }


def kind_of(s):
    return s["kind"] if isinstance(s, dict) else s


def mergeable(a, b):
    if a["kind"] == "null" or b["kind"] == "null":
        return True
    if a["kind"] != b["kind"]:
        return False
    if a["kind"] in ("integer", "float"):
        return True
    if a["kind"] == "object":
        return True
    if a["kind"] == "list":
        return True
    return True


def walk(ref, nudge, path, issues, notes):
    rk = ref.get("kind")
    nk = nudge.get("kind")
    if rk == "object" and nk == "object":
        for k in sorted(set(ref["keys"]) | set(nudge["keys"])):
            p = f"{path}.{k}"
            if k not in nudge["keys"]:
                issues.append({"path": p, "type": "missing_in_nudge", "ref_shape": ref["keys"][k]})
                continue
            if k not in ref["keys"]:
                issues.append({"path": p, "type": "extra_in_nudge", "nudge_shape": nudge["keys"][k]})
                continue
            rv = ref["keys"][k]
            nv = nudge["keys"][k]
            if k == "__typename":
                if rv != nv:
                    issues.append(
                        {
                            "path": p,
                            "type": "typename_mismatch",
                            "ref": rv.get("value", rv.get("kind")),
                            "nudge": nv.get("value", nv.get("kind")),
                        }
                    )
                continue
            if not mergeable(rv, nv):
                issues.append(
                    {
                        "path": p,
                        "type": "kind_mismatch",
                        "ref": rv.get("kind"),
                        "nudge": nv.get("kind"),
                    }
                )
                continue
            walk(rv, nv, p, issues, notes)
        return
    if rk == "list" and nk == "list":
        if ref["length"] == 0 or nudge["length"] == 0:
            notes.append(f"{path}: empty list on one side (ref={ref['length']}, nudge={nudge['length']})")
        ref_members = [m for m in ref["members"] if m["kind"] != "null"]
        nudge_members = [m for m in nudge["members"] if m["kind"] != "null"]
        if not ref_members or not nudge_members:
            return
        for i, r in enumerate(ref_members):
            matched = False
            for j, n in enumerate(nudge_members):
                sub_issues = []
                sub_notes = []
                walk(r, n, f"{path}[{i}]", sub_issues, sub_notes)
                if not sub_issues:
                    matched = True
                    notes.extend(sub_notes)
                    break
                if j == 0:
                    issues.extend(sub_issues)
                    notes.extend(sub_notes)
                    matched = True
            if not matched:
                issues.append({"path": f"{path}[{i}]", "type": "no_compatible_element_shape"})
        return
    if rk == "null" or nk == "null":
        if rk != nk and (rk in ("object", "list") or nk in ("object", "list")):
            issues.append(
                {
                    "path": path,
                    "type": "null_vs_structure",
                    "ref": rk,
                    "nudge": nk,
                }
            )
            return
        return
    if rk != nk and not (rk in ("integer", "float") and nk in ("integer", "float")):
        issues.append({"path": path, "type": "kind_mismatch", "ref": rk, "nudge": nk})


def errors_of(payload):
    out = []
    for e in payload.get("errors") or []:
        ext = e.get("extensions") or {}
        out.append(
            {
                "message": (e.get("message") or "")[:200],
                "path": "/".join(str(x) for x in (e.get("path") or [])),
                "code": ext.get("code"),
                "subCode": ext.get("subCode"),
            }
        )
    return out


def identity(item):
    if not isinstance(item, dict):
        return None
    for holder in (item, item.get("node")):
        if not isinstance(holder, dict):
            continue
        for key in ("id", "universalIdentifier", "workflowRunId", "handle"):
            value = holder.get(key)
            if isinstance(value, (str, int)):
                return f"{key}:{value}"
    return None


CONTENT_KEYS = ("name", "nameSingular", "namePlural", "key", "label", "handle", "type")


def content_value(item, candidate):
    if not isinstance(item, dict):
        return None
    if isinstance(item.get(candidate), str):
        return item[candidate]
    node = item.get("node")
    if isinstance(node, dict) and isinstance(node.get(candidate), str):
        return node[candidate]
    return None


def content_key(ref, nudge):
    for candidate in CONTENT_KEYS:
        ref_values = [content_value(item, candidate) for item in ref]
        nudge_values = [content_value(item, candidate) for item in nudge]
        if not all(isinstance(value, str) for value in ref_values + nudge_values):
            continue
        if len(set(ref_values)) == len(ref_values) and len(set(nudge_values)) == len(
            nudge_values
        ):
            return candidate
    return None


def keyed_list(ref, nudge, key, path, issues, notes):
    if key in CONTENT_KEYS:
        def key_of(item):
            return content_value(item, key)
    else:
        def key_of(item):
            return identity(item)
    ref_map = {key_of(item): item for item in ref}
    nudge_map = {key_of(item): item for item in nudge}
    for value in sorted(set(ref_map) | set(nudge_map)):
        child = f"{path}[{key}={value}]"
        if value not in nudge_map:
            issues.append({"path": child, "type": "missing_in_nudge", "ref": "object"})
            continue
        if value not in ref_map:
            issues.append({"path": child, "type": "extra_in_nudge", "nudge": "object"})
            continue
        walk_raw(ref_map[value], nudge_map[value], child, issues, notes)


def scalar_kind(value):
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "boolean"
    if isinstance(value, int):
        return "integer"
    if isinstance(value, float):
        return "float"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "list"
    return "object"


def walk_raw(ref, nudge, path, issues, notes):
    rk = scalar_kind(ref)
    nk = scalar_kind(nudge)
    if rk != nk:
        if rk == "null" or nk == "null":
            issues.append(
                {"path": path, "type": "null_vs_structure", "ref": rk, "nudge": nk}
            )
            return
        if {rk, nk} == {"integer", "float"}:
            issues.append({"path": path, "type": "kind_mismatch", "ref": rk, "nudge": nk})
            return
        issues.append({"path": path, "type": "kind_mismatch", "ref": rk, "nudge": nk})
        return
    if rk == "object":
        for key in sorted(set(ref) | set(nudge)):
            child = f"{path}.{key}"
            if key not in nudge:
                issues.append({"path": child, "type": "missing_in_nudge", "ref": scalar_kind(ref[key])})
                continue
            if key not in ref:
                issues.append({"path": child, "type": "extra_in_nudge", "nudge": scalar_kind(nudge[key])})
                continue
            if key == "__typename" and ref[key] != nudge[key]:
                issues.append(
                    {
                        "path": child,
                        "type": "typename_mismatch",
                        "ref": ref[key],
                        "nudge": nudge[key],
                    }
                )
                continue
            walk_raw(ref[key], nudge[key], child, issues, notes)
        return
    if rk == "list":
        if len(ref) != len(nudge):
            notes.append(f"{path}: list length ref={len(ref)} nudge={len(nudge)}")
        objects = all(isinstance(item, dict) for item in ref) and all(
            isinstance(item, dict) for item in nudge
        )
        if objects:
            candidate = content_key(ref, nudge)
            if candidate:
                keyed_list(ref, nudge, candidate, path, issues, notes)
                return
            ref_ids = [identity(item) for item in ref]
            nudge_ids = [identity(item) for item in nudge]
            if (
                all(i is not None for i in ref_ids)
                and all(i is not None for i in nudge_ids)
                and set(ref_ids) & set(nudge_ids)
            ):
                keyed_list(ref, nudge, "id", path, issues, notes)
                return
        if not objects:
            for index in range(min(len(ref), len(nudge))):
                walk_raw(ref[index], nudge[index], f"{path}[{index}]", issues, notes)
            return
        notes.append(f"{path}: no shared list key, comparing merged member shapes")
        walk(shape(ref), shape(nudge), path, issues, notes)


def compare(name, doc, ref_vars, nudge_vars):
    r_status, r_body = call(REF, doc["endpoint"], name, doc["query"], ref_vars)
    n_status, n_body = call(NUDGE, doc["endpoint"], name, doc["query"], nudge_vars)
    issues = []
    notes = []
    r_err = errors_of(r_body)
    n_err = errors_of(n_body)
    r_data = r_body.get("data")
    n_data = n_body.get("data")
    if r_status != n_status:
        issues.append({"path": "$", "type": "http_status_mismatch", "ref": r_status, "nudge": n_status})
    if bool(r_err) != bool(n_err):
        issues.append(
            {
                "path": "$",
                "type": "error_presence_mismatch",
                "ref": [e["code"] for e in r_err],
                "nudge": [e["code"] for e in n_err],
            }
        )
    else:
        ref_codes = sorted({e["code"] for e in r_err})
        nudge_codes = sorted({e["code"] for e in n_err})
        if ref_codes != nudge_codes:
            issues.append(
                {
                    "path": "$",
                    "type": "error_code_mismatch",
                    "ref": ref_codes,
                    "nudge": nudge_codes,
                }
            )
    if r_data is not None and n_data is not None:
        walk_raw(r_data, n_data, "$", issues, notes)
    return {
        "operation": name,
        "endpoint": doc["endpoint"],
        "variables": {"ref": ref_vars, "nudge": nudge_vars},
        "ref_http": r_status,
        "nudge_http": n_status,
        "ref_errors": r_err,
        "nudge_errors": n_err,
        "shape_issues": issues,
        "notes": notes,
        "ref_shape": shape(r_data) if r_data is not None else None,
        "nudge_shape": shape(n_data) if n_data is not None else None,
        "ref_raw": r_body,
        "nudge_raw": n_body,
    }


def main():
    only = json.loads(sys.argv[1]) if len(sys.argv) > 1 else sorted(DOCS)
    nudge_member = os.environ.get("NUDGE_MEMBER_ID", "")
    results = []
    for name in only:
        doc = DOCS[name]
        ref_vars = dict(doc["variables"])
        nudge_vars = dict(doc["variables"])
        if name == "CheckUserExists":
            ref_vars = {"email": "parity-probe-55ec671a@refhq.test", "captchaToken": None}
            nudge_vars = {"email": "probe@local.test", "captchaToken": None}
        elif name == "FindOneWorkspaceMember" and nudge_member:
            nudge_vars = {"objectRecordId": nudge_member}
        elif name == "TrackAnalytics":
            nudge_vars = {
                "type": ref_vars["type"],
                "name": ref_vars["name"],
                "event": ref_vars.get("event"),
                "properties": {"pathname": "/objects/company", "locale": "en-US"},
            }
        res = compare(name, doc, ref_vars, nudge_vars)
        results.append(res)
        print(
            f"{name}: ref {res['ref_http']} nudge {res['nudge_http']} "
            f"issues {len(res['shape_issues'])} err_ref {len(res['ref_errors'])} err_nudge {len(res['nudge_errors'])}"
        )
    out = os.environ.get("SHAPE_OUT", "/tmp/shape-diff-raw.json")
    json.dump(results, open(out, "w"), indent=1, sort_keys=True)


if __name__ == "__main__":
    main()
