"""Enumerate every query the port's own frontend sends to the /metadata plane.

usage: python3 rust/parity/front-queries-26-2026-12-04/frontend-metadata-queries.py [out.json]

Walks rust/crates/front-app/src and rust/crates/front-core/src. A constant is read whether it is one
string literal or a `concat!("…", "…")` of them (`auth_pages/steps.rs` builds its onboarding documents
that way), and each value is whitespace-normalized before its operation root is parsed. Attribution
rules, in order of precedence:

1. the query is referenced inside a function whose body selects `Endpoint::*` — that plane wins;
2. the query is passed to a helper function that itself contains `Endpoint::Metadata`
   (e.g. `records.rs:756 metadata_mutation`, which builds
   `RequestOptions::new(Endpoint::Metadata)` at `records.rs:761`);
3. otherwise the nearest `Endpoint::*` selector within `WINDOW` characters wins, and the
   distance is recorded so the reader can see how loose that is;
4. a query only referenced as a struct field (`document: NAME`) inherits the plane of the
   function that reads that field — for `ViewChildCall.document` that is
   `records.rs:1245 run_view_child_swap`, which calls `metadata_mutation` at `records.rs:1247`.

Anything left unresolved is printed as `unattributed` rather than guessed. Each row also carries the
`pieces` list — the literal bodies in source order — so a consumer can re-check the row against the file
without assuming the document is one contiguous string.
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
SEARCH_DIRS = [
    ROOT / "crates" / "front-app" / "src",
    ROOT / "crates" / "front-core" / "src",
]
KINDS = ("query", "mutation", "subscription")
CONST = re.compile(
    r'const\s+(?P<name>[A-Z0-9_]+)\s*:\s*&str\s*=\s*'
    r'(?P<value>r#"(?P<raw>.*?)"#|"(?P<plain>(?:[^"\\]|\\.)*)")\s*;',
    re.S,
)
CONCAT = re.compile(
    r"const\s+(?P<name>[A-Z0-9_]+)\s*:\s*&str\s*=\s*concat!\((?P<body>.*?)\)\s*;",
    re.S,
)
PIECE = re.compile(r'r#"(?P<raw>.*?)"#|"(?P<plain>(?:[^"\\]|\\.)*)"', re.S)
FN = re.compile(r"(?:pub |async )*\bfn\s+(?P<name>[A-Za-z_][A-Za-z0-9_]*)\s*\(")
SELECTOR = re.compile(r"Endpoint::(\w+)")
FIELD_USE = re.compile(r"document:\s*(?P<name>[A-Z0-9_]+)")
WINDOW = 900


def constants(text):
    """Every `const NAME: &str` whose value is one literal or a `concat!` of literals.

    Yields the joined value and the individual literal bodies. A `concat!` value cannot be found in the
    source as one string — the separators are part of the file — so the `pieces` list is what a reader
    checks against the source text.
    """
    for match in CONST.finditer(text):
        body = match.group("raw") or match.group("plain") or ""
        yield match, " ".join(body.split()), [body]
    for match in CONCAT.finditer(text):
        pieces = [p.group("raw") or p.group("plain") or "" for p in PIECE.finditer(match.group("body"))]
        yield match, " ".join("".join(pieces).split()), pieces


def operation(query):
    head = query.lstrip()
    kind = next((k for k in KINDS if head.startswith(k)), None)
    if kind is None:
        return None, None
    rest = head[len(kind):]
    brace = rest.find("{")
    if brace == -1:
        return kind, None
    root = re.match(r"\s*([A-Za-z_][A-Za-z0-9_]*)", rest[brace + 1:])
    return kind, (root.group(1) if root else None)


def functions(text):
    spans = []
    for match in FN.finditer(text):
        open_brace = text.find("{", match.start())
        if open_brace == -1:
            continue
        depth = 0
        for i in range(open_brace, len(text)):
            if text[i] == "{":
                depth += 1
            elif text[i] == "}":
                depth -= 1
                if depth == 0:
                    spans.append((match.group("name"), match.start(), i + 1))
                    break
    return spans


def enclosing(spans, at):
    hits = [s for s in spans if s[1] <= at < s[2]]
    return min(hits, key=lambda s: s[2] - s[1]) if hits else None


def main():
    out_path = sys.argv[1] if len(sys.argv) > 1 else None
    rows = []
    for directory in SEARCH_DIRS:
        if not directory.exists():
            continue
        for path in sorted(directory.rglob("*.rs")):
            text = path.read_text()
            if "Endpoint::" not in text:
                continue
            rel = str(path.relative_to(ROOT))
            spans = functions(text)
            selectors = [(m.start(), m.group(1)) for m in SELECTOR.finditer(text)]
            helpers = {name for name, start, end in spans
                       if "Endpoint::Metadata" in text[start:end]}
            helper_sites = []
            for name in helpers:
                for m in re.finditer(r"\b%s\(" % re.escape(name), text):
                    helper_sites.append((m.start(), "Metadata"))
            sites = sorted(selectors + helper_sites)
            for match, query, pieces in constants(text):
                if not query.startswith(KINDS):
                    continue
                kind, root = operation(query)
                best = None
                for ref in re.finditer(r"\b%s\b" % match.group("name"), text):
                    if ref.start() == match.start():
                        continue
                    span = enclosing(spans, ref.start())
                    if span:
                        inside = [(pos, e) for pos, e in selectors if span[1] <= pos < span[2]]
                        distinct = {e for _, e in inside}
                        if len(distinct) == 1:
                            pos = min((p for p, _ in inside), key=lambda q: abs(q - ref.start()))
                            best = (abs(pos - ref.start()), next(iter(distinct)), "function-body")
                            break
                    for pos, endpoint in sites:
                        distance = abs(pos - ref.start())
                        if distance > WINDOW:
                            continue
                        rule = "helper-call" if (pos, endpoint) in helper_sites else "nearest-site"
                        if best is None or distance < best[0]:
                            best = (distance, endpoint, rule)
                rule = best[2] if best else "unattributed"
                if best is None:
                    for m in FIELD_USE.finditer(text):
                        if m.group("name") == match.group("name"):
                            rule = "struct-field"
                            best = (None, "Metadata", rule)
                rows.append({
                    "file": rel,
                    "const": match.group("name"),
                    "pieces": pieces,
                    "endpoint": best[1] if best else "unattributed",
                    "rule": best[2] if best else None,
                    "distance": best[0] if best else None,
                    "kind": kind,
                    "root": root,
                    "query": query,
                })
    metadata = [r for r in rows if r["endpoint"] == "Metadata"]
    payload = {"rows": rows, "metadata": metadata}
    if out_path:
        pathlib.Path(out_path).write_text(json.dumps(payload, indent=1, sort_keys=True))
    by_rule = {}
    for r in rows:
        by_rule.setdefault((r["endpoint"], r["rule"]), []).append(r)
    print("query constants found:", len(rows))
    for (endpoint, rule), items in sorted(by_rule.items()):
        print(f"  {endpoint} via {rule}: {len(items)}")
    print("metadata-plane roots:")
    seen = set()
    for r in sorted(metadata, key=lambda x: (x["root"] or "", x["file"])):
        if r["root"] in seen:
            continue
        seen.add(r["root"])
        print(f"  {r['root']} ({r['kind']})")
    print("distinct metadata roots:", len(seen))
    unattr = [r for r in rows if r["endpoint"] == "unattributed"]
    if unattr:
        print("unattributed:")
        for r in unattr:
            print("  ", r["file"], r["const"], r["root"])


if __name__ == "__main__":
    main()
