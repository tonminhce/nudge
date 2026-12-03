#!/usr/bin/env python3
"""Read-only argument-name probe for the two #154 stub roots whose reference
answer is an argument rule rather than a value.

Usage: python3 rust/parity/meta-converge/probe-reference-argument-names.py \
           /tmp/mc-ref-token.json out.json
"""

import json
import sys
import urllib.error
import urllib.request

PROBES = [
    "query{ findOneApplication(id:\"00000000-0000-4000-8000-000000000001\"){ __typename } }",
    "query{ findOneApplication(applicationId:\"00000000-0000-4000-8000-000000000001\"){ __typename } }",
    "query{ findOneApplication(universalIdentifier:\"00000000-0000-4000-8000-000000000001\"){ __typename } }",
    "query{ findOneApplication(applicationUniversalIdentifier:\"00000000-0000-4000-8000-000000000001\"){ __typename } }",
    "query{ findOneApplication{ __typename } }",
    "query{ findClaimableApplicationRegistration{ __typename } }",
    "query{ findClaimableApplicationRegistration(sourcePackage:\"@scope/pkg\"){ __typename } }",
    "query{ findClaimableApplicationRegistration(universalIdentifier:\"@scope/pkg\"){ __typename } }",
    "query{ findClaimableApplicationRegistration(sourcePackage:\"@scope/pkg\",universalIdentifier:\"@scope/pkg\"){ __typename } }",
]


def main():
    token_path, out_path = sys.argv[1:3]
    auth = json.load(open(token_path))
    host = auth["origin"].split("://", 1)[1]
    url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
    headers = {
        "content-type": "application/json",
        "host": host,
        "authorization": "Bearer " + auth["token"],
    }
    capture = []
    for query in PROBES:
        request = urllib.request.Request(
            url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                capture.append({"query": query, "http": response.status, "body": json.loads(response.read().decode())})
        except urllib.error.HTTPError as error:
            capture.append({"query": query, "http": error.code, "body": json.loads(error.read().decode())})
    json.dump(capture, open(out_path, "w"), indent=1)
    for row in capture:
        errors = row["body"].get("errors") or []
        code = errors[0]["extensions"]["code"] if errors else "OK"
        message = errors[0]["message"] if errors else json.dumps(row["body"].get("data"))[:80]
        print("%-4s %-26s %s" % (row["http"], code, message))
        print("     %s" % row["query"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
