#!/usr/bin/env python3
"""Probe /metadata + /rest validation behaviour of a nudge/twenty server.

usage: validation-probe-rest.py LABEL BASE_URL OUT_JSON [TOKEN_JSON]

TOKEN_JSON is a {"origin","token",...} file produced by mint-drawer-token.py.
The token value is never written to the output artifact. The artifact keeps the
per-op nested shape of validation-probe-2026-12-01.json so both files aggregate.
"""

import json
import os
import re
import sys
import urllib.error
import urllib.request

UUID_RE = re.compile(
    r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", re.I
)
TOKEN_RE = re.compile(r"eyJ[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}")

REFERENCE = "reference"
PORT = "port"

OP_PATH = {"graphql_transport": "/graphql"}


def scrub(text):
    return UUID_RE.sub("<uuid>", TOKEN_RE.sub("<jwt>", text))


# op -> scenario -> (query, variables, audience)
OPS = {
    "getViews": {
        "valid": ("query{ getViews{ id name key objectMetadataId viewFields{ id } } }", {}, None),
        "valid_view_types_variable": (
            "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }",
            {"viewTypes": ["TABLE"]},
            None,
        ),
        "unknown_subfield": ("query{ getViews{ edges{ node{ id } } } }", {}, None),
        "unknown_subfield_flat": ("query{ getViews{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ getViews(bogusArg: 1){ id } }", {}, None),
        "viewTypes_bogus_literal": ("query{ getViews(viewTypes:[BOGUS_VIEW_TYPE]){ id } }", {}, None),
        "viewTypes_bogus_variable": (
            "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }",
            {"viewTypes": ["BOGUS_VIEW_TYPE"]},
            None,
        ),
        "viewTypes_string_variable": (
            "query V($viewTypes: String){ getViews(viewTypes:$viewTypes){ id } }",
            {"viewTypes": "TABLE"},
            None,
        ),
        "objectMetadataId_wrong_type_variable": (
            "query O($objectMetadataId: String){ getViews(objectMetadataId:$objectMetadataId){ id } }",
            {"objectMetadataId": 12345},
            None,
        ),
        "viewTypes_quoted_valid_literal": (
            'query{ getViews(viewTypes:["TABLE"]){ id } }',
            {},
            None,
        ),
        "viewTypes_quoted_bogus_literal": (
            'query{ getViews(viewTypes:["BOGUS"]){ id } }',
            {},
            None,
        ),
        "viewTypes_near_miss_literal": (
            "query{ getViews(viewTypes:TABLEE){ id } }",
            {},
            None,
        ),
        "viewTypes_number_literal": ("query{ getViews(viewTypes:1){ id } }", {}, None),
        "viewTypes_list_bool_literal": ("query{ getViews(viewTypes:[true]){ id } }", {}, None),
        "viewTypes_list_null_literal": ("query{ getViews(viewTypes:[null]){ id } }", {}, None),
        "viewTypes_null_literal": ("query{ getViews(viewTypes:null){ id } }", {}, None),
        "viewTypes_single_string_variable": (
            "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }",
            {"viewTypes": "TABLE"},
            None,
        ),
        "viewTypes_number_variable": (
            "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }",
            {"viewTypes": [1]},
            None,
        ),
        "viewTypes_list_null_variable": (
            "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }",
            {"viewTypes": ["TABLE", None]},
            None,
        ),
        "viewTypes_near_miss_variable": (
            "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }",
            {"viewTypes": ["TABLEE"]},
            None,
        ),
        "unauthenticated": ("query{ getViews{ id } }", {}, "unauthenticated"),
    },
    "getView": {
        "valid": ('query{ getView(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "unknown_subfield": (
            'query{ getView(id:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
        "unknown_arg": (
            'query{ getView(viewId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            PORT,
        ),
        "missing_required_arg": ("query{ getView{ id } }", {}, None),
    },
    "getViewFields": {
        "valid": (
            'query{ getViewFields(viewId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "unknown_subfield": (
            'query{ getViewFields(viewId:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
        "unknown_arg": ("query{ getViewFields(bogusArg:1){ id } }", {}, None),
        "missing_required_arg": ("query{ getViewFields{ id } }", {}, None),
    },
    "getViewField": {
        "valid": ('query{ getViewField(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "missing_required_arg": ("query{ getViewField{ id } }", {}, None),
    },
    "getViewFilters": {
        "valid": (
            'query{ getViewFilters(viewId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "unknown_subfield": (
            'query{ getViewFilters(viewId:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
        "missing_required_arg": ("query{ getViewFilters{ id } }", {}, None),
    },
    "getViewFilter": {
        "valid": ('query{ getViewFilter(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "missing_required_arg": ("query{ getViewFilter{ id } }", {}, None),
    },
    "getViewFilterGroups": {
        "valid": (
            'query{ getViewFilterGroups(viewId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "unknown_subfield": (
            'query{ getViewFilterGroups(viewId:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
    },
    "getViewFilterGroup": {
        "valid": (
            'query{ getViewFilterGroup(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None
        ),
        "missing_required_arg": ("query{ getViewFilterGroup{ id } }", {}, None),
    },
    "getViewSorts": {
        "valid": (
            'query{ getViewSorts(viewId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "unknown_subfield": (
            'query{ getViewSorts(viewId:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
    },
    "getViewSort": {
        "valid": ('query{ getViewSort(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "missing_required_arg": ("query{ getViewSort{ id } }", {}, None),
    },
    "getViewGroups": {
        "valid": (
            'query{ getViewGroups(viewId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "unknown_subfield": (
            'query{ getViewGroups(viewId:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
    },
    "getViewGroup": {
        "valid": ('query{ getViewGroup(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "missing_required_arg": ("query{ getViewGroup{ id } }", {}, None),
    },
    "getViewFieldGroups": {
        "valid": (
            'query{ getViewFieldGroups(viewId:"00000000-0000-4000-8000-000000000001"){ id viewFields{ id } } }',
            {},
            None,
        ),
        "unknown_subfield": (
            'query{ getViewFieldGroups(viewId:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
    },
    "getViewFieldGroup": {
        "valid": (
            'query{ getViewFieldGroup(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None
        ),
        "missing_required_arg": ("query{ getViewFieldGroup{ id } }", {}, None),
    },
    "objects": {
        "valid": (
            "query{ objects(paging:{first:1}, filter:{}){ edges{ node{ id } } } }", {}, None
        ),
        "no_args": ("query{ objects{ edges{ node{ id } } } }", {}, None),
        "paging_only": ("query{ objects(paging:{first:1}){ edges{ node{ id } } } }", {}, None),
        "unknown_paging_field": (
            "query{ objects(paging:{bogusProp:1}, filter:{}){ edges{ node{ id } } } }", {}, None
        ),
        "unknown_filter_field": (
            "query{ objects(paging:{first:1}, filter:{bogusProp:1}){ edges{ node{ id } } } }",
            {},
            None,
        ),
        "filter_bare_scalar_literal": (
            "query{ objects(filter:{isActive:true}){ edges{ node{ id } } } }", {}, None
        ),
        "filter_bogus_string_literal": (
            'query{ objects(filter:{isActive:"yes"}){ edges{ node{ id } } } }', {}, None
        ),
        "filter_comparison_literal": (
            "query{ objects(filter:{isActive:{is:true}}){ edges{ node{ id } } } }", {}, None
        ),
        "filter_comparison_unknown_field": (
            "query{ objects(filter:{isActive:{bogusZzz:true}}){ edges{ node{ id } } } }", {}, None
        ),
        "filter_and_nested_unknown_field": (
            "query{ objects(filter:{and:[{bogusZzz:true}]}){ edges{ node{ id } } } }", {}, None
        ),
        "filter_and_nested_bare_scalar": (
            "query{ objects(filter:{and:[{isActive:true}]}){ edges{ node{ id } } } }", {}, None
        ),
        "paging_unknown_field_via_variable": (
            "query P($paging: CursorPaging){ objects(paging:$paging){ edges{ node{ id } } } }",
            {"paging": {"bogusProp": 5}},
            None,
        ),
        "paging_int_as_string_variable": (
            "query P($paging: CursorPaging){ objects(paging:$paging){ edges{ node{ id } } } }",
            {"paging": {"first": "5"}},
            None,
        ),
        "paging_int_as_bool_variable": (
            "query P($paging: CursorPaging){ objects(paging:$paging){ edges{ node{ id } } } }",
            {"paging": {"first": True}},
            None,
        ),
        "paging_first_string_literal": (
            'query{ objects(paging:{first:"5"}){ edges{ node{ id } } } }', {}, None
        ),
        "paging_first_true_literal": ("query{ objects(paging:{first:true}){ edges{ node{ id } } } }", {}, None),
        "paging_limit_literal": (
            "query{ objects(paging:{limit:10}){ edges{ node{ id } } } }", {}, None
        ),
        "filter_unknown_field_via_variable": (
            "query F($filter: ObjectFilter){ objects(filter:$filter){ edges{ node{ id } } } }",
            {"filter": {"bogusProp": {"is": True}}},
            None,
        ),
        "filter_bare_scalar_via_variable": (
            "query F($filter: ObjectFilter){ objects(filter:$filter){ edges{ node{ id } } } }",
            {"filter": {"isActive": True}},
            None,
        ),
        "filter_comparison_unknown_field_via_variable": (
            "query F($filter: ObjectFilter){ objects(filter:$filter){ edges{ node{ id } } } }",
            {"filter": {"isActive": {"bogusZzz": True}}},
            None,
        ),
        "unknown_arg": ("query{ objects(bogusArg:1){ edges{ node{ id } } } }", {}, None),
    },
    "object": {
        "valid": ('query{ object(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "unknown_subfield": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }', {}, None
        ),
        "unknown_arg": (
            'query{ object(bogusArg:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None
        ),
        "universal_identifier_arg": (
            'query{ object(universalIdentifier:"x"){ id } }', {}, None
        ),
        "missing_required_arg": ("query{ object{ id } }", {}, None),
        "nested_fields_connection": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ fields{ bogusZzz } } }',
            {},
            None,
        ),
        "nested_fields_edge": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ fields{ edges{ bogusZzz } } } }',
            {},
            None,
        ),
        "nested_fields_node": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ fields{ edges{ node{ bogusZzz } } } } }',
            {},
            None,
        ),
        "nested_fields_total_count": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ fields{ totalCount } } }',
            {},
            None,
        ),
        "nested_fields_list": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ fieldsList{ bogusZzz } } }',
            {},
            None,
        ),
        "nested_index_metadatas_edge": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ indexMetadatas{ edges{ bogusZzz } } } }',
            {},
            None,
        ),
        "nested_index_metadata_list": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ indexMetadataList{ bogusZzz } } }',
            {},
            None,
        ),
        "nested_search_fields": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ searchFieldMetadataList{ bogusZzz } } }',
            {},
            None,
        ),
        "nested_valid_deep": (
            'query{ object(id:"00000000-0000-4000-8000-000000000001"){ fields{ edges{ node{ id name } } pageInfo{ hasNextPage } } } }',
            {},
            None,
        ),
    },
    "field": {
        "valid": ('query{ field(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "unknown_subfield": (
            'query{ field(id:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }', {}, None
        ),
        "missing_required_arg": ("query{ field{ id } }", {}, None),
        "nested_relation": (
            'query{ field(id:"00000000-0000-4000-8000-000000000001"){ relation{ bogusZzz } } }',
            {},
            None,
        ),
        "nested_object": (
            'query{ field(id:"00000000-0000-4000-8000-000000000001"){ object{ fields{ bogusZzz } } } }',
            {},
            None,
        ),
    },
    "getPageLayout": {
        "valid": (
            'query{ getPageLayout(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None
        ),
        "missing_required_arg": ("query{ getPageLayout{ id } }", {}, None),
        "unknown_subfield": (
            'query{ getPageLayout(id:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
    },
    "getPageLayoutTabs": {
        "valid": (
            'query{ getPageLayoutTabs(pageLayoutId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("query{ getPageLayoutTabs{ id } }", {}, None),
    },
    "getPageLayoutTab": {
        "valid": (
            'query{ getPageLayoutTab(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None
        ),
        "missing_required_arg": ("query{ getPageLayoutTab{ id } }", {}, None),
    },
    "getPageLayoutWidgets": {
        "valid": (
            'query{ getPageLayoutWidgets(pageLayoutTabId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("query{ getPageLayoutWidgets{ id } }", {}, None),
        "unknown_arg": (
            'query{ getPageLayoutWidgets(pageLayoutId:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
        "unknown_subfield": (
            'query{ getPageLayoutWidgets(pageLayoutTabId:"00000000-0000-4000-8000-000000000001"){ bogusZzz } }',
            {},
            None,
        ),
    },
    "getPageLayoutWidget": {
        "valid": (
            'query{ getPageLayoutWidget(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None
        ),
        "missing_required_arg": ("query{ getPageLayoutWidget{ id } }", {}, None),
    },
    "minimalMetadata": {
        "valid": ("query{ minimalMetadata{ collectionHashes{ collectionName hash } } }", {}, None),
        "unknown_subfield": ("query{ minimalMetadata{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ minimalMetadata(bogusArg:1){ collectionHashes{ collectionName } } }", {}, None),
    },
    "createOneObject": {
        "valid_input": (
            'mutation{ createOneObject(input:{object:{nameSingular:"probe", namePlural:"probes", labelSingular:"Probe", labelPlural:"Probes"}}){ id } }',
            {},
            None,
        ),
        "input_wrong_type_variable": (
            "mutation C($input: CreateOneObjectInput){ createOneObject(input:$input){ id } }",
            {"input": 12345},
            None,
        ),
        "missing_required_arg": ("mutation{ createOneObject{ id } }", {}, None),
        "unknown_arg": ("mutation{ createOneObject(bogusArg:1){ id } }", {}, None),
        "unknown_subfield": (
            'mutation{ createOneObject(input:{object:{nameSingular:"probe"}}){ bogusZzz } }',
            {},
            None,
        ),
        "payload_wrapper_selection": (
            'mutation{ createOneObject(input:{object:{nameSingular:"probe", namePlural:"probes", labelSingular:"Probe", labelPlural:"Probes"}}){ object{ id } } }',
            {},
            None,
        ),
        "payload_nested_unknown_subfield": (
            'mutation{ createOneObject(input:{object:{nameSingular:"probe", namePlural:"probes", labelSingular:"Probe", labelPlural:"Probes"}}){ fields{ bogusZzz } } }',
            {},
            None,
        ),
        "data_arg": (
            'mutation{ createOneObject(data:{nameSingular:"probe"}){ id } }', {}, PORT
        ),
        "input_missing_object": ("mutation{ createOneObject(input:{}){ id } }", {}, None),
        "input_unknown_field": ("mutation{ createOneObject(input:{bogusProp:1}){ id } }", {}, None),
        "object_unknown_field": (
            'mutation{ createOneObject(input:{object:{bogusProp:1}}){ id } }', {}, None
        ),
        "object_missing_required": (
            'mutation{ createOneObject(input:{object:{nameSingular:"probe"}}){ id } }', {}, None
        ),
        "object_wrong_scalar_type": (
            'mutation{ createOneObject(input:{object:{nameSingular:12345}}){ id } }', {}, None
        ),
        "unauthenticated": (
            'mutation{ createOneObject(input:{object:{nameSingular:"probe", namePlural:"probes", labelSingular:"Probe", labelPlural:"Probes"}}){ id } }',
            {},
            "unauthenticated",
        ),
    },
    "updateOneObject": {
        "valid_input": (
            'mutation{ updateOneObject(input:{id:"00000000-0000-4000-8000-000000000001", update:{nameSingular:"probe"}}){ id } }',
            {},
            None,
        ),
        "id_arg": (
            'mutation{ updateOneObject(id:"00000000-0000-4000-8000-000000000001", data:{}){ id } }',
            {},
            PORT,
        ),
        "missing_required_arg": ("mutation{ updateOneObject{ id } }", {}, None),
        "payload_wrapper_selection": (
            'mutation{ updateOneObject(input:{id:"00000000-0000-4000-8000-000000000001", update:{nameSingular:"probe"}}){ object{ id } } }',
            {},
            None,
        ),
        "payload_unknown_subfield": (
            'mutation{ updateOneObject(input:{id:"00000000-0000-4000-8000-000000000001", update:{nameSingular:"probe"}}){ bogusZzz } }',
            {},
            None,
        ),
        "unknown_input_field": (
            'mutation{ updateOneObject(input:{bogusProp:1}){ id } }', {}, None
        ),
    },
    "deleteOneObject": {
        "valid_input": (
            'mutation{ deleteOneObject(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ deleteOneObject{ id } }", {}, None),
        "payload_unknown_subfield": (
            'mutation{ deleteOneObject(input:{id:"00000000-0000-4000-8000-000000000001"}){ bogusZzz } }',
            {},
            None,
        ),
        "unknown_input_field": ("mutation{ deleteOneObject(input:{bogusProp:1}){ id } }", {}, None),
    },
    "createOneField": {
        "valid_input": (
            'mutation{ createOneField(input:{field:{nameSingular:"probe", type:"TEXT", objectMetadataId:"00000000-0000-4000-8000-000000000001"}}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ createOneField{ id } }", {}, None),
        "payload_wrapper_selection": (
            'mutation{ createOneField(input:{field:{nameSingular:"probe"}}){ field{ id } } }',
            {},
            None,
        ),
        "payload_unknown_subfield": (
            'mutation{ createOneField(input:{field:{nameSingular:"probe"}}){ bogusZzz } }',
            {},
            None,
        ),
        "unknown_arg": ('mutation{ createOneField(bogusArg:1, input:{field:{}}){ id } }', {}, None),
        "unknown_input_field": ("mutation{ createOneField(input:{bogusProp:1}){ id } }", {}, None),
        "field_unknown_key": (
            'mutation{ createOneField(input:{field:{bogusProp:1}}){ id } }', {}, None
        ),
        "data_arg": (
            'mutation{ createOneField(data:{nameSingular:"probe", type:"TEXT"}){ id } }', {}, PORT
        ),
    },
    "updateOneField": {
        "valid_input": (
            'mutation{ updateOneField(input:{id:"00000000-0000-4000-8000-000000000001", update:{labelSingular:"Probe"}}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ updateOneField{ id } }", {}, None),
        "payload_unknown_subfield": (
            'mutation{ updateOneField(input:{id:"00000000-0000-4000-8000-000000000001", update:{labelSingular:"Probe"}}){ bogusZzz } }',
            {},
            None,
        ),
        "payload_nested_unknown_subfield": (
            'mutation{ updateOneField(input:{id:"00000000-0000-4000-8000-000000000001", update:{labelSingular:"Probe"}}){ object{ bogusZzz } } }',
            {},
            None,
        ),
    },
    "deleteOneField": {
        "valid_input": (
            'mutation{ deleteOneField(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ deleteOneField{ id } }", {}, None),
    },
    "createOneIndex": {
        "valid_input": (
            'mutation{ createOneIndex(input:{index:{objectMetadataId:"00000000-0000-4000-8000-000000000001", unique:false, indexKey:{}}}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ createOneIndex{ id } }", {}, None),
    },
    "deleteOneIndex": {
        "valid_input": (
            'mutation{ deleteOneIndex(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ deleteOneIndex{ id } }", {}, None),
    },
    "createWebhook": {
        "valid_input": (
            'mutation{ createWebhook(input:{name:"probe", url:"http://127.0.0.1/hook"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ createWebhook{ id } }", {}, None),
    },
    "updateWebhook": {
        "valid_input": (
            'mutation{ updateWebhook(input:{id:"00000000-0000-4000-8000-000000000001", name:"probe"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ updateWebhook{ id } }", {}, None),
    },
    "deleteWebhook": {
        "valid_id": (
            'mutation{ deleteWebhook(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None
        ),
        "missing_required_arg": ("mutation{ deleteWebhook{ id } }", {}, None),
    },
    "createView": {
        "valid_input": ('mutation{ createView(input:{key:"probe"}){ id } }', {}, None),
        "payload_unknown_subfield": ('mutation{ createView(input:{key:"probe"}){ bogusZzz } }', {}, None),
        "payload_nested_unknown_subfield": (
            'mutation{ createView(input:{key:"probe"}){ viewGroups{ bogusZzz } } }', {}, None
        ),
        "port_extension_input": (
            'mutation{ createView(input:{name:"p",objectMetadataId:"00000000-0000-4000-8000-000000000001",icon:"List",type:TABLE,isPrivate:true}){ id } }',
            {},
            None,
        ),
        "port_extension_input_variable": (
            "mutation C($input: CreateViewInput!){ createView(input:$input){ id } }",
            {
                "input": {
                    "name": "p",
                    "objectMetadataId": "00000000-0000-4000-8000-000000000001",
                    "icon": "List",
                    "type": "TABLE",
                    "isPrivate": True,
                }
            },
            None,
        ),
        "missing_required_arg": ("mutation{ createView{ id } }", {}, None),
    },
    "updateView": {
        "valid_input": (
            'mutation{ updateView(id:"00000000-0000-4000-8000-000000000001", input:{name:"probe"}){ id } }',
            {},
            None,
        ),
        "port_extension_input": (
            'mutation{ updateView(id:"00000000-0000-4000-8000-000000000001", input:{isPrivate:true}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ updateView{ id } }", {}, None),
        "unknown_arg": (
            'mutation{ updateView(bogusArg:1, id:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            None,
        ),
    },
    "deleteView": {
        "valid_id": ('mutation{ deleteView(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "missing_required_arg": ("mutation{ deleteView{ id } }", {}, None),
    },
    "destroyView": {
        "valid_id": ('mutation{ destroyView(id:"00000000-0000-4000-8000-000000000001"){ id } }', {}, None),
        "valid_input": ('mutation{ destroyView(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }', {}, PORT),
        "missing_required_arg": ("mutation{ destroyView{ id } }", {}, None),
    },
    "createViewField": {
        "valid_input": (
            'mutation{ createViewField(input:{viewId:"00000000-0000-4000-8000-000000000001", fieldMetadataId:"00000000-0000-4000-8000-000000000002"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ createViewField{ id } }", {}, None),
    },
    "updateViewField": {
        "valid_input": (
            'mutation{ updateViewField(input:{id:"00000000-0000-4000-8000-000000000001", position:1}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ updateViewField{ id } }", {}, None),
    },
    "deleteViewField": {
        "valid_input": (
            'mutation{ deleteViewField(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ deleteViewField{ id } }", {}, None),
    },
    "destroyViewField": {
        "valid_input": (
            'mutation{ destroyViewField(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }',
            {},
            PORT,
        ),
    },
    "createManyViewFields": {
        "valid_inputs": ("mutation{ createManyViewFields(inputs:[]){ id } }", {}, None),
        "payload_unknown_subfield": ("mutation{ createManyViewFields(inputs:[]){ bogusZzz } }", {}, None),
        "missing_required_arg": ("mutation{ createManyViewFields{ id } }", {}, None),
    },
    "createViewFilter": {
        "valid_input": (
            'mutation{ createViewFilter(input:{viewId:"00000000-0000-4000-8000-000000000001", fieldMetadataId:"00000000-0000-4000-8000-000000000002", operand:IS, value:"x"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ createViewFilter{ id } }", {}, None),
        "operand_bogus_literal": (
            'mutation{ createViewFilter(input:{viewId:"00000000-0000-4000-8000-000000000001", fieldMetadataId:"00000000-0000-4000-8000-000000000002", operand:BOGUS_OP, value:"x"}){ id } }',
            {},
            None,
        ),
        "operand_bogus_variable": (
            "mutation F($input: CreateViewFilterInput){ createViewFilter(input:$input){ id } }",
            {
                "input": {
                    "viewId": "00000000-0000-4000-8000-000000000001",
                    "fieldMetadataId": "00000000-0000-4000-8000-000000000002",
                    "operand": "BOGUS_OP",
                    "value": "x",
                }
            },
            None,
        ),
        "input_unknown_field": (
            'mutation{ createViewFilter(input:{bogusProp:1}){ id } }', {}, None
        ),
    },
    "updateViewFilter": {
        "valid_input": (
            'mutation{ updateViewFilter(input:{id:"00000000-0000-4000-8000-000000000001", value:"x"}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ updateViewFilter{ id } }", {}, None),
    },
    "destroyViewFilter": {
        "valid_input": (
            'mutation{ destroyViewFilter(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }',
            {},
            PORT,
        ),
        "valid_id": (
            'mutation{ destroyViewFilter(id:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            REFERENCE,
        ),
    },
    "createViewSort": {
        "valid_input": (
            'mutation{ createViewSort(input:{viewId:"00000000-0000-4000-8000-000000000001", fieldMetadataId:"00000000-0000-4000-8000-000000000002", direction:ASC}){ id } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ createViewSort{ id } }", {}, None),
    },
    "updateViewSort": {
        "valid_input": (
            'mutation{ updateViewSort(input:{id:"00000000-0000-4000-8000-000000000001", direction:DESC}){ id } }',
            {},
            None,
        ),
        "payload_unknown_subfield": (
            'mutation{ updateViewSort(input:{id:"00000000-0000-4000-8000-000000000001", direction:DESC}){ bogusZzz } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ updateViewSort{ id } }", {}, None),
    },
    "destroyViewSort": {
        "valid_input": (
            'mutation{ destroyViewSort(input:{id:"00000000-0000-4000-8000-000000000001"}){ id } }',
            {},
            PORT,
        ),
        "valid_id": (
            'mutation{ destroyViewSort(id:"00000000-0000-4000-8000-000000000001"){ id } }',
            {},
            REFERENCE,
        ),
    },
    "addQueryToEventStream": {
        "valid_input": (
            'mutation{ addQueryToEventStream(input:{eventStreamId:"s", queryId:"q"}){ success } }',
            {},
            None,
        ),
        "missing_required_arg": ("mutation{ addQueryToEventStream{ success } }", {}, None),
    },
    "removeQueryFromEventStream": {
        "valid_input": (
            'mutation{ removeQueryFromEventStream(input:{queryId:"q"}){ success } }', {}, None
        ),
        "missing_required_arg": ("mutation{ removeQueryFromEventStream{ success } }", {}, None),
    },
    "signIn": {
        "valid": (
            'mutation{ signIn(email:"probe@example.com", password:"secret"){ availableWorkspaces{ availableWorkspacesForSignIn{ id } } } }',
            {},
            None,
        ),
        "unknown_arg": (
            'mutation{ signIn(bogusArg:1, email:"probe@example.com"){ availableWorkspaces{ availableWorkspacesForSignIn{ id } } } }',
            {},
            None,
        ),
        "missing_required_arg": (
            "mutation{ signIn{ availableWorkspaces{ availableWorkspacesForSignIn{ id } } } }",
            {},
            None,
        ),
        "email_wrong_type_variable": (
            "mutation S($email: String!){ signIn(email:$email){ availableWorkspaces{ availableWorkspacesForSignIn{ id } } } }",
            {"email": 12345},
            None,
        ),
    },
    "checkUserExists": {
        "valid": ('query{ checkUserExists(email:"probe@example.com"){ exists } }', {}, None),
        "email_wrong_type_variable": (
            "query C($email: String!){ checkUserExists(email:$email){ exists } }",
            {"email": 12345},
            None,
        ),
        "email_string_variable_declared_string": (
            "query C($email: String){ checkUserExists(email:$email){ exists } }",
            {"email": "probe@example.com"},
            None,
        ),
    },
    "trackAnalytics": {
        "valid": ('mutation{ trackAnalytics(type:TRACK, name:"x"){ success } }', {}, None),
        "unknown_arg": ("mutation{ trackAnalytics(bogusArg:1){ success } }", {}, None),
    },
    "currentUser": {
        "valid": ("query{ currentUser{ id } }", {}, None),
        "unknown_subfield": ("query{ currentUser{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ currentUser(bogusArg:1){ id } }", {}, None),
        "port_only_fields": (
            "query{ currentUser{ timeZone dateFormat openRecordIn calendarStartDay currentUserWorkspace{ id } } }",
            {},
            PORT,
        ),
    },
    "commandMenuItems": {
        "valid": (
            "query{ commandMenuItems(paging:{first:10}, filter:{}){ edges{ node{ id } } } }",
            {},
            PORT,
        ),
        "valid_plain": ("query{ commandMenuItems{ id } }", {}, None),
        "unknown_subfield": ("query{ commandMenuItems{ bogusZzz } }", {}, None),
    },
    "views_legacy": {
        "views_unknown_root": ("query{ views(paging:{first:1}, filter:{}){ edges{ node{ id } } } }", {}, None),
        "viewFields_unknown_root": (
            "query{ viewFields(paging:{first:1}, filter:{}){ edges{ node{ id } } } }", {}, None
        ),
        "viewFilters_unknown_root": ("query{ viewFilters{ id } }", {}, None),
        "viewSorts_unknown_root": ("query{ viewSorts{ id } }", {}, None),
    },
    "findManyApplications": {
        "valid": ("query{ findManyApplications{ id } }", {}, None),
        "unknown_subfield": ("query{ findManyApplications{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ findManyApplications(bogusArg:1){ id } }", {}, None),
        "no_selection": ("query{ findManyApplications }", {}, None),
    },
    "findManyLogicFunctions": {
        "valid": ("query{ findManyLogicFunctions{ id } }", {}, None),
        "unknown_subfield": ("query{ findManyLogicFunctions{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ findManyLogicFunctions(bogusArg:1){ id } }", {}, None),
        "no_selection": ("query{ findManyLogicFunctions }", {}, None),
    },
    "frontComponents": {
        "valid": ("query{ frontComponents{ id } }", {}, None),
        "unknown_subfield": ("query{ frontComponents{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ frontComponents(bogusArg:1){ id } }", {}, None),
        "no_selection": ("query{ frontComponents }", {}, None),
    },
    "getPageLayouts": {
        "valid": ("query{ getPageLayouts{ id } }", {}, None),
        "unknown_subfield": ("query{ getPageLayouts{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ getPageLayouts(bogusArg:1){ id } }", {}, None),
        "no_selection": ("query{ getPageLayouts }", {}, None),
        "pageLayoutType_bogus_literal": (
            "query{ getPageLayouts(pageLayoutType:NOT_A_TYPE){ id } }", {}, None
        ),
        "pageLayoutType_bogus_variable": (
            "query P($pageLayoutType: PageLayoutType){ getPageLayouts(pageLayoutType:$pageLayoutType){ id } }",
            {"pageLayoutType": "NOT_A_TYPE"},
            None,
        ),
        "pageLayoutType_wrong_type_variable": (
            "query P($pageLayoutType: PageLayoutType){ getPageLayouts(pageLayoutType:$pageLayoutType){ id } }",
            {"pageLayoutType": 12345},
            None,
        ),
        "objectMetadataId_wrong_type_variable": (
            "query O($objectMetadataId: String){ getPageLayouts(objectMetadataId:$objectMetadataId){ id } }",
            {"objectMetadataId": 12345},
            None,
        ),
    },
    "myConnectedAccounts": {
        "valid": ("query{ myConnectedAccounts{ id } }", {}, None),
        "unknown_subfield": ("query{ myConnectedAccounts{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ myConnectedAccounts(bogusArg:1){ id } }", {}, None),
        "no_selection": ("query{ myConnectedAccounts }", {}, None),
    },
    "navigationMenuItems": {
        "valid": ("query{ navigationMenuItems{ id } }", {}, None),
        "unknown_subfield": ("query{ navigationMenuItems{ bogusZzz } }", {}, None),
        "unknown_arg": ("query{ navigationMenuItems(bogusArg:1){ id } }", {}, None),
        "no_selection": ("query{ navigationMenuItems }", {}, None),
    },
    "graphql_transport": {
        "unknown_subfield": (
            "query{ aggregatePeople(objectMetadataId:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
            {},
            None,
        ),
        "unknown_arg": (
            "query{ aggregatePeople(bogusArg:1){ count } }",
            {},
            None,
        ),
        "unknown_root": ("query{ bogusRootZzz{ id } }", {}, None),
        "missing_required_arg": ("query{ findOneWorkspaceMember{ id } }", {}, None),
    },
    "unknown_root": {
        "bogus_root": ("query{ bogusRootZzz{ id } }", {}, None),
        "empty_selection": ("query{ getViews }", {}, None),
    },
}

REST_CASES = [
    ("GET", "/rest/people?fields=", None),
    ("GET", "/rest/people?fields=bogusZzz", None),
    ("GET", "/rest/people?fields=name,bogusZzz", None),
    ("GET", "/rest/people?bogusParam=1&limit=1", None),
    ("GET", "/rest/people?limit=bogus", None),
    ("GET", "/rest/people?limit=-5", None),
    ("GET", "/rest/people?limit=0", None),
    ("GET", "/rest/people?depth=9", None),
    ("GET", "/rest/people?filter=notjson", None),
    ("GET", "/rest/people?order_by=name[Bogus]", None),
    ("GET", "/rest/people?group_by=bogusZzz&limit=1", None),
    ("GET", "/rest/people/11111111-1111-1111-1111-111111111111", None),
    ("GET", "/rest/bogus-object-zzz", None),
    ("GET", "/rest/people?fields=company&depth=1&limit=1", None),
    ("POST", "/rest/people", '{"bogusField":1}'),
    ("POST", "/rest/people", "not-json"),
    ("PATCH", "/rest/people/11111111-1111-1111-1111-111111111111", '{"firstName":"probe"}'),
    ("GET", "/rest/people", "UNAUTHENTICATED"),
]


def post_graphql(base, payload, token, path="/metadata"):
    req = urllib.request.Request(
        base.rstrip("/") + path,
        data=json.dumps(payload).encode(),
        method="POST",
    )
    req.add_header("content-type", "application/json")
    if token:
        req.add_header("authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except Exception:
            return error.code, {"raw": raw[:200]}
    except Exception as error:
        return 0, {"error": str(error)}


def http_call(base, method, path, body, token):
    req = urllib.request.Request(
        base.rstrip("/") + path,
        data=body.encode() if body is not None else None,
        method=method,
    )
    req.add_header("content-type", "application/json")
    if token:
        req.add_header("authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            return response.status, decode(response.read().decode())
    except urllib.error.HTTPError as error:
        return error.code, decode(error.read().decode())
    except Exception as error:
        return 0, {"error": str(error)}


def decode(raw):
    try:
        return json.loads(raw)
    except Exception:
        return {"raw": raw[:200]}


def summarise(status, body):
    if isinstance(body, dict) and "errors" in body:
        errors = []
        for err in body.get("errors", []):
            extensions = err.get("extensions") or {}
            errors.append(
                {
                    "message": scrub(str(err.get("message"))),
                    "code": extensions.get("code"),
                    "subCode": extensions.get("subCode"),
                }
            )
        return {"http": status, "hasData": body.get("data") not in (None, {}), "errors": errors}
    if isinstance(body, dict) and "data" in body:
        return {"http": status, "hasData": body.get("data") is not None, "errors": []}
    return {"http": status, "body": scrub(json.dumps(body))[:300]}


def main():
    label, base, out = sys.argv[1], sys.argv[2], sys.argv[3]
    audience = REFERENCE if label == REFERENCE else PORT
    token = None
    if len(sys.argv) > 4:
        token = json.load(open(sys.argv[4]))["token"]
    result = {
        "label": label,
        "base": base,
        "credential": "token" if token else "none",
        "ops": {},
        "rest": {},
    }
    for op, scenarios in OPS.items():
        path = OP_PATH.get(op, "/metadata")
        entry = {"endpoint": path}
        for name, (query, variables, scope) in scenarios.items():
            if scope in (REFERENCE, PORT) and scope != audience:
                continue
            call_token = None if scope == "unauthenticated" else token
            payload = {"query": query}
            if variables:
                payload["variables"] = variables
            status, body = post_graphql(base, payload, call_token, path)
            entry[name] = summarise(status, body)
        result["ops"][op] = entry
    for method, path, body in REST_CASES:
        call_token = None if body == "UNAUTHENTICATED" else token
        payload = None if body == "UNAUTHENTICATED" else body
        status, parsed = http_call(base, method, path, payload, call_token)
        result["rest"]["%s %s" % (method, path)] = summarise(status, parsed)
    directory = os.path.dirname(os.path.abspath(out))
    if directory:
        os.makedirs(directory, exist_ok=True)
    with open(out, "w") as handle:
        json.dump(result, handle, indent=2)
    cases = sum(len(v) - 1 for v in result["ops"].values()) + len(result["rest"])
    print("wrote", out, "cases:", cases)
    return 0


if __name__ == "__main__":
    sys.exit(main())
