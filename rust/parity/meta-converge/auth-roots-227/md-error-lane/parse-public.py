import re
import sys

paths = [
    "/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts",
    "/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts",
]
METHOD = re.compile(r"^\s*(?:async\s+)?([A-Za-z][A-Za-z0-9_]*)\s*\(")
DECORATOR_KINDS = (
    "PublicEndpointGuard",
    "AccessControlGuard",
    "CaptchaGuard",
    "FeatureFlagGuard",
    "AuthGuard",
    "TwoFactorMethodGuard",
    "ApiScopeGuard",
)

for path in paths:
    try:
        lines = open(path).read().splitlines()
    except OSError as error:
        print("MISSING %s (%s)" % (path, error))
        continue
    print("=== %s" % path)
    current = []
    public = []
    other = {}
    for index, line in enumerate(lines, start=1):
        if line.strip().startswith("@"):
            for kind in DECORATOR_KINDS:
                if kind in line:
                    current.append((kind, index))
            continue
        match = METHOD.match(line)
        if match and current:
            name = match.group(1)
            kinds = [kind for kind, _line in current]
            if "PublicEndpointGuard" in kinds:
                public.append((name, current[0][1], ",".join(kinds)))
            for kind in kinds:
                if kind != "PublicEndpointGuard":
                    other.setdefault(name, []).append(kind)
            current = []
        elif match:
            current = []
    print("PUBLIC_COUNT %d" % len(public))
    for name, line, kinds in public:
        print("  %-45s :%s  decorators=%s" % (name, line, kinds))
    print("NON_PUBLIC_METHODS_WITH_OTHER_GUARDS")
    for name in sorted(other):
        if name not in {p[0] for p in public}:
            print("  %-45s %s" % (name, ",".join(sorted(set(other[name])))))
print("PARSE_DONE")
