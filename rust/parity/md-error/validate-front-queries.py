"""Two-sided /metadata validation leg for every query the port's own frontend emits.

usage: python3 rust/parity/md-error/validate-front-queries.py [port] [stamp]

The input is `frontend-metadata-queries.json`, produced by `frontend-metadata-queries.py`.
Only rows attributed to `Endpoint::Metadata` are sent. Each row is posted ANONYMOUSLY (no
Authorization header) to both sides:

* reference `http://127.0.0.1:3001` with `Host: ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001`;
* the lane build served on `port`.

Anonymous is deliberate. Both engines run GraphQL validation before any credential guard, so a
request with no token still reaches `selection::validate` / upstream's validator and then stops at
the auth guard: no resolver executes, and on the read-only reference nothing can be written. The two
exceptions are the roots upstream serves behind `PublicEndpointGuard` (`signIn`,
`getAuthTokensFromLoginToken`, `getPublicWorkspaceDataByDomain`), which do run; every value they
carry is a dead identifier, so they fail by construction the same way
`rust/parity/auth-transport/probe-roots.py` does.

Variable-typed operations get a type-derived dead value per declared variable (the table in
`dead_value`), because a client-shaped `$input` is what the frontend actually sends. A message is
classified as `selection` only when it comes from the field/argument layer this lane tightens;
everything else is bucketed so the reader can see which rows the capture cannot judge.
"""

import json
import pathlib
import re
import sys
import urllib.error
import urllib.request
from datetime import date

HERE = pathlib.Path(__file__).resolve().parent
REFERENCE_BASE = "http://127.0.0.1:3001"
REFERENCE_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
DEAD_UUID = "00000000-0000-4000-8000-000000000000"
VAR_DEF = re.compile(r"\$(?P<name>\w+)\s*:\s*(?P<type>[A-Za-z0-9_!\[\] ]+)")
SELECTION_PATTERNS = (
    "Cannot query field",
    "Unknown argument",
    "is required, but it was not provided",
    "must have a selection of subfields",
    "Unknown type name",
    "Unknown fragment name",
)


def dead_value(type_name):
    inner = type_name.replace("!", "").strip()
    if inner.startswith("["):
        return []
    if inner in ("String", "ID"):
        return "deadbeef"
    if inner == "UUID":
        return DEAD_UUID
    if inner in ("Int", "Float"):
        return 0
    if inner == "Boolean":
        return False
    return {}


def variables_for(query):
    return {m.group("name"): dead_value(m.group("type")) for m in VAR_DEF.finditer(query)}


def classify(message):
    for pattern in SELECTION_PATTERNS:
        if pattern in message:
            return "selection"
    if message.startswith("Missing authentication token"):
        return "auth"
    if "of required type" in message or message.startswith('Variable "$'):
        return "coercion"
    return "resolver"


def post(base, headers, payload):
    request = urllib.request.Request(
        base + "/metadata",
        data=json.dumps(payload).encode(),
        headers={**headers, "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        try:
            return error.code, json.loads(error.read())
        except Exception:
            return error.code, {}
    except Exception as error:
        return 0, {"transport": str(error)}


def messages(payload):
    return [e.get("message", "") for e in payload.get("errors", [])] if "errors" in payload else []


def main():
    port = sys.argv[1] if len(sys.argv) > 1 else "3112"
    stamp = sys.argv[2] if len(sys.argv) > 2 else "after"
    inventory = json.loads((HERE / "frontend-metadata-queries.json").read_text())
    rows = [r for r in inventory["rows"] if r["endpoint"] == "Metadata"]
    rows.sort(key=lambda r: (r["file"], r["const"]))
    sides = [
        ("reference", REFERENCE_BASE, {"Host": REFERENCE_HOST}),
        ("port", f"http://127.0.0.1:{port}", {}),
    ]
    capture = {}
    lines = [
        "# selection-layer acceptance for the frontend's own /metadata operations,",
        f"# captured {date.today()} against reference :3001 (Host {REFERENCE_HOST}) and port :{port}.",
        f"# repro: python3 rust/parity/md-error/validate-front-queries.py {port} {stamp}",
        "# rows: every frontend-metadata-queries.json entry attributed to Endpoint::Metadata.",
        "# anonymous on purpose: validation runs before the credential guard on both engines,",
        "# so a row that passes the selection layer answers the auth error instead of executing.",
        "",
    ]
    for label, base, headers in sides:
        capture[label] = {}
        lines.append(f"== {label} ({base}/metadata, no Authorization header)")
        for row in rows:
            variables = variables_for(row["query"])
            payload = {"query": row["query"]}
            if variables:
                payload["variables"] = variables
            status, body = post(base, headers, payload)
            msgs = messages(body)
            buckets = {}
            for msg in msgs:
                buckets.setdefault(classify(msg), []).append(msg)
            record = {
                "file": row["file"],
                "const": row["const"],
                "root": row["root"],
                "kind": row["kind"],
                "query": row["query"],
                "variables": variables,
                "http": status,
                "messages": msgs,
                "buckets": {k: v for k, v in buckets.items()},
                "dataKeys": sorted((body.get("data") or {}).keys()),
            }
            capture[label][f"{row['file']}::{row['const']}"] = record
            summary = " ".join(
                f"{name}={len(items)}" for name, items in sorted(buckets.items())
            ) or "no-errors"
            lines.append(f"  {row['const']} [{row['root']}/{row['kind']}] http={status} {summary}")
            for msg in msgs:
                lines.append(f"    {classify(msg)}: {msg}")
        lines.append("")

    lines.append("== verdict")
    for label, _, _ in sides:
        selection = [
            (key, msg)
            for key, rec in capture[label].items()
            for msg in rec["buckets"].get("selection", [])
        ]
        clean = len(rows) - len({key for key, _ in selection})
        lines.append(f"  {label}: {clean}/{len(rows)} rows carry no selection-layer error")
        for key, msg in selection:
            lines.append(f"    {key}: {msg}")
    disagree = []
    for row in rows:
        key = f"{row['file']}::{row['const']}"
        ref = [m for m in capture["reference"][key]["messages"] if classify(m) == "selection"]
        portm = [m for m in capture["port"][key]["messages"] if classify(m) == "selection"]
        if ref != portm:
            disagree.append((key, ref, portm))
    lines.append(f"  selection-message disagreements between the two sides: {len(disagree)}")
    for key, ref, portm in disagree:
        lines.append(f"    {key}\n      reference={ref}\n      port={portm}")
    lines.append("")
    lines.append("== rows the selection layer cannot be read from on the port")
    for row in rows:
        key = f"{row['file']}::{row['const']}"
        buckets = capture["port"][key]["buckets"]
        if "coercion" in buckets or "resolver" in buckets:
            names = sorted(set(buckets.get("coercion", []) + buckets.get("resolver", [])))
            lines.append(f"  {key}: {' | '.join(names)}")
    lines.append("")
    lines.append("== rows that stop at the credential guard (the selection layer accepted them)")
    for row in rows:
        key = f"{row['file']}::{row['const']}"
        buckets = capture["port"][key]["buckets"]
        if list(buckets) == ["auth"] and list(capture["reference"][key]["buckets"]) == ["auth"]:
            lines.append(f"  {key}: both sides -> Missing authentication token")

    text = "\n".join(lines) + "\n"
    (HERE / f"validate-front-queries-{stamp}.txt").write_text(text)
    (HERE / f"validate-front-queries-{stamp}.json").write_text(
        json.dumps(capture, indent=1, sort_keys=True)
    )
    print(text)


if __name__ == "__main__":
    main()
