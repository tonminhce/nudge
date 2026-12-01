"""Generate Rust validation tables for the metadata roots added after the first validation lane.

Read-only introspection of the live reference: BFS over OBJECT types reachable from the newly
validated root return types, over INPUT_OBJECT/ENUM types reachable from the root arguments, and
the argument type text itself. Emits JSON for review plus a Rust snippet holding the const entries.
"""

import json
import os
import re
import sys
import urllib.request

REF = json.load(open(os.environ.get("REF_TARGET_FILE", "/tmp/ref-token-creds.json")))

QUERY_ROOTS = {
    "getViews": "View",
    "getView": "View",
    "getViewFields": "ViewField",
    "getViewField": "ViewField",
    "getViewFilters": "ViewFilter",
    "getViewFilter": "ViewFilter",
    "getViewFilterGroups": "ViewFilterGroup",
    "getViewFilterGroup": "ViewFilterGroup",
    "getViewSorts": "ViewSort",
    "getViewSort": "ViewSort",
    "getViewGroups": "ViewGroup",
    "getViewGroup": "ViewGroup",
    "getViewFieldGroups": "ViewFieldGroup",
    "getViewFieldGroup": "ViewFieldGroup",
    "object": "Object",
    "field": "Field",
    "getPageLayout": "PageLayout",
    "getPageLayoutTab": "PageLayoutTab",
    "getPageLayoutTabs": "PageLayoutTab",
    "getPageLayoutWidgets": "PageLayoutWidget",
    "getPageLayoutWidget": "PageLayoutWidget",
}

MUTATION_ROOTS = [
    "createOneObject",
    "updateOneObject",
    "deleteOneObject",
    "createOneField",
    "updateOneField",
    "deleteOneField",
    "createOneIndex",
    "deleteOneIndex",
    "createWebhook",
    "updateWebhook",
    "deleteWebhook",
    "createView",
    "updateView",
    "createViewField",
    "createManyViewFields",
    "updateViewField",
    "deleteViewField",
    "createViewFilter",
    "updateViewFilter",
    "createViewSort",
    "updateViewSort",
    "addQueryToEventStream",
    "removeQueryFromEventStream",
    "signIn",
    "createValidationRule",
    "updateValidationRule",
    "deleteValidationRule",
]

TARGET_FIELDS = {
    "Query": set(QUERY_ROOTS) | {"objects"},
    "Mutation": set(MUTATION_ROOTS),
}

TYPE_EXPR = """
  kind
  name
  ofType {
    kind
    name
    ofType {
      kind
      name
      ofType { kind name ofType { kind name ofType { kind name } } }
    }
  }
"""


def call(query, variables=None):
    origin = REF["origin"]
    host = origin.split("://", 1)[1]
    local = ".localhost" in host or host.startswith("localhost:")
    url = (
        "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
        if local
        else origin + "/metadata"
    )
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    headers = {"Content-Type": "application/json", "Authorization": "Bearer " + REF["token"]}
    if local:
        headers["Host"] = host
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=90) as response:
        return json.loads(response.read().decode())


def unwrap(node):
    if node is None:
        return None, False
    if node.get("name"):
        return node["name"], False
    inner = unwrap(node.get("ofType"))
    if node["kind"] == "NON_NULL":
        return inner[0], True
    return inner[0], False


def type_text(node):
    if node is None:
        return ""
    if node.get("name"):
        return node["name"]
    if node["kind"] == "NON_NULL":
        return type_text(node.get("ofType")) + "!"
    if node["kind"] == "LIST":
        return "[" + type_text(node.get("ofType")) + "]"
    return ""


FIELDS_Q = """
query F($name: String!) {
  __type(name: $name) {
    name
    kind
    fields(includeDeprecated: true) {
      name
      type { %s }
      args { name type { %s } defaultValue }
    }
    inputFields { name type { %s } defaultValue }
    enumValues { name }
  }
}
""" % (TYPE_EXPR, TYPE_EXPR, TYPE_EXPR)


OBJECT_KINDS = ("OBJECT", "INTERFACE", "UNION")

objects = {}
inputs = {}
enums = {}
field_args = {}
root_texts = {}
visited = set()


def has_default(node):
    return node.get("defaultValue") not in (None, "")


def expand(name):
    if name in visited:
        return
    visited.add(name)
    node = (call(FIELDS_Q, {"name": name}).get("data") or {}).get("__type")
    if not node:
        return
    kind = node.get("kind")
    if kind in OBJECT_KINDS:
        entry = {}
        wanted = TARGET_FIELDS.get(name)
        fields = node.get("fields") or []
        if wanted is not None:
            fields = [f for f in fields if f["name"] in wanted]
        for field in fields:
            named, _ = unwrap(field["type"])
            entry[field["name"]] = (named, type_text(field["type"]))
            if name in ("Query", "Mutation"):
                root_texts["%s.%s" % (name, field["name"])] = type_text(field["type"])
            specs = []
            for arg in field.get("args") or []:
                arg_named, non_null = unwrap(arg["type"])
                specs.append(
                    {
                        "name": arg["name"],
                        "type": type_text(arg["type"]),
                        "named": arg_named,
                        "required": non_null and not has_default(arg),
                    }
                )
                if arg_named:
                    expand(arg_named)
            if specs:
                field_args[(name, field["name"])] = specs
        if wanted is None:
            objects[name] = entry
            for named, _ in entry.values():
                if named and named not in visited:
                    probe = (call(FIELDS_Q, {"name": named}).get("data") or {}).get("__type")
                    if probe and probe.get("kind") in OBJECT_KINDS:
                        expand(named)
    elif kind == "INPUT_OBJECT":
        entry = {}
        for field in node.get("inputFields") or []:
            named, non_null = unwrap(field["type"])
            entry[field["name"]] = (
                named,
                type_text(field["type"]),
                non_null and not has_default(field),
            )
        inputs[name] = entry
        for named, _, _ in entry.values():
            if not named or named in visited:
                continue
            probe = (call(FIELDS_Q, {"name": named}).get("data") or {}).get("__type")
            if not probe:
                continue
            if probe.get("kind") == "INPUT_OBJECT":
                expand(named)
            elif probe.get("kind") == "ENUM":
                expand(named)
    elif kind == "ENUM":
        enums[name] = [value["name"] for value in node.get("enumValues") or []]


def args_of(parent, names):
    expand(parent)
    result = {}
    for name in names:
        specs = field_args.get((parent, name))
        if specs is None:
            result[name] = None
            continue
        for spec in specs:
            named = spec["named"]
            if named in enums:
                spec["kind"] = "E:" + named
            elif named in inputs:
                spec["kind"] = "I:" + named
            else:
                spec["kind"] = ""
        result[name] = {"args": specs}
    return result


query_args = {}
for root in QUERY_ROOTS.values():
    expand(root)
mutation_args = args_of("Mutation", MUTATION_ROOTS)
query_args = args_of("Query", list(QUERY_ROOTS) + ["objects"])
for root, ret in QUERY_ROOTS.items():
    if root in query_args:
        query_args[root]["returns"] = ret

registry = {
    "objects": objects,
    "inputs": inputs,
    "enums": enums,
    "query_args": query_args,
    "mutation_args": mutation_args,
    "query_roots": QUERY_ROOTS,
    "root_type_texts": root_texts,
}
json.dump(registry, open("/tmp/blr/validation-registry.json", "w"), indent=2)

SOURCE = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "..",
    "crates",
    "server",
    "src",
    "metadata",
    "api",
    "selection.rs",
)
existing = open(SOURCE).read()
known_types = set(re.findall(r'\(\s*\n?\s*"([A-Z][A-Za-z0-9_]*)",', existing))
known_roots = set(re.findall(r'\("\w+", "[A-Z]\w*"\)', existing))


def input_kind(named):
    if named in enums:
        return "E:%s" % named
    if named in inputs:
        return "I:%s" % named
    return ""


def block(entries):
    return "".join(entries)


new_types = []
for name in sorted(objects):
    if name in known_types:
        continue
    rows = ['    (\n        "%s",\n        &[\n' % name]
    rows += ['            "%s",\n' % fname for fname in sorted(objects[name])]
    rows.append("        ],\n        &[\n")
    for fname, (named, _) in sorted(objects[name].items()):
        if named and named in objects:
            rows.append('            ("%s", "%s"),\n' % (fname, named))
    rows.append("        ],\n    ),\n")
    new_types.append(block(rows))

input_rows = []
for name in sorted(inputs):
    rows = ['    (\n        "%s",\n        &[\n' % name]
    for fname in inputs[name]:
        named, text, required = inputs[name][fname]
        rows.append(
            '            ("%s", "%s", %s, "%s"),\n'
            % (fname, text, str(required).lower(), input_kind(named))
        )
    rows.append("        ],\n    ),\n")
    input_rows.append(block(rows))

root_text_rows = [
    '    ("%s", "%s"),\n' % (root.split(".", 1)[1], text)
    for root, text in sorted(root_texts.items())
    if "." in root
]

new_roots = []
new_args = []
for parent, table in (("Query", query_args), ("Mutation", mutation_args)):
    for root, meta in sorted(table.items()):
        if meta is None:
            continue
        if meta.get("returns") and '("%s", "%s")' % (root, meta["returns"]) not in known_roots:
            new_roots.append('    ("%s", "%s"),\n' % (root, meta["returns"]))
        rows = ['    (\n        "%s",\n        &[\n' % root]
        for spec in meta["args"]:
            rows.append(
                '            ("%s", "%s", %s, "%s"),\n'
                % (
                    spec["name"],
                    spec["type"],
                    str(spec["required"]).lower(),
                    spec["kind"],
                )
            )
        rows.append("        ],\n    ),\n")
        new_args.append(block(rows))

new_enums = []
for name in sorted(enums):
    if '"%s", &[' % name in existing:
        continue
    new_enums.append(
        '    ("%s", &[\n' % name
        + "".join('            "%s",\n' % value for value in enums[name])
        + "        ]),\n"
    )

for path, header, entries in (
    ("/tmp/blr/new_type_registry.rs", "TYPE_REGISTRY entries", new_types),
    ("/tmp/blr/new_input_types.rs", "INPUT_TYPES const", input_rows),
    ("/tmp/blr/new_root_fields.rs", "ROOT_FIELDS entries", new_roots),
    ("/tmp/blr/new_arg_specs.rs", "ARG_SPECS entries", new_args),
    ("/tmp/blr/new_enum_values.rs", "ENUM_VALUES entries", new_enums),
    ("/tmp/blr/new_root_type_texts.rs", "ROOT_TYPE_TEXTS const", root_text_rows),
):
    open(path, "w").write("// %s\n%s" % (header, "".join(entries)))


def const_bounds(text, decl):
    start = text.index(decl)
    body = text.index("= &[", start) + 4
    depth = 1
    cursor = body
    while depth:
        if text[cursor] == "[":
            depth += 1
        elif text[cursor] == "]":
            depth -= 1
        cursor += 1
    return start, body, cursor - 1


def split_entries(inner):
    entries = []
    depth = 0
    current = ""
    for char in inner:
        if char in "([":
            depth += 1
        elif char in ")]":
            depth -= 1
        if depth == 0 and char == ",":
            entries.append(current.strip())
            current = ""
            continue
        current += char
    return [entry for entry in entries if entry.strip()]


def entry_name(entry):
    first = entry.split('"')[1] if '"' in entry else entry
    return first


def apply(source_text):
    arg_rows = {}
    for chunk in "".join(new_args).split("    (\n")[1:]:
        arg_rows[chunk.split('"')[1]] = "    (" + chunk.rstrip("\n")

    start, body, end = const_bounds(source_text, "const ARG_SPECS: &[ArgSet] = &[")
    kept = []
    seen = set()
    for entry in split_entries(source_text[body:end]):
        name = entry_name(entry)
        seen.add(name)
        kept.append((arg_rows.get(name) or entry.strip()).rstrip(",") + ",")
    extra = [row for name, row in sorted(arg_rows.items()) if name not in seen]
    source_text = (
        source_text[:body]
        + "\n"
        + "\n".join(kept + extra)
        + "\n"
        + source_text[end:]
    )

    start, body, end = const_bounds(source_text, "const INPUT_TYPES: &[InputEntry] = &[")
    source_text = (
        source_text[:body]
        + "\n"
        + "".join(input_rows).rstrip("\n")
        + "\n"
        + source_text[end:]
    )

    if "const ROOT_TYPE_TEXTS" not in source_text:
        _, _, end = const_bounds(source_text, "const ROOT_FIELDS: &[(&str, &str)] = &[")
        source_text = (
            source_text[:end]
            + "];\n\nconst ROOT_TYPE_TEXTS: &[(&str, &str)] = &[\n"
            + "".join(root_text_rows).rstrip("\n")
            + "\n"
            + source_text[end:]
        )
    else:
        _, body, end = const_bounds(source_text, "const ROOT_TYPE_TEXTS: &[(&str, &str)] = &[")
        source_text = (
            source_text[:body]
            + "\n"
            + "".join(root_text_rows).rstrip("\n")
            + "\n"
            + source_text[end:]
        )

    return source_text


if "--apply" in sys.argv:
    merged = apply(existing)
    for marker in (
        "const TYPE_REGISTRY",
        "const ROOT_FIELDS",
        "const ARG_SPECS",
        "const ENUM_VALUES",
        "const INPUT_TYPES",
        "const ROOT_TYPE_TEXTS",
        "pub fn validate(",
    ):
        if marker not in merged:
            raise SystemExit("refusing to write: %s missing" % marker)
    if len(merged.splitlines()) < 1000:
        raise SystemExit("refusing to write: output too short")
    temp = SOURCE + ".tmp"
    open(temp, "w").write(merged)
    os.replace(temp, SOURCE)
    print("applied to", SOURCE, len(merged.splitlines()), "lines")

print("objects", len(objects), "inputs", len(inputs), "enums", len(enums))
print("new type entries", len(new_types), "new roots", len(new_roots), "new arg sets", len(new_args))
print("mutation roots absent on reference:", [m for m, v in mutation_args.items() if v is None])
for name in sorted(enums):
    print("  enum", name, enums[name])
