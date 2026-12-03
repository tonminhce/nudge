| plane | case | token | match | ref status | ref code/subCode + message | port status | port code/subCode + message |
|---|---|---|---|---|---|---|---|
| /metadata | alias-eof | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | anon-def-and-use | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Cannot query field "id" on ty… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$b" is not defined. / Variable "$a" is never … |
| /metadata | anon-undeclared-named-op | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$missing" is not defined by operation "Named". | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$missing" is not defined by operation "Named". |
| /metadata | anon-unused-var | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is never used. | 200 | GRAPHQL_VALIDATION_FAILED \| Variable "$id" is never used. |
| /metadata | args-eof | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | bad-lit-char | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "@". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "@". |
| /metadata | bare-dollar | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found ")". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found ")". |
| /metadata | deep-12 | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "}". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "}". |
| /metadata | deep-5 | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "}". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "}". |
| /metadata | empty-doc | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected <EOF>. |
| /metadata | kw-junk | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected Name "banana". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected Name "banana". |
| /metadata | lit-close-paren | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected ")". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected ")". |
| /metadata | multiline-trunc | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | multiline-unused | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$a" is never used in operation "Two". / Varia… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$a" is never used in operation "Two". / Varia… |
| /metadata | name-after-kw | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected "{", found Name "bar". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected "{", found Name "bar". |
| /metadata | objlit-eof | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | op-name-eof | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected "{", found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected "{", found <EOF>. |
| /metadata | same-var-twice | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Can… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$a" is not defined … |
| /metadata | selset-eof | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | stray-brace-r | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "}". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected "}". |
| /metadata | stray-paren | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found ")". | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found ")". |
| /metadata | trunc-args | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unexpected <EOF>. |
| /metadata | trunc-object | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | two-undeclared | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Can… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$a" is not defined … |
| /metadata | two-unused-vars | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$a" is never used in operation "Two". / Varia… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$a" is never used in operation "Two". / Varia… |
| /metadata | type-eof | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected Name, found <EOF>. |
| /metadata | undeclared-named | valid | yes | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$missing" is not defined by operation "Named"… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Variable "$missing" is not defined by operation "Named"… |
| /metadata | undef-and-used-order | valid | NO | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Can… | 200 | GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED GRAPHQL_VALIDATION_FAILED \| Var… |
| /metadata | unterm-string | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unterminated string. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Unterminated string. |
| /metadata | vardef-eof | valid | yes | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected "$", found <EOF>. | 200 | GRAPHQL_PARSE_FAILED \| Syntax Error: Expected "$", found <EOF>. |
