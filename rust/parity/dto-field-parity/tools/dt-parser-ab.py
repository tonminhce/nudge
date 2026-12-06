#!/usr/bin/env python3
"""Compare the pre-patch and post-patch differ parse over identical selection.rs copies."""
import os
import subprocess
import sys

WT = os.path.abspath(os.path.join(os.path.dirname(__file__), *[os.pardir] * 4))
D = "/tmp/dt-parser-ab"
os.makedirs(D, exist_ok=True)

# The differ as it stood before the comment-blindness fix; HEAD carries the patched one.
PRE_PATCH = "a0ab0b9d"

NEW = os.path.join(WT, "rust/tools/api-surface-diff.py")
OLD = os.path.join(D, "api-surface-diff-old.py")
subprocess.run(
    ["git", "-C", WT, "show", "%s:rust/tools/api-surface-diff.py" % PRE_PATCH],
    stdout=open(OLD, "w"), check=True,
)

SEL = os.path.join(WT, "rust/crates/server/src/metadata/api/selection.rs")
copies = {}
for label, rev in (("origin-main", "origin/main"), ("lane-head", "HEAD")):
    path = os.path.join(D, "%s-selection.rs" % label)
    with open(path, "w") as fh:
        subprocess.run(["git", "-C", WT, "show", "%s:rust/crates/server/src/metadata/api/selection.rs" % rev],
                       stdout=fh, check=True)
    copies[label] = path
copies["worktree"] = SEL

# The comment the parser used to read as a tuple, re-added to a copy so the fix can be seen biting.
commented = os.path.join(D, "commented-selection.rs")
text = open(SEL).read()
needle = '    ("getRoles", "Role"),\n'
block = (
    '    // DT-4 probe text: the reference answers `Cannot query field "zzzBogusDt4" on type "Role".`\n'
)
open(commented, "w").write(text.replace(needle, block + needle, 1))
copies["commented-copy"] = commented

CHILD = (
    "import importlib.util,sys;"
    "s=importlib.util.spec_from_file_location('as',%r);"
    "m=importlib.util.module_from_spec(s);sys.modules['as']=m;s.loader.exec_module(m);"
    "md=m.parse_port_metadata();"
    "print('|'.join('%%s=%%d'%%(k,len(md[k])) for k in sorted(md) if hasattr(md[k],'__len__')));"
)

KEYS = ("ops=", "rootTypeLines=", "rootFieldNames=", "argSpecNames=", "typeRegistry=",
        "objectFieldTypes=", "enumValues=", "inputTypes=", "dispatch=")


def value(line, key):
    for part in line.split("|"):
        if part.startswith(key):
            return part[len(key):]
    return "?"


rows = {}
for tool_label, tool in (("OLD", OLD), ("NEW", NEW)):
    for case, path in copies.items():
        env = dict(os.environ)
        env["PORT_SELECTION_RS"] = path
        code = CHILD % tool
        out = subprocess.run([sys.executable, "-c", code], env=env, capture_output=True, text=True, timeout=900)
        line = out.stdout.strip()
        if not line:
            line = "ERR " + out.stderr.strip()[-160:]
        rows[(tool_label, case)] = line

for case in ("origin-main", "lane-head", "worktree", "commented-copy"):
    o = rows[("OLD", case)]
    n = rows[("NEW", case)]
    same = "IDENTICAL" if o == n else "DIFFERS"
    print("CASE=%s %s" % (case, same))
    for k in KEYS:
        print("   %-18s old=%-6s new=%-6s" % (k.rstrip("="), value(o, k), value(n, k)))
print("FULL_OLD_VS_NEW_PER_CASE_DONE=1")
