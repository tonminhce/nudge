import json
import os
import pathlib
import re
import subprocess
import urllib.error
import urllib.request
from urllib.parse import urlsplit
import uuid


BASE_URL = os.environ.get("NUDGE_RECORD_VALIDATION_BASE_URL", "http://127.0.0.1:3012")
DB_CONTAINER = os.environ.get("NUDGE_RECORD_VALIDATION_DB_CONTAINER", "infra-db-1")
DB_NAME = os.environ.get("NUDGE_RECORD_VALIDATION_DB_NAME", "")
STATE_PATH = pathlib.Path(
    os.environ.get("NUDGE_RECORD_PARITY_STATE", "/tmp/nudge-record-parity-state.json")
)


INVALID_VALUES = {
    "ACTOR": {"unknown": 1},
    "ADDRESS": {"unknown": 1},
    "ARRAY": {"unknown": 1},
    "BOOLEAN": "true",
    "CURRENCY": {"currencyCode": "ZZZ"},
    "DATE": "invalid-date",
    "DATE_TIME": "invalid-date-time",
    "EMAILS": {"primaryEmail": "invalid-email"},
    "FILES": 1,
    "FULL_NAME": {"unknown": 1},
    "LINKS": {"unknown": 1},
    "MORPH_RELATION": "invalid-relation",
    "MULTI_SELECT": ["__invalid_option__"],
    "NUMBER": "not-a-number",
    "NUMERIC": "not-a-number",
    "PHONES": {"primaryPhoneNumber": 7},
    "POSITION": "not-a-number",
    "RATING": "__invalid_option__",
    "RAW_JSON": 7,
    "RELATION": "invalid-relation",
    "RICH_TEXT": {"unknown": 1},
    "SELECT": "__invalid_option__",
    "TEXT": 7,
    "TS_VECTOR": "cannot-write",
    "UUID": "not-a-uuid",
}


def request(url, body, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    request_value = urllib.request.Request(
        url,
        data=json.dumps(body, separators=(",", ":")).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request_value, timeout=20) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return json.loads(raw)
        except json.JSONDecodeError:
            raise RuntimeError(f"HTTP {error.code}: {raw}") from error


def graphql(query, variables, token):
    return request(
        f"{BASE_URL.rstrip('/')}/graphql",
        {"query": query, "variables": variables},
        token,
    )


def metadata_graphql(query, variables, token):
    return request(
        f"{BASE_URL.rstrip('/')}/metadata",
        {"query": query, "variables": variables},
        token,
    )


def psql(query, variables=None):
    if DB_NAME == "twenty_ref" or not DB_NAME:
        raise RuntimeError("Set NUDGE_RECORD_VALIDATION_DB_NAME to the isolated test database")
    command = [
        "docker",
        "exec",
        "-i",
        DB_CONTAINER,
        "psql",
        "-X",
        "-A",
        "-t",
        "-F",
        "\t",
        "-v",
        "ON_ERROR_STOP=1",
        "-U",
        "postgres",
        "-d",
        DB_NAME,
    ]
    for key, value in (variables or {}).items():
        command.extend(["-v", f"{key}={value}"])
    # psql only expands :variables for scripts read on stdin, not for -c.
    result = subprocess.run(command, input=query, check=True, capture_output=True, text=True)
    return result.stdout.strip()


def require_no_errors(response, label):
    errors = response.get("errors") or []
    if errors:
        raise RuntimeError(f"{label} failed: {json.dumps(errors[0], sort_keys=True)}")
    return response.get("data") or {}


def pascal_case(value):
    if not value:
        raise RuntimeError("Empty object name")
    return value[0].upper() + value[1:]


def login(state):
    first = request(
        f"{BASE_URL.rstrip('/')}/auth/login-token",
        {
            "email": state["email"],
            "password": state["password"],
            "workspaceId": state["workspaceId"],
        },
    )
    login_token = first.get("loginToken")
    if not login_token:
        raise RuntimeError(f"login-token failed: {json.dumps(first, sort_keys=True)}")
    second = request(
        f"{BASE_URL.rstrip('/')}/auth/tokens",
        {"loginToken": login_token, "workspaceId": state["workspaceId"]},
    )
    access_token = second.get("accessToken")
    if not access_token:
        raise RuntimeError(f"auth token exchange failed: {json.dumps(second, sort_keys=True)}")
    return access_token


def load_fields(workspace_id):
    rows = psql(
        "SELECT o.\"nameSingular\", o.id::text, f.id::text, \
         f.\"universalIdentifier\"::text, f.name, f.\"type\"::text, \
         f.\"isSystemSideEffect\"::text, COALESCE(f.options::text, ''), \
         COALESCE(f.settings::text, ''), COALESCE(f.\"relationTargetObjectMetadataId\"::text, '') \
         FROM core.\"objectMetadata\" o \
         JOIN core.\"fieldMetadata\" f ON f.\"objectMetadataId\" = o.id \
         WHERE f.\"workspaceId\" = :'workspace'::uuid AND f.\"isActive\" \
         ORDER BY o.\"nameSingular\", f.name",
        {"workspace": workspace_id},
    )
    fields = []
    for line in rows.splitlines():
        parts = line.split("\t")
        if len(parts) != 10:
            continue
        object_name, object_id, field_id, universal_id, field_name, field_type, side_effect, options, settings, target_id = parts
        fields.append(
            {
                "object": object_name,
                "objectId": object_id,
                "id": field_id,
                "universalIdentifier": universal_id,
                "name": field_name,
                "type": field_type,
                "sideEffect": side_effect == "true",
                "options": json.loads(options) if options else None,
                "settings": json.loads(settings) if settings else {},
                "targetId": target_id or None,
            }
        )
    return fields


def option_values(field, workspace_id):
    rows = psql(
        "SELECT value FROM core.\"fieldMetadataOption\" \
         WHERE \"workspaceId\" = :'workspace'::uuid \
           AND \"fieldMetadataId\" = :'field'::uuid \
         ORDER BY position, \"universalIdentifier\"",
        {"workspace": workspace_id, "field": field["id"]},
    )
    if rows:
        return rows.splitlines()
    raw = field.get("options")
    if isinstance(raw, list):
        return [entry["value"] for entry in raw if isinstance(entry, dict) and isinstance(entry.get("value"), str)]
    if isinstance(raw, dict):
        return [entry["value"] for entry in raw.values() if isinstance(entry, dict) and isinstance(entry.get("value"), str)]
    return []


def create_test_field(token, person_id, suffix, field_type, options=None):
    field = {
        "objectMetadataId": person_id,
        "name": f"validationProbe{field_type.title().replace('_', '')}{suffix}",
        "label": f"Validation probe {field_type.lower()} {suffix}",
        "type": field_type,
        "isNullable": True,
    }
    if options is not None:
        field["options"] = options
    response = metadata_graphql(
        "mutation CreateValidationProbe($input: JSON!) { createOneField(input: $input) { id name type } }",
        {"input": {"field": field}},
        token,
    )
    node = require_no_errors(response, f"create {field_type} test field").get("createOneField") or {}
    if not node.get("id"):
        raise RuntimeError(f"create {field_type} test field returned no id")
    return node


def delete_test_field(token, field_id):
    response = metadata_graphql(
        "mutation DeleteValidationProbe($input: JSON!) { deleteOneField(input: $input) { id } }",
        {"input": {"id": field_id}},
        token,
    )
    require_no_errors(response, "delete test-created field")


def invalid_value(field_type):
    return INVALID_VALUES[field_type]


def valid_value(field, workspace_id, company_id):
    field_type = field["type"]
    options = option_values(field, workspace_id)
    if field_type in {"SELECT", "RATING", "MULTI_SELECT"} and not options:
        raise RuntimeError(f"No real option values for {field_type} field {field['name']}")
    if field_type == "ACTOR":
        return {"source": "API", "name": "Validation probe"}
    if field_type == "ADDRESS":
        return {"addressCity": "Validation probe"}
    if field_type == "ARRAY":
        return ["Validation probe"]
    if field_type == "BOOLEAN":
        return True
    if field_type == "CURRENCY":
        return {"amountMicros": "1250000", "currencyCode": "USD"}
    if field_type == "DATE":
        return "2026-11-30"
    if field_type == "DATE_TIME":
        return "2026-11-30T12:34:56Z"
    if field_type == "EMAILS":
        return {"primaryEmail": "validation-probe@example.com"}
    if field_type == "FILES":
        return [
            {"fileId": str(uuid.uuid4()), "label": f"validation-probe-{index}.txt"}
            for index in range(files_limit(field))
        ]
    if field_type == "FULL_NAME":
        return {"firstName": "Validation", "lastName": "Probe"}
    if field_type == "LINKS":
        return {"primaryLinkUrl": "https://example.com"}
    if field_type == "MULTI_SELECT":
        return [options[0]]
    if field_type == "NUMBER":
        return 1.7976931348623157e308
    if field_type == "NUMERIC":
        return "12.5"
    if field_type == "PHONES":
        return {"primaryPhoneNumber": "+12025550123"}
    if field_type == "POSITION":
        return 1
    if field_type == "RATING":
        return options[0]
    if field_type == "RAW_JSON":
        return {"valid": True}
    if field_type in {"RELATION", "MORPH_RELATION"}:
        if field.get("settings", {}).get("relationType") == "ONE_TO_MANY":
            return None
        return {"connect": {"where": {"id": company_id}}}
    if field_type == "RICH_TEXT":
        return {"markdown": "Validation probe"}
    if field_type == "SELECT":
        return options[0]
    if field_type == "TEXT":
        return "x" * 65536
    if field_type == "UUID":
        return str(uuid.uuid4())
    return None


def record_mutation(token, operation, object_name, data, record_id=None):
    root = f"{operation}{pascal_case(object_name)}"
    if operation == "create":
        query = f"mutation Probe($data: JSON!) {{ {root}(data: $data) {{ id }} }}"
        variables = {"data": data}
    else:
        query = f"mutation Probe($id: UUID!, $data: JSON!) {{ {root}(id: $id, data: $data) {{ id }} }}"
        variables = {"id": record_id, "data": data}
    return graphql(query, variables, token)


def destroy_record(token, object_name, record_id):
    root = f"destroy{pascal_case(object_name)}"
    return graphql(
        f"mutation Cleanup($id: UUID!) {{ {root}(id: $id) {{ id }} }}",
        {"id": record_id},
        token,
    )


def rest_request(method, path, body, token):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    payload = None if body is None else json.dumps(body, separators=(",", ":")).encode()
    request_value = urllib.request.Request(
        f"{BASE_URL.rstrip('/')}/rest{path}",
        data=payload,
        headers=headers,
        method=method,
    )
    try:
        with urllib.request.urlopen(request_value, timeout=20) as response:
            return response.status, json.loads(response.read() or b"{}")
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except json.JSONDecodeError:
            raise RuntimeError(f"REST HTTP {error.code}: {raw}") from error


OPTION_TYPES = {"SELECT", "RATING", "MULTI_SELECT"}

ROUND_TRIP_OBJECTS = {"person", "company"}

ROUND_TRIP_PROBE_TYPES = (
    "ACTOR",
    "ARRAY",
    "BOOLEAN",
    "NUMBER",
    "NUMERIC",
    "RAW_JSON",
    "RICH_TEXT",
    "SELECT",
    "UUID",
)


def probe_options(field_type):
    if field_type not in OPTION_TYPES:
        return None
    values = {
        "SELECT": ["PROBE_ALPHA", "PROBE_BETA"],
        "RATING": ["PROBE_LOW", "PROBE_HIGH"],
        "MULTI_SELECT": ["PROBE_ONE", "PROBE_TWO"],
    }[field_type]
    return [
        {"value": value, "label": value.title(), "color": "blue", "position": position}
        for position, value in enumerate(values)
    ]


def alternate_value(field, value, workspace_id):
    field_type = field["type"]
    if field_type in OPTION_TYPES:
        options = option_values(field, workspace_id)
        if field_type == "MULTI_SELECT":
            return options[:2] if len(options) > 1 else value
        return options[1] if len(options) > 1 else value
    if field_type == "TEXT":
        return f"{value}2"
    if field_type in {"NUMBER", "POSITION"}:
        return 3
    if field_type == "NUMERIC":
        return "7.5"
    if field_type == "BOOLEAN":
        return False
    if field_type == "DATE":
        return "2026-12-01"
    if field_type == "DATE_TIME":
        return "2026-12-01T12:34:56Z"
    if field_type == "UUID":
        return str(uuid.uuid4())
    if field_type == "RICH_TEXT":
        return {"markdown": "Validation probe alternate"}
    if field_type == "FULL_NAME":
        return {"firstName": "Validation", "lastName": "Alternate"}
    if field_type == "EMAILS":
        return {"primaryEmail": "validation-alternate@example.com"}
    if field_type == "PHONES":
        return {"primaryPhoneNumber": "+12025550999"}
    if field_type == "LINKS":
        return {"primaryLinkUrl": "https://alternate.example.com"}
    if field_type == "ADDRESS":
        return {"addressCity": "Validation alternate"}
    if field_type == "CURRENCY":
        return {"amountMicros": "2500000", "currencyCode": "USD"}
    if field_type == "ARRAY":
        return ["Validation probe", "Validation probe alternate"]
    if field_type == "RAW_JSON":
        return {"valid": True, "alternate": 1}
    if field_type == "ACTOR":
        return {"source": "API", "name": "Validation probe alternate"}
    if field_type == "FILES":
        return [
            {"fileId": str(uuid.uuid4()), "label": f"validation-probe-alt-{index}.txt"}
            for index in range(files_limit(field))
        ]
    return value


def object_seed(fields, object_name, suffix):
    name_field = next(
        (field for field in fields if field["object"] == object_name and field["name"] == "name"),
        None,
    )
    marker = f"Rest probe {suffix}"
    if name_field is None:
        return {}
    if name_field["type"] == "FULL_NAME":
        return {"name": {"firstName": "Rest", "lastName": marker}}
    if name_field["type"] == "CURRENCY":
        return {"name": {"amountMicros": "1", "currencyCode": "USD"}}
    if name_field["type"] in {"TEXT", "NUMERIC"}:
        return {"name": marker}
    return {}


def connect_target_id(value):
    if not isinstance(value, dict):
        return None
    connect = value.get("connect")
    if not isinstance(connect, dict):
        return None
    where = connect.get("where")
    if isinstance(where, dict):
        return where.get("id")
    return connect.get("id")


def rest_read(token, object_name, record_id):
    status, body = rest_request("GET", f"/{object_name}/{record_id}?depth=1", None, token)
    if status != 200:
        raise RuntimeError(f"REST read of {object_name} failed: {json.dumps(body, sort_keys=True)}")
    return (body.get("data") or {}).get(object_name) or {}


def same_value(left, right):
    return json.dumps(left, sort_keys=True) == json.dumps(right, sort_keys=True)


def graphql_read(token, object_name, record_id, selection):
    response = graphql(
        f"query Probe($f: JSON!) {{ {object_name}(filter: $f) {{ id {selection} }} }}",
        {"f": {"id": {"eq": record_id}}},
        token,
    )
    errors = response.get("errors") or []
    if errors:
        raise RuntimeError(f"GraphQL read of {object_name} failed: {json.dumps(errors[0], sort_keys=True)}")
    return (response.get("data") or {}).get(object_name) or {}


def relation_types(field):
    return field["type"] in {"RELATION", "MORPH_RELATION"}


def graphql_selection(field, value):
    if relation_types(field):
        return f"{field['name']} {{ id }}"
    if isinstance(value, dict):
        return f"{field['name']} {{ {' '.join(sorted(value))} }}"
    return field["name"]


def expected_value(field, value):
    if field["type"] != "LINKS" or field.get("settings", {}).get("type") != "domain":
        return value
    return {
        key: (urlsplit(item).hostname or item) if key.endswith("Url") else item
        for key, item in value.items()
    }


def readback_matches(field, actual, expected, company_id):
    expected = expected_value(field, expected)
    if relation_types(field):
        if isinstance(actual, dict):
            return actual.get("id") == company_id
        return actual == company_id
    if isinstance(expected, dict) and set(expected) == {"connect"}:
        return True
    if isinstance(expected, dict) and isinstance(actual, dict):
        return all(same_value(actual.get(key), want) for key, want in expected.items())
    return same_value(actual, expected)


def files_limit(field):
    limit = field.get("settings", {}).get("maxNumberOfValues")
    return limit if isinstance(limit, int) and limit > 0 else 1


def round_trip_candidates(fields, field_type, object_names, company_only_relations):
    candidates = [
        field
        for field in fields
        if field["type"] == field_type
        and not field["sideEffect"]
        and field["object"] in ROUND_TRIP_OBJECTS
    ]
    if company_only_relations:
        candidates = [
            field
            for field in candidates
            if field_type not in {"RELATION", "MORPH_RELATION"}
            or object_names.get(field.get("targetId")) == "company"
        ]
    candidates.sort(
        key=lambda field: (
            field.get("settings", {}).get("relationType") == "ONE_TO_MANY",
            field["object"],
            field["name"],
        )
    )
    return candidates


def check_graphql_round_trip(token, fields, workspace_id, company_id, suffix):
    object_names = {field["objectId"]: field["object"] for field in fields}
    tested = {}
    for field_type in sorted(INVALID_VALUES):
        if field_type == "TS_VECTOR":
            continue
        candidates = round_trip_candidates(fields, field_type, object_names, True)
        if not candidates:
            continue
        field = candidates[0]
        value = valid_value(field, workspace_id, company_id)
        if value is None:
            continue
        record = dict(object_seed(fields, field["object"], suffix))
        field_key = field["name"]
        record[field_key] = value
        created = require_no_errors(
            record_mutation(token, "create", field["object"], record),
            f"GraphQL create with a valid {field_type} value",
        )
        create_key = "create" + pascal_case(field["object"])
        selection = graphql_selection(field, value)
        alternate = alternate_value(field, value, workspace_id)
        alternate_selection = graphql_selection(field, alternate)
        record_id = (created.get(create_key) or {}).get("id")
        if not record_id:
            raise RuntimeError(f"GraphQL {field_type} create returned no id")
        try:
            read_back = graphql_read(token, field["object"], record_id, selection).get(field_key)
            if not readback_matches(field, read_back, value, company_id):
                raise RuntimeError(
                    f"GraphQL readback lost {field_type}: sent {json.dumps(value, sort_keys=True)} "
                    f"got {json.dumps(read_back, sort_keys=True)}"
                )
            require_no_errors(
                record_mutation(token, "update", field["object"], {field_key: alternate}, record_id),
                f"GraphQL update with a valid {field_type} value",
            )
            updated = graphql_read(
                token, field["object"], record_id, alternate_selection
            ).get(field_key)
            if not readback_matches(field, updated, alternate, company_id):
                raise RuntimeError(
                    f"GraphQL update did not persist {field_type}: sent "
                    f"{json.dumps(alternate, sort_keys=True)} got {json.dumps(updated, sort_keys=True)}"
                )
            tested[field_type] = "updated" if not same_value(alternate, value) else "persisted"
        finally:
            destroy_record(token, field["object"], record_id)
    return tested


def check_rest_invalid_fields(token, fields):
    rejected = set()
    for field_type, bad_value in INVALID_VALUES.items():
        candidates = [field for field in fields if field["type"] == field_type]
        if not candidates:
            continue
        candidates.sort(key=lambda field: (field["sideEffect"], field["object"], field["name"]))
        field = candidates[0]
        status, body = rest_request("POST", f"/{field['object']}", {field["name"]: bad_value}, token)
        if status == 201:
            raise RuntimeError(f"REST accepted an invalid {field_type} value: {json.dumps(bad_value)}")
        if status != 400:
            raise RuntimeError(f"Unexpected REST {field_type} status {status}: {json.dumps(body, sort_keys=True)}")
        if field["name"] not in " ".join(body.get("messages") or []):
            raise RuntimeError(f"REST {field_type} error lost the field name: {json.dumps(body, sort_keys=True)}")
        rejected.add(field_type)
    if rejected != set(INVALID_VALUES):
        raise RuntimeError(f"REST did not exercise every field type: {sorted(set(INVALID_VALUES) - rejected)}")
    return rejected


def check_rest_round_trip(token, fields, workspace_id, company_id, suffix):
    object_names = {field["objectId"]: field["object"] for field in fields}
    tested = {}
    for field_type in sorted(INVALID_VALUES):
        if field_type == "TS_VECTOR":
            continue
        candidates = round_trip_candidates(fields, field_type, object_names, True)
        if not candidates:
            continue
        field = candidates[0]
        value = valid_value(field, workspace_id, company_id)
        if value is None:
            continue
        record = dict(object_seed(fields, field["object"], suffix))
        field_key = field["name"]
        record[field_key] = value
        status, body = rest_request("POST", f"/{field['object']}", record, token)
        if status != 201:
            raise RuntimeError(
                f"REST create rejected a valid {field_type} value: {json.dumps(body, sort_keys=True)}"
            )
        create_key = "create" + pascal_case(field["object"])
        node = (body.get("data") or {}).get(create_key) or {}
        record_id = node.get("id")
        if not record_id:
            raise RuntimeError(f"REST {field_type} create returned no id: {json.dumps(body, sort_keys=True)}")
        try:
            created = rest_read(token, field["object"], record_id)
            read_back = created.get(field_key)
            if not readback_matches(field, read_back, value, company_id):
                raise RuntimeError(
                    f"REST readback lost {field_type}: sent {json.dumps(value, sort_keys=True)} "
                    f"got {json.dumps(read_back, sort_keys=True)}"
                )
            if relation_types(field) and created.get(f"{field_key}Id") != connect_target_id(value):
                raise RuntimeError(
                    f"REST readback lost the flat relation id for {field_type}: "
                    f"{json.dumps(created.get(f'{field_key}Id'), sort_keys=True)}"
                )
            alternate = alternate_value(field, value, workspace_id)
            status, body = rest_request(
                "PATCH", f"/{field['object']}/{record_id}", {"data": {field_key: alternate}}, token
            )
            if status != 200:
                raise RuntimeError(
                    f"REST update rejected a valid {field_type} value: {json.dumps(body, sort_keys=True)}"
                )
            updated_record = rest_read(token, field["object"], record_id)
            updated = updated_record.get(field_key)
            if relation_types(field) and updated_record.get(f"{field_key}Id") != connect_target_id(alternate):
                raise RuntimeError(
                    f"REST update lost the flat relation id for {field_type}: "
                    f"{json.dumps(updated_record.get(f'{field_key}Id'), sort_keys=True)}"
                )
            if not readback_matches(field, updated, alternate, company_id):
                raise RuntimeError(
                    f"REST update did not persist {field_type}: sent "
                    f"{json.dumps(alternate, sort_keys=True)} got {json.dumps(updated, sort_keys=True)}"
                )
            tested[field_type] = "updated" if not same_value(alternate, value) else "persisted"
        finally:
            rest_request("DELETE", f"/{field['object']}/{record_id}", None, token)
    return tested


def check_rest_custom_rule(token, workspace_id, rule):
    first_name = f"RestRule{rule['suffix']}"
    status, body = rest_request(
        "POST",
        "/person",
        {"name": {"firstName": first_name, "lastName": "Rule"}, "jobTitle": "RuleTrip"},
        token,
    )
    if status != 400:
        raise RuntimeError(f"REST custom rule returned status {status}: {json.dumps(body, sort_keys=True)}")
    if body.get("code") != "VALIDATION_RULE_VIOLATION":
        raise RuntimeError(f"REST custom rule lost its code: {json.dumps(body, sort_keys=True)}")
    if "Job title must not be RuleTrip" not in (body.get("messages") or []):
        raise RuntimeError(f"REST custom rule lost its message: {json.dumps(body, sort_keys=True)}")
    violations = body.get("validationRuleViolations") or []
    if len(violations) != 1 or violations[0].get("ruleId") != rule["ruleId"]:
        raise RuntimeError(f"REST custom rule violations are wrong: {json.dumps(body, sort_keys=True)}")
    if violations[0].get("fieldMetadataId") != rule["fieldId"]:
        raise RuntimeError(f"REST custom rule field identity is wrong: {json.dumps(violations[0], sort_keys=True)}")
    schema_name = psql(
        "SELECT \"databaseSchema\" FROM core.\"workspace\" WHERE id = :'workspace'::uuid",
        {"workspace": workspace_id},
    ).strip()
    if not re.fullmatch(r"[A-Za-z0-9_]+", schema_name):
        raise RuntimeError("Workspace schema name is not a safe identifier")
    leftovers = psql(
        f"SELECT count(*) FROM \"{schema_name}\".\"person\" WHERE \"nameFirstName\" = :'first_name'",
        {"first_name": first_name},
    )
    if leftovers.strip() != "0":
        raise RuntimeError("The REST rule rejection left its record in the database")
    return "passed"


def check_invalid_fields(token, fields, workspace_id):
    tested = set()
    for field_type, bad_value in INVALID_VALUES.items():
        candidates = [field for field in fields if field["type"] == field_type]
        candidates.sort(key=lambda field: (field["sideEffect"], field["object"], field["name"]))
        if not candidates:
            raise RuntimeError(f"No live metadata field for field type {field_type}")
        field = candidates[0]
        response = record_mutation(token, "create", field["object"], {field["name"]: bad_value})
        errors = response.get("errors") or []
        if not errors:
            raise RuntimeError(f"Invalid {field_type} input was accepted by the live record API")
        error = errors[0]
        extensions = error.get("extensions") or {}
        if extensions.get("code") != "BAD_USER_INPUT" or extensions.get("subCode") != "INVALID_ARGS_DATA":
            raise RuntimeError(f"Unexpected {field_type} error payload: {json.dumps(error, sort_keys=True)}")
        if "userFriendlyMessage" not in extensions:
            raise RuntimeError(f"Missing userFriendlyMessage for {field_type}: {json.dumps(error, sort_keys=True)}")
        if field["name"] not in error.get("message", ""):
            raise RuntimeError(f"Missing field name for {field_type}: {json.dumps(error, sort_keys=True)}")
        tested.add(field_type)
    if tested != set(INVALID_VALUES):
        raise RuntimeError(f"Not all field types were exercised: {sorted(set(INVALID_VALUES) - tested)}")
    return tested


def check_valid_fields(token, fields, workspace_id, company_id):
    tested = set()
    missing_id = str(uuid.uuid4())
    object_names = {field["objectId"]: field["object"] for field in fields}

    def targets_company(field):
        return object_names.get(field.get("targetId")) == "company"

    for field_type in sorted(INVALID_VALUES):
        candidates = [field for field in fields if field["type"] == field_type]
        if not candidates:
            continue
        candidates.sort(
            key=lambda field: (
                field["sideEffect"],
                field.get("settings", {}).get("relationType") == "ONE_TO_MANY",
                field_type in {"RELATION", "MORPH_RELATION"} and not targets_company(field),
                field["object"],
                field["name"],
            )
        )
        field = candidates[0]
        if field_type == "TS_VECTOR":
            continue
        value = valid_value(field, workspace_id, company_id)
        if value is None:
            continue
        response = record_mutation(token, "update", field["object"], {field["name"]: value}, missing_id)
        errors = response.get("errors") or []
        if errors:
            extensions = errors[0].get("extensions") or {}
            if extensions.get("subCode") == "INVALID_ARGS_DATA":
                raise RuntimeError(f"Valid {field_type} input was rejected: {json.dumps(errors[0], sort_keys=True)}")
        tested.add(field_type)
    return tested


def seed_custom_rule(workspace_id, suffix):
    object_row = psql(
        "SELECT o.id::text, o.\"applicationId\"::text, f.id::text, \
         f.\"universalIdentifier\"::text FROM core.\"objectMetadata\" o \
         JOIN core.\"fieldMetadata\" f ON f.\"objectMetadataId\" = o.id \
         WHERE o.\"workspaceId\" = :'workspace'::uuid AND o.\"nameSingular\" = 'person' \
         AND f.name = 'jobTitle' LIMIT 1",
        {"workspace": workspace_id},
    )
    if not object_row:
        raise RuntimeError("The live workspace has no person.jobTitle field")
    object_id, application_id, error_field_id, field_universal_id = object_row.split("\t")
    rule_id = str(uuid.uuid4())
    universal_id = str(uuid.uuid4())
    psql(
        "INSERT INTO core.\"validationRule\" \
         (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \
          \"objectMetadataId\", \"errorFieldMetadataId\", name, expression, bindings, \
          message, \"isActive\") \
         VALUES (:'rule'::uuid, :'universal'::uuid, :'application'::uuid, :'workspace'::uuid, \
                 :'object'::uuid, :'error_field'::uuid, :'name', \
                 'jobTitle != ''RuleTrip''', :'bindings'::jsonb, :'message', true)",
        {
            "rule": rule_id,
            "universal": universal_id,
            "application": application_id,
            "workspace": workspace_id,
            "object": object_id,
            "error_field": error_field_id,
            "name": f"Live validation rule {suffix}",
            "bindings": json.dumps({"jobTitle": field_universal_id}),
            "message": "Job title must not be RuleTrip",
        },
    )
    return {
        "ruleId": rule_id,
        "fieldId": error_field_id,
        "personObjectId": object_id,
        "suffix": suffix,
    }


def check_custom_rule(token, workspace_id, rule):
    created_id = None
    first_name = f"Validation{rule['suffix']}"
    try:
        response = record_mutation(
            token,
            "create",
            "person",
            {
                "name": {"firstName": first_name, "lastName": "Rule"},
                "jobTitle": "RuleTrip",
            },
        )
        errors = response.get("errors") or []
        if not errors:
            created_id = response.get("data", {}).get("createPerson", {}).get("id")
            raise RuntimeError("Custom validation rule allowed its failing record")
        error = errors[0]
        extensions = error.get("extensions") or {}
        if extensions.get("code") != "BAD_USER_INPUT":
            raise RuntimeError(f"Custom rule returned the wrong GraphQL code: {json.dumps(error, sort_keys=True)}")
        if extensions.get("subCode") != "VALIDATION_RULE_VIOLATION":
            raise RuntimeError(f"Custom rule returned the wrong subCode: {json.dumps(error, sort_keys=True)}")
        if extensions.get("userFriendlyMessage") != "Job title must not be RuleTrip":
            raise RuntimeError(f"Custom rule returned the wrong friendly message: {json.dumps(error, sort_keys=True)}")
        violations = extensions.get("validationRuleViolations")
        if not isinstance(violations, list) or len(violations) != 1:
            raise RuntimeError(f"Custom rule violation extension is missing: {json.dumps(error, sort_keys=True)}")
        violation = violations[0]
        if violation.get("ruleId") != rule["ruleId"] or violation.get("fieldMetadataId") != rule["fieldId"]:
            raise RuntimeError(f"Custom rule field identity is wrong: {json.dumps(violation, sort_keys=True)}")
        if violation.get("inputIndex") != 0 or violation.get("message") != "Job title must not be RuleTrip":
            raise RuntimeError(f"Custom rule input details are wrong: {json.dumps(violation, sort_keys=True)}")
        created_id = violation.get("recordId")
        schema_name = psql(
            "SELECT \"databaseSchema\" FROM core.\"workspace\" WHERE id = :'workspace'::uuid",
            {"workspace": workspace_id},
        ).strip()
        if not re.fullmatch(r"[A-Za-z0-9_]+", schema_name):
            raise RuntimeError("Workspace schema name is not a safe identifier")
        persisted = psql(
            f"SELECT count(*) FROM \"{schema_name}\".\"person\" WHERE id = :'record'::uuid",
            {"record": created_id},
        )
        if persisted.strip() != "0":
            raise RuntimeError("A validation-rule rejection left its record in the database")
    finally:
        if created_id:
            destroy_record(token, "person", created_id)
        schema_name = psql(
            "SELECT \"databaseSchema\" FROM core.\"workspace\" WHERE id = :'workspace'::uuid",
            {"workspace": workspace_id},
        ).strip()
        if re.fullmatch(r"[A-Za-z0-9_]+", schema_name):
            remaining_ids = psql(
                f"SELECT id::text FROM \"{schema_name}\".\"person\" \
                 WHERE \"nameFirstName\" = :'first_name' AND \"nameLastName\" = 'Rule'",
                {"first_name": first_name},
            )
            for record_id in remaining_ids.splitlines():
                destroy_record(token, "person", record_id)


def delete_custom_rule(rule):
    psql(
        "DELETE FROM core.\"validationRule\" WHERE id = :'rule'::uuid",
        {"rule": rule["ruleId"]},
    )


def main():
    state = json.loads(STATE_PATH.read_text())
    token = login(state)
    if DB_NAME == "twenty_ref":
        raise RuntimeError("The live test must use an isolated database copied from the reference")
    fields = load_fields(state["workspaceId"])
    missing_types = set(INVALID_VALUES) - {field["type"] for field in fields}
    person = next(field for field in fields if field["object"] == "person")
    suffix = uuid.uuid4().hex[:8]
    created_fields = []
    custom_rule = None
    try:
        custom_rule = seed_custom_rule(state["workspaceId"], suffix)
        for field_type in sorted(missing_types):
            if field_type not in {"DATE", "MULTI_SELECT", "RATING"}:
                raise RuntimeError(f"No live field exists for required type {field_type}")
            created_fields.append(
                create_test_field(token, person["objectId"], suffix, field_type, probe_options(field_type))
            )
        fields = load_fields(state["workspaceId"])
        covered = {
            field["type"]
            for field in fields
            if not field["sideEffect"] and field["object"] in ROUND_TRIP_OBJECTS
        }
        for field_type in sorted(set(ROUND_TRIP_PROBE_TYPES) - covered):
            created_fields.append(
                create_test_field(token, person["objectId"], suffix, field_type, probe_options(field_type))
            )
        fields = load_fields(state["workspaceId"])
        invalid_tested = check_invalid_fields(token, fields, state["workspaceId"])
        company_id = next(iter(state.get("companyIds") or []), str(uuid.uuid4()))
        accepted_tested = check_valid_fields(token, fields, state["workspaceId"], company_id)
        graphql_round_trip = check_graphql_round_trip(
            token, fields, state["workspaceId"], company_id, suffix
        )
        check_custom_rule(token, state["workspaceId"], custom_rule)
        rest_rejected = check_rest_invalid_fields(token, fields)
        rest_round_trip = check_rest_round_trip(
            token, fields, state["workspaceId"], company_id, suffix
        )
        rest_rule = check_rest_custom_rule(token, state["workspaceId"], custom_rule)
        print(json.dumps({
            "invalidFieldTypes": sorted(invalid_tested),
            "acceptedFieldTypes": sorted(accepted_tested),
            "graphqlRoundTrip": graphql_round_trip,
            "customRule": "passed",
            "restInvalidFieldTypes": sorted(rest_rejected),
            "restRoundTrip": rest_round_trip,
            "restCustomRule": rest_rule,
        }, sort_keys=True))
    finally:
        if custom_rule is not None:
            delete_custom_rule(custom_rule)
        for field in reversed(created_fields):
            delete_test_field(token, field["id"])


if __name__ == "__main__":
    main()
