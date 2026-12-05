#!/usr/bin/env python3
"""Read-only reference capture for the two metadata-plane MCP divergences.

Two questions, both answered from the reference's own answers:

(1) TYPE PRESENCE. `mcp-ai/type-presence.json` says the reference declares
    `McpServerTool` and the port does not, but no `McpServerTool.ref.json` was
    captured - so the declared field set is unknown and cannot be invented.
(2) THE FLAG GATE ORDER. `mcpServers` answers FORBIDDEN with the feature off.
    Which OTHER mcp roots refuse, and does the refusal happen before argument
    validation? That decides where the port's guard sits in the dispatch chain.

Every payload that could write is invalid by construction (zero uuids, an empty
input object, a URL that is not a URL), so a pass-through past the gate still
cannot persist a row. Nothing is seeded and the reference's feature flags are
never flipped.

Usage: python3 capture-reference-mcp-frames.py <token-file> <out-dir>
  token-file: {"origin","token","workspaceId"} from rust/tools/mint-reference-token.py
"""
import json
import pathlib
import sys
import urllib.error
import urllib.request

DEPTH = """
  fields {
    name
    type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
  }
"""


def post(url, host, token, query):
    body = json.dumps({"query": query}).encode()
    headers = {"content-type": "application/json"}
    if host:
        headers["host"] = host
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=45) as response:
            return json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            return json.loads(raw)
        except json.JSONDecodeError:
            return {"httpError": error.code, "body": raw[:400]}


def frame(answer):
    """Keep the discriminating parts: error code/message/extensions and the data shape."""
    out = {}
    if "errors" in answer:
        out["errors"] = [
            {
                "message": e.get("message"),
                "extensions": {
                    k: v
                    for k, v in (e.get("extensions") or {}).items()
                    if k in ("code", "subCode", "userFriendlyMessage")
                },
            }
            for e in answer["errors"]
        ]
    if "data" in answer:
        out["data"] = answer["data"]
    if "httpError" in answer:
        out["httpError"] = answer["httpError"]
        out["body"] = answer.get("body")
    return out


def main():
    token_file = sys.argv[1]
    out_dir = pathlib.Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    cred = json.load(open(token_file))
    origin = cred["origin"]
    token = cred["token"]
    host = origin.split("://", 1)[1]
    url = "http://127.0.0.1:3001/metadata"

    def call(query):
        return frame(post(url, host, token, query))

    # --- (1) the declared type, at full field depth ---------------------------
    types = {}
    for name in ("McpServerTool", "McpServer"):
        types[name] = call("{ __type(name: \"%s\") {%s} }" % (name, DEPTH))
    (out_dir / "ref-mcp-types.json").write_text(json.dumps(types, indent=1) + "\n")

    # --- (2) the whole mcp family, feature flag OFF ---------------------------
    zero = "00000000-0000-0000-0000-000000000000"
    roots = {
        "mcpServers_query": ("query { mcpServers { id name } }", "the field the census diverged on"),
        "mcpServers_plain": ("query { mcpServers { tools { name } } }", "a nested selection through the gated list"),
        "mcpServers_nested_tool": (
            "query { mcpServers { tools { id name description inputSchema } } }",
            "if McpServerTool is reachable, these are its fields",
        ),
        "mcpServer_singular": ('query { mcpServer(id: "%s") { id name } }' % zero, "singular root, same flag"),
        "mcpServer_argless": ("query { mcpServer { id } }", "does the gate fire before the missing-arg error?"),
        "applicationContent_mcpServers": (
            "query { findOneApplication(id: \"%s\") { content { mcpServers { id } } } }" % zero,
            "the field nested under an application, not the root",
        ),
        "createMcpServer": (
            'mutation { createMcpServer(input: {name: "x", url: "not-a-url"}) { id } }',
            "a mutation of the same entity, payload invalid by construction",
        ),
        "updateMcpServer": (
            'mutation { updateMcpServer(id: "%s", updates: {label: "x"}) { id } }' % zero,
            "mutation, zero uuid cannot resolve",
        ),
        "deleteMcpServer": ('mutation { deleteMcpServer(id: "%s") { id } }' % zero, "mutation, zero uuid"),
        "syncMcpServerTools": (
            'mutation { syncMcpServerTools(id: "%s") { id toolsSyncError } }' % zero,
            "mutation, zero uuid",
        ),
    }
    frames = {}
    for key, (document, note) in roots.items():
        frames[key] = {"document": document, "why": note, "answer": call(document)}
    (out_dir / "ref-mcp-gate-frames.json").write_text(json.dumps(frames, indent=1) + "\n")

    # --- (3) is the refusal workspace-flag state or a schema-level absence? ----
    flags = call(
        "query { getAuthTokensFromLoginToken(loginToken: \"bogus\", origin: \"%s\") { ok } }" % origin
    )
    meta = {
        "origin_host_label": host,
        "workspaceId": cred.get("workspaceId"),
        "token_length": len(token),
        "control_bogus_mutation": flags,
    }
    (out_dir / "ref-capture-meta.json").write_text(json.dumps(meta, indent=1) + "\n")

    for name in ("ref-mcp-types.json", "ref-mcp-gate-frames.json"):
        print("wrote", out_dir / name)
    print("mcpServers:", json.dumps(frames["mcpServers_query"]["answer"])[:300])
    print("McpServerTool kind:", json.dumps(types["McpServerTool"])[:200])
    return 0


if __name__ == "__main__":
    sys.exit(main())
