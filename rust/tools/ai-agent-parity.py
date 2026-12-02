#!/usr/bin/env python3
"""Measure the port's AI agent/chat/tools /metadata surface against the live reference.

Reuses rust/tools/api-surface-diff.py for the two-sided machinery: authenticated
reference introspection (the authoritative upstream v2.61.0 contract for these
@MetadataResolver roots) plus the port's Rust registries and a live acceptance
probe of the running port on /metadata.

    python3 rust/tools/ai-agent-parity.py

Env: PORT_ORIGIN, PORT_TOKEN_FILE, REF_TOKEN_FILE, REF_CREDS_FILE, RUN_DATE,
OUT_DIR. Writes upstream-contract-<date>.json and port-surface-<date>.json.
Reference traffic is introspection only (no mutations, no writes).
"""

import importlib.util
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.dirname(os.path.dirname(HERE))
os.environ.setdefault("REPO_ROOT", REPO)

_spec = importlib.util.spec_from_file_location(
    "api_surface_diff", os.path.join(HERE, "api-surface-diff.py"))
asd = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(asd)

RUN_DATE = os.environ.get("RUN_DATE", time.strftime("%Y-%m-%d"))
OUT_DIR = os.environ.get("OUT_DIR", os.path.join(REPO, "rust/parity/ai"))
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")
UP = "packages/twenty-server/src/engine"

# Custom @MetadataResolver roots for the AI agents/chat/tools block (upstream
# file:line from the resolver sources), plus the two tool-provider queries.
# kind is the reference operation type; answerToolCall is a @CoreResolver (the
# core /graphql plane) and is tracked separately.
OPS = [
    # (op, kind, upstream file:line)
    ("chatThread", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:86"),
    ("getAiSystemPromptPreview", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:302"),
    ("openDirectMessage", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:100"),
    ("createChatThread", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:114"),
    ("sendChatMessage", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:128"),
    ("retryChatMessage", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:205"),
    ("stopAgentChatStream", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:244"),
    ("deleteQueuedChatMessage", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts:262"),

    ("agentChatChannelThreadIds", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:99"),
    ("agentChatChannelSummaries", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:132"),
    ("agentChatChannels", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:140"),
    ("agentChatChannelRoles", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:156"),
    ("createAgentChatChannel", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:164"),
    ("updateAgentChatChannel", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:180"),
    ("deleteAgentChatChannel", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:201"),
    ("moveAgentChatThreadToChannel", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:223"),
    ("markAgentChatThreadAsDoneInChannel", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:239"),
    ("snoozeAgentChatThreadInChannel", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:253"),
    ("reopenAgentChatThreadInChannel", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-channel.resolver.ts:268"),

    ("findManyAgents", "Query", f"{UP}/metadata-modules/ai/ai-agent/agent.resolver.ts:57"),
    ("findOneAgent", "Query", f"{UP}/metadata-modules/ai/ai-agent/agent.resolver.ts:84"),
    ("createOneAgent", "Mutation", f"{UP}/metadata-modules/ai/ai-agent/agent.resolver.ts:110"),
    ("updateOneAgent", "Mutation", f"{UP}/metadata-modules/ai/ai-agent/agent.resolver.ts:137"),
    ("deleteOneAgent", "Mutation", f"{UP}/metadata-modules/ai/ai-agent/agent.resolver.ts:173"),

    ("agentRuns", "Query", f"{UP}/metadata-modules/ai/ai-agent-runs/resolvers/agent-runs.resolver.ts:61"),
    ("agentRunSummaries", "Query", f"{UP}/metadata-modules/ai/ai-agent-runs/resolvers/agent-runs.resolver.ts:96"),
    ("agentRunInsights", "Query", f"{UP}/metadata-modules/ai/ai-agent-runs/resolvers/agent-runs.resolver.ts:125"),

    ("chatMessages", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-history.resolver.ts:62"),
    ("chatStreamCatchupChunks", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-history.resolver.ts:112"),

    ("agentChatOpenThreadsSummary", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-thread-participant.resolver.ts:52"),
    ("updateAgentChatThreadInboxState", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-thread-participant.resolver.ts:63"),
    ("assignAgentChatThread", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-thread-participant.resolver.ts:93"),

    ("attachRecordToInboxThread", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-inbox-thread.resolver.ts:47"),
    ("detachRecordFromInboxThread", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-inbox-thread.resolver.ts:58"),
    ("sendInboxMessage", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-inbox.resolver.ts:54"),
    ("archiveInboxThread", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-inbox.resolver.ts:73"),

    ("addAgentChatMessageReaction", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-message-reaction.resolver.ts:41"),
    ("removeAgentChatMessageReaction", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-message-reaction.resolver.ts:56"),

    ("aiChatUsage", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/ai-chat-usage.resolver.ts:42"),
    ("aiChatUserCreditsUsage", "Query", f"{UP}/metadata-modules/ai/ai-chat/resolvers/ai-chat-usage.resolver.ts:50"),

    ("startWorkspaceSetupChat", "Mutation", f"{UP}/metadata-modules/ai/ai-chat/resolvers/workspace-setup-chat.resolver.ts:51"),

    ("findWorkspaceAiStats", "Query", f"{UP}/metadata-modules/ai/ai-workspace-stats/resolvers/ai-workspace-stats.resolver.ts:36"),

    ("runAgent", "Mutation", f"{UP}/metadata-modules/ai/ai-agent-execution/resolvers/agent-run.resolver.ts:64"),
    ("generate", "Mutation", f"{UP}/metadata-modules/ai/ai-agent-execution/resolvers/agent-run.resolver.ts:86"),
    ("stopGenerate", "Mutation", f"{UP}/metadata-modules/ai/ai-agent-execution/resolvers/agent-run.resolver.ts:108"),

    ("getToolIndex", "Query", f"{UP}/core-modules/tool-provider/resolvers/tool-index.resolver.ts:70"),
    ("getToolInputSchema", "Query", f"{UP}/core-modules/tool-provider/resolvers/tool-index.resolver.ts:89"),

    ("onAgentChatEvent", "Subscription", f"{UP}/metadata-modules/ai/ai-chat/resolvers/agent-chat-subscription.resolver.ts:67"),
]

# @CoreResolver op: lives on the core /graphql plane, tracked separately.
CORE_OPS = [
    ("answerToolCall", "Mutation", f"{UP}/metadata-modules/ai/ai-tool-call-answer/resolvers/tool-call-answer.resolver.ts:60"),
]

# Error codes raised directly in the resolver bodies I read.
OP_ERRORS = {
    "deleteQueuedChatMessage": ["MESSAGE_NOT_FOUND"],
    "updateAgentChatThreadInboxState": ["INVALID_CHAT_THREAD_SNOOZE_TIME"],
}


def dto_fields(types, name, depth=0):
    t = types.get(name) or {}
    out = {}
    for fname, fmeta in (t.get("fields") or {}).items():
        out[fname] = fmeta.get("type")
    return out


def summarize_response(body):
    """A read probe's shape: does it return data, and if erroring, the code/message."""
    errors = body.get("errors") or []
    first = errors[0] if errors else {}
    ext = first.get("extensions") or {}
    return {
        "hasData": bool(body.get("data")),
        "code": ext.get("code"),
        "message": (first.get("message") or "")[:160],
    }


def live_read_probe(op, port_url, port_tok, ref_url, ref_tok, ref_host):
    """Call a no/optional-argument read query on both sides. Read-only: no writes,
    no arguments, so a `{ op { __typename } }` cannot persist anything. Captures
    whether the port truly resolves (returns data / a typed __typename) versus the
    reference's own answer."""
    q = "{ %s { __typename } }" % op
    p_status, p_body = asd.post(port_url, port_tok, None, q)
    r_status, r_body = asd.post(ref_url, ref_tok, ref_host, q)

    def typename(body):
        node = (body.get("data") or {}).get(op)
        if isinstance(node, list):
            node = node[0] if node else None
        if isinstance(node, dict):
            return node.get("__typename"), len(node)
        return (None, 0) if node is None else (type(node).__name__, 1)

    p_tn, p_len = typename(p_body)
    r_tn, r_len = typename(r_body)
    pe = summarize_response(p_body)
    re = summarize_response(r_body)
    return {"op": op, "port": {"typename": p_tn, **pe},
            "reference": {"typename": r_tn, **re},
            "resolvesOnPort": pe["hasData"] and not pe["code"],
            "resolvesOnReference": re["hasData"] and not re["code"]}



def main():
    ref = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")))
    port_tok = json.load(open(os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")))
    ref_origin, ref_host = asd.loopback(ref["origin"])
    ref_meta_url = ref_origin + "/metadata"
    ref_core_url = ref_origin + "/graphql"
    port_meta_url = PORT_ORIGIN + "/metadata"

    asd.log("fetching reference /metadata introspection ...")
    ref_meta = asd.fetch_live_surface("reference/metadata", ref_meta_url, ref["token"], ref_host)
    asd.log("  types=%d roots=%s" % (len(ref_meta["types"]), {k: len(v) for k, v in ref_meta["roots"].items()}))
    asd.log("fetching reference core /graphql introspection ...")
    ref_core = asd.fetch_live_surface("reference/core", ref_core_url, ref["token"], ref_host)

    asd.log("parsing port /metadata registries ...")
    port_meta = asd.parse_port_metadata()
    live_port = asd.probe_port_metadata_ops(port_meta, port_meta_url, port_tok["token"])
    asd.log("  port registry ops=%d, live-accepted=%d" % (len(port_meta["ops"]), len(live_port)))

    contract = {"measuredAt": RUN_DATE, "reference": {"metadata": ref_meta_url, "core": ref_core_url},
                "plane": "metadata @MetadataResolver roots", "operations": []}
    surface = {"measuredAt": RUN_DATE, "plane": "metadata", "reference": ref_meta_url,
               "port": port_meta_url, "rows": [], "counts": {}}

    ref_roots = {k: ref_meta["roots"].get(k, {}) for k in ("Query", "Mutation", "Subscription")}

    def ref_shape(op, kind):
        meta = ref_roots.get(kind, {}).get(op)
        if not meta:
            return None
        named = meta.get("returnNamedType")
        return {
            "returnType": meta.get("returnType"),
            "returnNamedType": named,
            "args": {a: {"type": s["type"], "required": s["required"], "default": s.get("default")}
                     for a, s in meta["args"].items()},
            "dtoFields": dto_fields(ref_meta["types"], named) if named else {},
        }

    declared = implemented = args_exact = dto_exact = op_matches = 0
    for op, kind, src in OPS:
        rshape = ref_shape(op, kind)
        ref_present = rshape is not None
        port_entry = live_port.get(op)
        port_declared = op in port_meta["ops"]
        port_resolved = port_entry is not None
        named = port_entry.get("returnNamedType") if port_entry else None
        port_fields = (port_meta["typeRegistry"].get(named, {}) or {}).get("fields", {}) if named else {}

        entry = {"op": op, "kind": kind, "upstream": src,
                 "referenceDeclared": ref_present,
                 "reference": rshape,
                 "errorCodes": OP_ERRORS.get(op, [])}

        row = {"op": op, "kind": kind, "referenceDeclared": ref_present,
               "portDeclared": port_declared, "portResolved": port_resolved,
               "returnNamedTypeRef": (rshape or {}).get("returnNamedType"),
               "returnNamedTypePort": named}

        if ref_present:
            op_matches += 1
            if port_resolved:
                implemented += 1
            if port_declared:
                declared += 1
            # args
            ref_args = (rshape or {}).get("args", {})
            port_args = (port_entry or {}).get("args", {}) if port_entry else (port_meta["ops"].get(op, {}).get("args", {}))
            missing_args = sorted(set(ref_args) - set(port_args))
            extra_args = sorted(set(port_args) - set(ref_args))
            type_diffs = {}
            for a in ref_args:
                if a in port_args and (ref_args[a]["type"] or "").rstrip("!") != (port_args[a]["type"] or "").rstrip("!"):
                    type_diffs[a] = {"ref": ref_args[a]["type"], "port": port_args[a]["type"]}
            if not missing_args and not extra_args and not type_diffs:
                args_exact += 1
            row["missingArgs"] = missing_args
            row["extraArgs"] = extra_args
            row["argTypeDiffs"] = type_diffs
            # dto shape
            ref_fields = (rshape or {}).get("dtoFields", {})
            if ref_fields and port_fields:
                miss = sorted(set(ref_fields) - set(port_fields))
                row["dtoMissingFields"] = miss
                if not miss:
                    dto_exact += 1
            elif not ref_fields:
                row["dtoMissingFields"] = []
                dto_exact += 1
            else:
                row["dtoMissingFields"] = sorted(ref_fields)
        if kind == "Query":
            row["liveRead"] = live_read_probe(op, port_meta_url, port_tok["token"],
                                              ref_meta_url, ref["token"], ref_host)
        contract["operations"].append(entry)
        surface["rows"].append(row)

    for op, kind, src in CORE_OPS:
        core_shape = ref_core["roots"].get(kind, {}).get(op)
        contract["operations"].append({"op": op, "kind": kind, "plane": "core", "upstream": src,
                                       "referenceDeclared": bool(core_shape),
                                       "reference": core_shape,
                                       "note": "@CoreResolver: the reference declares this on core /graphql, not /metadata"})
        surface["rows"].append({"op": op, "kind": kind, "plane": "core",
                                "referenceDeclared": bool(core_shape),
                                "portDeclared": False, "portResolved": False,
                                "note": "core plane; the port's core /graphql dispatch is owned by another lane"})

    read_no_arg = [r for r in surface["rows"]
                   if r.get("kind") == "Query" and not r.get("missingArgs")
                   and not r.get("extraArgs") and not r.get("argTypeDiffs")
                   and (r.get("liveRead") is not None)]
    surface["counts"] = {
        "opsConsidered": len(OPS),
        "referenceDeclared": op_matches,
        "portDeclared": declared,
        "portResolvedLive": implemented,
        "argsExact": args_exact,
        "dtoFieldsExact": dto_exact,
        "readOpsNoArg": len(read_no_arg),
        "readOpsResolveOnPort": len([r for r in surface["rows"] if (r.get("liveRead") or {}).get("resolvesOnPort")]),
        "readOpsResolveOnReference": len([r for r in surface["rows"] if (r.get("liveRead") or {}).get("resolvesOnReference")]),
    }
    contract["errorCodesEnum"] = [
        "AGENT_NOT_FOUND", "AGENT_ALREADY_EXISTS", "AGENT_IS_STANDARD", "AGENT_IS_INACTIVE",
        "AGENT_EXECUTION_FAILED", "INVALID_AGENT_INPUT", "THREAD_NOT_FOUND", "RECORD_NOT_FOUND",
        "WORKSPACE_NOT_FOUND", "CONTEXT_WINDOW_EXCEEDED", "INVALID_CHAT_THREAD_SNOOZE_TIME",
        "INVALID_CHAT_MESSAGE_REACTION_EMOJI", "CHAT_THREAD_ASSIGNEE_CANNOT_REPLY",
        "CHAT_THREAD_ASSIGNEE_CANNOT_UNSUBSCRIBE", "CHAT_THREAD_NOT_IN_CHANNEL",
        "CHAT_THREAD_CANNOT_LEAVE_CHANNEL", "CHAT_CHANNEL_NOT_FOUND", "CHAT_CHANNELS_UNAVAILABLE",
        "CHAT_UPGRADE_IN_PROGRESS", "CHAT_CHANNEL_NOT_EMPTY", "CHAT_CHANNEL_BUSY",
        "CHAT_CHANNEL_IS_STANDARD", "INVALID_CHAT_CHANNEL_NAME", "INVALID_CHAT_CHANNEL_ROLE",
        "INVALID_CHAT_CHANNEL_DESTINATION", "INVALID_CHAT_CHANNEL_THREAD_CURSOR", "MESSAGE_NOT_FOUND",
        "INVALID_TOOL_CALL_OUTPUT", "TOOL_CALL_NOT_FOUND", "TOOL_CALL_NOT_PENDING",
        "API_KEY_NOT_CONFIGURED", "ROLE_NOT_FOUND", "ROLE_CANNOT_BE_ASSIGNED_TO_AGENTS",
        "RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED", "RUN_AS_WORKSPACE_MEMBER_NOT_FOUND",
        "RUN_AGENT_NOT_ALLOWED", "AGENT_PRIVACY_CHANGE_NOT_ALLOWED", "NO_FAILED_TURN_TO_RETRY",
        "STREAM_INTERRUPTED", "EVALUATION_MODEL_NOT_FOUND", "EVALUATION_QUESTION_UNSUPPORTED",
        "INVALID_EVALUATION_REQUEST", "TOOL_CALL_RESOLUTION_FORBIDDEN", "THREAD_AWAITING_ANSWER",
        "CHAT_RECIPIENTS_CANNOT_REPLY", "MODEL_NOT_ALLOWED_BY_DATA_POLICY",
    ]

    os.makedirs(OUT_DIR, exist_ok=True)
    cpath = os.path.join(OUT_DIR, "upstream-contract-%s.json" % RUN_DATE)
    spath = os.path.join(OUT_DIR, "port-surface-%s.json" % RUN_DATE)
    with open(cpath, "w") as h:
        json.dump(contract, h, indent=1, sort_keys=True); h.write("\n")
    with open(spath, "w") as h:
        json.dump(surface, h, indent=1, sort_keys=True); h.write("\n")
    asd.log("contract: %s (%d ops)" % (cpath, len(contract["operations"])))
    asd.log("surface: %s" % spath)
    asd.log("COUNTS %s" % json.dumps(surface["counts"]))
    unres = [r["op"] for r in surface["rows"] if r["referenceDeclared"] and not r.get("portResolved")]
    asd.log("reference-declared but port does NOT resolve (%d): %s" % (len(unres), ", ".join(unres)))
    asd.log("live no-arg read probes (port vs reference __typename resolution):")
    for r in read_no_arg:
        lr = r["liveRead"]
        asd.log("  %-26s port=%-16s ref=%-16s" % (
            r["op"],
            lr["port"]["typename"] or ("err:" + (lr["port"]["code"] or lr["port"]["message"][:24])),
            lr["reference"]["typename"] or ("err:" + (lr["reference"]["code"] or lr["reference"]["message"][:24]))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
