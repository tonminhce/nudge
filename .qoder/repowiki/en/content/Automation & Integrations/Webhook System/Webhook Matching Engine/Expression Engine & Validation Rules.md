# Expression Engine & Validation Rules

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/workflow/expression/mod.rs)
- [tokenizer.rs](file://rust/crates/server/src/workflow/expression/tokenizer.rs)
- [parser.rs](file://rust/crates/server/src/workflow/expression/parser.rs)
- [value.rs](file://rust/crates/server/src/workflow/expression/value.rs)
- [fields.rs](file://rust/crates/server/src/workflow/expression/fields.rs)
- [functions.rs](file://rust/crates/server/src/workflow/expression/functions.rs)
- [evaluator.rs](file://rust/crates/server/src/workflow/expression/evaluator.rs)
- [validation_rules.rs](file://rust/crates/server/src/metadata/api/validation_rules.rs)
</cite>

## Table of Contents

1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Conclusion

## Introduction

This document explains the standalone expression engine used for workflow condition expressions and validation-rule expressions, plus the GraphQL handler that exposes validation-rule metadata. The engine is implemented as a small declarative language supporting identifiers, numeric and text literals, unary and binary operators, function calls, structured field paths, date/time helpers, and special variables for record values, previous-record values, and the evaluation timestamp.

Its main purpose in this codebase is twofold:

1. **Compilation**: Validate a human-written expression string against a schema of available fields, resolve identifier paths to stable field identifiers, and produce a compact in-memory representation together with read binding information.
2. **Evaluation**: Execute the compiled expression against current record data and optional previous-record data at runtime, producing a boolean pass/fail result or an error suitable for validation feedback.

The same tokenizer and parser underpin both `workflow/expression` and the broader validation subsystem. The public contract is exposed through the `Workflow::expression` module, while the GraphQL API layer persists and serves rule metadata but delegates expression validity checks to the same compiler.

## Project Structure

The expression engine lives inside `rust/crates/server/src/workflow/expression`. It separates lexical analysis, parsing, type-safe value representation, field schema resolution, built-in functions, and runtime evaluation into focused files.

```mermaid
graph TB
    token["Tokenizer<br/>lexical_analysis"]
    parse["Parser<br/>grammar_and_parsing"]
    value["RuleValue<br/>runtime_value_types"]
    fields["Field registry<br/>bindings_and_resolution"]
    funcs["Function catalog<br/>built-ins"]
    eval["Evaluator<br/>compilation_and_execution"]
    graphql["GraphQL handler<br/>validation rules API"]

    token --> parse
    parse --> eval
    fields --> eval
    funcs --> eval
    value --> eval
    fields --> graphql
    eval --> graphql
```

**Diagram sources**
- [tokenizer.rs](file://rust/crates/server/src/workflow/expression/tokenizer.rs)
- [parser.rs](file://rust/crates/server/src/workflow/expression/parser.rs)
- [value.rs](file://rust/crates/server/src/workflow/expression/value.rs)
- [fields.rs](file://rust/crates/server/src/workflow/expression/fields.rs)
- [functions.rs](file://rust/crates/server/src/workflow/expression/functions.rs)
- [evaluator.rs](file://rust/crates/server/src/workflow/expression/evaluator.rs)
- [validation_rules.rs](file://rust/crates/server/src/metadata/api/validation_rules.rs)

## Core Components

### Public Entry Point

The `workflow/expression` module re-exports the types required by callers:

| Export | Meaning |
|---|---|
| `compile_validation_rule_expression` | Compiles an expression string and validates it against declared fields. |
| `CompilationResult` | Distinguishes successfully compiled expressions from compilation-time errors. |
| `EvaluationResult` | Distinguishes passed, failed, and errored runtime evaluation outcomes. |
| `ExpressionError` | Represents an exception during compilation or evaluation. |
| `ValidationRuleEvaluator` | Reusable evaluator backed by one compiled expression. |
| `ValidationRuleBindings` | Stable mapping from path-like variable names to field identifiers. |
| `ValidationRuleFieldDescriptor` | Describes a field available inside expression contexts. |
| `VALIDATION_RULE_NOW_VARIABLE_NAME` | Reserved name for the current evaluation time variable. |
| `VALIDATION_RULE_PREVIOUS_VARIABLE_NAME` | Reserved name for the previous-record context variable. |
| `Expression` | Compile-time AST. |
| `RuleValue` | Runtime value type used across evaluation and functions. |

**Section sources**
- [mod.rs:1-19](file://rust/crates/server/src/workflow/expression/mod.rs#L1-L19)

### Tokenizer

The tokenizer breaks an expression string into meaningful tokens. It recognizes:

- Whitespace
- Numbers: integers and decimal numbers
- Strings: single-quoted or double-quoted strings
- Paths: dotted identifiers such as `company.address.city`
- Symbols: multi-character symbols such as `>>>`, `==`, `!=`, `<=`, `>=`, `&&`, `||`, `<<`, `>>`, and `**`, plus single-character symbols
- Unclosed-string detection: a malformed quoted string becomes `UnclosedString` rather than terminating silently

The implementation reads character-by-character without a full lexer generator. Numeric reading only requires ASCII digits; string parsing handles simple escape sequences including newlines, tabs, carriage returns, backslashes, and escaped quote characters.

A convenience helper filters out whitespace tokens, returning the `meaningful_tokens` vector consumed by the parser and higher-level validators.

**Key design points:**

- Token text retains source material so syntax diagnostics can point to the original substring.
- Path scanning supports dotted identifier chains but stops before trailing dots, because the grammar does not permit trailing member access.
- Symbol scanning prefers longest multi-character match, which prevents `<` from being misread when `<<` follows.

**Section sources**
- [tokenizer.rs:1-200](file://rust/crates/server/src/workflow/expression/tokenizer.rs#L1-L200)

### Parser

The parser consumes `meaningful_tokens` and builds the `Expression` AST. Its grammar supports:

| Construct | Example | Notes |
|---|---|---|
| Number literal | `42`, `3.14` | Parsed as `f64`. |
| String literal | `'a'`, `"text"` | Escape sequences are handled before the parser sees them. |
| Boolean literal | Not tokenized directly here; constructed during evaluation. |
| Identifier path | `employees` or `company.employees.name` | Dotted path is kept as a single path string. |
| Function call | `isDefined(name)` | Name followed by parenthesized arguments. |
| Unary operator | `-x`, `+x`, `!x` | Precedence-based recursive descent. |
| Binary operator | Logical, comparison, arithmetic, bitwise, and shift operators. | Operator precedence governs association order. |

Supported binary operators include logical operations, comparisons, numeric operations, `in`, bit shifts, bitwise operators, and exponentiation syntax, though the exponentiation operator is explicitly rejected at runtime.

```mermaid
classDiagram
    class Expression {
        +Number(f64)
        +String(String)
        +Boolean(bool)
        +Path(String)
        +Call{name, arguments}
        +Unary{operator, operand}
        +Binary{operator, left, right}
    }

    class UnaryOperator {
        <<enumeration>>
        Negate
        Plus
        Not
    }

    class BinaryOperator {
        <<enumeration>>
        Or
        And
        BitwiseOr
        BitwiseXor
        BitwiseAnd
        Equal
        NotEqual
        GreaterThan
        GreaterThanOrEqual
        LessThan
        LessThanOrEqual
        In
        LeftShift
        RightShift
        UnsignedRightShift
        Add
        Subtract
        Multiply
        Divide
        Remainder
        Power
        from_symbol(symbol)
        precedence()
    }

    class ParseError {
        +message String
        +code &'static str
    }

    Expression --> UnaryOperator : "uses"
    Expression --> BinaryOperator : "uses"
```

**Diagram sources**
- [parser.rs:1-200](file://rust/crates/server/src/workflow/expression/parser.rs#L1-L200)

Parser-specific constraints relevant to validation:

- An empty expression yields `EMPTY_EXPRESSION`.
- An unclosed string yields `UNCLOSED_TEXT`.
- Trailing tokens after a complete expression yield `INVALID_SYNTAX`.
- The `**` exponentiation symbol is rejected with `INVALID_SYNTAX`, even though the symbol exists.

**Section sources**
- [parser.rs:1-200](file://rust/crates/server/src/workflow/expression/parser.rs#L1-L200)

### Value Type

`RuleValue` is the runtime value representation. Its variants are:

| Variant | Runtime meaning |
|---|---|
| `Undefined` | Missing or absent value. |
| `Null` | Explicit JSON null. |
| `Placeholder(BTreeMap)` | Intermediate computed subobject whose leaf values may be missing. Used during path traversal so later segments can be resolved lazily. |
| `Boolean` | Strict true/false. |
| `Number` | Floating-point number. |
| `String` | UTF-8 text. |
| `Array(Vec)` | Homogeneous collection for contains-length checks. |
| `Object` | Structured field with named fields and optional composite-type metadata. |

The value type includes utility methods for truthiness testing, safe typed extraction, dot-access lookup, and conversion to text representations. Importantly:

- `Undefined`, `Null`, and `Placeholder(_)` are treated as falsey.
- Numeric formatting converts `NaN`, infinity, whole numbers below a safe integer threshold, and normal floats differently.
- Text representation of arrays joins items with commas, skipping undefined/null array entries.
- Object values stringify as `[object Object]`.

**Section sources**
- [value.rs:1-97](file://rust/crates/server/src/workflow/expression/value.rs#L1-L97)

### Field Registry and Validation-Rule Bindings

The field descriptor describes what paths are valid:

| Descriptor field | Role |
|---|---|
| `name` | Root path segment visible in expressions. |
| `field_type` | Determines whether nested subfields exist and how unknown values normalize. |
| `universal_identifier` | Stable machine-readable identifier emitted in bindings. |
| `relation_type` | Declares relation shape metadata. |
| `relation_target_fields` | Declares allowed target fields for relations, enabling cross-object access like `company.name`. |

Special constants expose reserved variable names:

| Constant | Variable name | Meaning |
|---|---|---|
| `VALIDATION_RULE_PREVIOUS_VARIABLE_NAME` | `previous` | Previous record state when comparing changes. |
| `VALIDATION_RULE_NOW_VARIABLE_NAME` | `now` | Current evaluation timestamp provided as ISO-8601 text. |
| `VALIDATION_RULE_EXPRESSION_MAX_LENGTH` | 2000 | Maximum expression length before compilation rejects it. |

Supported composite subfield access includes links, currency, full name, address, actor, emails, phones, rich text, and other composite metadata field types. Only one nesting level beyond the root is permitted for composite subfields. Relation targets can also support one additional member segment.

Validation-rules bindings map readable expression paths to immutable universal identifiers. For example, reading `company.employees` produces a binding entry mapping that path to the employee field’s stable identifier. This lets audit or analytics layers know which database columns were evaluated.

Key path-resolution rules:

- Unknown root identifiers produce `UNKNOWN_FIELD`.
- Paths ending in a relation are rejected under `previous`; previous state is restricted to scalar and composite properties on the record itself.
- Composite or relation property access deeper than allowed produces `SUBFIELD_TOO_DEEP`.
- Accessing an unrecognized composite property produces `UNKNOWN_SUBFIELD`.
- Non-field references such as plain variable names resolve to `NOT_A_VALUE`.
- The `now` variable must stand alone; `now.something` is invalid.

**Section sources**
- [fields.rs:1-200](file://rust/crates/server/src/workflow/expression/fields.rs#L1-L200)

### Function Catalog

Built-in functions are dispatched by name inside the evaluator. They return `RuleValue` and raise `FunctionError`, which the evaluator wraps as `ExpressionError`.

Supported functions include:

| Function | Parameters | Returns | Behavior |
|---|---|---|---|
| `isDefined` | One value | Boolean | True if the value is defined and not null or placeholder-only. |
| `isEmpty` | One value | Boolean | Treats undefined, null, placeholder, empty object/array/string, zero-number semantics appropriately per the validation subsystem. |
| `isNonEmptyString` | One value | Boolean | True only when the argument is a non-empty string. |
| `includes` | Container, needle | Boolean | Array containment uses strict equality; string containment is substring-based. Other container types return false. |
| `arrayLength` | Array or missing | Number | Returns array length or `0` for missing/non-array inputs. |
| `dateDiff` | Date/time pair, unit | Number | Computes difference between two dates in supported units. |
| `dateAdd` | Date/time, amount, unit | Date/text | Adds calendar-aware intervals; month/quarter/year arithmetic normalizes days. |
| `dateTrunc` | Date/time, unit | Date/text | Rounds down to period start. |
| `datePart` | Date/time, part | Number | Extracts year, quarter, month, week, day, day-of-week, hour, minute. |
| `isInRelativeDateRange` | Value, boundary A, boundary B, unit | Boolean | Compares a date value to a relative range using the `now` reference timestamp. |

Date handling distinguishes date-only strings (`YYYY-MM-DD`) from RFC 3339 timestamps. Calendar month arithmetic caps months to `1..=9999`, rounds days toward the end of the target month when necessary, and computes period boundaries according to minutes, hours, days, weeks (ISO), quarters, and years.

```mermaid
flowchart TD
    Start(["Function Call"]) --> CheckName{"Known function?"}
    CheckName -->|"No"| UndefinedError["Throw undefined-function error"]
    CheckName -->|"Yes"| Invoke["Dispatch to built-in function"]
    Invoke --> Args["Evaluate arguments and apply conversions"]
    Args --> Result["Return RuleValue or throw function error"]
    Result --> End(["Expression continues"])
```

**Diagram sources**
- [evaluator.rs:800-895](file://rust/crates/server/src/workflow/expression/evaluator.rs#L800-L895)
- [functions.rs:1-200](file://rust/crates/server/src/workflow/expression/functions.rs#L1-L200)

**Section sources**
- [functions.rs:1-200](file://rust/crates/server/src/workflow/expression/functions.rs#L1-L200)
- [evaluator.rs:800-895](file://rust/crates/server/src/workflow/expression/evaluator.rs#L800-L895)

### Evaluator

The evaluator owns three responsibilities:

1. **Compile**: Validate expression length, reject bracketed access, detect spaced member-dot patterns, tokenize, parse, collect identifier paths, resolve them against field descriptors, build bindings, and construct an evaluator instance.
2. **Execute**: Materialize context values once, traverse nested paths safely, apply unaries and binaries, and resolve function calls.
3. **Constrain**: Require final expression results to be boolean and expose errors with codes suitable for user feedback.

The compilation pipeline is:

```mermaid
flowchart TD
    Input(["Input string and field descriptors"]) --> LengthCheck["Reject empty or too-long expression"]
    LengthCheck --> Tokenize["Tokenize and filter whitespace"]
    Tokenize --> BracketCheck{"Contains '[' ?"}
    BracketCheck -->|"Yes"| RejectBracket["Return BRACKET_ACCESS"]
    BracketCheck -->|"No"| Parse["Parse expression AST"]
    Parse --> ParseOk{"Parsing succeeded?"}
    ParseOk -->|"No"| RejectSyntax["Return parser error"]
    ParseOk -->|"Yes"| SpacedDotCheck["Detect spaced member.dot"]
    SpacedDotCheck -->|"Found"| RejectSpacedDot["Return SPACED_MEMBER_DOT"]
    SpacedDotCheck --> CollectPaths["Collect identifier paths"]
    CollectPaths --> Resolve["Resolve each path against fields"]
    Resolve --> BuildEvaluator["Build ValidationRuleEvaluator"]
    BuildEvaluator --> DryRun["Dry-run evaluation with empty record"]
    DryRun --> EvalOk{"Runtime error?"}
    EvalOk -->|"Yes"| RejectRuntime["Propagate runtime error"]
    EvalOk -->|"No"| Success["Return CompiledExpression"]
```

**Diagram sources**
- [evaluator.rs:1-200](file://rust/crates/server/src/workflow/expression/evaluator.rs#L1-L200)

At execution time, the evaluator constructs a context containing:

- Record fields referenced by the expression.
- `previous` if any path resolves under previous-state semantics.
- `now` when present.

Relation targets are accessed via `relation_target_fields`, allowing expressions to compare a parent record’s relationship target property. If a relation is missing, its children materialize as placeholders so later field access evaluates safely rather than panicking.

Binary and unary logic has explicit coercion and comparison behavior:

- Comparison operators require both operands to be defined.
- Numeric comparisons coerce strings where possible, treating numeric-looking dates specially.
- Equality comparison performs stricter exact matching for non-string types and normalized numeric/date normalization for string-to-string comparisons.
- `and`/`or` evaluate left-to-right with short-circuit semantics but return the selected operand, not merely `true`.
- String addition concatenates; all other arithmetic coerces to `f64`.
- Bitwise and shift operators truncate operands to integers first.
- The exponentiation operator is intentionally disallowed.
- Final evaluation must return a boolean; otherwise, `NON_BOOLEAN_RESULT` is reported.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Compiler as "Compiler"
    participant Parser as "Parser"
    participant Fields as "Field resolver"
    participant Evaluator as "ValidatorRuleEvaluator"
    participant Functions as "Function catalog"

    Caller->>Compiler: compile(expression, fields)
    Compiler->>Compiler: validate_length_and_accessors
    Compiler->>Parser: parse(expression)
    Parser-->>Compiler: Expression AST
    Compiler->>Fields: resolve_paths(paths)
    Fields-->>Compiler: ValidationRuleBindings
    Compiler->>Evaluator: new(compiled)
    Caller->>Evaluator: evaluate(record, previous, now)
    Evaluator->>Evaluator: build_context(record, previous, now)
    Evaluator->>Functions: call_function(name, args)
    Functions-->>Evaluator: RuleValue
    Evaluator-->>Caller: Passed, Failed, or Errored
```

**Diagram sources**
- [evaluator.rs:1-200](file://rust/crates/server/src/workflow/expression/evaluator.rs#L1-L200)
- [evaluator.rs:200-400](file://rust/crates/server/src/workflow/expression/evaluator.rs#L200-L400)
- [evaluator.rs:800-895](file://rust/crates/server/src/workflow/expression/evaluator.rs#L800-L895)

**Section sources**
- [evaluator.rs:1-200](file://rust/crates/server/src/workflow/expression/evaluator.rs#L1-L200)
- [evaluator.rs:200-400](file://rust/crates/server/src/workflow/expression/evaluator.rs#L200-L400)
- [evaluator.rs:400-600](file://rust/crates/server/src/workflow/expression/evaluator.rs#L400-L600)
- [evaluator.rs:600-895](file://rust/crates/server/src/workflow/expression/evaluator.rs#L600-L895)

## Architecture Overview

The system splits cleanly between API concerns and execution concerns:

- The GraphQL handler validates request structure and maps mutations to persistence operations.
- The expression compiler runs immediately when validating saved expressions.
- The evaluator runs again at runtime whenever a validation rule needs to be checked.

```mermaid
graph TB
    Client["Client"]
    GraphQL["GraphQL validation rules handler"]
    SchemaValidator["GraphQL input/output shape validator"]
    Persistence["Validation rule persistence layer"]
    Compiler["compile_validation_rule_expression"]
    Resolver["resolve_validation_rule_identifier_path"]
    Evaluator["ValidationRuleEvaluator"]

    Client --> GraphQL
    GraphQL --> SchemaValidator
    GraphQL --> Persistence
    GraphQL --> Compiler
    Compiler --> Resolver
    Compiler --> Evaluator
```

**Diagram sources**
- [validation_rules.rs:1-200](file://rust/crates/server/src/metadata/api/validation_rules.rs#L1-L200)
- [evaluator.rs:1-200](file://rust/crates/server/src/workflow/expression/evaluator.rs#L1-L200)
- [fields.rs:1-200](file://rust/crates/server/src/workflow/expression/fields.rs#L1-L200)

## Detailed Component Analysis

### Validation-Rule GraphQL Handler

The handler dispatches by selection name and query/mutation direction:

| Operation | Query? | Required arguments | Purpose |
|---|---:|---|---|
| `validationRules` | Yes | `objectMetadataId` | List validation rules for a given object. |
| `validationRulesReadingField` | Yes | `fieldMetadataId` | List validation rules attached to a specific field. |
| `createValidationRule` | No | `input` | Persist a new validation rule. |
| `updateValidationRule` | No | `id`, `input.update` | Partial update of existing rule. |
| `deleteValidationRule` | No | `id` | Remove a rule. |

For create input, required fields are:

| Field | Type category |
|---|---|
| `objectMetadataId` | UUID |
| `errorFieldMetadataId` | Optional UUID |
| `name` | String |
| `description` | Optional String |
| `icon` | Optional String |
| `expression` | String |
| `message` | String |
| `isActive` | Boolean |

Update updates may contain:

| Field | Meaning |
|---|---|
| `errorFieldMetadataId` | Error destination field override. |
| `name` | Display name. |
| `description` | Human explanation. |
| `icon` | UI icon choice. |
| `expression` | Validation expression. |
| `message` | User-facing failure message. |
| `isActive` | Enable/disable flag. |

Only these fields can be queried on a `ValidationRule` response node. Any unknown argument, unknown input field, unknown response field, or selection on primitive fields fails GraphQL validation with a descriptive error.

The handler also maps row records to JSON DTOs containing:

- `id`
- `objectMetadataId`
- `errorFieldMetadataId`
- `name`
- `description`
- `icon`
- `expression`
- `message`
- `isActive`

Notably, this handler appears responsible for exposing validation-rule metadata and routing graph operations. Expression compilation is delegated elsewhere in the application lifecycle, but the expression schema and error messages remain shared with the same expression engine.

**Section sources**
- [validation_rules.rs:1-200](file://rust/crates/server/src/metadata/api/validation_rules.rs#L1-L200)

### Expression Compilation Contract

The compiler enforces a stricter surface area than the raw parser:

| Check | Result |
|---|---|
| Empty expression | `EMPTY_EXPRESSION` |
| More than 2000 characters | `EXPRESSION_TOO_LONG` |
| Square-bracket access | `BRACKET_ACCESS` |
| Invalid token stream | `INVALID_SYNTAX` |
| Unclosed text | `UNCLOSED_TEXT` |
| Incomplete expression | `INCOMPLETE_EXPRESSION` |
| Spaced member-dot like `member . dot` | `SPACED_MEMBER_DOT` |
| Unknown field | `UNKNOWN_FIELD` |
| Subfield depth violation | `SUBFIELD_TOO_DEEP` |
| Unrecognized composite subfield | `UNKNOWN_SUBFIELD` |
| Non-value or inappropriate `previous` usage | `NOT_A_VALUE` or `PREVIOUS_VALUE_OF_RELATION` |
| Final expression does not evaluate to boolean | `NON_BOOLEAN_RESULT` |

This layered validation makes error reporting useful for developers configuring validation rules.

**Section sources**
- [evaluator.rs:1-200](file://rust/crates/server/src/workflow/expression/evaluator.rs#L1-L200)
- [parser.rs:1-200](file://rust/crates/server/src/workflow/expression/parser.rs#L1-L200)
- [fields.rs:1-200](file://rust/crates/server/src/workflow/expression/fields.rs#L1-L200)

### Runtime Evaluation Contract

Runtime evaluation accepts:

- `record`: the current JSON record.
- `previous_record`: optional prior version of the record.
- `now`: ISO 8601 datetime text supplied by the caller.

Returned outcomes are:

| Outcome | When |
|---|---|
| `Passed` | Boolean true. |
| `Failed` | Boolean false. |
| `Errored` | Syntax error, function error, undefined path error, or non-boolean result. |

If no previous record is provided and an expression accesses `previous.*`, the evaluator treats prior values as empty.

**Section sources**
- [evaluator.rs:200-400](file://rust/crates/server/src/workflow/expression/evaluator.rs#L200-L400)

### Built-In Operators and Coercion Rules

| Category | Operators | Notes |
|---|---|---|
| Logical | `or`, `and`, `\|\|`, `&&` | Short-circuit; `or` returns first truthy, `and` returns last checked value. |
| Comparison | `==`, `!=`, `>`, `>=`, `<`, `<=` | Compare numeric or string values; `in` tests array membership. |
| Arithmetic | `+`, `-`, `*`, `/`, `%`, `**` | Addition is overloaded for string concatenation; `**` is syntactically parsed but rejected at runtime. |
| Shift/Bitwise | `|`, `^`, `&`, `<<`, `>>`, `>>>` | Integer-truncated bitwise/shift operations. |
| Unary | `+`, `-`, `!` | Numeric coercion except for boolean negation. |

Comparison treats `undefined`, `null`, and placeholders specially:

- Defined-only comparisons fail rather than raising errors.
- String-to-string comparison can normalize instant-like timestamps to nanoseconds for numeric ordering.
- Plain date-only strings are not normalized unless both sides can be parsed as datetimes or date-only forms participate in symmetric normalization.

Truthiness:

- `Undefined`, `Null`, and `Placeholder` → false.
- `Boolean(true)` → true.
- Nonzero finite number → true.
- Nonempty string → true.
- Arrays and objects → true.

**Section sources**
- [evaluator.rs:600-895](file://rust/crates/server/src/workflow/expression/evaluator.rs#L600-L895)

### Composite Types and Relations

Composite fields allow expression access to a fixed set of nested fields rather than arbitrary nested JSON. Supported properties include:

- Links: primary link label, URL, secondary links.
- Currency: amount micros, currency code.
- Full name: first name, last name.
- Address: street lines, city, postcode, state, country, latitude, longitude.
- Actor: source, workspace member ID, display name, context.
- Emails: primary email, additional emails.
- Phones: phone number, country code, calling code, additional phones.
- Rich text: blocknote, markdown, tip tap structures.

Relations add an extra layer of nesting: a relation field can expose declared target fields, making expressions like `company.employees` legal even though the runtime value might be absent. Missing relations become placeholder objects so subsequent segments do not panic.

**Section sources**
- [fields.rs:1-200](file://rust/crates/server/src/workflow/expression/fields.rs#L1-L200)
- [evaluator.rs:400-600](file://rust/crates/server/src/workflow/expression/evaluator.rs#L400-L600)

## Dependency Analysis

```mermaid
graph LR
    token_mod["tokenizer.rs"]
    parser_mod["parser.rs"]
    value_mod["value.rs"]
    fields_mod["fields.rs"]
    functions_mod["functions.rs"]
    evaluator_mod["evaluator.rs"]
    api_mod["metadata/api/validation_rules.rs"]

    token_mod --> parser_mod
    token_mod --> evaluator_mod
    token_mod --> api_mod
    parser_mod --> evaluator_mod
    value_mod --> evaluator_mod
    fields_mod --> evaluator_mod
    fields_mod --> api_mod
    functions_mod --> evaluator_mod
    evaluator_mod --> api_mod
```

**Diagram sources**
- [tokenizer.rs:1-200](file://rust/crates/server/src/workflow/expression/tokenizer.rs#L1-L200)
- [parser.rs:1-200](file://rust/crates/server/src/workflow/expression/parser.rs#L1-L200)
- [value.rs:1-97](file://rust/crates/server/src/workflow/expression/value.rs#L1-L97)
- [fields.rs:1-200](file://rust/crates/server/src/workflow/expression/fields.rs#L1-L200)
- [functions.rs:1-200](file://rust/crates/server/src/workflow/expression/functions.rs#L1-L200)
- [evaluator.rs:1-200](file://rust/crates/server/src/workflow/expression/evaluator.rs#L1-L200)
- [validation_rules.rs:1-200](file://rust/crates/server/src/metadata/api/validation_rules.rs#L1-L200)

Coupling observations:

- The evaluator depends on every other expression component.
- The API layer depends primarily on fields and expression compilation through shared modules, not on the internal tokenizer directly in the analyzed file.
- Field resolution is central to both compile-time and runtime correctness, tying metadata shape to expression paths.
- The function catalog isolates domain logic such as date arithmetic from general expression evaluation.

## Performance Considerations

Practical performance characteristics include:

- **Expression size limit**: Expressions over 2000 characters are rejected quickly, avoiding costly parsing.
- **Single-pass compilation**: The compiler collects identifiers, parses once, and resolves paths once before construction of the evaluator.
- **Context reuse**: A `ValidationRuleEvaluator` can be reused for multiple evaluation calls with different record payloads.
- **Lazy materialization**: Placeholder objects let deep path traversal avoid allocating large intermediate structures when intermediate nodes are missing.
- **No dynamic dispatch per token**: The parser and evaluator use explicit Rust enums and match arms, avoiding reflection or string-based routing inside hot paths except for function names.

Potential areas to monitor:

- Large relation target field trees increase compile-time path resolution work.
- Expressions with many distinct paths generate larger contexts.
- Date-heavy expressions rely on chrono parsing and calendar arithmetic, which is linear in expression complexity.
- String operations, especially concatenation and regex-free substring search, scale with string lengths.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common Compilation Errors

| Symptom | Likely cause | Resolution |
|---|---|---|
| Expression rejected as empty | Literal empty input or collapsed expression. | Ensure at least one valid expression term. |
| Too long | Exceeds 2000 characters. | Split rule logic into smaller rules or simplify conditions. |
| Bracket access blocked | Use `a.b.c` instead of `a[0].c`. | Replace array-style access with dot notation. |
| Unexpected token | Invalid grammar, extra operator, or incomplete expression. | Simplify and verify unmatched parentheses or operators. |
| Unclosed text | Mismatched or missing quote. | Close strings or fix escape sequences. |
| Spaced member-dot | Wrote `field . prop`. | Write `field.prop` with no surrounding spaces. |
| Unknown field | Field name does not match declaration. | Check spelling and ensure the field is mapped into `fields`. |
| Too-deep subfield | More than one nesting level beyond root. | Reduce `field.sub` usage to allowed depth. |
| Previous value of relation | Tried reading `previous.relation.someField`. | Read previous scalar/composite values only. |
| Non-boolean result | Top-level expression does not evaluate to true/false. | Wrap in `isDefined(...)`, comparisons, or functions returning boolean. |

### Runtime Evaluation Failures

| Symptom | Likely cause | Resolution |
|---|---|---|
| Expression did not return true or false | Missing comparison or function returning a non-boolean. | Convert to boolean by wrapping in comparison or predicate function. |
| `isDefined` seems false | Value is undefined, null, or placeholder. | Inspect field presence or record shape. |
| Date difference is unexpected | Month-end normalization, week boundaries, or unit mismatch. | Review date-only vs timestamp behavior and unit choice. |
| Relative date range returns false | Boundary values or unit do not cover the intended window. | Confirm reference date, boundaries, and unit alignment. |
| Equality ignores time | Both sides are valid RFC 3339 strings compared numerically. | Normalize timestamps or convert to date-only strings when time should be ignored. |

### GraphQL Validation Errors

| Symptom | Likely cause |
|---|---|
| Unknown argument on operation | Provided argument not declared for mutation/query. |
| Required argument missing | Omitted argument expected by operation. |
| Field not defined by `CreateValidationRuleInput` | Unknown create-input key. |
| Field not defined by `UpdateValidationRuleInputUpdates` | Unknown update-input key. |
| Cannot query field on type `ValidationRule` | Requested field not in allowed response list. |
| Field must not have a selection | Queried a scalar field with a subselection. |

**Section sources**
- [evaluator.rs:1-200](file://rust/crates/server/src/workflow/expression/evaluator.rs#L1-L200)
- [evaluator.rs:200-400](file://rust/crates/server/src/workflow/expression/evaluator.rs#L200-L400)
- [evaluator.rs:600-895](file://rust/crates/server/src/workflow/expression/evaluator.rs#L600-L895)
- [parser.rs:1-200](file://rust/crates/server/src/workflow/expression/parser.rs#L1-L200)
- [fields.rs:1-200](file://rust/crates/server/src/workflow/expression/fields.rs#L1-L200)
- [validation_rules.rs:1-200](file://rust/crates/server/src/metadata/api/validation_rules.rs#L1-L200)

## Conclusion

The Nudge expression engine is a tightly scoped validation-and-workflow DSL. It is deliberately restrictive to reduce configuration mistakes: square brackets, the exponentiation operator, bracket-adjacent spacing, relation-based previous access, unknown fields, and non-boolean top-level results are all rejected at compile time where possible. At runtime, it normalizes JSON, composites, and relations into a typed internal value model, applies coercion and comparison rules consistently, and delegates domain logic such as date math to a dedicated function catalog.

For contributors:

- Treat `compile_validation_rule_expression` as the canonical validator for expression strings.
- Treat `ValidationRuleEvaluator` as the reusable runtime executor.
- Extend built-in behavior through `fields.rs` for allowed paths and `functions.rs` for domain logic.
- Keep GraphQL shape validation separate from semantic expression validation.
- Prefer error codes over opaque messages, because callers can translate codes to localized feedback.