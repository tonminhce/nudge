import argparse
import glob
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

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
PARTIAL_TABLES = ("pageLayout", "pageLayoutTab", "pageLayoutWidget")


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


def page_layout_rows(repository):
    identifiers = repository.load_module(PAGE_LAYOUT_IDENTIFIERS_PATH)[
        "STANDARD_PAGE_LAYOUT_UNIVERSAL_IDENTIFIERS"
    ]
    layouts = []
    tabs = []
    widgets = []
    for definition in identifiers.values():
        if not isinstance(definition, dict) or "universalIdentifier" not in definition:
            continue
        layouts.append({"universalIdentifier": definition["universalIdentifier"]})
        for tab_key, tab in (definition.get("tabs") or {}).items():
            tabs.append(
                {
                    "universalIdentifier": tab["universalIdentifier"],
                    "pageLayoutUniversalIdentifier": definition["universalIdentifier"],
                }
            )
            for widget in (tab.get("widgets") or {}).values():
                widgets.append(
                    {
                        "universalIdentifier": widget["universalIdentifier"],
                        "pageLayoutTabUniversalIdentifier": tab["universalIdentifier"],
                    }
                )
    return layouts, tabs, widgets


def coverage(name, source_rows, baseline_rows, key=None):
    baseline_by_uid = {row["universalIdentifier"]: row for row in baseline_rows}
    missing = []
    mismatched = []
    for row in source_rows:
        baseline = baseline_by_uid.get(row["universalIdentifier"])
        if baseline is None:
            missing.append(row["universalIdentifier"])
        elif key is not None and normalise(baseline.get(key)) != normalise(row.get(key)):
            mismatched.append((row["universalIdentifier"], key))
    return {
        "table": name,
        "sourceRows": len(source_rows),
        "baselineRows": len(baseline_rows),
        "matchedInBaseline": len(source_rows) - len(missing),
        "missingFromBaseline": sorted(missing),
        "mismatchedColumns": mismatched,
    }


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


def normalise(value):
    if isinstance(value, float) or isinstance(value, int):
        return float(value)
    if isinstance(value, bool):
        return value
    if value is None:
        return None
    if isinstance(value, str):
        return value
    return json.dumps(value, sort_keys=True)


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
            suffix = field_identifiers.get(configuration.get("fieldMetadataId"))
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
    args = parser.parse_args()

    repository = Repository(args.upstream)
    objects = object_views(repository)
    with open(args.baseline) as handle:
        baseline = json.load(handle)["tables"]
    with open(args.object_baseline) as handle:
        object_metadata = json.load(handle)
    with open(args.field_baseline) as handle:
        field_metadata = json.load(handle)

    source_views = view_rows(repository, objects)
    layouts, tabs, widgets = page_layout_rows(repository)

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
        coverage("pageLayout", layouts, baseline["pageLayout"]),
        coverage("pageLayoutTab", tabs, baseline["pageLayoutTab"], "pageLayoutUniversalIdentifier"),
        coverage(
            "pageLayoutWidget",
            widgets,
            baseline["pageLayoutWidget"],
            "pageLayoutTabUniversalIdentifier",
        ),
    ]

    report.extend(
        page_layout_derivation(
            baseline, object_metadata, field_metadata, layouts, tabs, widgets
        )
    )

    print(json.dumps(report, indent=1, sort_keys=True))
    if any(
        entry.get("missingFromSource")
        or entry.get("extraInSource")
        or entry.get("mismatchedColumns")
        or entry.get("unexplainedRows")
        or (
            entry["table"] not in PARTIAL_TABLES
            and (
                entry.get("missingFromBaseline")
                or entry["sourceRows"] != entry["baselineRows"]
            )
        )
        for entry in report
    ):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
