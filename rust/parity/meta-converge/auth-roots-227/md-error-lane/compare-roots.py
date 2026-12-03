import json
import sys

REF = "rust/parity/auth-transport/public-roots-reference.json"


def shape(payload):
    if "errors" in payload:
        first = payload["errors"][0]
        ext = first.get("extensions", {})
        return (
            "ERR "
            + str(first.get("message"))
            + " code="
            + str(ext.get("code"))
            + " subCode="
            + str(ext.get("subCode"))
            + " friendly="
            + json.dumps(ext.get("userFriendlyMessage"), sort_keys=True)
        )
    return "DATA " + json.dumps(payload.get("data"), sort_keys=True)


def main():
    port_file = sys.argv[1] if len(sys.argv) > 1 else "rust/parity/auth-transport/public-roots-port-after.json"
    reference = json.load(open(REF))
    port = json.load(open(port_file))
    exact = guard_open = differed = 0
    for name in sorted(reference):
        ref = shape(reference[name]["payload"])
        got = shape(port[name]["payload"])
        if ref == got:
            exact += 1
            tag = "IDENTICAL"
        elif got.startswith("ERR Missing authentication token"):
            guard_open += 1
            tag = "STILL GATED"
        else:
            differed += 1
            tag = "DIVERGENT"
        print(f"{tag:12s} {name}")
        print(f"  reference: {ref}")
        print(f"  port     : {got}")
    print(f"totals identical={exact} still_gated={guard_open} divergent={differed}")


if __name__ == "__main__":
    main()
