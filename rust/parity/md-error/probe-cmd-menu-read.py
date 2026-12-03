"""Live confirmation that the command-menu read #233 sends is accepted by both engines.

usage: python3 rust/parity/md-error/probe-cmd-menu-read.py [port] [branch]

Reads the `COMMAND_MENU_ITEMS_QUERY` literal out of `rust/crates/front-app/src/records.rs` **as that
branch holds it** (default `feature/cmd-menu-callers`, the #233 lane), not from the working tree, because
this lane may not edit `front-app`. The document is the argless `commandMenuItems` list root plus a named
`CommandMenuItemFields` fragment; the second request inserts one invented field. Both are posted to the
lane server on `port` (default 3112) and to the read-only reference on `:3001`.

Requests are anonymous: both engines run validation before the credential guard, so a document that passes
the selection layer stops at the guard and no resolver can write to the reference. The pair is two-sided
when the lane and the reference agree on the message set, which is what `HANDOFF.md` H6 and
`FRONT-QUERY-ACCEPTANCE.md` claim.
"""

import json
import pathlib
import re
import subprocess
import sys
import urllib.request

REFERENCE_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
REPO = pathlib.Path(__file__).resolve().parents[2]
REL = "rust/crates/front-app/src/records.rs"
ASSIGN = re.compile(r"const COMMAND_MENU_ITEMS_QUERY: &str = (.*?);\n", re.S)
PIECE = re.compile(r'r#"(?P<raw>.*?)"#|"(?P<plain>[^"]*)"')
BOGUS_ANCHOR = "label icon shortLabel"


def document(branch):
    """The query text the branch's frontend actually sends, re-read rather than copied.

    A `concat!` value is not one string in the file, so the pieces are joined in source order the way the
    compiler does it; a single literal is taken whole.
    """
    shown = subprocess.run(
        ["git", "-C", str(REPO.parent), "show", f"{branch}:{REL}"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    statement = ASSIGN.search(shown)
    if statement is None:
        raise SystemExit(f"{REL} on {branch} has no COMMAND_MENU_ITEMS_QUERY literal")
    pieces = [
        match.group("raw") or match.group("plain") or ""
        for match in PIECE.finditer(statement.group(1))
    ]
    if not pieces:
        raise SystemExit(f"no literal piece found for COMMAND_MENU_ITEMS_QUERY on {branch}")
    return "".join(pieces)


def post(url, host, query):
    body = json.dumps({"query": query}).encode()
    headers = {"content-type": "application/json"}
    if host:
        headers["host"] = host
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    with urllib.request.urlopen(request) as response:
        return response.status, json.load(response)


def main():
    port = sys.argv[1] if len(sys.argv) > 1 else "3112"
    branch = sys.argv[2] if len(sys.argv) > 2 else "feature/cmd-menu-callers"
    doc = document(branch)
    if BOGUS_ANCHOR not in doc:
        raise SystemExit(f"{BOGUS_ANCHOR!r} is not in the {branch} field list, update the bogus insert")
    queries = {"plain": doc, "bogus": doc.replace(BOGUS_ANCHOR, "label bogusZzz icon shortLabel", 1)}
    for label, query in queries.items():
        for side, url, host in (
            ("lane", f"http://127.0.0.1:{port}/metadata", ""),
            ("reference", "http://127.0.0.1:3001/metadata", REFERENCE_HOST),
        ):
            status, payload = post(url, host, query)
            messages = [error.get("message") for error in payload.get("errors", [])]
            data_keys = list((payload.get("data") or {}).keys())
            print(
                f"{side} [{label}] http={status} errors={json.dumps(messages)} dataKeys={data_keys}"
            )
    print(f"branch read: {branch}, document length: {len(doc)}")


if __name__ == "__main__":
    main()
