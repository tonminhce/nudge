import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
OPERATION = re.compile(r'"operationName":"([^"]+)"')
QUERY = re.compile(r'"query":"((?:[^"\\]|\\.)*)"')
VARIABLES = re.compile(r'"variables":\s*')
NOISE = {
    "TrackAnalytics",
    "GetCurrentUser",
    "AddQueryToEventStream",
    "FindMinimalMetadata",
    "MyConnectedAccounts",
    "FindManyApplications",
    "GetPublicWorkspaceDataByDomain",
}


def object_at(text, start):
    depth = 0
    for index in range(start, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return text[start : index + 1]
    return None


def unescape(text):
    for cut in range(len(text), 0, -1):
        try:
            return json.loads('"%s"' % text[:cut])
        except json.JSONDecodeError:
            continue
    return None


def parse_body(body):
    try:
        parsed = json.loads(body)
        if isinstance(parsed, dict) and parsed.get("query"):
            return parsed.get("operationName"), parsed["query"], parsed.get("variables")
    except json.JSONDecodeError:
        pass
    name = OPERATION.search(body)
    query = QUERY.search(body)
    if not name or not query:
        return None, None, None
    variables = VARIABLES.search(body)
    blob = object_at(body, body.index("{", variables.end())) if variables else None
    decoded = unescape(blob) if blob else None
    return name.group(1), unescape(query.group(1)), json.loads(decoded) if decoded else None


def documents():
    found = {}
    for capture in sorted(HERE.glob("*/*-requests.json")):
        for entry in json.loads(capture.read_text()):
            operation, text, variables = parse_body(entry.get("postData") or "")
            if not operation or not text or operation in NOISE:
                continue
            stem = capture.name[: -len("-requests.json")]
            record = {
                "plane": entry["url"].rstrip("/").rsplit("/", 1)[-1],
                "capture": capture.parent.name + "/" + stem,
                "query": text,
                "variables": variables,
            }
            if operation in found and found[operation]["query"] != text:
                print("conflicting documents for", operation, file=sys.stderr)
            found.setdefault(operation, record)
    return found


if __name__ == "__main__":
    out = HERE / "reference-graphql-documents.json"
    data = documents()
    out.write_text(json.dumps(dict(sorted(data.items())), indent=1) + "\n")
    print(len(data), "operations ->", out)
