import json
import os
import re
import sys

SECRET_KEYS = ("password", "loginToken", "accessToken", "refreshToken", "token")


def redact_text(text, secrets):
    if not text:
        return text
    for secret in secrets:
        if secret:
            text = text.replace(secret, "<redacted>")
    for key in SECRET_KEYS:
        text = re.sub(
            r'(%s\\?":\\?"|\\b%s: \\")([^"\\]+)(\\")' % (key, key),
            r"\1<redacted>\3",
            text,
        )
    return text


def redact_variables(variables, secrets):
    if not isinstance(variables, dict):
        return variables
    redacted = {}
    for key, value in variables.items():
        if key in SECRET_KEYS and isinstance(value, str):
            redacted[key] = "<redacted>"
        else:
            redacted[key] = redact_text(value, secrets) if isinstance(value, str) else value
    return redacted


def main():
    if len(sys.argv) < 2:
        print("usage: redact-capture.py <capture.json> [capture.json ...]")
        return 1
    secrets = []
    for path in ("/tmp/nudge-parity-creds.json", "/tmp/nudge-ref-creds.json"):
        if not os.path.exists(path):
            continue
        with open(path) as handle:
            creds = json.load(handle)
        for key, value in creds.items():
            if "pass" in key.lower() or "token" in key.lower() or key == "secret":
                if isinstance(value, str) and value:
                    secrets.append(value)
    for path in sys.argv[1:]:
        with open(path) as handle:
            capture = json.load(handle)
        for request in capture.get("requests", []):
            request["postData"] = redact_text(request.get("postData"), secrets)
            if request.get("selectionSet"):
                request["selectionSet"] = redact_text(request["selectionSet"], secrets)
            if request.get("variables"):
                request["variables"] = redact_variables(request["variables"], secrets)
        for entry in capture.get("requestsAfterViewOpen", []):
            entry["postData"] = redact_text(entry.get("postData"), secrets)
            if entry.get("selectionSet"):
                entry["selectionSet"] = redact_text(entry["selectionSet"], secrets)
            if entry.get("variables"):
                entry["variables"] = redact_variables(entry["variables"], secrets)
        with open(path, "w") as handle:
            json.dump(capture, handle, indent=2)
        print(f"redacted {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
