import argparse
import json
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(REPO_ROOT, "baseline")
CONTENT_PATH = os.path.join(BASELINE, "standard-application-content-2.61.0.json")
CORE_SQL_PATH = os.path.join(BASELINE, "core-2.61.0.sql")
OUTPUT = os.path.join(
    REPO_ROOT, "crates", "server", "src", "standard_application", "definitions.rs"
)

TABLE_ORDER = [
    "role",
    "view",
    "viewFieldGroup",
    "viewGroup",
    "viewField",
    "viewFilter",
    "pageLayout",
    "pageLayoutTab",
    "pageLayoutWidget",
    "commandMenuItem",
    "navigationMenuItem",
    "timelineActivityType",
]

MARKER_PREFIX = "@@nudge:"
MARKER_PATTERN = re.compile(
    r"@@nudge:[A-Za-z]+:[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}@@"
)

REFERENCE_TARGETS = {
    "objectMetadata": "objectMetadata",
    "fieldMetadata": "fieldMetadata",
    "view": "view",
    "viewFieldGroup": "viewFieldGroup",
    "viewField": "viewField",
    "pageLayout": "pageLayout",
    "pageLayoutTab": "pageLayoutTab",
    "navigationMenuItem": "navigationMenuItem",
    "timelineActivityType": "timelineActivityType",
}

REFERENCE_PREFIX_OVERRIDES = {
    "parent": "navigationMenuItem",
    "defaultTabToFocusOnMobileAndSidePanel": "pageLayoutTab",
}

CREATE_TABLE_RE = re.compile(
    r'CREATE TABLE core\.(?:"([^"]+)"|([A-Za-z_]\w*)) \(\n(.*?)\n\);', re.S
)
UNIVERSAL_SUFFIX = "UniversalIdentifier"


def parse_column_types(sql_path):
    tables = {}
    with open(sql_path) as handle:
        text = handle.read()
    for match in CREATE_TABLE_RE.finditer(text):
        table_name = match.group(1) or match.group(2)
        columns = {}
        logical = ""
        depth = 0
        for raw_line in match.group(3).split("\n"):
            logical += raw_line.strip() + " "
            depth += raw_line.count("(") - raw_line.count(")")
            if depth > 0:
                continue
            stripped = logical.strip().rstrip(",")
            logical = ""
            upper = stripped.upper()
            if upper.startswith(
                ("CONSTRAINT", "PRIMARY KEY", "UNIQUE", "FOREIGN KEY", "CHECK")
            ):
                continue
            name_match = re.match(
                r'(?:"([^"]+)"|([A-Za-z_]\w*))\s+(.+)$', stripped
            )
            if name_match is None:
                continue
            columns[name_match.group(1) or name_match.group(2)] = normalise_type(
                name_match.group(3)
            )
        tables[table_name] = columns
    return tables


def normalise_type(declared):
    value = declared.strip().split(" ")[0]
    if '"' in value:
        return value
    return value.lower()


def reference_metadata(prefix):
    if prefix in REFERENCE_PREFIX_OVERRIDES:
        return REFERENCE_PREFIX_OVERRIDES[prefix]
    lowered = prefix.lower()
    candidates = [
        target
        for key, target in REFERENCE_TARGETS.items()
        if lowered.endswith(key.lower())
    ]
    if len(candidates) == 1:
        return candidates[0]
    return None


def classify(table_name, column, column_types):
    if column == "universalIdentifier":
        return None
    if not column.endswith(UNIVERSAL_SUFFIX):
        return ("value", column)
    prefix = column[: -len(UNIVERSAL_SUFFIX)]
    target = reference_metadata(prefix)
    if target is not None and prefix + "Id" in column_types.get(table_name, {}):
        return ("reference", (prefix + "Id", target))
    if column in column_types.get(table_name, {}):
        return ("value", column)
    raise SystemExit(
        "%s.%s is neither a resolvable reference nor a column of core.%s"
        % (table_name, column, table_name)
    )


def rust_escape(value):
    return value.replace("\\", "\\\\").replace('"', '\\"')


def rust_string(value):
    return '"%s"' % rust_escape(str(value))


def rust_float(value):
    return repr(float(value))


def cast_for(declared_type):
    if declared_type.startswith("core."):
        return "::%s" % declared_type
    if declared_type in ("jsonb", "uuid[]", "text[]"):
        return "::%s" % declared_type
    return ""


def value_expression(kind, declared_type, value):
    if kind == "reference":
        target, universal_identifier = value
        return (
            "StandardApplicationValue::Reference(StandardApplicationReference {"
            " metadata_name: %s, universal_identifier: %s })"
            % (rust_string(target), rust_string(universal_identifier))
        )
    if value is None:
        raise SystemExit("null value reached the generator")
    if isinstance(value, bool):
        return "StandardApplicationValue::Boolean(%s)" % ("true" if value else "false")
    if isinstance(value, (int, float)):
        if declared_type == "integer":
            return "StandardApplicationValue::Integer(%d)" % int(value)
        return "StandardApplicationValue::Float(%s)" % rust_float(value)
    if isinstance(value, str):
        if declared_type == "uuid":
            return "StandardApplicationValue::Uuid(%s)" % rust_string(value)
        if declared_type in ("jsonb", "json"):
            return "StandardApplicationValue::Json(%s)" % rust_string(json.dumps(value))
        return "StandardApplicationValue::Text(%s)" % rust_string(value)
    if isinstance(value, list):
        items = ", ".join(rust_string(item) for item in value)
        if declared_type == "uuid[]":
            return "StandardApplicationValue::UuidList(&[%s])" % items
        return "StandardApplicationValue::TextList(&[%s])" % items
    if isinstance(value, dict):
        payload = json.dumps(value, separators=(",", ":"), sort_keys=True)
        return "StandardApplicationValue::Json(%s)" % rust_string(payload)
    raise SystemExit("unsupported value %r" % (value,))


def struct_names(table_name):
    parts = []
    current = ""
    for char in table_name:
        if char.isupper() and current:
            parts.append(current)
            current = char
        else:
            current += char
    parts.append(current)
    return "".join(part.capitalize() for part in parts)


HEADER = [
    "pub struct StandardApplicationReference {",
    "    pub metadata_name: &'static str,",
    "    pub universal_identifier: &'static str,",
    "}",
    "",
    "pub enum StandardApplicationValue {",
    "    Text(&'static str),",
    "    Uuid(&'static str),",
    "    Boolean(bool),",
    "    Float(f64),",
    "    Integer(i32),",
    "    Json(&'static str),",
    "    TextList(&'static [&'static str]),",
    "    UuidList(&'static [&'static str]),",
    "    Reference(StandardApplicationReference),",
    "}",
    "",
    "pub struct StandardApplicationColumn {",
    "    pub name: &'static str,",
    "    pub cast: &'static str,",
    "    pub value: StandardApplicationValue,",
    "}",
    "",
    "pub struct StandardApplicationRow {",
    "    pub universal_identifier: &'static str,",
    "    pub columns: &'static [StandardApplicationColumn],",
    "}",
    "",
    "pub struct StandardApplicationDeferredReference {",
    "    pub row_universal_identifier: &'static str,",
    "    pub name: &'static str,",
    "    pub target_metadata_name: &'static str,",
    "    pub target_universal_identifier: &'static str,",
    "}",
    "",
    "pub struct StandardApplicationTable {",
    "    pub metadata_name: &'static str,",
    "    pub rows: &'static [StandardApplicationRow],",
    "    pub deferred: &'static [StandardApplicationDeferredReference],",
    "}",
    "",
]


def deferred_splits(row, used, table_indices, table_name):
    insert = []
    deferred = []
    for column, classified in used:
        value = row.get(column)
        if value is None:
            continue
        if classified[0] != "reference":
            insert.append((column, classified))
            continue
        target = classified[1][1]
        if target in table_indices and table_indices[target] > table_indices[table_name]:
            deferred.append((column, classified))
        else:
            insert.append((column, classified))
    return deferred, insert


def same_table_dependencies(rows, used, table_name):
    identifiers = {row["universalIdentifier"] for row in rows}
    dependencies = {}
    for row in rows:
        needed = []
        for column, classified in used:
            if classified[0] != "reference" or classified[1][1] != table_name:
                continue
            value = row.get(column)
            if value is not None and value in identifiers and value != row["universalIdentifier"]:
                needed.append(value)
        dependencies[row["universalIdentifier"]] = needed
    return dependencies


def order_rows(rows, used, table_name):
    dependencies = same_table_dependencies(rows, used, table_name)
    by_identifier = {row["universalIdentifier"]: row for row in rows}
    ordered = []
    resolved = set()
    pending = set()

    def visit(identifier):
        if identifier in resolved:
            return
        if identifier in pending:
            raise SystemExit(
                "reference cycle in core.%s at %s" % (table_name, identifier)
            )
        pending.add(identifier)
        for parent in dependencies[identifier]:
            visit(parent)
        pending.discard(identifier)
        resolved.add(identifier)
        ordered.append(by_identifier[identifier])

    for row in rows:
        visit(row["universalIdentifier"])
    return ordered


def main():
    global CONTENT_PATH, CORE_SQL_PATH
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", default=OUTPUT)
    parser.add_argument("--content", default=CONTENT_PATH)
    parser.add_argument("--core-sql", default=CORE_SQL_PATH)
    args = parser.parse_args()
    output = os.path.abspath(args.output)
    CONTENT_PATH = os.path.abspath(args.content)
    CORE_SQL_PATH = os.path.abspath(args.core_sql)

    with open(CONTENT_PATH) as handle:
        content = json.load(handle)
    column_types = parse_column_types(CORE_SQL_PATH)
    tables = content["tables"]

    missing = [name for name in TABLE_ORDER if name not in tables]
    if missing:
        raise SystemExit("baseline is missing tables: %s" % ", ".join(missing))
    extra = sorted(set(tables) - set(TABLE_ORDER))
    if extra:
        raise SystemExit("baseline has unhandled tables: %s" % ", ".join(extra))

    lines = list(HEADER)
    counts = {}
    deferred_counts = {}
    references = 0
    table_indices = {name: index for index, name in enumerate(TABLE_ORDER)}

    for table_name in TABLE_ORDER:
        rows = tables[table_name]
        if not rows:
            raise SystemExit("baseline table %s is empty" % table_name)
        columns = column_types.get(table_name)
        if columns is None:
            raise SystemExit("core.%s is not part of the captured schema" % table_name)

        used = []
        present = {key for row in rows for key in row if row[key] is not None}
        for column in sorted(present):
            if column in ("workspaceId", "applicationId", "createdAt", "updatedAt"):
                continue
            classified = classify(table_name, column, column_types)
            if classified is None:
                continue
            kind, detail = classified
            sql_name = detail[0] if kind == "reference" else detail
            if sql_name not in columns:
                raise SystemExit(
                    "baseline column %s.%s is absent from core.%s"
                    % (table_name, column, table_name)
                )
            if classified[0] == "reference":
                references += 1
            used.append((column, classified))

        ordered = order_rows(rows, used, table_name)
        row_columns = {}
        deferred = []
        for row in ordered:
            row_deferred, row_used = deferred_splits(
                row, used, table_indices, table_name
            )
            if row_deferred:
                deferred.append((row, row_deferred))
            row_columns[row["universalIdentifier"]] = row_used

        constant = "STANDARD_APPLICATION_%s_ROWS" % struct_names(table_name).upper()
        lines.append("const %s: &[StandardApplicationRow] = &[" % constant)
        for row in ordered:
            lines.append("    StandardApplicationRow {")
            lines.append(
                "        universal_identifier: %s," % rust_string(row["universalIdentifier"])
            )
            lines.append("        columns: &[")
            for column, classified in row_columns[row["universalIdentifier"]]:
                if column not in row or row[column] is None:
                    continue
                kind, detail = classified
                if kind == "reference":
                    sql_name, target = detail
                    declared = columns[sql_name]
                    payload = (target, row[column])
                else:
                    sql_name = detail
                    declared = columns[sql_name]
                    payload = row[column]
                lines.append("            StandardApplicationColumn {")
                lines.append("                name: %s," % rust_string(sql_name))
                lines.append("                cast: %s," % rust_string(cast_for(declared)))
                lines.append(
                    "                value: %s,"
                    % value_expression(kind, declared, payload)
                )
                lines.append("            },")
            lines.append("        ],")
            lines.append("    },")
            counts[table_name] = counts.get(table_name, 0) + 1
        lines.append("];")
        lines.append("")

        deferred_constant = "STANDARD_APPLICATION_%s_DEFERRED" % struct_names(
            table_name
        ).upper()
        lines.append(
            "const %s: &[StandardApplicationDeferredReference] = &["
            % deferred_constant
        )
        for row, row_deferred in deferred:
            for column, classified in row_deferred:
                sql_name, target = classified[1]
                lines.append("    StandardApplicationDeferredReference {")
                lines.append(
                    "        row_universal_identifier: %s,"
                    % rust_string(row["universalIdentifier"])
                )
                lines.append("        name: %s," % rust_string(sql_name))
                lines.append(
                    "        target_metadata_name: %s," % rust_string(target)
                )
                lines.append(
                    "        target_universal_identifier: %s,"
                    % rust_string(row[column])
                )
                lines.append("    },")
                deferred_counts[table_name] = deferred_counts.get(table_name, 0) + 1
        lines.append("];")
        lines.append("")

    lines.append(
        "pub const STANDARD_APPLICATION_TABLES: &[StandardApplicationTable] = &["
    )
    for table_name in TABLE_ORDER:
        struct = struct_names(table_name).upper()
        lines.append("    StandardApplicationTable {")
        lines.append("        metadata_name: %s," % rust_string(table_name))
        lines.append("        rows: STANDARD_APPLICATION_%s_ROWS," % struct)
        lines.append("        deferred: STANDARD_APPLICATION_%s_DEFERRED," % struct)
        lines.append("    },")
    lines.append("];")
    lines.append("")

    rendered = "\n".join(lines)
    occurrences = MARKER_PATTERN.findall(rendered)
    if len(occurrences) != rendered.count(MARKER_PREFIX):
        raise SystemExit("a malformed nested identifier marker reached the definitions")
    markers = set(occurrences)
    nested = content.get("nestedIdentifiers", {})
    declared = set(nested.get("markers", []))
    reference_identifiers = nested.get("referenceIdentifiers", [])
    if not declared or not reference_identifiers:
        raise SystemExit("the capture declares no nested identifiers to guard")
    missing = sorted(declared - markers)
    if missing:
        raise SystemExit(
            "nested identifiers captured but absent from the definitions: %s"
            % ", ".join(missing)
        )
    undeclared = sorted(markers - declared)
    if undeclared:
        raise SystemExit(
            "nested identifiers absent from the capture: %s" % ", ".join(undeclared)
        )
    captured_occurrences = sum(nested.get("counts", {}).values())
    if captured_occurrences != len(occurrences):
        raise SystemExit(
            "%d nested identifiers were captured but %d reached the definitions"
            % (captured_occurrences, len(occurrences))
        )
    if len(reference_identifiers) != len(declared):
        raise SystemExit(
            "%d reference identifiers map to %d markers"
            % (len(reference_identifiers), len(declared))
        )
    residual = sorted(
        identifier
        for identifier in reference_identifiers
        if identifier in rendered or identifier.upper() in rendered
    )
    if residual:
        raise SystemExit(
            "reference workspace identifiers survived in the definitions: %s"
            % ", ".join(residual)
        )
    tables = sorted({marker.split(":")[1] for marker in markers})
    lines.append("pub const NESTED_REFERENCE_TABLES: &[&str] = &[")
    for table in tables:
        lines.append("    %s," % rust_string(table))
    lines.append("];")
    lines.append("")
    rendered = "\n".join(lines)

    os.makedirs(os.path.dirname(output), exist_ok=True)
    with open(output, "w") as handle:
        handle.write(rendered)

    print("wrote %s: %d lines" % (output, len(lines)))
    print(
        "rows=%s references=%d deferred=%s"
        % (
            json.dumps(counts, sort_keys=True),
            references,
            json.dumps(deferred_counts, sort_keys=True),
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
