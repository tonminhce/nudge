"""Two-sided tally of the auth-root battery: this build's /metadata vs the reference's.

Reads port-auth-roots.txt and reference-auth-roots.txt (both produced by auth-roots-leg.sh) and prints
one MATCH/DIFF line per case, then the tallies. It compares the rendered answer line only, so no token
text can reach the output.
"""

import sys


def load(path):
    rows = {}
    for line in open(path):
        parts = line.split(None, 1)
        if len(parts) != 2:
            continue
        rows[parts[0]] = parts[1].rstrip("\n")
    return rows


port = load("port-auth-roots.txt")
ref = load("reference-auth-roots.txt")
matches = 0
for name in ref:
    same = port.get(name) == ref[name]
    matches += 1 if same else 0
    print(("MATCH " if same else "DIFF  ") + name)
    if not same:
        print("   port: %s" % port.get(name))
        print("   ref : %s" % ref[name])

extra = sorted(set(port) - set(ref))
for name in extra:
    print("PORT_ONLY %s: %s" % (name, port[name]))

print("CASES=%d MATCHES=%d MISMATCHES=%d PORT_ONLY=%d" % (len(ref), matches, len(ref) - matches, len(extra)))
sys.exit(0)
