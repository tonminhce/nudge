"""Collect the HTTP routes the upstream Twenty 2.61.0 server controllers register.

Usage: python3 rust/tools/reference-rest-surface.py [upstream-twenty-server-src] [output.json]

Resolution follows the decorators: @Controller(<path>) plus @Get/@Post/@Put/@Patch/@Delete/@All/@Head.
Template literals that reference the ApiPath enum are resolved from twenty-shared so that
prefixes such as `${ApiPath.RestApi}/...` become concrete paths. Any path that still needs a
runtime value is skipped rather than guessed.
"""

import glob
import json
import os
import re
import sys

DEFAULT_UPSTREAM = "/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages"
controller_re = re.compile(r"@Controller\(([^)]*)\)")
verb_re = re.compile(r"@(Get|Post|Put|Patch|Delete|All|Head)\(([^)]*)\)")
string_re = re.compile(r"`([^`]*)`|'([^']*)'|\"([^\"]*)\"")
enum_re = re.compile(r"^\s*(\w+)\s*=\s*'([^']*)'", re.M)
template_re = re.compile(r"\$\{([^}]+)\}")


def api_paths(shared_file):
    return dict(enum_re.findall(open(shared_file, errors="replace").read()))


def resolve(template, enums):
    def substitute(match):
        key = match.group(1).split(".")[-1]
        return enums.get(key, "\x00" + key)

    return template_re.sub(substitute, template)


bare_re = re.compile(r"\w+(\.\w+)*")


def literal(argument):
    match = string_re.search(argument or "")
    if match:
        return next(group for group in match.groups() if group is not None)
    stripped = (argument or "").strip()
    if bare_re.fullmatch(stripped):
        return "${%s}" % stripped
    if stripped:
        return "\x00dynamic"
    return ""


def collect(src_root):
    enums = api_paths(
        os.path.join(os.path.dirname(os.path.dirname(src_root)), "twenty-shared/src/types/ApiPath.ts")
    )
    routes = {}
    for path in sorted(glob.glob(os.path.join(src_root, "**/*.controller.ts"), recursive=True)):
        source = open(path, errors="replace").read()
        head = controller_re.search(source)
        if not head:
            continue
        controller = resolve(literal(head.group(1)), enums)
        relative = path.replace(os.path.dirname(src_root) + "/", "")
        for verb in verb_re.finditer(source):
            sub = resolve(literal(verb.group(2)), enums)
            joined = "/".join(
                part
                for part in (controller + ("/" + sub if sub else "")).strip("/").split("/")
                if part
            )
            if "\x00" in joined:
                continue
            line = source[: verb.start()].count("\n") + 1
            entry = routes.setdefault(
                "/" + joined, {"methods": set(), "file": relative, "line": line}
            )
            entry["methods"].add(verb.group(1).lower())
            entry["line"] = min(entry["line"], line)
    return {
        path: {"methods": sorted(entry["methods"]), "file": entry["file"], "line": entry["line"]}
        for path, entry in routes.items()
    }


if __name__ == "__main__":
    src = sys.argv[1] if len(sys.argv) > 1 else os.path.join(DEFAULT_UPSTREAM, "twenty-server/src")
    target = sys.argv[2] if len(sys.argv) > 2 else "/tmp/ref-rest-surface.json"
    routes = collect(src)
    with open(target, "w") as handle:
        json.dump(routes, handle, indent=1, sort_keys=True)
    print("reference routes:", len(routes))
    print("wrote", target)
