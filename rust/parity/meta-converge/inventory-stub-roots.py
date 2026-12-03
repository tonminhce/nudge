#!/usr/bin/env python3
"""Static inventory of the /metadata stub responder for task #154.

Prints, from the sources in this worktree:
  * every STUB_ROOTS row (name, kind, return type),
  * the ARG_SPECS required/optional arguments for that root,
  * whether the root is reachable with an empty argument list,
  * which dispatch arm answers it (an earlier named arm, or the stub catch-all).

Usage: python3 rust/parity/meta-converge/inventory-stub-roots.py > /tmp/mc-inventory.txt
"""
import json
import re
import sys

API = "rust/crates/server/src/metadata/api"


def extract_block(src, marker, opener="["):
    a = src.index(marker)
    i = src.index(opener, src.index("= &", a) + 1)
    depth = 0
    k = i
    instr = False
    esc = False
    closer = {"[": "]", "(": ")"}[opener]
    while k < len(src):
        ch = src[k]
        if instr:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                instr = False
        else:
            if ch == '"':
                instr = True
            elif ch == opener:
                depth += 1
            elif ch == closer:
                depth -= 1
                if depth == 0:
                    return src[i + 1 : k]
        k += 1
    raise ValueError("unterminated block for " + marker)


def split_top(block):
    parts = []
    buf = ""
    depth = 0
    instr = False
    esc = False
    for ch in block:
        if instr:
            buf += ch
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                instr = False
            continue
        if ch == '"':
            instr = True
            buf += ch
            continue
        if ch in "([":
            depth += 1
        elif ch in ")]":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append(buf)
            buf = ""
        else:
            buf += ch
    if buf.strip():
        parts.append(buf)
    return parts


ARG_TUPLE = re.compile(r'\(\s*"([^"]+)",\s*"([^"]*)",\s*(true|false),\s*"([^"]*)"\s*,?\s*\)')


def arg_specs(src):
    body = extract_block(src, "const ARG_SPECS")
    specs = {}
    for entry in split_top(body):
        head = re.match(r'\s*\(\s*"([^"]+)",\s*&\[', entry)
        if not head:
            continue
        specs[head.group(1)] = [
            {"name": n, "type": t, "required": r == "true"}
            for n, t, r, _ in ARG_TUPLE.findall(entry)
        ]
    return specs


def stub_roots(src):
    block = src[src.index("pub const STUB_ROOTS") :]
    block = block[: block.index("\n];")]
    return [
        {"name": n, "kind": k, "returnType": t}
        for n, k, t in re.findall(
            r'name:\s*"([^"]+)",\s*\n\s*kind:\s*StubRootKind::(\w+),\s*\n\s*return_type:\s*"([^"]+)"',
            block,
        )
    ]


STUB_ARM = "name if super::service::stub_root(name).is_some()"


def pre_arm_names(handlers_src):
    cut = handlers_src.index(STUB_ARM)
    return set(re.findall(r'"([A-Za-z_][A-Za-z0-9_]*)"', handlers_src[:cut]))


def scalar_base(return_type):
    named = return_type.rstrip("!")
    return named


def generic_default(return_type):
    if return_type.startswith("["):
        return json.dumps([])
    if not return_type.endswith("!"):
        return "null"
    named = return_type.rstrip("!")
    if named == "Boolean":
        return "false"
    if named in ("Int", "Float"):
        return "0"
    if named in ("String", "ID", "UUID", "DateTime", "Timestamp", "TSVector"):
        return '""'
    return '{"__typename": %s}' % json.dumps(named)


def main():
    svc = open(API + "/service.rs").read()
    sel = open(API + "/selection.rs").read()
    hdl = open(API + "/handlers.rs").read()
    specs = arg_specs(sel)
    roots = stub_roots(svc)
    defaults = {}
    for entry in split_top(extract_block(sel, "const ARG_DEFAULTS")):
        head = re.match(r'\s*\(\s*"([^"]+)",\s*&\[', entry)
        if not head:
            continue
        pairs = re.findall(r'\(\s*"([^"]+)",\s*("(?:[^"\\]|\\.)*"|r#""(?:[^"]|"")*""|#?"[^"]*"#)\)',
                           entry[head.end() - 1 :])
        defaults[head.group(1)] = {
            name: text.strip("r#\"").strip('"') for name, text in pairs
        }
    armed = pre_arm_names(hdl)
    print("STUB_ROOTS rows: %d" % len(roots))
    print("ARG_SPECS sets parsed: %d" % len(specs))
    print("names named in a dispatch arm ahead of the stub catch-all: %d" % len(armed))
    out = []
    for root in roots:
        args = specs.get(root["name"])
        required = [a for a in (args or []) if a["required"]]
        answerable = not required
        answered_by = (
            "earlier arm" if root["name"] in armed else "stub catch-all"
        )
        out.append(
            {
                **root,
                "args": args,
                "argLess": answerable,
                "answeredBy": answered_by,
                "genericDefault": generic_default(root["returnType"])
                if answered_by == "stub catch-all"
                else None,
                "argDefaults": defaults.get(root["name"]),
            }
        )
        if args is None:
            print("WARN no ARG_SPECS set for %s" % root["name"])
    by_reach = [r for r in out if r["argLess"] and r["answeredBy"] == "stub catch-all"]
    print(
        "stub-answered rows: %d | reachable with no arguments: %d (Query %d / Mutation %d / Subscription %d)"
        % (
            len([r for r in out if r["answeredBy"] == "stub catch-all"]),
            len(by_reach),
            len([r for r in by_reach if r["kind"] == "Query"]),
            len([r for r in by_reach if r["kind"] == "Mutation"]),
            len([r for r in by_reach if r["kind"] == "Subscription"]),
        )
    )
    for kind in ("Query", "Mutation", "Subscription"):
        print("  %s default shapes: %s" % (kind, json.dumps(
            sorted({r["genericDefault"] for r in by_reach if r["kind"] == kind})[:12],
        )))
    print("roots carrying an ARG_DEFAULTS entry: %d" % len([r for r in out if r["argDefaults"]]))
    for r in out:
        if r["argDefaults"]:
            print(
                "  %-32s %-12s answered by %-14s defaults=%s"
                % (r["name"], r["kind"], r["answeredBy"], json.dumps(r["argDefaults"]))
            )
    json.dump(out, open("/tmp/mc-stub-inventory.json", "w"), indent=1)
    print("wrote /tmp/mc-stub-inventory.json")
    return 0


if __name__ == "__main__":
    sys.exit(main())
