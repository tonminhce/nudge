#!/usr/bin/env python3
"""Compare the rendered text of the objects plane between two parity captures."""

import argparse
import json
import re
from collections import Counter


def tokens(text: str) -> list[str]:
    normalized = re.sub(r"[ \t]+", " ", text or "").strip()
    return [token for token in re.split(r"\n|\|", normalized) if token.strip()]


def load(path: str) -> dict:
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("reference")
    parser.add_argument("nudge")
    parser.add_argument("--json", dest="as_json", action="store_true")
    args = parser.parse_args()

    reference = tokens((load(args.reference).get("dom") or {}).get("bodyText", ""))
    nudge = tokens((load(args.nudge).get("dom") or {}).get("bodyText", ""))

    reference_counts = Counter(reference)
    nudge_counts = Counter(nudge)

    missing = [token for token, count in reference_counts.items() if nudge_counts[token] < count]
    extra = [token for token, count in nudge_counts.items() if reference_counts[token] < count]

    report = {
        "referenceTokens": len(reference),
        "nudgeTokens": len(nudge),
        "missingInNudge": missing,
        "extraInNudge": extra,
    }

    if args.as_json:
        print(json.dumps(report, indent=2))
        return 0

    print("reference tokens:", report["referenceTokens"], "nudge tokens:", report["nudgeTokens"])
    print("missing in nudge:", missing)
    print("extra in nudge:", extra)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
