import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
REF = json.load(open(os.path.join(HERE, "reference-db-schema.json"), encoding="utf-8"))
PORT = json.load(open(os.path.join(HERE, "port-db-schema.json"), encoding="utf-8"))


def column_key(row):
    return (
        row["ordinal"],
        row["column"],
        row["dataType"],
        row["nullable"],
        row["default"],
    )


def index_key(row):
    definition = row["definition"].replace('"', "").replace("  ", " ")

    return row["index"], definition


ref_columns = {column_key(row): row["column"] for row in REF["columns"]}
port_columns = {column_key(row): row["column"] for row in PORT["columns"]}
ref_indexes = {index_key(row) for row in REF["indexes"]}
port_indexes = {index_key(row) for row in PORT["indexes"]}

missing_columns = sorted(set(ref_columns) - set(port_columns))
extra_columns = sorted(set(port_columns) - set(ref_columns))
missing_indexes = sorted(key[0] for key in ref_indexes - port_indexes)
extra_indexes = sorted(key[0] for key in port_indexes - ref_indexes)

payload = {
    "instrument": "rust/parity/skill/diff-schema.py",
    "inputs": ["reference-db-schema.json", "port-db-schema.json"],
    "match": not (missing_columns or extra_columns or missing_indexes or extra_indexes),
    "missingColumns": [list(key) for key in missing_columns],
    "extraColumns": [list(key) for key in extra_columns],
    "missingIndexes": missing_indexes,
    "extraIndexes": extra_indexes,
    "rowCounts": {"port": PORT["rowCount"], "reference": REF["rowCount"]},
}

with open(os.path.join(HERE, "schema-diff.json"), "w", encoding="utf-8") as handle:
    json.dump(payload, handle, indent=1, sort_keys=True)
    handle.write("\n")

print("match", payload["match"], "missingColumns", len(missing_columns),
      "extraColumns", len(extra_columns), "missingIndexes", missing_indexes,
      "extraIndexes", extra_indexes)
