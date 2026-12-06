#!/usr/bin/env python3
"""Bite leg: the exact in-block comment, parsed by the pre-patch and post-patch differ."""
import os
import subprocess
import sys

WT = os.path.abspath(os.path.join(os.path.dirname(__file__), *[os.pardir] * 4))
D = "/tmp/dt-parser-ab"
os.makedirs(D, exist_ok=True)
OLD = os.path.join(D, "api-surface-diff-old.py")
subprocess.run(["git", "-C", WT, "show", "a0ab0b9d:rust/tools/api-surface-diff.py"],
               stdout=open(OLD, "w"), check=True)
SEL = os.path.join(WT, "rust/crates/server/src/metadata/api/selection.rs")
COMMENT = (
    "    // DT-4's surviving pair: the reference refuses an invented subfield here\n"
    "    // (`Cannot query field \"zzzBogusDt4\" on type \"Role\".` / `\u2026 on type \"Webhook\".`) and the port only\n"
    "    // gates a subfield for a root that `is_validated_root` admits, which means a name in this table or a\n"
    "    // row in `ARG_SPECS`. Neither root has arguments, so this table is the only way in.\n"
)
path = os.path.join(D, "exact-comment-selection.rs")
text = open(SEL).read()
needle = '    ("getRoles", "Role"),\n'
assert needle in text
open(path, "w").write(text.replace(needle, COMMENT + needle, 1))

CHILD = (
    "import importlib.util,sys;"
    "s=importlib.util.spec_from_file_location('as',%r);"
    "m=importlib.util.module_from_spec(s);sys.modules['as']=m;s.loader.exec_module(m);"
    "md=m.parse_port_metadata();"
    "print('OPS=%%d RTT=%%d RF=%%d BOGUS_IN_OPS=%%s BOGUS_DECLARED_AT=%%s' %% (len(md['ops']),"
    "len(md['rootTypeLines']),len(md['rootFieldNames']),'zzzBogusDt4' in md['ops'],"
    "str(md['ops'].get('zzzBogusDt4',{}).get('declared',[None,None])[1])));"
)
for label, tool in (("OLD", os.path.join(D, "api-surface-diff-old.py")),
                    ("NEW", os.path.join(WT, "rust/tools/api-surface-diff.py"))):
    env = dict(os.environ)
    env["PORT_SELECTION_RS"] = path
    out = subprocess.run([sys.executable, "-c", CHILD % tool], env=env, capture_output=True, text=True, timeout=900)
    print("%s %s" % (label, out.stdout.strip() or out.stderr.strip()[-200:]))
