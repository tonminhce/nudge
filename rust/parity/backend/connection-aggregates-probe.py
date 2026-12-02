#!/usr/bin/env python3
"""Two-sided capture of the plain-connection aggregate fields.

Runs identical GraphQL documents against the reference (127.0.0.1:3001) and
the port (127.0.0.1:3000) and writes the raw answers to stdout.
Reference DB is READ-ONLY: only queries below.
"""
import json
import sys
import urllib.request

DOCUMENTS = {
    "plain-aggregates": "query { people { totalCount countEmptyName countNotEmptyName } }",
    "with-edges": "query { people(first: 1) { totalCount countEmptyName countNotEmptyName percentageEmptyName countUniqueValuesName edges { node { id } } pageInfo { hasNextPage } } }",
    "filtered": "query { people(filter: {jobTitle: {is: \"NOT_NULL\"}}) { totalCount countNotEmptyName countEmptyName } }",
    "aggregate-unknown-field": "query { people { countEmptyNoSuchField } }",
    "plain-unknown-field": "query { people { bogus } }",
    "record-field-on-connection": "query { people { name } }",
    "group-by": "query { peopleGroupBy(groupBy: [{jobTitle: true}]) { groupByDimensionValues totalCount countNotEmptyName } }",
    "date-aggregates": "query { people { minCreatedAt maxCreatedAt countUniqueValuesCreatedAt } }",
    "composite-actor": "query { people { countEmptyCreatedBy countNotEmptyCreatedBy countUniqueValuesCreatedBy } }",
    "composite-emails": "query { people { countEmptyEmails countNotEmptyEmails percentageNotEmptyEmails } }",
    "numeric-family": "query { companies { totalCount minEmployees maxEmployees avgEmployees sumEmployees countEmptyEmployees countNotEmptyEmployees } }",
    "currency-family": "query { opportunities { totalCount minAmountAmountMicros maxAmountAmountMicros sumAmountAmountMicros avgAmountAmountMicros countEmptyAmount } }",
    "numeric-type-declaration": 'query { __type(name: "AgentTurnConnection") { fields { name } } }',
    "company-aggregates": "query { companies { totalCount countEmptyName countNotEmptyName countUniqueValuesName } }",
    "introspection-task-connection": 'query { __type(name: "TaskConnection") { fields { name } } }',
    "introspection-company-connection": 'query { __type(name: "CompanyConnection") { fields { name } } }',
    "introspection-workflow-version-connection": 'query { __type(name: "WorkflowVersionConnection") { fields { name } } }',
    "introspection-connection": 'query { __type(name: "PersonConnection") { fields { name } } }',
    "introspection-group-by-connection": 'query { __type(name: "PersonGroupByConnection") { fields { name } } }',
}


def read_token(path):
    with open(path) as handle:
        return json.load(handle)


def post(url, token, document):
    body = json.dumps({"query": document}).encode()
    request = urllib.request.Request(
        url,
        data=body,
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}"},
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        return {"httpStatus": error.code, "body": error.read().decode(errors="replace")}


def main():
    side = sys.argv[1] if len(sys.argv) > 1 else "both"
    captures = {}
    if side in ("ref", "both"):
        ref = read_token("/tmp/nudge-ref-creds.json")
        try:
            ref_token = read_token("/tmp/ref-token-creds.json")["token"]
        except (OSError, KeyError):
            ref_token = ref["accessToken"]
        for name, document in DOCUMENTS.items():
            captures[f"ref:{name}"] = post("http://127.0.0.1:3001/graphql", ref_token, document)
    if side in ("port", "both"):
        mine = read_token("/tmp/nudge-token-mine.json")
        for name, document in DOCUMENTS.items():
            captures[f"port:{name}"] = post("http://127.0.0.1:3000/graphql", mine["token"], document)
    print(json.dumps(captures, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
