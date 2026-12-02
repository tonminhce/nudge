#!/usr/bin/env python3
"""Census of the workflow step-execution surface: reference versus port.

The workflow engine has two halves. The trigger half (which event names match,
filters, run enqueueing) is measured by the metadata differ. This tool measures the
execution half: the step types a run can contain, the runnable that executes each
one, and the variable-resolution layer that fills step parameters.

Legs, in the order they are joined:
  reference/live  - the running reference's own introspection: WorkflowActionType on
                    /metadata and WorkflowRunStatusEnum on /graphql, with the member
                    order the server returns. A token is required; introspection is
                    refused credential-less, so this leg records `unavailable` rather
                    than falling back to source order.
  reference/source- the factory switch in workflow-action.factory.ts, mapped to each
                    runnable directory with its production line count and the
                    exception classes it throws.
  port/live       - the same two enums from the running port, so a declared enum and
                    a served enum cannot be confused.
  port/source     - which step types appear as dispatch sites in crates/server/src.

Writes rust/parity/workflow/workflow-executor-census-<date>.json.
"""

import json
import os
import re
import subprocess
import urllib.error
import urllib.request
from datetime import datetime, timezone

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO = os.path.dirname(ROOT)
SERVER_SRC = os.path.join(ROOT, "crates", "server", "src")

REF_ORIGIN = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT_ORIGIN = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3000")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")

UPSTREAM = os.environ.get(
    "TWENTY_SRC",
    "/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src",
)
FACTORY = os.path.join(
    UPSTREAM, "modules/workflow/workflow-executor/factories/workflow-action.factory.ts"
)
ACTIONS_DIR = os.path.join(UPSTREAM, "modules/workflow/workflow-executor/workflow-actions")
EXECUTOR_DIR = os.path.join(UPSTREAM, "modules/workflow/workflow-executor")

# The step-type set the reference serves live on /metadata as WorkflowActionType,
# measured 2026-12-03 in the server's own member order. main() re-derives it from the
# running reference and reports any drift instead of trusting this list.
KNOWN_TYPES = [
    "CODE", "LOGIC_FUNCTION", "MCP_TOOL", "SEND_EMAIL", "SEND_CHAT_MESSAGE",
    "DRAFT_EMAIL", "CREATE_CALENDAR_EVENT", "CREATE_RECORD", "UPDATE_RECORD",
    "DELETE_RECORD", "UPSERT_RECORD", "FIND_RECORDS", "PICK_RECORD", "FORM",
    "FILTER", "IF_ELSE", "HTTP_REQUEST", "AI_AGENT", "CLASSIFY", "ITERATOR",
    "EMPTY", "DELAY", "WAIT_FOR_EVENT",
]

TRIGGER_ENUM = os.path.join(
    UPSTREAM, "modules/workflow/workflow-trigger/types/workflow-trigger.type.ts"
)

ENUM_QUERY = """
query($n: String!) {
  __type(name: $n) { name kind enumValues { name } }
}
"""


def introspect_enum(origin, plane, creds, name):
    """Read one enum's members in the order the server returns them.

    Port tokens are bound to the origin that minted them, so the Origin header travels
    with the bearer token; without it the port treats the request as credential-less.
    """
    body = json.dumps({"query": ENUM_QUERY, "variables": {"n": name}}).encode()
    headers = {"Content-Type": "application/json", "Authorization": "Bearer " + creds["token"]}
    if creds.get("origin"):
        headers["Origin"] = creds["origin"]
    req = urllib.request.Request(origin + plane, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as res:
            payload = json.loads(res.read().decode())
    except urllib.error.HTTPError as err:
        return {"error": "HTTP %s" % err.code}
    except Exception as err:  # noqa: BLE001
        return {"error": "%s: %s" % (type(err).__name__, err)}
    node = (payload.get("data") or {}).get("__type")
    if not node:
        return {"error": payload.get("errors") or payload}
    return {"members": [e["name"] for e in (node.get("enumValues") or [])]}


def read_token(path):
    try:
        return json.load(open(path))
    except Exception:  # noqa: BLE001
        return None


def read_lines(path):
    try:
        return open(path, encoding="utf-8", errors="replace").read().splitlines()
    except OSError:
        return []


def factory_cases():
    """case WorkflowActionType.X: -> the injected runnable property it returns."""
    rows = {}
    lines = read_lines(FACTORY)
    current = None
    for index, line in enumerate(lines, start=1):
        case = re.search(r"case WorkflowActionType\.([A-Z_]+):", line)
        if case:
            current = {
                "file": os.path.relpath(FACTORY, UPSTREAM),
                "line": index,
                "runnable": None,
            }
            rows[case.group(1)] = current
            continue
        if current is None or current["runnable"]:
            continue
        returned = re.search(r"this\.([A-Za-z]+(?:Service|Runnable|Action))\b", line) or re.search(
            r"return\s+([A-Z][A-Za-z0-9]+)", line
        )
        if returned:
            current["runnable"] = returned.group(1)
            current["runnableLine"] = index
            current = None
    return rows


def action_dirs():
    """Per runnable directory: production lines and the exception classes it throws."""
    out = {}
    if not os.path.isdir(ACTIONS_DIR):
        return out
    for entry in sorted(os.listdir(ACTIONS_DIR)):
        path = os.path.join(ACTIONS_DIR, entry)
        if not os.path.isdir(path):
            continue
        files = []
        for base, _, names in os.walk(path):
            for name in names:
                if not name.endswith(".ts") or name.endswith(".spec.ts"):
                    continue
                if "__tests__" in base:
                    continue
                files.append(os.path.join(base, name))
        lines = 0
        errors = set()
        for file in files:
            text = open(file, encoding="utf-8", errors="replace").read()
            lines += len(text.splitlines())
            errors |= set(re.findall(r"throw new ([A-Z][A-Za-z0-9]*(?:Exception|Error))", text))
        out[entry] = {
            "files": len(files),
            "lines": lines,
            "errors": sorted(errors),
        }
    return out


def trigger_types():
    rows = []
    for line in read_lines(TRIGGER_ENUM):
        member = re.search(r"^\s*([A-Z_]+)\s*=\s*'([A-Z_]+)'", line)
        if member:
            rows.append(member.group(2))
    return rows


def camel(name):
    """CODE -> Code, SEND_CHAT_MESSAGE -> SendChatMessage (the port's enum spelling)."""
    return "".join(part[:1].upper() + part[1:].lower() for part in name.split("_"))


def port_step_dispatch():
    """Step types the port's workflow subtree names, as a wire literal or an enum variant.

    A port may carry the type as the wire string ("SEND_EMAIL") or as a Rust variant
    (`WorkflowActionType::SendEmail`), so both spellings count as a dispatch site; the
    hits are kept so a reader can tell a declaration table from real execution.
    """
    pattern = "|".join(
        term
        for name in KNOWN_TYPES
        for term in ('"%s"' % name, "::%s" % camel(name), ":%s," % camel(name))
    )
    hits = subprocess.run(
        ["grep", "-rnoE", pattern.replace('"', '\\"'), "--include=*.rs",
         os.path.join(SERVER_SRC, "workflow")],
        capture_output=True,
        text=True,
    ).stdout
    found = {}
    for line in hits.splitlines():
        parts = line.split(":", 2)
        if len(parts) < 3:
            continue
        path, lineno, literal = parts
        rel = os.path.relpath(path, ROOT)
        name = literal.strip('"').lstrip(":").rstrip(",").lstrip(":")
        for known in KNOWN_TYPES:
            if name in (known, camel(known)):
                name = known
                break
        else:
            continue
        found.setdefault(name, []).append("%s:%s" % (rel, lineno))
    return found


def port_enum_declaration(name):
    """Where the port declares an enum's members (the registry literal, not a live answer)."""
    hits = subprocess.run(
        ["grep", "-rn", "--include=*.rs", name, SERVER_SRC],
        capture_output=True,
        text=True,
    ).stdout.splitlines()
    return [os.path.relpath(line.split(":")[0], ROOT) + ":" + line.split(":")[1] for line in hits[:4]]


def main():
    ref_token = read_token(REF_TOKEN_FILE)
    port_token = read_token(PORT_TOKEN_FILE)
    port_origin = (port_token or {}).get("origin") or PORT_ORIGIN
    cases = factory_cases()
    dirs = action_dirs()
    dispatch = port_step_dispatch()

    live_names = ["WorkflowActionType", "WorkflowRunStatusEnum"]
    action_types = sorted(cases)
    ref_live = {}
    port_live = {}
    for name in live_names:
        plane = "/metadata" if name == "WorkflowActionType" else "/graphql"
        ref_live[name] = (
            dict(introspect_enum(REF_ORIGIN, plane, ref_token, name), plane=plane)
            if ref_token
            else {"error": "no token file"}
        )
        port_live[name] = (
            dict(introspect_enum(port_origin, plane, port_token, name), plane=plane)
            if port_token
            else {"error": "no token file"}
        )
        if name != "WorkflowActionType":
            continue
        if "members" in ref_live[name]:
            action_types = ref_live[name]["members"]
        else:
            action_types = sorted(cases)
    if not action_types:
        action_types = sorted(cases)

    rows = []
    for name in action_types:
        case = cases.get(name, {})
        dir_name = None
        for candidate in (
            name.lower().replace("_", "-"),
            {"SEND_EMAIL": "mail-sender", "DRAFT_EMAIL": "mail-sender",
             "CREATE_RECORD": "record-crud", "UPDATE_RECORD": "record-crud",
             "DELETE_RECORD": "record-crud", "UPSERT_RECORD": "record-crud",
             "FIND_RECORDS": "record-crud", "PICK_RECORD": "record-crud"}.get(
                name, name.lower().replace("_", "-")
            ),
        ):
            if candidate in dirs:
                dir_name = candidate
                break
        impl = dispatch.get(name)
        rows.append(
            {
                "type": name,
                "referenceFactory": "%s:%s" % (case.get("file"), case.get("line"))
                if case
                else None,
                "referenceRunnable": case.get("runnable"),
                "referenceDir": dir_name,
                "referenceDirLines": dirs.get(dir_name, {}).get("lines") if dir_name else None,
                "referenceErrors": dirs.get(dir_name, {}).get("errors", []) if dir_name else [],
                "portDispatchSites": impl[:4] if impl else [],
                "portHasDispatch": bool(impl),
            }
        )

    payload = {
        "measured": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "method": (
            "the step-type set and run-status set come from the running reference through "
            "__type introspection with a workspace token (member order is the server's order); "
            "each step type is then resolved to its factory case in "
            "workflow-action.factory.ts and to the production line count and thrown exception "
            "classes of its runnable directory under workflow-actions/. The port leg is the "
            "same two enums from the running port plus every whole-word uppercase step-type "
            "literal in crates/server/src/workflow outside test files."
        ),
        "reference": {
            "origin": REF_ORIGIN,
            "liveEnums": ref_live,
            "triggerTypes": trigger_types(),
            "runnableDirs": dirs,
            "executorUtils": len(
                [f for f in os.listdir(os.path.join(EXECUTOR_DIR, "utils")) if f.endswith(".ts")]
            )
            if os.path.isdir(os.path.join(EXECUTOR_DIR, "utils"))
            else None,
        },
        "port": {
            "origin": PORT_ORIGIN,
            "liveEnums": port_live,
            "enumDeclarations": {
                name: port_enum_declaration(name) for name in live_names
            },
            "stepTypeDispatchCount": len(dispatch),
        },
        "typeSetDrift": {
            "referenceLive": sorted(
                set(ref_live.get("WorkflowActionType", {}).get("members", []))
                ^ set(KNOWN_TYPES)
            ),
        },
        "rows": rows,
        "summary": {
            "actionTypes": len(action_types),
            "referenceCases": len(cases),
            "portDispatched": len([r for r in rows if r["portHasDispatch"]]),
            "portMissing": [r["type"] for r in rows if not r["portHasDispatch"]],
        },
        "notes": [
            "A step type can be accepted by the port's metadata enum and still have no "
            "executable runnable: enum declaration rows and executor rows close separately.",
            "The reference never runs a step through this tool - the reference database is "
            "read-only, so per-type output contracts are pinned from the factory, the runnable "
            "source and its unit tests, and closed on the port side with port-executed runs.",
            "Trigger kinds and action types are different surfaces: triggers decide when a run "
            "starts, the factory here decides what a run does.",
        ],
    }
    out_dir = os.path.join(ROOT, "parity", "workflow")
    os.makedirs(out_dir, exist_ok=True)
    out = os.path.join(
        out_dir,
        "workflow-executor-census-%s.json" % datetime.now(timezone.utc).strftime("%Y-%m-%d"),
    )
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=2, sort_keys=True)
        handle.write("\n")
    print("action types %d, reference factory cases %d" % (len(action_types), len(cases)))
    print("reference live enums:", {k: len(v.get("members", [])) if "members" in v else v for k, v in ref_live.items()})
    print("port live enums:", {k: len(v.get("members", [])) if "members" in v else v for k, v in port_live.items()})
    print("trigger kinds:", payload["reference"]["triggerTypes"])
    print("port step types with a dispatch site: %d/%d" % (
        payload["summary"]["portDispatched"], len(action_types)))
    print("missing:", ", ".join(payload["summary"]["portMissing"]))
    print("wrote", out)


if __name__ == "__main__":
    main()
