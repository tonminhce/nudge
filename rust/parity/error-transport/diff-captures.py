#!/usr/bin/env python3
"""Diff two probe-error-transport.py captures row by row.

  python3 rust/parity/error-transport/diff-captures.py \
      rust/parity/error-transport/ref.json rust/parity/error-transport/port-after.json \
      --md rust/parity/error-transport/rows.md

A row matches only when status, every error's message, and every error's full
extensions object agree. Key order is reported separately because it is part of the
wire contract but not part of JSON equality.
"""

import argparse
import json


def key_order(row):
    shape = row.get("shape") or {}
    parts = ["|".join(shape.get("top_level_keys") or [])]
    for error in shape.get("errors") or []:
        parts.append(
            "%s:%s"
            % (
                "|".join(error.get("keys") or []),
                "|".join(error.get("extensions_keys") or []),
            )
        )
    return ";".join(parts)


def identity(row):
    return (row["plane"], row["case"], row["token_state"])


def normalized(row):
    summary = row.get("summary") or {}
    errors = summary.get("errors") if isinstance(summary, dict) else None
    return (
        row.get("status"),
        json.dumps(errors, sort_keys=True) if errors is not None else None,
        row.get("content_type"),
    )


def label(row):
    errors = (row.get("summary") or {}).get("errors") or []
    codes = " ".join(
        "%s%s"
        % (
            (error.get("extensions") or {}).get("code", "-"),
            "/" + (error.get("extensions") or {})["subCode"]
            if (error.get("extensions") or {}).get("subCode")
            else "",
        )
        for error in errors
    )
    messages = " / ".join(str(error.get("message", ""))[:70] for error in errors)
    return "%s | %s" % (codes or "(no errors)", messages or "-")


def cell(text, width):
    text = str(text)
    return text if len(text) <= width else text[: width - 1] + "…"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("reference")
    parser.add_argument("port")
    parser.add_argument("--md", help="also write a markdown table here")
    parser.add_argument("--only-divergent", action="store_true")
    args = parser.parse_args()

    ref = {identity(r): r for r in json.load(open(args.reference))["results"]}
    port = {identity(r): r for r in json.load(open(args.port))["results"]}

    rows = []
    for key in sorted(set(ref) & set(port)):
        r, p = ref[key], port[key]
        matches = normalized(r) == normalized(p)
        order_matches = key_order(r) == key_order(p)
        rows.append(
            {
                "plane": key[0],
                "case": key[1],
                "token_state": key[2],
                "matches": matches,
                "key_order_matches": order_matches,
                "ref_status": r["status"],
                "port_status": p["status"],
                "ref": label(r),
                "port": label(p),
            }
        )

    matched = sum(1 for row in rows if row["matches"])
    order_only = sum(1 for row in rows if row["matches"] and not row["key_order_matches"])
    print("rows compared: %d" % len(rows))
    print("full-body matches: %d/%d" % (matched, len(rows)))
    print("key-order-only divergences among matches: %d" % order_only)
    print("divergent rows: %d" % (len(rows) - matched))
    in_ref = set(ref) - set(port)
    in_port = set(port) - set(ref)
    if in_ref or in_port:
        print("uncompared: ref-only %d, port-only %d" % (len(in_ref), len(in_port)))

    for row in rows:
        if args.only_divergent and row["matches"] and row["key_order_matches"]:
            continue
        flag = "OK  " if row["matches"] and row["key_order_matches"] else (
            "ORD " if row["matches"] else "DIFF"
        )
        print(
            "%s %-9s %-20s %-13s ref[%s] %s"
            % (flag, row["plane"], row["case"], row["token_state"], row["ref_status"], row["ref"])
        )
        if not row["matches"]:
            print("     %-46s port[%s] %s" % ("", row["port_status"], row["port"]))

    if args.md:
        with open(args.md, "w") as handle:
            handle.write(
                "| plane | case | token | match | ref status | ref code/subCode + message | port status | port code/subCode + message |\n"
            )
            handle.write("|---|---|---|---|---|---|---|---|\n")
            for row in rows:
                handle.write(
                    "| %s | %s | %s | %s | %s | %s | %s | %s |\n"
                    % (
                        row["plane"],
                        row["case"],
                        row["token_state"],
                        "yes" if row["matches"] else ("order" if row["key_order_matches"] else "NO"),
                        row["ref_status"],
                        cell(row["ref"], 110).replace("|", "\\|"),
                        row["port_status"],
                        cell(row["port"], 110).replace("|", "\\|"),
                    )
                )
        print("wrote %s" % args.md)


if __name__ == "__main__":
    main()
