#!/usr/bin/env python3
"""Authoritative metadata-plane arm census.

Served roots  = ROOT_KINDS (operation_kind.rs) union STUB_ROOTS (service.rs).
Armed roots   = names that appear in a match-arm pattern position inside either
                dispatcher body in handlers.rs (dispatch(ctx) or dispatch_public),
                spelled either as a "stringLiteral" or as a CONST_FIELD that maps
                to that literal. A pattern token is "armed" when the token is
                followed (ignoring whitespace) by `=>`, `|`, or an `if` guard that
                leads to `=>` -- i.e. it sits on the left-hand side of an arm, not
                in a handler body.

Unarmed served roots are the ones a reference operation reaches but the port
answers with the stub refusal / public fallthrough.

Usage: python3 census-arms.py [--watch name1 name2 ...]
"""
import re
import sys
import pathlib

API = pathlib.Path("rust/crates/server/src/metadata/api")
OPKIND = API / "operation_kind.rs"
SERVICE = API / "service.rs"
HANDLERS = API / "handlers.rs"

KIND_QUERY = "Query"
KIND_MUTATION = "Mutation"
KIND_SUBSCRIPTION = "Subscription"


def served_roots():
    names = {}
    opkind = OPKIND.read_text()
    block = opkind[opkind.index("pub const ROOT_KINDS"):]
    for m in re.finditer(
        r'\(\s*"([A-Za-z][A-Za-z0-9_]*)"\s*,\s*OperationKind::(Query|Mutation|Subscription)\s*\)',
        block,
    ):
        names[m.group(1)] = m.group(2)
    service = SERVICE.read_text()
    stub = service[service.index("pub const STUB_ROOTS"):]
    stub = stub[: stub.index("\n];") + 3]
    for m in re.finditer(
        r'name:\s*"([A-Za-z][A-Za-z0-9_]*)",\s*\n\s*kind:\s*StubRootKind::(Query|Mutation|Subscription)',
        stub,
    ):
        names.setdefault(m.group(1), m.group(2))
    return names


def const_to_name():
    mapping = {}
    for path in API.rglob("*.rs"):
        for m in re.finditer(
            r'const\s+([A-Z][A-Z0-9_]*)\s*:\s*&str\s*=\s*"([A-Za-z][A-Za-z0-9_]*)"',
            path.read_text(),
        ):
            mapping[m.group(1)] = m.group(2)
    return mapping


def dispatcher_bodies(text):
    out = []
    for sig in ("pub async fn dispatch(", "pub async fn dispatch_public("):
        i = text.find(sig)
        if i < 0:
            continue
        j = text.index("{", i)
        depth = 0
        k = j
        while k < len(text):
            if text[k] == "{":
                depth += 1
            elif text[k] == "}":
                depth -= 1
                if depth == 0:
                    break
            k += 1
        out.append(text[i:k])
    return out


def armed_roots():
    text = HANDLERS.read_text()
    bodies = dispatcher_bodies(text)
    cmap = const_to_name()
    armed = set()
    lit_re = re.compile(r'"([A-Za-z][A-Za-z0-9_]*)"')
    const_re = re.compile(r'\b([A-Z][A-Z0-9_]{2,})\b')
    for body in bodies:
        for m in lit_re.finditer(body):
            rest = body[m.end():]
            if re.match(r'\s*(=>|\|)', rest) or re.match(r'\s*if\b[^=]*=>', rest):
                armed.add(m.group(1))
        for m in const_re.finditer(body):
            const = m.group(1)
            name = cmap.get(const)
            if not name:
                continue
            rest = body[m.end():]
            if re.match(r'\s*(=>|\|)', rest) or re.match(r'\s*if\b[^=]*=>', rest):
                armed.add(name)
    return armed


def public_roots():
    text = HANDLERS.read_text()
    i = text.index("pub const PUBLIC_AUTH_ROOT_FIELDS")
    block = text[i: text.index("];", i)]
    cmap = const_to_name()
    names = set(re.findall(r'"([A-Za-z][A-Za-z0-9_]*)"', block))
    for m in re.finditer(r'\b([A-Z][A-Z0-9_]{2,})\b', block):
        if m.group(1) in cmap:
            names.add(cmap[m.group(1)])
    return names


def main():
    watch = []
    if "--watch" in sys.argv:
        watch = sys.argv[sys.argv.index("--watch") + 1:]
    served = served_roots()
    armed = armed_roots()
    pub = public_roots()
    unarmed = sorted(n for n in served if n not in armed)

    print(f"served roots (ROOT_KINDS + STUB_ROOTS): {len(served)}")
    print(f"armed roots (dispatch | dispatch_public): {len(armed)}")
    print(f"public-listed roots: {len(pub)}")
    print(f"UNARMED served roots: {len(unarmed)}")
    print()
    for n in unarmed:
        plane = "public" if n in pub else "auth"
        print(f"  {n}\t{served[n]}\t{plane}")

    if watch:
        print("\n-- watch list --")
        for n in watch:
            flags = []
            flags.append("served" if n in served else "NOT-served")
            flags.append("armed" if n in armed else "unarmed")
            flags.append("public" if n in pub else "auth-plane")
            kind = served.get(n, "?")
            print(f"  {n}\t{kind}\t" + "  ".join(flags))


if __name__ == "__main__":
    main()
