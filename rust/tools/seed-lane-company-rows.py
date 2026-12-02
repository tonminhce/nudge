#!/usr/bin/env python3
"""Seed company rows into the lane's private database through the port's core API.

Usage: python3 rust/tools/seed-lane-company-rows.py <origin> <token-file> [count]
"""

import json
import sys
import urllib.error
import urllib.request

ROWS = [
    {
        "name": "Acme Corp",
        "domainName": {"primaryLinkLabel": "acme.test", "primaryLinkUrl": "https://acme.test"},
                "address": {"addressStreet1": "1 Market Street", "addressCity": "San Francisco", "addressCountry": "USA"},
        "annualRevenue": {"amountMicros": 12000000000000, "currencyCode": "USD"},
        "linkedinLink": {"primaryLinkLabel": "Acme Corp", "primaryLinkUrl": "https://linkedin.test/acme"},
    },
    {
        "name": "Globex",
        "domainName": {"primaryLinkLabel": "globex.test", "primaryLinkUrl": "https://globex.test"},
                "address": {"addressStreet1": "22 Boulevard", "addressCity": "Paris", "addressCountry": "France"},
        "annualRevenue": {"amountMicros": 8300000000000, "currencyCode": "EUR"},
        "linkedinLink": {"primaryLinkLabel": "Globex", "primaryLinkUrl": "https://linkedin.test/globex"},
    },
    {
        "name": "Initech",
        "domainName": {"primaryLinkLabel": "initech.test", "primaryLinkUrl": "https://initech.test"},
                "address": {"addressStreet1": "9 Elm Street", "addressCity": "Austin", "addressCountry": "USA"},
        "annualRevenue": {"amountMicros": 4500000000000, "currencyCode": "USD"},
        "linkedinLink": {"primaryLinkLabel": "Initech", "primaryLinkUrl": "https://linkedin.test/initech"},
    },
]

MUTATION = (
    "mutation CreateOneCompany($data: CompanyCreateInput!) { "
    "createCompany(data: $data) { id name domainNamePrimaryLinkLabel "
    "addressAddressCity annualRevenueAmountMicros linkedinLinkPrimaryLinkLabel } }"
)


def post(url, payload, token):
    request = urllib.request.Request(
        url,
        data=json.dumps(payload).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {token}",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        return {"_http": error.code, "_body": error.read()[:400].decode("utf8", "replace")}


def main():
    origin = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3013").rstrip("/")
    token = json.load(open(sys.argv[2]))["token"]
    count = int(sys.argv[3]) if len(sys.argv) > 3 else len(ROWS)
    created = 0
    for row in ROWS[:count]:
        answer = post(
            f"{origin}/graphql",
            {"query": MUTATION, "operationName": "CreateOneCompany", "variables": {"data": row}},
            token,
        )
        if "errors" in answer:
            print("error", json.dumps(answer["errors"])[:300])
            continue
        created += 1
    print("created", created, "company rows")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
