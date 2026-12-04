import json
import sys


def walk(o, name):
    if isinstance(o, dict):
        if o.get("name") == name:
            for k, v in o.items():
                print(" ", k, "=", json.dumps(v)[:500])
        for v in o.values():
            walk(v, name)
    elif isinstance(o, list):
        for v in o:
            walk(v, name)


for path in sys.argv[1:]:
    print("==", path)
    try:
        walk(json.load(open(path)), "nav-collapse")
    except Exception as exc:
        print("  unreadable:", exc)
