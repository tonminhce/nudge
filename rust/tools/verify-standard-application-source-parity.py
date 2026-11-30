import argparse
import glob
import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from ts_value_loader import Parser
from ts_value_loader import Repository

SERVER_UTILS = (
    "packages/twenty-server/src/engine/workspace-manager/twenty-standard-application/utils"
)
SERVER_CONSTANTS = (
    "packages/twenty-server/src/engine/workspace-manager/twenty-standard-application/constants"
)
OBJECT_BUILDER_ORDER_RE = re.compile(r"^  ([A-Za-z][A-Za-z0-9]*): \(", re.M)
STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER = (
    "20202020-64aa-4b6f-b003-9c74b97cee20"
)
TIMELINE_SOURCES_PATH = (
    "packages/twenty-server/src/engine/metadata-modules/timeline-activity-type/"
    "constants/standard-timeline-activity-type-definitions.constant.ts"
)
PAGE_LAYOUT_IDENTIFIERS_PATH = (
    "packages/twenty-shared/src/metadata/constants/"
    "standard-page-layout-universal-identifiers.constant.ts"
)
PAGE_LAYOUT_CONFIG_DIR = (
    "packages/twenty-server/src/engine/workspace-manager/twenty-standard-application/"
    "utils/page-layout-config"
)
REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFINITIONS_PATH = os.path.join(
    REPO_ROOT, "crates", "server", "src", "standard_application", "definitions.rs"
)
CORE_SQL_PATH = os.path.join(REPO_ROOT, "baseline", "core-2.61.0.sql")
GENERATOR_PATH = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "generate-standard-application-content.py",
)
LAYOUT_TEMPLATE_PATH = (
    "packages/twenty-server/src/engine/workspace-manager/twenty-standard-application/"
    "constants/standard-page-layout-tabs.template.ts"
)
SHARED_TYPES_PATH = "packages/twenty-shared/src/types/index.ts"
FIELD_DISPLAY_MODE_PATH = (
    "packages/twenty-server/src/engine/metadata-modules/page-layout-widget/"
    "enums/field-display-mode.enum.ts"
)
DASHBOARD_WIDGET_SOURCE_PATH = (
    "packages/twenty-server/src/engine/workspace-manager/twenty-standard-application/"
    "utils/page-layout-widget/compute-my-first-dashboard-widgets.util.ts"
)
WIDGET_MAPS_SOURCE_PATH = (
    "packages/twenty-server/src/engine/workspace-manager/twenty-standard-application/"
    "utils/page-layout-widget/build-standard-flat-page-layout-widget-metadata-maps.util.ts"
)
DEFAULT_LEGACY_GRID_POSITION = {
    "row": 0,
    "column": 0,
    "rowSpan": 1,
    "columnSpan": 12,
}
NESTED_MARKER_RE = re.compile(
    r"@@nudge:([A-Za-z]+):([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})@@"
)
NESTED_REFERENCE_TABLES_RE = re.compile(
    r"NESTED_REFERENCE_TABLES: &\[\&str\] = &\[(.*?)\];", re.S
)
RECORD_FORM_ELIGIBLE_FIELD_TYPES = (
    "ADDRESS",
    "ARRAY",
    "BOOLEAN",
    "CURRENCY",
    "DATE",
    "DATE_TIME",
    "EMAILS",
    "FILES",
    "FULL_NAME",
    "LINKS",
    "MORPH_RELATION",
    "MULTI_SELECT",
    "NUMBER",
    "PHONES",
    "RAW_JSON",
    "RELATION",
    "RICH_TEXT",
    "SELECT",
    "TEXT",
    "UUID",
)


class ParityRepository(Repository):
    def evaluate_call(self, node, scope):
        callee = node[1]
        if (
            callee[0] == "member"
            and callee[1] == ("ident", "JSON")
            and callee[2] == "stringify"
        ):
            value = self.evaluate(node[2][0], scope)
            return json.dumps(value, separators=(",", ":"))
        return super().evaluate_call(node, scope)


def nested_marker(value, metadata_name):
    if not isinstance(value, str):
        return None
    match = NESTED_MARKER_RE.fullmatch(value.strip())
    if match is None or match.group(1) != metadata_name:
        return None
    return match.group(2)


def deterministic_uuid(entity_namespace, value, application=STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER):
    import uuid

    return str(uuid.uuid5(uuid.UUID(application), "%s:%s" % (entity_namespace, value)))


def object_builder_order(repository):
    path = SERVER_UTILS + "/object-metadata/create-standard-flat-object-metadata.util.ts"
    repository.optional_load(path)
    with open(os.path.join(repository.root, path)) as handle:
        text = handle.read()
    marker = text.index("STANDARD_FLAT_OBJECT_METADATA_BUILDERS_BY_OBJECT_NAME")
    return OBJECT_BUILDER_ORDER_RE.findall(text[marker:])


def command_menu_item_rows(repository, objects, object_metadata):
    definitions = repository.load_module(
        SERVER_CONSTANTS + "/standard-command-menu-item.constant.ts"
    )["STANDARD_COMMAND_MENU_ITEMS"]
    rows = []
    for definition in definitions.values():
        rows.append(
            {
                "universalIdentifier": definition["universalIdentifier"],
                "label": definition.get("label"),
                "shortLabel": definition.get("shortLabel"),
                "icon": definition.get("icon"),
                "position": float(definition.get("position", 0)),
                "isPinned": bool(definition.get("isPinned", False)),
                "availabilityType": definition.get("availabilityType"),
                "conditionalAvailabilityExpression": definition.get(
                    "conditionalAvailabilityExpression"
                ),
                "conditionalPinnedExpression": definition.get(
                    "conditionalPinnedExpression"
                ),
                "engineComponentKey": definition.get("engineComponentKey"),
                "payload": definition.get("payload"),
                "hotKeys": definition.get("hotKeys"),
                "availabilityObjectMetadataUniversalIdentifier": definition.get(
                    "availabilityObjectMetadataUniversalIdentifier"
                ),
                "availabilityCoreObjectName": definition.get(
                    "availabilityCoreObjectName"
                ),
                "isActive": True,
                "isSystemSideEffect": False,
            }
        )
    by_name = {row["nameSingular"]: row for row in object_metadata}
    ordered = [
        by_name[name] for name in object_builder_order(repository) if name in by_name
    ]
    navigable = [
        row
        for row in ordered
        if "canReadObjectRecords" not in (row.get("disabledObjectPermissionActions") or [])
    ]
    navigable = sorted(navigable, key=lambda row: bool(row["isSystem"]))
    next_position = max(row["position"] for row in rows) + 1
    for row in navigable:
        rows.append(
            {
                "universalIdentifier": deterministic_uuid(
                    "commandMenuItem", "%s:navigation" % row["universalIdentifier"]
                ),
                "label": "Go to {objectLabelPlural}",
                "shortLabel": "{objectLabelPlural}",
                "icon": "{objectIcon}",
                "position": float(next_position),
                "isPinned": False,
                "availabilityType": "GLOBAL",
                "conditionalAvailabilityExpression": "targetObjectReadPermissions.%s"
                % row["nameSingular"],
                "conditionalPinnedExpression": None,
                "engineComponentKey": "NAVIGATION",
                "payload": None,
                "hotKeys": ["G", row["shortcut"]] if row.get("shortcut") else None,
                "availabilityObjectMetadataUniversalIdentifier": None,
                "availabilityCoreObjectName": None,
                "navigationTargetObjectMetadataUniversalIdentifier": row[
                    "universalIdentifier"
                ],
                "isActive": True,
                "isSystemSideEffect": True,
            }
        )
        next_position += 1
    return rows


def navigation_menu_item_rows(repository, objects, source_views):
    constants = repository.load_module(
        SERVER_CONSTANTS + "/standard-navigation-menu-item.constant.ts"
    )
    definitions = constants["STANDARD_NAVIGATION_MENU_ITEMS"]
    colors = constants["STANDARD_NAVIGATION_MENU_ITEM_DEFAULT_COLORS"]
    build_path = (
        SERVER_UTILS
        + "/navigation-menu-item/build-standard-flat-navigation-menu-item-maps.util.ts"
    )
    repository.optional_load(build_path)
    scope = repository.module_scopes[build_path]
    object_by_view = {
        row["universalIdentifier"]: objects[row["objectName"]]["universalIdentifier"]
        for row in source_views
    }
    rows = []

    def blank(row):
        row.setdefault("name", None)
        row.setdefault("icon", None)
        row.setdefault("color", None)
        row.setdefault("nativePageKey", None)
        row.setdefault("parentUniversalIdentifier", None)
        row.setdefault("targetObjectMetadataUniversalIdentifier", None)
        row.setdefault("viewId", None)
        row["isActive"] = True
        return row

    section = definitions["workspaceSection"]
    rows.append(
        blank(
            {
                "universalIdentifier": section["universalIdentifier"],
                "type": "SECTION",
                "name": section["name"],
                "position": float(section["position"]),
            }
        )
    )
    for name in scope["FLAT_NAVIGATION_MENU_ITEM_NAMES"]:
        definition = definitions[name]
        view_identifier = definition["viewUniversalIdentifier"]
        rows.append(
            blank(
                {
                    "universalIdentifier": definition["universalIdentifier"],
                    "type": definition["type"],
                    "position": float(definition["position"]),
                    "color": colors.get(name),
                    "parentUniversalIdentifier": section["universalIdentifier"],
                    "targetObjectMetadataUniversalIdentifier": object_by_view[
                        view_identifier
                    ],
                }
            )
        )
    for folder in scope["FOLDERS"]:
        folder_definition = definitions[folder["folderName"]]
        rows.append(
            blank(
                {
                    "universalIdentifier": folder_definition["universalIdentifier"],
                    "type": "FOLDER",
                    "name": folder_definition["name"],
                    "icon": folder_definition.get("icon"),
                    "position": float(folder_definition["position"]),
                    "color": colors.get(folder["folderName"]),
                    "parentUniversalIdentifier": section["universalIdentifier"],
                }
            )
        )
        for item_name in folder["itemNames"]:
            definition = definitions[item_name]
            native_page_key = definition.get("nativePageKey")
            view_identifier = definition.get("viewUniversalIdentifier")
            rows.append(
                blank(
                    {
                        "universalIdentifier": definition["universalIdentifier"],
                        "type": "NATIVE_PAGE" if native_page_key else "OBJECT",
                        "nativePageKey": native_page_key,
                        "position": float(definition["position"]),
                        "color": None if native_page_key else "gray",
                        "parentUniversalIdentifier": folder_definition[
                            "universalIdentifier"
                        ],
                        "targetObjectMetadataUniversalIdentifier": (
                            None
                            if view_identifier is None
                            else object_by_view[view_identifier]
                        ),
                    }
                )
            )
    return rows


def role_rows(repository):
    standard_role = repository.load_module(SERVER_CONSTANTS + "/standard-role.constant.ts")[
        "STANDARD_ROLE"
    ]
    calls = repository.extract_builder_calls(
        SERVER_UTILS + "/role-metadata/create-standard-flat-role-metadata.util.ts",
        "createStandardRoleFlatMetadata",
    )
    rows = []
    for call in calls:
        context = call["context"]
        row = dict(context)
        row["universalIdentifier"] = standard_role[context["roleName"]][
            "universalIdentifier"
        ]
        row["isSystemSideEffect"] = False
        row["canBeAssignedToApplications"] = False
        rows.append(row)
    return rows


def timeline_activity_type_rows(repository):
    repository.optional_load(TIMELINE_SOURCES_PATH)
    sources = repository.module_scopes[TIMELINE_SOURCES_PATH][
        "STANDARD_TIMELINE_ACTIVITY_TYPE_DEFINITION_SOURCES"
    ]
    rows = []
    for definition in sources:
        through = definition["emit"].get("through") or {}
        rows.append(
            {
                "universalIdentifier": definition["universalIdentifier"],
                "name": definition["name"],
                "label": definition["label"],
                "action": definition["emit"]["on"],
                "icon": definition["icon"],
                "frontComponentUniversalIdentifier": definition.get(
                    "frontComponentUniversalIdentifier"
                ),
                "objectUniversalIdentifier": definition["emit"][
                    "objectUniversalIdentifier"
                ],
                "targetRelationFieldUniversalIdentifier": through.get(
                    "relationFieldUniversalIdentifier"
                ),
                "triggerFieldUniversalIdentifiers": through.get(
                    "triggerFieldUniversalIdentifiers"
                ),
                "happensAtFieldUniversalIdentifier": through.get(
                    "happensAtFieldUniversalIdentifier"
                ),
                "replacesTimelineActivityTypeUniversalIdentifier": None,
                "isActive": True,
            }
        )
    return rows



def record_form_eligible(field):
    if field.get("isSystemSideEffect") or field.get("isSystem"):
        return False
    if not field.get("isActive") or not field.get("isUIEditable"):
        return False
    if field.get("name") == "id":
        return False
    if field.get("type") not in RECORD_FORM_ELIGIBLE_FIELD_TYPES:
        return False
    if field.get("type") in ("RELATION", "MORPH_RELATION"):
        settings = field.get("settings") or {}
        return settings.get("relationType") == "MANY_TO_ONE"
    return True


def record_form_rows(object_metadata, field_rows):
    fields_by_object = {}
    for field in field_rows:
        fields_by_object.setdefault(field.get("objectMetadataId"), []).append(field)

    layouts = []
    tabs = []
    widgets = []
    for obj in object_metadata:
        layout_identifier = deterministic_uuid(
            "pageLayout", "%s:RECORD_FORM" % obj["universalIdentifier"]
        )
        tab_identifier = deterministic_uuid(
            "pageLayoutTab", "%s:Fields" % layout_identifier
        )
        label_identifier = obj.get("labelIdentifierFieldMetadataId")
        eligible = [
            field
            for field in fields_by_object.get(obj["id"], [])
            if record_form_eligible(field)
        ]
        ordered = [field for field in eligible if field["id"] == label_identifier] + [
            field for field in eligible if field["id"] != label_identifier
        ]
        layouts.append(
            {
                "universalIdentifier": layout_identifier,
                "objectMetadataUniversalIdentifier": obj["universalIdentifier"],
                "name": "Creation Form",
                "type": "RECORD_FORM",
                "defaultTabToFocusOnMobileAndSidePanelUniversalIdentifier": None,
                "isFirstTabPinned": True,
                "isSystemSideEffect": True,
                "deletedAt": None,
            }
        )
        tabs.append(
            {
                "universalIdentifier": tab_identifier,
                "pageLayoutUniversalIdentifier": layout_identifier,
                "title": "Fields",
                "position": 10,
                "icon": "IconList",
                "layoutMode": "VERTICAL_LIST",
                "isActive": True,
                "isSystemSideEffect": True,
                "overrides": None,
                "deletedAt": None,
            }
        )
        for index, field in enumerate(ordered):
            widgets.append(
                {
                    "universalIdentifier": deterministic_uuid(
                        "pageLayoutWidget",
                        "%s:%s" % (tab_identifier, field["universalIdentifier"]),
                    ),
                    "pageLayoutTabUniversalIdentifier": tab_identifier,
                    "title": "",
                    "type": "FORM_FIELD",
                    "position": {"layoutMode": "VERTICAL_LIST", "index": index},
                    "gridPosition": dict(DEFAULT_LEGACY_GRID_POSITION),
                    "conditionalDisplay": None,
                    "conditionalAvailabilityExpression": None,
                    "objectMetadataUniversalIdentifier": obj["universalIdentifier"],
                    "isActive": True,
                    "isSystemSideEffect": True,
                    "overrides": None,
                    "deletedAt": None,
                    "configurationType": "FORM_FIELD",
                    "fieldMetadataUniversalIdentifier": field["universalIdentifier"],
                    "expectedConfiguration": {
                        "configurationType": ("value", "FORM_FIELD"),
                        "fieldMetadataId": (
                            "marker",
                            "fieldMetadata",
                            field["universalIdentifier"],
                        ),
                    },
                }
            )
    return layouts, tabs, widgets


def configuration_comparison(baseline_rows, derived_rows, field_by_identifier):
    derived_by_uid = {row["universalIdentifier"]: row for row in derived_rows}
    baseline_by_uid = {row["universalIdentifier"]: row for row in baseline_rows}
    mismatched = []
    for identifier in sorted(set(derived_by_uid) & set(baseline_by_uid)):
        derived = derived_by_uid[identifier]
        row = baseline_by_uid[identifier]
        configuration = row.get("configuration") or {}
        position = row.get("position") or {}
        field = field_by_identifier.get(
            nested_marker(configuration.get("fieldMetadataId"), "fieldMetadata")
        )
        if nested_marker(configuration.get("fieldMetadataId"), "fieldMetadata") != (
            derived["fieldMetadataUniversalIdentifier"]
        ):
            mismatched.append((identifier, "configuration.fieldMetadataId"))
        elif configuration.get("configurationType") != "FORM_FIELD":
            mismatched.append((identifier, "configurationType"))
        elif set(configuration) != {"configurationType", "fieldMetadataId"}:
            mismatched.append((identifier, sorted(configuration)))
        elif row.get("type") != "FORM_FIELD" or row.get("title") != "":
            mismatched.append((identifier, "type/title"))
        elif position.get("layoutMode") != "VERTICAL_LIST":
            mismatched.append((identifier, "position.layoutMode"))
        elif row["pageLayoutTabUniversalIdentifier"] != (
            derived["pageLayoutTabUniversalIdentifier"]
        ):
            mismatched.append((identifier, "pageLayoutTabUniversalIdentifier"))
        elif field is None or row.get("objectMetadataUniversalIdentifier") != (
            field_by_identifier[derived["fieldMetadataUniversalIdentifier"]][
                "objectUniversalIdentifier"
            ]
        ):
            mismatched.append((identifier, "objectMetadataUniversalIdentifier"))
    return {
        "table": "formFieldWidgetConfiguration",
        "sourceRows": len(derived_by_uid),
        "baselineRows": len(baseline_by_uid),
        "matchedInBaseline": len(set(derived_by_uid) & set(baseline_by_uid)),
        "missingFromBaseline": sorted(set(derived_by_uid) - set(baseline_by_uid)),
        "missingFromSource": sorted(set(baseline_by_uid) - set(derived_by_uid)),
        "danglingNestedIdentifiers": sorted(
            identifier
            for identifier in baseline_by_uid
            if nested_marker(
                (baseline_by_uid[identifier].get("configuration") or {}).get(
                    "fieldMetadataId"
                ),
                "fieldMetadata",
            )
            not in field_by_identifier
        ),
        "mismatchedColumns": sorted(mismatched),
    }


def rust_tokens(text):
    tokens = []
    index = 0
    length = len(text)
    while index < length:
        char = text[index]
        if char.isspace():
            index += 1
            continue
        if char == '"':
            index += 1
            buffer = []
            escaped = False
            while index < length:
                current = text[index]
                if escaped:
                    buffer.append(current)
                    escaped = False
                elif current == "\\":
                    buffer.append(current)
                    escaped = True
                elif current == '"':
                    index += 1
                    break
                else:
                    buffer.append(current)
                index += 1
            tokens.append("STR:" + "".join(buffer))
            continue
        if char in ",;":
            index += 1
            continue
        match = re.match(r"[A-Za-z0-9_]+", text[index:])
        if match is not None:
            tokens.append(match.group(0))
            index += match.end()
            continue
        tokens.append(char)
        index += 1
    return tokens


def tail_token(tokens):
    return tokens[-1] if tokens else "nothing"


def declared_nested_tables(text):
    tables = set()
    for block in NESTED_REFERENCE_TABLES_RE.findall(text):
        tables.update(re.findall(r'"([A-Za-z]+)"', block))
    return tables


def generated_definitions(baseline_path, definitions_path, core_sql_path, document):
    with tempfile.TemporaryDirectory() as workspace:
        generated_path = os.path.join(workspace, "definitions.rs")
        result = subprocess.run(
            [
                sys.executable,
                GENERATOR_PATH,
                "--content",
                baseline_path,
                "--core-sql",
                core_sql_path,
                "--output",
                generated_path,
            ],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            raise SystemExit(
                "the generator refused the baseline: %s" % result.stdout.strip()
            )
        with open(generated_path) as handle:
            generated = handle.read()
    with open(definitions_path) as handle:
        committed = handle.read()

    generated_tokens = rust_tokens(generated)
    committed_tokens = rust_tokens(committed)
    divergence = []
    for index, (left, right) in enumerate(zip(generated_tokens, committed_tokens)):
        if left != right:
            divergence = [index, left, right]
            break
    if not divergence and len(generated_tokens) != len(committed_tokens):
        divergence = [
            min(len(generated_tokens), len(committed_tokens)),
            "generated ends with %s" % tail_token(generated_tokens),
            "committed ends with %s" % tail_token(committed_tokens),
        ]

    nested = document.get("nestedIdentifiers", {})
    reference_identifiers = nested.get("referenceIdentifiers", [])
    declared = set(nested.get("markers", []))
    residual = sorted(
        identifier
        for identifier in reference_identifiers
        if identifier in committed or identifier.upper() in committed
    )
    found = set(
        "@@nudge:%s:%s@@" % (table, identifier)
        for table, identifier in NESTED_MARKER_RE.findall(committed)
    )
    declared_tables = declared_nested_tables(committed)
    marker_tables = {table for table, _ in NESTED_MARKER_RE.findall(committed)}

    return [
        {
            "table": "generatedDefinitions",
            "baselineRows": sum(len(rows) for rows in document["tables"].values()),
            "sourceRows": sum(len(rows) for rows in document["tables"].values()),
            "formattingDifferences": divergence,
            "residualIdentifiers": residual,
            "undeclaredMarkers": sorted(found - declared),
            "missingFromBaseline": sorted(declared - found),
            "missingFromSource": sorted(marker_tables - declared_tables),
            "extraInSource": sorted(declared_tables - marker_tables),
            "mismatchedColumns": [],
        }
    ]



def object_views(repository):
    module = repository.load_module(
        "packages/twenty-shared/src/metadata/constants/standard-object.constant.ts"
    )
    return module["STANDARD_OBJECTS"]


def build_args(calls):
    grouped = []
    for call in calls:
        grouped.append((call.get("objectName"), call.get("context")))
    return grouped


def view_rows(repository, objects):
    rows = []
    for path in sorted(glob.glob(os.path.join(repository.root, SERVER_UTILS, "view/compute-standard-*-views.util.ts"))):
        relative = os.path.relpath(path, repository.root)
        for object_name, context in build_args(
            repository.extract_builder_calls(relative, "createStandardViewFlatMetadata")
        ):
            definition = objects[object_name]["views"][context["viewName"]]
            fields = objects[object_name]["fields"]

            def field_uid(name):
                return None if name is None else fields[name]["universalIdentifier"]

            rows.append(
                {
                    "universalIdentifier": definition["universalIdentifier"],
                    "objectName": object_name,
                    "name": context["name"],
                    "type": context["type"],
                    "key": context.get("key"),
                    "icon": context.get("icon", ""),
                    "position": float(context["position"]),
                    "isCompact": bool(context.get("isCompact", False)),
                    "openRecordIn": context.get("openRecordIn", "SIDE_PANEL"),
                    "kanbanAggregateOperation": context.get(
                        "kanbanAggregateOperation", None
                    ),
                    "kanbanAggregateOperationFieldMetadataUniversalIdentifier": field_uid(
                        context.get("kanbanAggregateOperationFieldName")
                    ),
                    "mainGroupByFieldMetadataUniversalIdentifier": field_uid(
                        context.get("mainGroupByFieldName")
                    ),
                    "calendarFieldMetadataUniversalIdentifier": field_uid(
                        context.get("calendarFieldName")
                    ),
                    "calendarEndFieldMetadataUniversalIdentifier": field_uid(
                        context.get("calendarEndFieldName")
                    ),
                    "visibility": "WORKSPACE",
                    "groupLoadLimit": 8,
                    "shouldHideEmptyGroups": False,
                    "shouldDisplayGroupsAsTabs": False,
                    "isActive": True,
                    "isSystemSideEffect": context.get("key") == "INDEX"
                    or context.get("type") == "FIELDS_WIDGET",
                }
            )
    return rows


def view_field_rows(repository, objects, source_views):
    side_effect_by_view = {
        row["universalIdentifier"]: row["isSystemSideEffect"] for row in source_views
    }
    rows = []
    for path in sorted(
        glob.glob(
            os.path.join(
                repository.root, SERVER_UTILS, "view-field/compute-standard-*-view-fields.util.ts"
            )
        )
    ):
        relative = os.path.relpath(path, repository.root)
        for object_name, context in build_args(
            repository.extract_builder_calls(
                relative, "createStandardViewFieldFlatMetadata"
            )
        ):
            view = objects[object_name]["views"][context["viewName"]]
            groups = view.get("viewFieldGroups") or {}
            group_name = context.get("viewFieldGroupName")
            rows.append(
                {
                    "universalIdentifier": view["viewFields"][context["viewFieldName"]][
                        "universalIdentifier"
                    ],
                    "viewUniversalIdentifier": view["universalIdentifier"],
                    "fieldMetadataUniversalIdentifier": objects[object_name]["fields"][
                        context["fieldName"]
                    ]["universalIdentifier"],
                    "viewFieldGroupUniversalIdentifier": (
                        None
                        if group_name is None
                        else groups[group_name]["universalIdentifier"]
                    ),
                    "position": float(context["position"]),
                    "isVisible": context["isVisible"],
                    "size": int(context["size"]),
                    "aggregateOperation": context.get("aggregateOperation"),
                    "isActive": True,
                    "isCanonical": True,
                    "isSystemSideEffect": side_effect_by_view.get(
                        view["universalIdentifier"], True
                    ),
                }
            )
    return rows


def view_field_group_rows(repository, objects):
    rows = []
    for path in sorted(
        glob.glob(
            os.path.join(
                repository.root,
                SERVER_UTILS,
                "view-field-group/compute-standard-*-view-field-groups.util.ts",
            )
        )
    ):
        relative = os.path.relpath(path, repository.root)
        for object_name, context in build_args(
            repository.extract_builder_calls(
                relative, "createStandardViewFieldGroupFlatMetadata"
            )
        ):
            view = objects[object_name]["views"][context["viewName"]]
            rows.append(
                {
                    "universalIdentifier": view["viewFieldGroups"][
                        context["viewFieldGroupName"]
                    ]["universalIdentifier"],
                    "viewUniversalIdentifier": view["universalIdentifier"],
                    "name": context["name"],
                    "position": float(context["position"]),
                    "isVisible": context["isVisible"],
                    "isActive": True,
                    "isSystemSideEffect": True,
                }
            )
    return rows


def view_group_rows(repository, objects):
    rows = []
    for path in sorted(
        glob.glob(
            os.path.join(
                repository.root, SERVER_UTILS, "view-group/compute-standard-*-view-groups.util.ts"
            )
        )
    ):
        relative = os.path.relpath(path, repository.root)
        for object_name, context in build_args(
            repository.extract_builder_calls(relative, "createStandardViewGroupFlatMetadata")
        ):
            view = objects[object_name]["views"][context["viewName"]]
            rows.append(
                {
                    "universalIdentifier": view["viewGroups"][context["viewGroupName"]][
                        "universalIdentifier"
                    ],
                    "viewUniversalIdentifier": view["universalIdentifier"],
                    "isVisible": context["isVisible"],
                    "fieldValue": context["fieldValue"],
                    "position": float(context["position"]),
                }
            )
    return rows


def view_filter_rows(repository, objects):
    rows = []
    for path in sorted(
        glob.glob(
            os.path.join(
                repository.root,
                SERVER_UTILS,
                "view-filter/compute-standard-*-view-filters.util.ts",
            )
        )
    ):
        relative = os.path.relpath(path, repository.root)
        for object_name, context in build_args(
            repository.extract_builder_calls(relative, "createStandardViewFilterFlatMetadata")
        ):
            view = objects[object_name]["views"][context["viewName"]]
            target = context.get("relationTargetField")
            rows.append(
                {
                    "universalIdentifier": view["viewFilters"][
                        context["viewFilterName"]
                    ]["universalIdentifier"],
                    "viewUniversalIdentifier": view["universalIdentifier"],
                    "fieldMetadataUniversalIdentifier": objects[object_name]["fields"][
                        context["fieldName"]
                    ]["universalIdentifier"],
                    "viewFilterGroupUniversalIdentifier": None,
                    "operand": context["operand"],
                    "value": context["value"],
                    "subFieldName": context.get("subFieldName"),
                    "positionInViewFilterGroup": context.get("positionInViewFilterGroup"),
                    "relationTargetFieldMetadataUniversalIdentifier": (
                        None
                        if target is None
                        else objects[target["objectName"]]["fields"][target["fieldName"]][
                            "universalIdentifier"
                        ]
                    ),
                }
            )
    return rows



def tool_module(name):
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), name)
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def captured_tables():
    return list(tool_module("capture-standard-application-content.py").TABLES)


def require_captured_tables(baseline):
    absent = [table for table in captured_tables() if table not in baseline]
    if absent:
        raise SystemExit(
            "captured baseline has no %s table: re-capture the catalogue from the "
            "reference database before generating content" % ", ".join(absent)
        )


def gate_scope_gaps(report):
    covered = {entry["table"] for entry in report}
    return sorted(set(captured_tables()) - covered)


DECLARED_TYPE_KINDS = (
    (("boolean",), "boolean"),
    (("integer", "smallint", "bigint", "serial"), "integer"),
    (("double", "real", "numeric", "decimal"), "number"),
    (
        ("text", "character", "varchar", "uuid", "date", "timestamp"),
        "string",
    ),
    (("jsonb", "json"), "json"),
)


def declared_type_kind(declared):
    if declared.startswith("core."):
        return "string"
    if declared.endswith("[]"):
        return "array"
    for prefixes, kind in DECLARED_TYPE_KINDS:
        for prefix in prefixes:
            if declared == prefix or declared.startswith(prefix + " "):
                return kind
    return None


def declared_type_matches(declared, value):
    kind = declared_type_kind(declared)
    if kind == "boolean":
        return isinstance(value, bool)
    if kind == "integer":
        return isinstance(value, int) and not isinstance(value, bool)
    if kind == "number":
        return isinstance(value, (int, float)) and not isinstance(value, bool)
    if kind == "string":
        return isinstance(value, str) and not isinstance(value, bool)
    if kind == "array":
        return isinstance(value, list)
    if kind == "json":
        return isinstance(value, (dict, list, str))
    return None


def captured_value_types(baseline, core_sql_path):
    column_types = tool_module(
        "generate-standard-application-content.py"
    ).parse_column_types(core_sql_path)
    mismatches = []
    checked = 0
    for table, rows in sorted(baseline.items()):
        declared = column_types.get(table)
        if declared is None:
            mismatches.append((table, "*", "absent from the captured schema"))
            continue
        for row in rows:
            for column, value in sorted(row.items()):
                if value is None:
                    continue
                checked += 1
                type_name = declared.get(column)
                if type_name is None:
                    if column.endswith("UniversalIdentifier"):
                        type_name = "uuid"
                    else:
                        mismatches.append(
                            (table, column, "absent from core.%s" % table)
                        )
                        continue
                if declared_type_kind(type_name) is None:
                    mismatches.append(
                        (
                            table,
                            column,
                            "no value rule for core.%s.%s %s" % (table, column, type_name),
                        )
                    )
                elif declared_type_matches(type_name, value) is False:
                    mismatches.append(
                        (
                            table,
                            column,
                            "core.%s.%s is %s, captured %s"
                            % (table, column, type_name, type(value).__name__),
                        )
                    )
    return {
        "table": "capturedValueTypes",
        "sourceRows": checked,
        "baselineRows": checked,
        "mismatchedColumns": mismatches,
        "missingFromSource": [],
        "extraInSource": [],
        "unexplainedRows": [],
        "missingFromBaseline": [],
        "danglingNestedIdentifiers": [],
    }


def baseline_view_filter_rows(baseline):
    return list(baseline["viewFilter"])


def layout_scope(repository, objects):
    scope = dict(repository.load_module(LAYOUT_TEMPLATE_PATH))
    scope.update(repository.load_module(FIELD_DISPLAY_MODE_PATH))
    shared = repository.load_module(SHARED_TYPES_PATH)
    for name in ("PageLayoutType", "WidgetType", "PageLayoutTabLayoutMode"):
        scope[name] = shared[name]
    scope["STANDARD_PAGE_LAYOUT_UNIVERSAL_IDENTIFIERS"] = repository.load_module(
        PAGE_LAYOUT_IDENTIFIERS_PATH
    )["STANDARD_PAGE_LAYOUT_UNIVERSAL_IDENTIFIERS"]
    scope["STANDARD_OBJECTS"] = objects
    return scope


def evaluate_layout_config(repository, relative, scope):
    with open(os.path.join(repository.root, relative)) as handle:
        text = handle.read()

    local = dict(scope)
    for match in re.finditer(
        r"(?m)^const\s+([A-Za-z_$][\w$]*)\s*(?::[^=;]+)?=", text
    ):
        name = match.group(1)
        if name in local:
            continue
        parser = Parser(text[match.end() :])
        local[name] = repository.evaluate(parser.parse_expression(), local)

    exported = {}
    for match in re.finditer(
        r"export\s+const\s+([A-Za-z_$][\w$]*)\s*(?::[^=;]+)?=", text
    ):
        parser = Parser(text[match.end() :])
        exported[match.group(1)] = repository.evaluate(parser.parse_expression(), local)

    return exported


def layout_configs(repository, scope):
    directory = os.path.join(repository.root, PAGE_LAYOUT_CONFIG_DIR)
    configs = []
    for name in sorted(os.listdir(directory)):
        if not name.endswith(".config.ts"):
            continue
        relative = os.path.join(PAGE_LAYOUT_CONFIG_DIR, name)
        exported = evaluate_layout_config(repository, relative, scope)
        for config in exported.values():
            if isinstance(config, dict) and "tabs" in config:
                configs.append(config)
    return configs


def widget_grid_position(position):
    if isinstance(position, dict) and position.get("layoutMode") == "GRID":
        return {
            "row": position.get("row"),
            "column": position.get("column"),
            "rowSpan": position.get("rowSpan"),
            "columnSpan": position.get("columnSpan"),
        }
    return dict(DEFAULT_LEGACY_GRID_POSITION)


def dashboard_widget_specs(repository, objects):
    with open(os.path.join(repository.root, DASHBOARD_WIDGET_SOURCE_PATH)) as handle:
        text = handle.read()

    specs = {}
    pattern = re.compile(
        r"widgetName: '([A-Za-z0-9_]+)',\s*"
        r"title: '([^']*)',\s*"
        r"type: WidgetType\.([A-Z_]+),\s*"
        r"position: \{\s*"
        r"layoutMode: PageLayoutTabLayoutMode\.([A-Z_]+),\s*"
        r"row: ([0-9]+),\s*"
        r"column: ([0-9]+),\s*"
        r"rowSpan: ([0-9]+),\s*"
        r"columnSpan: ([0-9]+),\s*"
        r"\}",
        re.S,
    )
    for match in pattern.finditer(text):
        name, title, widget_type, layout_mode, row, column, row_span, column_span = (
            match.groups()
        )
        specs[name] = {
            "title": title,
            "type": widget_type,
            "position": {
                "layoutMode": layout_mode,
                "row": int(row),
                "column": int(column),
                "rowSpan": int(row_span),
                "columnSpan": int(column_span),
            },
        }

    object_pattern = re.compile(
        r"objectMetadataUniversalIdentifier:\s*"
        r"(?:STANDARD_OBJECTS\.([A-Za-z0-9_]+)\.universalIdentifier|null),\s*"
        r"context: \{\s*"
        r"layoutName: 'myFirstDashboard',\s*"
        r"tabTitle: 'tab1',\s*"
        r"widgetName: '([A-Za-z0-9_]+)'",
        re.S,
    )
    for match in object_pattern.finditer(text):
        object_name, widget_name = match.groups()
        if widget_name in specs:
            specs[widget_name]["objectMetadataUniversalIdentifier"] = (
                None
                if object_name is None
                else objects[object_name]["universalIdentifier"]
            )

    for spec in specs.values():
        spec.setdefault("objectMetadataUniversalIdentifier", None)

    return specs


def widget_type_maps(repository):
    with open(os.path.join(repository.root, WIDGET_MAPS_SOURCE_PATH)) as handle:
        text = handle.read()

    types = set(
        re.findall(
            r"RECORD_PAGE_LAYOUT_WIDGET_TYPES = \[(.*?)\];", text, re.S
        )
        and re.findall(r"WidgetType\.([A-Z_]+)", re.findall(r"RECORD_PAGE_LAYOUT_WIDGET_TYPES = \[(.*?)\];", text, re.S)[0])
    )

    configuration_types = {}
    block = re.search(
        r"WIDGET_TYPE_TO_CONFIGURATION_TYPE[^=]*=\s*\{(.*?)\n\};", text, re.S
    )
    if block is not None:
        for widget_type, configuration_type in re.findall(
            r"\[WidgetType\.([A-Z_]+)\]:\s*WidgetConfigurationType\.([A-Z_]+)",
            block.group(1),
        ):
            configuration_types[widget_type] = configuration_type

    fields_views = {}
    block = re.search(
        r"RECORD_PAGE_FIELDS_VIEW_NAME_BY_OBJECT[^=]*=\s*\{(.*?)\n\};", text, re.S
    )
    if block is not None:
        for object_name, view_name in re.findall(
            r"([A-Za-z0-9_]+):\s*'([A-Za-z0-9_]+)'", block.group(1)
        ):
            fields_views[object_name] = view_name

    return types, configuration_types, fields_views


def expected_widget_configuration(
    widget_type,
    configuration_types,
    field_identifier,
    field_display_mode,
    embedded_view_identifier,
    fields_view_identifier,
):
    configuration_type = configuration_types.get(widget_type)
    if configuration_type is None:
        return {}

    expected = {"configurationType": ("value", configuration_type)}
    if widget_type == "FIELDS":
        expected["newFieldDefaultVisibility"] = ("value", True)
        if fields_view_identifier is not None:
            expected["viewId"] = ("marker", "view", fields_view_identifier)
        return expected
    if widget_type == "FIELD":
        if field_identifier is not None:
            expected["fieldMetadataId"] = (
                "marker",
                "fieldMetadata",
                field_identifier,
            )
        expected["fieldDisplayMode"] = ("value", field_display_mode or "CARD")
        if embedded_view_identifier is not None:
            expected["viewId"] = ("marker", "view", embedded_view_identifier)
        return expected
    return expected


def fields_view_identifier(objects, object_names, fields_views, widget_type, config):
    if widget_type != "FIELDS":
        return None
    object_name = object_names.get(config["objectUniversalIdentifier"])
    if object_name is None:
        return None
    view_name = fields_views.get(object_name)
    if view_name is None:
        return None
    views = objects[object_name].get("views") or {}
    view = views.get(view_name)
    return None if view is None else view["universalIdentifier"]


def source_layout_rows(repository, objects):
    scope = layout_scope(repository, objects)
    dashboard = dashboard_widget_specs(repository, objects)
    record_page_types, configuration_types, fields_views = widget_type_maps(
        repository
    )

    layouts = []
    tabs = []
    widgets = []
    object_names = {
        value["universalIdentifier"]: name for name, value in objects.items()
    }
    for config in layout_configs(repository, scope):
        layout_identifier = config["universalIdentifier"]
        record_page = config["type"] == "RECORD_PAGE"
        layouts.append(
            {
                "universalIdentifier": layout_identifier,
                "name": config["name"],
                "type": config["type"],
                "objectMetadataUniversalIdentifier": config[
                    "objectUniversalIdentifier"
                ],
                "defaultTabToFocusOnMobileAndSidePanelUniversalIdentifier": config[
                    "defaultTabUniversalIdentifier"
                ],
                "isFirstTabPinned": True,
                "isSystemSideEffect": record_page,
                "deletedAt": None,
            }
        )

        for tab in config["tabs"].values():
            tabs.append(
                {
                    "universalIdentifier": tab["universalIdentifier"],
                    "pageLayoutUniversalIdentifier": layout_identifier,
                    "title": tab["title"],
                    "position": tab["position"],
                    "icon": tab["icon"],
                    "layoutMode": tab["layoutMode"],
                    "isActive": True,
                    "isSystemSideEffect": record_page,
                    "overrides": None,
                    "deletedAt": None,
                }
            )

            for widget_key, widget in tab["widgets"].items():
                spec = dashboard.get(widget_key, widget)
                position = spec.get("position")
                widget_type = spec.get("type")
                if widget_type is None:
                    continue
                if widget_key in dashboard:
                    object_identifier = dashboard[widget_key][
                        "objectMetadataUniversalIdentifier"
                    ]
                elif widget_type in record_page_types:
                    object_identifier = config["objectUniversalIdentifier"]
                else:
                    object_identifier = None
                widgets.append(
                    {
                        "universalIdentifier": widget["universalIdentifier"],
                        "pageLayoutTabUniversalIdentifier": tab[
                            "universalIdentifier"
                        ],
                        "title": spec.get("title"),
                        "type": widget_type,
                        "position": position,
                        "gridPosition": widget_grid_position(position),
                        "conditionalDisplay": widget.get("conditionalDisplay"),
                        "conditionalAvailabilityExpression": widget.get(
                            "conditionalAvailabilityExpression"
                        ),
                        "objectMetadataUniversalIdentifier": object_identifier,
                        "isActive": True,
                        "isSystemSideEffect": record_page,
                        "overrides": None,
                        "deletedAt": None,
                        "expectedConfiguration": expected_widget_configuration(
                            widget_type,
                            configuration_types,
                            widget.get("fieldUniversalIdentifier"),
                            widget.get("fieldDisplayMode"),
                            widget.get("embeddedViewUniversalIdentifier"),
                            fields_view_identifier(
                                objects,
                                object_names,
                                fields_views,
                                widget_type,
                                config,
                            ),
                        ),
                    }
                )

    return layouts, tabs, widgets


def without_widget_index(row):
    position = row.get("position")
    if not isinstance(position, dict) or "index" not in position:
        return row
    trimmed = dict(position)
    trimmed.pop("index")
    return dict(row, position=trimmed)


def widget_configuration_comparison(source_widgets, baseline_widgets, objects):
    source_by_uid = {row["universalIdentifier"]: row for row in source_widgets}
    baseline_by_uid = {row["universalIdentifier"]: row for row in baseline_widgets}
    mismatched = []
    uncovered = {}

    for identifier in sorted(set(source_by_uid) & set(baseline_by_uid)):
        derived = source_by_uid[identifier]
        configuration = baseline_by_uid[identifier].get("configuration") or {}
        expected = derived.get("expectedConfiguration") or {}
        if not expected:
            continue

        for key, expectation in sorted(expected.items()):
            stored = configuration.get(key)
            if expectation[0] == "marker":
                if nested_marker(stored, expectation[1]) != expectation[2]:
                    mismatched.append((identifier, "configuration.%s" % key))
                    break
            elif stored != expectation[1]:
                mismatched.append((identifier, "configuration.%s" % key))
                break

        for key in configuration:
            if key not in expected:
                uncovered[key] = uncovered.get(key, 0) + 1

    return {
        "table": "widgetConfiguration",
        "sourceRows": len(source_by_uid),
        "baselineRows": len(baseline_by_uid),
        "missingFromSource": sorted(set(baseline_by_uid) - set(source_by_uid)),
        "mismatchedColumns": sorted(mismatched),
        "uncoveredConfigurationKeys": dict(sorted(uncovered.items())),
    }


DECLARED_UNCOVERED_CONFIGURATION_KEYS = {"body", "viewId"}


def compare(name, source_rows, baseline_rows, keys):
    source_by_uid = {row["universalIdentifier"]: row for row in source_rows}
    baseline_by_uid = {
        row["universalIdentifier"]: row for row in baseline_rows
    }
    missing = sorted(set(baseline_by_uid) - set(source_by_uid))
    extra = sorted(set(source_by_uid) - set(baseline_by_uid))
    mismatched = []
    for uid in sorted(set(source_by_uid) & set(baseline_by_uid)):
        differences = [
            key
            for key in keys
            if normalise(source_by_uid[uid].get(key))
            != normalise(baseline_by_uid[uid].get(key))
        ]
        if differences:
            mismatched.append((uid, differences))
    return {
        "table": name,
        "sourceRows": len(source_rows),
        "baselineRows": len(baseline_rows),
        "missingFromSource": missing,
        "extraInSource": extra,
        "mismatchedColumns": mismatched,
    }


def canonical_value(value):
    if isinstance(value, bool):
        return value
    if isinstance(value, float):
        return int(value) if value.is_integer() else value
    if isinstance(value, int):
        return value
    if isinstance(value, dict):
        return {key: canonical_value(item) for key, item in value.items()}
    if isinstance(value, list):
        return [canonical_value(item) for item in value]
    return value


def normalise(value):
    if isinstance(value, bool):
        return ("boolean", value)
    if isinstance(value, float) or isinstance(value, int):
        return ("number", float(value))
    if value is None:
        return None
    if isinstance(value, str):
        return value
    return ("json", json.dumps(canonical_value(value), sort_keys=True))


VIEW_KEYS = [
    "name",
    "type",
    "key",
    "icon",
    "position",
    "isCompact",
    "openRecordIn",
    "kanbanAggregateOperation",
    "kanbanAggregateOperationFieldMetadataUniversalIdentifier",
    "mainGroupByFieldMetadataUniversalIdentifier",
    "calendarFieldMetadataUniversalIdentifier",
    "calendarEndFieldMetadataUniversalIdentifier",
    "visibility",
    "groupLoadLimit",
    "shouldHideEmptyGroups",
    "shouldDisplayGroupsAsTabs",
    "isActive",
    "isSystemSideEffect",
]

VIEW_FIELD_KEYS = [
    "viewUniversalIdentifier",
    "fieldMetadataUniversalIdentifier",
    "viewFieldGroupUniversalIdentifier",
    "position",
    "isVisible",
    "size",
    "aggregateOperation",
    "isActive",
    "isCanonical",
    "isSystemSideEffect",
]

VIEW_FIELD_GROUP_KEYS = [
    "viewUniversalIdentifier",
    "name",
    "position",
    "isVisible",
    "isActive",
    "isSystemSideEffect",
]


VIEW_GROUP_KEYS = [
    "viewUniversalIdentifier",
    "isVisible",
    "fieldValue",
    "position",
]

VIEW_FILTER_KEYS = [
    "viewUniversalIdentifier",
    "fieldMetadataUniversalIdentifier",
    "viewFilterGroupUniversalIdentifier",
    "operand",
    "value",
    "subFieldName",
    "positionInViewFilterGroup",
    "relationTargetFieldMetadataUniversalIdentifier",
]


PAGE_LAYOUT_KEYS = [
    "name",
    "type",
    "objectMetadataUniversalIdentifier",
    "defaultTabToFocusOnMobileAndSidePanelUniversalIdentifier",
    "isFirstTabPinned",
    "isSystemSideEffect",
    "deletedAt",
]

PAGE_LAYOUT_TAB_KEYS = [
    "title",
    "position",
    "icon",
    "layoutMode",
    "pageLayoutUniversalIdentifier",
    "isActive",
    "isSystemSideEffect",
    "overrides",
    "deletedAt",
]

PAGE_LAYOUT_WIDGET_KEYS = [
    "title",
    "type",
    "position",
    "gridPosition",
    "conditionalDisplay",
    "conditionalAvailabilityExpression",
    "pageLayoutTabUniversalIdentifier",
    "objectMetadataUniversalIdentifier",
    "isActive",
    "isSystemSideEffect",
    "overrides",
    "deletedAt",
]


COMMAND_MENU_ITEM_KEYS = [
    "label",
    "shortLabel",
    "icon",
    "position",
    "isPinned",
    "availabilityType",
    "conditionalAvailabilityExpression",
    "conditionalPinnedExpression",
    "engineComponentKey",
    "payload",
    "hotKeys",
    "availabilityObjectMetadataUniversalIdentifier",
    "availabilityCoreObjectName",
    "navigationTargetObjectMetadataUniversalIdentifier",
    "isActive",
    "isSystemSideEffect",
]

NAVIGATION_MENU_ITEM_KEYS = [
    "type",
    "name",
    "icon",
    "color",
    "position",
    "parentUniversalIdentifier",
    "targetObjectMetadataUniversalIdentifier",
    "nativePageKey",
    "viewId",
    "isActive",
]

ROLE_KEYS = [
    "label",
    "description",
    "icon",
    "isEditable",
    "canUpdateAllSettings",
    "canAccessAllTools",
    "canAccessAllAgentChatChannels",
    "canReadAllObjectRecords",
    "canCreateAllObjectRecords",
    "canUpdateAllObjectRecords",
    "canSoftDeleteAllObjectRecords",
    "canDestroyAllObjectRecords",
    "canBeAssignedToUsers",
    "canBeAssignedToAgents",
    "canBeAssignedToApiKeys",
    "canBeAssignedToApplications",
    "isSystemSideEffect",
]

TIMELINE_ACTIVITY_TYPE_KEYS = [
    "name",
    "label",
    "action",
    "icon",
    "frontComponentUniversalIdentifier",
    "objectUniversalIdentifier",
    "targetRelationFieldUniversalIdentifier",
    "triggerFieldUniversalIdentifiers",
    "happensAtFieldUniversalIdentifier",
    "replacesTimelineActivityTypeUniversalIdentifier",
    "isActive",
]


def derivation(name, baseline_rows, explainers):
    unexplained = []
    for row in baseline_rows:
        if not any(explainer(row) for explainer in explainers):
            unexplained.append(row["universalIdentifier"])
    return {
        "table": name,
        "baselineRows": len(baseline_rows),
        "sourceRows": len(baseline_rows) - len(unexplained),
        "sourceDerivedRows": len(baseline_rows) - len(unexplained),
        "unexplainedRows": sorted(unexplained),
    }


def page_layout_derivation(
    baseline,
    object_metadata,
    field_rows,
    source_layouts,
    source_tabs,
    source_widgets,
):
    object_identifiers = {row["universalIdentifier"] for row in object_metadata}
    field_identifiers = {row["id"]: row["universalIdentifier"] for row in field_rows}
    layout_identifiers = {row["universalIdentifier"] for row in source_layouts}
    tab_identifiers = {row["universalIdentifier"] for row in source_tabs}
    widget_identifiers = {row["universalIdentifier"] for row in source_widgets}

    def layout(row):
        object_identifier = row.get("objectMetadataUniversalIdentifier")
        if object_identifier not in object_identifiers:
            return row["universalIdentifier"] in layout_identifiers
        derived = {
            deterministic_uuid("pageLayout", "%s:RECORD_PAGE" % object_identifier),
            deterministic_uuid("pageLayout", "%s:RECORD_FORM" % object_identifier),
            deterministic_uuid(
                "pageLayout",
                "%s:%s" % (object_identifier, row["name"]),
            ),
        }
        return row["universalIdentifier"] in derived | layout_identifiers

    def tab(row):
        return row["universalIdentifier"] in tab_identifiers or row[
            "universalIdentifier"
        ] == deterministic_uuid(
            "pageLayoutTab",
            "%s:%s" % (row["pageLayoutUniversalIdentifier"], row["title"]),
        )

    def widget(row):
        if row["universalIdentifier"] in widget_identifiers:
            return True
        tab_identifier = row["pageLayoutTabUniversalIdentifier"]
        suffix = row["title"]
        if not suffix:
            configuration = row.get("configuration") or {}
            raw = configuration.get("fieldMetadataId")
            suffix = nested_marker(raw, "fieldMetadata") or field_identifiers.get(raw)
            if suffix is None:
                return False
        return row["universalIdentifier"] == deterministic_uuid(
            "pageLayoutWidget", "%s:%s" % (tab_identifier, suffix)
        )

    return [
        derivation("pageLayout", baseline["pageLayout"], [layout]),
        derivation("pageLayoutTab", baseline["pageLayoutTab"], [tab]),
        derivation("pageLayoutWidget", baseline["pageLayoutWidget"], [widget]),
    ]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--upstream", required=True)
    parser.add_argument("--baseline", required=True)
    parser.add_argument("--object-baseline", required=True)
    parser.add_argument("--field-baseline", required=True)
    parser.add_argument("--definitions", default=DEFINITIONS_PATH)
    parser.add_argument("--core-sql", default=CORE_SQL_PATH)
    parser.add_argument("--skip-generated", action="store_true")
    args = parser.parse_args()

    repository = ParityRepository(args.upstream)
    objects = object_views(repository)
    with open(args.baseline) as handle:
        baseline_document = json.load(handle)
    baseline = baseline_document["tables"]
    require_captured_tables(baseline)
    with open(args.object_baseline) as handle:
        object_metadata = json.load(handle)
    with open(args.field_baseline) as handle:
        field_metadata = json.load(handle)

    source_views = view_rows(repository, objects)
    layouts, tabs, widgets = source_layout_rows(repository, objects)
    form_layouts, form_tabs, form_widgets = record_form_rows(
        object_metadata, field_metadata
    )
    layouts = layouts + form_layouts
    tabs = tabs + form_tabs
    widgets = [without_widget_index(row) for row in widgets + form_widgets]

    report = [
        compare(
            "view",
            source_views,
            baseline["view"],
            VIEW_KEYS,
        ),
        compare(
            "viewField",
            view_field_rows(repository, objects, source_views),
            baseline["viewField"],
            VIEW_FIELD_KEYS,
        ),
        compare(
            "viewFieldGroup",
            view_field_group_rows(repository, objects),
            baseline["viewFieldGroup"],
            VIEW_FIELD_GROUP_KEYS,
        ),
        compare(
            "viewGroup",
            view_group_rows(repository, objects),
            baseline["viewGroup"],
            VIEW_GROUP_KEYS,
        ),
        compare(
            "viewFilter",
            view_filter_rows(repository, objects),
            baseline_view_filter_rows(baseline),
            VIEW_FILTER_KEYS,
        ),
        compare(
            "role",
            role_rows(repository),
            baseline["role"],
            ROLE_KEYS,
        ),
        compare(
            "timelineActivityType",
            timeline_activity_type_rows(repository),
            baseline["timelineActivityType"],
            TIMELINE_ACTIVITY_TYPE_KEYS,
        ),
        compare(
            "navigationMenuItem",
            navigation_menu_item_rows(repository, objects, source_views),
            baseline["navigationMenuItem"],
            NAVIGATION_MENU_ITEM_KEYS,
        ),
        compare(
            "commandMenuItem",
            command_menu_item_rows(repository, objects, object_metadata),
            baseline["commandMenuItem"],
            COMMAND_MENU_ITEM_KEYS,
        ),
        compare(
            "pageLayout",
            layouts,
            baseline["pageLayout"],
            PAGE_LAYOUT_KEYS,
        ),
        compare(
            "pageLayoutTab",
            tabs,
            baseline["pageLayoutTab"],
            PAGE_LAYOUT_TAB_KEYS,
        ),
        compare(
            "pageLayoutWidget",
            widgets,
            [
                without_widget_index(row) for row in baseline["pageLayoutWidget"]
            ],
            PAGE_LAYOUT_WIDGET_KEYS,
        ),
    ]

    report.extend(
        page_layout_derivation(
            baseline, object_metadata, field_metadata, layouts, tabs, widgets
        )
    )
    if not args.skip_generated:
        report.extend(
            generated_definitions(
                args.baseline, args.definitions, args.core_sql, baseline_document
            )
        )
    object_uid_by_id = {row["id"]: row["universalIdentifier"] for row in object_metadata}
    field_by_identifier = {
        row["universalIdentifier"]: {
            "objectUniversalIdentifier": object_uid_by_id.get(
                row.get("objectMetadataId")
            )
        }
        for row in field_metadata
    }
    report.append(
        widget_configuration_comparison(
            widgets,
            baseline["pageLayoutWidget"],
            objects,
        )
    )
    report.append(
        configuration_comparison(
            [
                row
                for row in baseline["pageLayoutWidget"]
                if row.get("type") == "FORM_FIELD"
            ],
            form_widgets,
            field_by_identifier,
        )
    )

    report.append(captured_value_types(baseline, args.core_sql))

    print(json.dumps(report, indent=1, sort_keys=True))
    uncovered = gate_scope_gaps(report)
    if uncovered:
        print(
            "the gate derives no source rows for %s" % ", ".join(uncovered),
            file=sys.stderr,
        )
        return 1
    undeclared_configuration_keys = sorted(
        {
            key
            for entry in report
            for key in (entry.get("uncoveredConfigurationKeys") or {})
            if key not in DECLARED_UNCOVERED_CONFIGURATION_KEYS
        }
    )
    if undeclared_configuration_keys:
        print(
            "the captured widget configuration holds keys the source does not derive: %s"
            % ", ".join(undeclared_configuration_keys),
            file=sys.stderr,
        )
        return 1
    if any(
        entry.get("missingFromSource")
        or entry.get("extraInSource")
        or entry.get("mismatchedColumns")
        or entry.get("unexplainedRows")
        or entry.get("missingFromBaseline")
        or entry.get("danglingNestedIdentifiers")
        or entry.get("formattingDifferences")
        or entry.get("residualIdentifiers")
        or entry.get("undeclaredMarkers")
        or entry["sourceRows"] != entry["baselineRows"]
        for entry in report
    ):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
