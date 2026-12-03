| plane | case | token | match | ref status | ref code/subCode + message | port status | port code/subCode + message |
|---|---|---|---|---|---|---|---|
| /graphql | bad-enum-literal | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-enum-literal | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-enum-literal | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-enum-literal | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | bad-enum-literal | valid | NO | 200 | BAD_USER_INPUT/FIELD_NOT_FOUND \| Field "title" does not exist or is not sortable | 200 | BAD_USER_INPUT/FIELD_NOT_FOUND \| Field "title" does not exist or is not sortable |
| /graphql | bad-filter-operator | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-filter-operator | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-filter-operator | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-filter-operator | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | bad-filter-operator | valid | NO | 200 | BAD_USER_INPUT/INVALID_ARGS_FILTER \| Sub field "notARealOperator" not found for composite type: FULL_NAME.  | 200 | BAD_USER_INPUT/INVALID_ARGS_FILTER \| Sub field "notARealOperator" not found for composite type: FULL_NAME.  |
| /graphql | bad-variable | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-variable | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-variable | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-variable | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | bad-variable | valid | NO | 200 | BAD_USER_INPUT/INVALID_QUERY_INPUT \| Invalid argument: "first" must be a number | 200 | (no errors) \| - |
| /graphql | bad-variable-value | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-variable-value | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-variable-value | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | bad-variable-value | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | bad-variable-value | valid | NO | 200 | BAD_USER_INPUT/INVALID_QUERY_INPUT \| Invalid argument: "first" must be a number | 200 | (no errors) \| - |
| /graphql | deep-field | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | deep-field | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | deep-field | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | deep-field | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | deep-field | valid | NO | 200 | (no errors) \| - | 200 | GRAPHQL_VALIDATION_FAILED \| Too many nested fragment spreads. |
| /graphql | missing-required-arg | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | missing-required-arg | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | missing-required-arg | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | missing-required-arg | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | missing-required-arg | valid | NO | 200 | BAD_USER_INPUT/INVALID_QUERY_INPUT \| Missing filter argument | 200 | BAD_USER_INPUT \| Missing filter argument |
| /graphql | read-baseline | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | read-baseline | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | read-baseline | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | read-baseline | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | read-baseline | valid | order | 200 | (no errors) \| - | 200 | (no errors) \| - |
| /graphql | syntax-error | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | syntax-error | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | syntax-error | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | syntax-error | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | syntax-error | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /graphql | typename | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | typename | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | typename | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | typename | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | typename | valid | yes | 200 | (no errors) \| - | 200 | (no errors) \| - |
| /graphql | undeclared-variable | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | undeclared-variable | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | undeclared-variable | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | undeclared-variable | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | undeclared-variable | valid | NO | 200 | (no errors) \| - | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$first" is not defined. |
| /graphql | unknown-arg | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-arg | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-arg | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-arg | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | unknown-arg | valid | NO | 200 | BAD_USER_INPUT/INVALID_QUERY_INPUT \| Argument not allowed: notAnArg | 200 | (no errors) \| - |
| /graphql | unknown-input-field | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-input-field | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-input-field | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-input-field | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | unknown-input-field | valid | NO | 200 | BAD_USER_INPUT/INVALID_ARGS_FILTER \| Object person doesn't have any "notAField" field. Filter keys must be  | 200 | BAD_USER_INPUT/INVALID_ARGS_FILTER \| Field metadata not found for field: notAField |
| /graphql | unknown-root-field | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-root-field | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-root-field | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unknown-root-field | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | unknown-root-field | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Cannot query field "thisRootFieldDoesNotExist" on type "Query". | 200 | GRAPHQL_VALIDATION_FAILED \| Cannot query field "thisRootFieldDoesNotExist" on type "Query". |
| /graphql | unused-variable | bad-signature | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unused-variable | garbage | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unused-variable | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /graphql | unused-variable | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Authentication required |
| /graphql | unused-variable | valid | NO | 200 | (no errors) \| - | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$first" is never used in operation "Unused". |
| /metadata | bad-enum-literal | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-enum-literal | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-enum-literal | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-enum-literal | none | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Value "NOT_A_LAYOUT_TYPE" does not exist in "PageLayoutType" enum. | 200 | GRAPHQL_VALIDATION_FAILED \| Value "NOT_A_LAYOUT_TYPE" does not exist in "PageLayoutType" enum. |
| /metadata | bad-enum-literal | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Value "NOT_A_LAYOUT_TYPE" does not exist in "PageLayoutType" enum. | 200 | GRAPHQL_VALIDATION_FAILED \| Value "NOT_A_LAYOUT_TYPE" does not exist in "PageLayoutType" enum. |
| /metadata | bad-filter-operator | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-filter-operator | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-filter-operator | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-filter-operator | none | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notARealOperator" is not defined by type "Object… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notARealOperator" is not defined by type "Object… |
| /metadata | bad-filter-operator | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notARealOperator" is not defined by type "Object… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notARealOperator" is not defined by type "Object… |
| /metadata | bad-variable | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-variable | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-variable | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-variable | none | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "Int!" used in position expecting type "String! | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "Int!" used in position expecting type "String! |
| /metadata | bad-variable | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "Int!" used in position expecting type "String! | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "Int!" used in position expecting type "String! |
| /metadata | bad-variable-value | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-variable-value | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-variable-value | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | bad-variable-value | none | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "String" used in position expecting type "Strin | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "String" used in position expecting type "Strin |
| /metadata | bad-variable-value | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "String" used in position expecting type "Strin | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" of type "String" used in position expecting type "Strin |
| /metadata | deep-field | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | deep-field | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | deep-field | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | deep-field | none | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Max… | 200 | GRAPHQL_VALIDATION_FAILED \| Too many nested fragment spreads. |
| /metadata | deep-field | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Maximum introspection depth exceeded | 200 | GRAPHQL_VALIDATION_FAILED \| Too many nested fragment spreads. |
| /metadata | missing-required-arg | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | missing-required-arg | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | missing-required-arg | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | missing-required-arg | none | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Field "getView" argument "id" of type "String!" is required, but it wa | 200 | GRAPHQL_VALIDATION_FAILED \| Field "getView" argument "id" of type "String!" is required, but it wa |
| /metadata | missing-required-arg | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED \| Field "getView" argument "id" of type "String!" is required, but it wa | 200 | GRAPHQL_VALIDATION_FAILED \| Field "getView" argument "id" of type "String!" is required, but it wa |
| /metadata | read-baseline | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | read-baseline | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | read-baseline | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | read-baseline | none | yes | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Missing authentication token | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Missing authentication token |
| /metadata | read-baseline | valid | NO | 200 | (no errors) \| - | 200 | INTERNAL_SERVER_ERROR \| error occurred while decoding column "user_workspace_id": unexpected n |
| /metadata | syntax-error | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | syntax-error | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | syntax-error | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | syntax-error | none | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | syntax-error | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | typename | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | typename | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | typename | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | typename | none | yes | 200 | (no errors) \| - | 200 | (no errors) \| - |
| /metadata | typename | valid | yes | 200 | (no errors) \| - | 200 | (no errors) \| - |
| /metadata | undeclared-variable | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | undeclared-variable | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | undeclared-variable | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | undeclared-variable | none | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is not defined. | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is not defined. |
| /metadata | undeclared-variable | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is not defined. | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is not defined. |
| /metadata | unknown-arg | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-arg | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-arg | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-arg | none | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Unknown argument "notAnArg" on field "Query.getView". /… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Unknown argument "notAnArg" on field "Query.getView". /… |
| /metadata | unknown-arg | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Unknown argument "notAnArg" on field "Query.getView". /… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Unknown argument "notAnArg" on field "Query.getView". /… |
| /metadata | unknown-input-field | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-input-field | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-input-field | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-input-field | none | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notAField" is not defined by type "CursorPaging"… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notAField" is not defined by type "CursorPaging"… |
| /metadata | unknown-input-field | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notAField" is not defined by type "CursorPaging"… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Field "notAField" is not defined by type "CursorPaging"… |
| /metadata | unknown-root-field | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-root-field | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-root-field | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unknown-root-field | none | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Cannot query field "thisRootFieldDoesNotExist" on type "Query". | 200 | GRAPHQL_VALIDATION_FAILED \| Cannot query field "thisRootFieldDoesNotExist" on type "Query". |
| /metadata | unknown-root-field | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Cannot query field "thisRootFieldDoesNotExist" on type "Query". | 200 | GRAPHQL_VALIDATION_FAILED \| Cannot query field "thisRootFieldDoesNotExist" on type "Query". |
| /metadata | unused-variable | bad-signature | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unused-variable | garbage | NO | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unused-variable | garbage-jwt | NO | 200 | INTERNAL_SERVER_ERROR \| Internal Server Error | 200 | UNAUTHENTICATED/UNAUTHENTICATED \| Token invalid. |
| /metadata | unused-variable | none | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is never used in operation "Unused". | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is never used in operation "Unused". |
| /metadata | unused-variable | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is never used in operation "Unused". | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is never used in operation "Unused". |
