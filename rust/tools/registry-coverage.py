#!/usr/bin/env python3
"""Count TYPE_REGISTRY entries depth-safely and diff them against reference introspection.

usage: registry-coverage.py SELECTION_RS SCHEMA_JSON
"""

import json
import re
import sys


def block(text, marker):
    start = text.index(marker) + len(marker)
    depth = 0
    for index in range(start - 1, len(text)):
        if text[index] == "[":
            depth += 1
        elif text[index] == "]":
            depth -= 1
            if depth == 0:
                return text[start - 1:index + 1]
    raise SystemExit("unbalanced " + marker)


def top_level_tuples(body):
    items, depth, start, in_str, esc = [], 0, None, False, False
    for offset, ch in enumerate(body):
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
        elif ch in "([":
            depth += 1
            if ch == "(" and depth == 2:
                start = offset
        elif ch in ")]":
            if ch == ")" and depth == 2 and start is not None:
                items.append(body[start + 1:offset])
                start = None
            depth -= 1
    return items


def parse(source):
    body = block(source, "const TYPE_REGISTRY: &[RegistryEntry] = &")
    registry = {}
    for entry in top_level_tuples(body):
        name = re.match(r'\s*"([A-Za-z0-9_]+)"', entry)
        if not name:
            continue
        arrays = re.findall(r'&\[(.*?)\]', entry, re.S)
        fields = re.findall(r'"([A-Za-z0-9_]+)"', arrays[0]) if arrays else []
        children = (
            re.findall(r'"([A-Za-z0-9_]+)",\s*"([A-Za-z0-9_]+)"', arrays[1])
            if len(arrays) > 1
            else []
        )
        registry[name.group(1)] = (fields, children)
    return registry


def unwrap(node):
    while node and node.get("kind") in {"NON_NULL", "LIST"}:
        node = node.get("ofType")
    return node


def main():
    registry = parse(open(sys.argv[1]).read())
    types = json.load(open(sys.argv[2]))
    objects = {t["name"]: t for t in types if t["kind"] == "OBJECT"}
    targets = {}
    for name, spec in objects.items():
        row = {}
        for field in spec.get("fields") or []:
            node = unwrap(field["type"])
            if node and node.get("name"):
                row[field["name"]] = node["name"]
        targets[name] = row

    print("registry entries parsed:", len(registry))
    print("reference objects:", len(objects))
    print("registry names absent from the reference schema:",
          sorted(set(registry) - set(objects)))

    mismatches = []
    for name, (fields, _) in sorted(registry.items()):
        if name not in objects or not fields:
            continue
        upstream = set(targets[name])
        ported = set(fields)
        if upstream != ported:
            mismatches.append(
                "  {}: port_only={} reference_only={}".format(
                    name, sorted(ported - upstream)[:8], sorted(upstream - ported)[:8]
                )
            )
    print("field-list mismatches:", len(mismatches))
    for line in mismatches[:12]:
        print(line)

    seen, queue = set(registry), list(registry)
    while queue:
        current = queue.pop()
        for target in targets.get(current, {}).values():
            if target in objects and target not in seen:
                seen.add(target)
                queue.append(target)
    print("object types reachable from the registered surface:", len(seen))
    print("reachable but unregistered:", len(seen - set(registry)))
    print("reference objects never touched:", len(set(objects) - seen))
    empty = sorted(n for n, (f, c) in registry.items() if not f and not c)
    print("entries carrying nothing ({}): {}".format(len(empty), empty[:10]))


if __name__ == "__main__":
    main()
