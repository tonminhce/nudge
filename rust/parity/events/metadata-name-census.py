"""Census the reference's metadata broadcast name set against the port's publish sites.

Read-only on the reference: it cats one compiled constant out of the running
twenty-ref container and greps this checkout for publish_metadata_event calls.
"""

import json
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SERVER_SRC = os.path.abspath(os.path.join(HERE, "..", "..", "crates", "server", "src"))
REFERENCE_CONTAINER = os.environ.get("NUDGE_REFERENCE_CONTAINER", "twenty-ref")
REFERENCE_NAMES_PATH = (
    "/app/node_modules/twenty-shared/dist/metadata/constants/"
    "all-metadata-name.constant.mjs"
)
REFERENCE_SOURCES = {
    "emitter": "engine/subscriptions/metadata-event/metadata-event-emitter.js",
    "publisher": "engine/subscriptions/metadata-event/metadata-event-publisher.js",
    "permission_gate": "engine/subscriptions/constants/"
    "required-permission-flag-by-broadcast-entity-name.constant.js",
    "property_gate": "engine/subscriptions/constants/"
    "broadcast-property-keys-by-gated-entity-name.constant.js",
    "event_name": "engine/subscriptions/metadata-event/utils/"
    "compute-metadata-event-name.util.js",
}
OUT = os.path.join(HERE, "metadata-name-census.json")
PUBLISH_RE = re.compile(r"publish_metadata_events?\s*\(")
NAME_RE = re.compile(r'^\s*([A-Za-z][A-Za-z0-9]*):\s*"([A-Za-z][A-Za-z0-9]*)",?\s*$', re.M)


def reference_names():
    raw = subprocess.run(
        ["docker", "exec", REFERENCE_CONTAINER, "cat", REFERENCE_NAMES_PATH],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    pairs = NAME_RE.findall(raw)
    names = [value for key, value in pairs if key == value]

    if not names:
        raise SystemExit("the reference metadata-name constant did not parse")

    return {"path": REFERENCE_NAMES_PATH, "container": REFERENCE_CONTAINER, "names": names}


def reference_source_markers():
    found = {}

    for label, path in REFERENCE_SOURCES.items():
        probe = subprocess.run(
            ["docker", "exec", REFERENCE_CONTAINER, "test", "-f",
             "/app/packages/twenty-server/dist/" + path],
            capture_output=True,
            text=True,
        )
        found[label] = {"path": path, "present": probe.returncode == 0}

    return found


def second_argument(text):
    depth = 0
    start = None
    commas = 0

    for index, char in enumerate(text):
        if char in "([{":
            depth += 1
        elif char in ")]}":
            depth -= 1

            if depth < 0:
                break
        elif char == "," and depth == 0:
            commas += 1

            if commas == 1:
                start = index + 1

                break

    if start is None:
        return False, None

    rest = text[start:].lstrip()
    literal = re.match(r'"([A-Za-z][A-Za-z0-9]*)"', rest)

    if literal:
        return True, literal.group(1)

    return False, None


def port_publish_sites():
    sites = []

    for root, _, files in os.walk(SERVER_SRC):
        for name in files:
            if not name.endswith(".rs"):
                continue
            path = os.path.join(root, name)

            with open(path, encoding="utf-8") as handle:
                lines = handle.readlines()

            test_start = next(
                (i for i, line in enumerate(lines) if "#[cfg(test)]" in line),
                len(lines),
            )

            for index, line in enumerate(lines[:test_start]):
                if not PUBLISH_RE.search(line) or "fn publish_metadata" in line:
                    continue
                window = "".join(lines[index:index + 12]).split("(", 1)[1]
                second = second_argument(window)
                resolved, literal = second
                sites.append(
                    {
                        "metadataName": literal if resolved else None,
                        "dynamicName": not resolved,
                        "file": os.path.relpath(path, SERVER_SRC),
                        "line": index + 1,
                    }
                )

    return sites


def crud_evidence(names):
    files = []

    for root, _, entries in os.walk(SERVER_SRC):
        for entry in entries:
            if not entry.endswith(".rs"):
                continue
            path = os.path.join(root, entry)

            with open(path, encoding="utf-8") as handle:
                files.append((os.path.relpath(path, SERVER_SRC), handle.read()))

    rows = {}

    for name in names:
        pascal = name[:1].upper() + name[1:]
        found = {}

        for op in ("createOne", "updateOne", "deleteOne", "create", "update", "destroy"):
            literal = op + pascal
            pattern = re.compile(r"[^A-Za-z]" + literal + r"[^A-Za-z]")

            for rel, text in files:
                match = pattern.search(text)

                if not match:
                    continue
                found[op] = f"{rel}:{text[:match.start()].count(chr(10)) + 1}"
                break

        rows[name] = found

    return rows


def main():
    ref = reference_names()
    sites = port_publish_sites()
    published = sorted({s["metadataName"] for s in sites if s["metadataName"]})
    ref_names = ref["names"]
    known = [name for name in ref_names if name in published]
    unpushed = [name for name in ref_names if name not in published]
    port_only = [name for name in published if name not in ref_names]
    crud = crud_evidence(unpushed)
    by_name = {}

    for site in sites:
        if not site["metadataName"]:
            continue
        by_name.setdefault(site["metadataName"], []).append(
            f'{site["file"]}:{site["line"]}'
        )

    def standard(name):
        ops = crud[name]

        return all(op in ops for op in ("createOne", "updateOne", "deleteOne"))

    def bespoke(name):
        ops = crud[name]

        return not standard(name) and any(op in ops for op in ("create", "update", "destroy"))

    out = {
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "instrument": "parity/events/metadata-name-census.py",
        "reference": ref,
        "referenceSourceFiles": reference_source_markers(),
        "referenceBroadcastRules": {
            "eventName": "metadata.<metadataName>.<created|updated|deleted>",
            "eventNameSource": "compute-metadata-event-name.util.ts:3-7",
            "publisherAllowsNames": False,
            "publisherSource": "metadata-event-publisher.ts:159-232",
            "permissionGated": ["workflow", "workflowVersion"],
            "propertyRedacted": {
                "workflow": ["id"],
                "workflowVersion": ["id", "coreWorkflowId"],
            },
            "recipientScoped": ["view", "navigationMenuItem", "workflow", "agent",
                                 "workflowVersion"],
            "lostAccessSynthesisesDeletedFrame": True,
            "workspaceIsAMetadataName": "workspace" in ref_names,
            "metadataNameFieldIsAString": True,
            "metadataNameFieldSource":
                "reference-metadata-subscription-shape-2026-12-02.json shape.metadata-event-union",
        },
        "port": {
            "srcRoot": os.path.relpath(SERVER_SRC, os.path.join(HERE, "..", "..")),
            "publishedNames": published,
            "sitesByName": by_name,
            "publishCallCount": len(sites),
            "dynamicNameSites": [
                f'{s["file"]}:{s["line"]}' for s in sites if not s["metadataName"]
            ],
        },
        "delta": {
            "referenceNamesPublishedByPort": known,
            "referenceNamesNeverPublishedByPort": unpushed,
            "portNamesOutsideReferenceMetadataNames": port_only,
            "unpushedNamesWithStandardCrud": sorted(name for name in unpushed if standard(name)),
            "unpushedNamesWithBespokeMutation": sorted(name for name in unpushed if bespoke(name)),
            "unpushedNamesWithNoMutationLiteral": sorted(
                name for name in unpushed if not standard(name) and not bespoke(name)
            ),
            "unpushedCrudEvidence": crud,
        },
    }
    with open(OUT, "w", encoding="utf-8") as handle:
        json.dump(out, handle, indent=1)
    print(json.dumps({
        "referenceNames": len(ref_names),
        "portPublished": published,
        "missing": unpushed,
        "missingWithStandardCrud": sorted(name for name in unpushed if standard(name)),
        "missingWithBespokeMutation": sorted(name for name in unpushed if bespoke(name)),
        "missingNoMutationLiteral": sorted(
            name for name in unpushed if not standard(name) and not bespoke(name)
        ),
        "portOnly": port_only,
        "calls": len(sites),
    }, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
