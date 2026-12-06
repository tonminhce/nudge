use serde::Deserialize;
use serde_json::json;
use serde_json::Value;
use std::collections::HashMap;

use super::errors::GraphQlError;

const NAME_START: &[u8] = b"_abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const NAME_REST_EXTRA: &[u8] = b"0123456789";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Query,
    Mutation,
    Subscription,
}

impl OperationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OperationKind::Query => "query",
            OperationKind::Mutation => "mutation",
            OperationKind::Subscription => "subscription",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldSelection {
    pub alias: Option<String>,
    pub name: String,
    pub line: usize,
    pub column: usize,
    pub arguments: Vec<(String, Value)>,
    pub selection: Vec<FieldSelection>,
    pub spreads: Vec<String>,
    pub type_condition: Option<String>,
}

impl FieldSelection {
    pub fn response_key(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.name)
    }

    pub fn argument(&self, name: &str) -> Option<&Value> {
        self.arguments
            .iter()
            .find(|(argument, _)| argument == name)
            .map(|(_, value)| value)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lit {
    pub value: Value,
    pub quoted: bool,
    pub items: Vec<Lit>,
    pub fields: Vec<(String, Lit)>,
    pub line: usize,
    pub column: usize,
    pub key_line: usize,
    pub key_column: usize,
}

impl Lit {
    pub fn position(&self) -> Option<(usize, usize)> {
        (self.line > 0).then_some((self.line, self.column))
    }

    pub fn key_position(&self) -> Option<(usize, usize)> {
        (self.key_line > 0).then_some((self.key_line, self.key_column))
    }
}

pub fn lit_from_json(value: &Value) -> Lit {
    match value {
        Value::Array(items) => Lit {
            value: value.clone(),
            quoted: false,
            items: items.iter().map(lit_from_json).collect(),
            fields: Vec::new(),
            ..Lit::default()
        },
        Value::Object(map) => Lit {
            value: value.clone(),
            quoted: false,
            items: Vec::new(),
            fields: map
                .iter()
                .map(|(key, item)| (key.clone(), lit_from_json(item)))
                .collect(),
            ..Lit::default()
        },
        other => Lit {
            value: other.clone(),
            quoted: false,
            items: Vec::new(),
            fields: Vec::new(),
            ..Lit::default()
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArgumentNode {
    pub name: String,
    pub value: Lit,
    pub line: usize,
    pub column: usize,
    pub value_line: usize,
    pub value_column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariableDefinition {
    pub name: String,
    pub type_ref: String,
    pub type_line: usize,
    pub type_column: usize,
    pub has_default: bool,
    pub used: bool,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedOperation {
    pub kind: OperationKind,
    pub name: Option<String>,
    pub fields: Vec<FieldSelection>,
    pub variables: Vec<VariableDefinition>,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnresolvedVariable {
    pub name: String,
    pub line: usize,
    pub column: usize,
    pub operation: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FragmentDefinition {
    pub fields: Vec<FieldSelection>,
    pub spreads: Vec<String>,
    pub type_condition: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedDocument {
    pub operations: Vec<ParsedOperation>,
    pub fragments: HashMap<String, FragmentDefinition>,
    pub root_arg_lits: Vec<(String, Vec<ArgumentNode>)>,
    pub unresolved_variables: Vec<UnresolvedVariable>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionRequest {
    pub operation_name: Option<String>,
    pub variables: Value,
    pub document: Option<ParsedDocument>,
}

#[derive(Debug, Deserialize)]
pub struct GraphqlRequestBody {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(rename = "operationName", default)]
    pub operation_name: Option<String>,
    #[serde(default)]
    pub variables: Option<Value>,
    #[serde(default)]
    pub extensions: Option<Value>,
}

#[derive(Debug, Default)]
struct Scope {
    variables: Vec<(String, Value)>,
    fields: Vec<FieldSelection>,
    spreads: Vec<String>,
    definitions: Vec<VariableDefinition>,
}

pub fn parse_request(body: GraphqlRequestBody) -> Result<ExecutionRequest, GraphQlError> {
    parse_request_with(body, false)
}

pub fn parse_request_lenient(body: GraphqlRequestBody) -> Result<ExecutionRequest, GraphQlError> {
    parse_request_with(body, true)
}

fn parse_request_with(
    body: GraphqlRequestBody,
    lenient_variables: bool,
) -> Result<ExecutionRequest, GraphQlError> {
    let mut variables = match body.variables {
        Some(Value::Object(_)) | Some(Value::Null) | None => body.variables.unwrap_or(Value::Null),
        Some(_) => {
            return Err(GraphQlError::validation(
                "Variables expected to be an Object.",
            ))
        }
    };

    let mut document = match &body.query {
        Some(query) => Some(parse_document(query, &variables, lenient_variables)?),
        None => None,
    };

    if let Some(parsed) = document.as_ref() {
        let rewrites =
            integral_int_variable_rewrites(parsed, body.operation_name.as_deref(), &variables);

        if !rewrites.is_empty() {
            if let Value::Object(map) = &mut variables {
                for (name, integer) in &rewrites {
                    map.insert(name.clone(), Value::from(*integer));
                }
            }

            if let Some(query) = &body.query {
                document = Some(parse_document(query, &variables, lenient_variables)?);
            }
        }
    }

    Ok(ExecutionRequest {
        operation_name: body.operation_name,
        variables,
        document,
    })
}

fn integral_int_variable_rewrites(
    document: &ParsedDocument,
    operation_name: Option<&str>,
    variables: &Value,
) -> Vec<(String, i64)> {
    let Ok(operation) = matched_operation(document, operation_name) else {
        return Vec::new();
    };
    let mut rewrites = Vec::new();

    for definition in &operation.variables {
        if definition.type_ref.replace('!', "").trim() != "Int" {
            continue;
        }

        let Some(Value::Number(number)) = variables.get(&definition.name) else {
            continue;
        };

        if number.is_i64() || number.is_u64() {
            continue;
        }

        if let Some(value) = number.as_f64().filter(|value| value.fract() == 0.0) {
            if value.abs() <= i64::MAX as f64 {
                rewrites.push((definition.name.clone(), value as i64));
            }
        }
    }

    rewrites
}

#[derive(Debug, Clone, PartialEq)]
pub struct SelectedOperation {
    pub kind: OperationKind,
    pub field: FieldSelection,
    pub arg_lits: Vec<ArgumentNode>,
}

pub fn select_operation(request: &ExecutionRequest) -> Result<SelectedOperation, GraphQlError> {
    let document = request
        .document
        .as_ref()
        .ok_or_else(|| GraphQlError::validation("Must provide query string."))?;

    let operation = matched_operation(document, request.operation_name.as_deref())?;

    if operation.fields.len() > 1 {
        return Err(more_than_one_root_field(request, operation));
    }

    let field = operation
        .fields
        .first()
        .cloned()
        .ok_or_else(|| GraphQlError::parse("Syntax Error: Expected Name, found \"}\"."))?;

    Ok(selected_operation(document, operation.kind, &field))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SelectedRoot {
    pub kind: OperationKind,
    pub root: SelectedOperation,
    pub type_names: Vec<String>,
}

pub fn select_metadata_root(request: &ExecutionRequest) -> Result<SelectedRoot, GraphQlError> {
    let document = request
        .document
        .as_ref()
        .ok_or_else(|| GraphQlError::validation("Must provide query string."))?;

    let operation = matched_operation(document, request.operation_name.as_deref())?;
    let mut data_root: Option<&FieldSelection> = None;
    let mut type_names: Vec<String> = Vec::new();

    for field in &operation.fields {
        if is_meta_typename(field) {
            let key = field.response_key().to_string();

            if !type_names.contains(&key) {
                type_names.push(key);
            }
        } else if data_root.is_none() {
            data_root = Some(field);
        }
    }

    let data_roots = operation
        .fields
        .iter()
        .filter(|field| !is_meta_typename(field))
        .count();

    if data_roots > 1 {
        return Err(more_than_one_root_field(request, operation));
    }

    let field = data_root
        .or_else(|| operation.fields.first())
        .cloned()
        .ok_or_else(|| GraphQlError::parse("Syntax Error: Expected Name, found \"}\"."))?;
    let key = field.response_key().to_string();

    type_names.retain(|candidate| *candidate != key);

    Ok(SelectedRoot {
        root: selected_operation(document, operation.kind, &field),
        kind: operation.kind,
        type_names,
    })
}

fn is_meta_typename(field: &FieldSelection) -> bool {
    field.name == "__typename" && field.selection.is_empty() && field.arguments.is_empty()
}

pub fn root_typename_field_errors(request: &ExecutionRequest) -> Vec<GraphQlError> {
    let Some(document) = request.document.as_ref() else {
        return Vec::new();
    };
    let Ok(operation) = matched_operation(document, request.operation_name.as_deref()) else {
        return Vec::new();
    };
    let type_label = match operation.kind {
        OperationKind::Query => "Query",
        OperationKind::Mutation => "Mutation",
        OperationKind::Subscription => "Subscription",
    };
    let mut errors = Vec::new();

    for field in &operation.fields {
        if field.name != "__typename" {
            continue;
        }

        for (argument, _) in &field.arguments {
            errors.push(GraphQlError::validation(format!(
                "Unknown argument \"{argument}\" on field \"{type_label}.__typename\"."
            )));
        }

        if !field.selection.is_empty() {
            errors.push(GraphQlError::validation(
                "Field \"__typename\" must not have a selection since type \"String!\" has no subfields.",
            ));
        }
    }

    errors
}

fn selected_operation(
    document: &ParsedDocument,
    kind: OperationKind,
    field: &FieldSelection,
) -> SelectedOperation {
    SelectedOperation {
        kind,
        arg_lits: document
            .root_arg_lits
            .iter()
            .rev()
            .find(|(name, _)| *name == field.name)
            .map(|(_, lits)| lits.clone())
            .unwrap_or_default(),
        field: field.clone(),
    }
}

fn more_than_one_root_field(
    request: &ExecutionRequest,
    operation: &ParsedOperation,
) -> GraphQlError {
    GraphQlError::validation(format!(
        "Operation \"{}\" has more than one root field.",
        request
            .operation_name
            .clone()
            .unwrap_or_else(|| operation.kind.as_str().to_string())
    ))
}

fn matched_operation<'a>(
    document: &'a ParsedDocument,
    operation_name: Option<&str>,
) -> Result<&'a ParsedOperation, GraphQlError> {
    if document.operations.is_empty() {
        return Err(GraphQlError::validation(
            "Must provide an operation to execute.",
        ));
    }

    let matched: Vec<&ParsedOperation> = match operation_name {
        Some(name) => document
            .operations
            .iter()
            .filter(|operation| operation.name.as_deref() == Some(name))
            .collect(),
        None if document.operations.len() == 1 => document.operations.iter().collect(),
        None => return Err(GraphQlError::operation_resolution()),
    };

    matched
        .first()
        .copied()
        .ok_or_else(GraphQlError::operation_resolution)
}

#[derive(Debug, Clone)]
pub enum VariableRules {
    Valid,
    Validation(Vec<GraphQlError>),
    Coercion(Vec<GraphQlError>),
}

pub fn variable_rules(request: &ExecutionRequest) -> VariableRules {
    let errors = variable_validation_errors(request);

    if !errors.is_empty() {
        return VariableRules::Validation(errors);
    }

    let coercion = variable_coercion_errors(request);

    if coercion.is_empty() {
        VariableRules::Valid
    } else {
        VariableRules::Coercion(coercion)
    }
}

pub fn variable_validation_errors(request: &ExecutionRequest) -> Vec<GraphQlError> {
    let mut errors = unknown_variable_type_errors(request, &super::selection::known_type, &|| {
        super::selection::known_type_names()
            .into_iter()
            .map(str::to_string)
            .collect()
    });

    errors.extend(variable_use_errors(request));

    errors
}

pub(crate) fn unknown_variable_type_errors(
    request: &ExecutionRequest,
    is_known_type: &dyn Fn(&str) -> bool,
    type_candidates: &dyn Fn() -> Vec<String>,
) -> Vec<GraphQlError> {
    let Some(document) = request.document.as_ref() else {
        return Vec::new();
    };
    let Ok(operation) = matched_operation(document, request.operation_name.as_deref()) else {
        return Vec::new();
    };
    let mut errors = Vec::new();

    for definition in &operation.variables {
        let name = super::selection::named_type(&definition.type_ref);

        if is_known_type(name) {
            continue;
        }

        let names = type_candidates();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();

        errors.push(super::selection::unknown_type_error_on(
            name,
            Some((definition.type_line, definition.type_column)),
            &refs,
        ));
    }

    errors
}

pub(crate) fn variable_use_errors(request: &ExecutionRequest) -> Vec<GraphQlError> {
    let Some(document) = request.document.as_ref() else {
        return Vec::new();
    };
    let Ok(operation) = matched_operation(document, request.operation_name.as_deref()) else {
        return Vec::new();
    };
    let matched = matched_operation_index(document, request.operation_name.as_deref());
    let mut errors = Vec::new();

    for use_site in &document.unresolved_variables {
        let Some(owner) = use_site.operation.or(matched) else {
            continue;
        };
        let Some(owner_op) = document.operations.get(owner) else {
            continue;
        };
        let suffix = match owner_op.name.as_deref() {
            Some(name) => format!(" by operation \"{name}\""),
            None => String::new(),
        };

        errors.push(
            GraphQlError::validation(format!(
                "Variable \"${}\" is not defined{suffix}.",
                use_site.name
            ))
            .with_locations(&[
                (use_site.line, use_site.column),
                (owner_op.line, owner_op.column),
            ]),
        );
    }

    for definition in &operation.variables {
        if definition.used {
            continue;
        }

        let suffix = match operation.name.as_deref() {
            Some(name) => format!(" in operation \"{name}\""),
            None => String::new(),
        };

        errors.push(
            GraphQlError::validation(format!(
                "Variable \"${}\" is never used{suffix}.",
                definition.name
            ))
            .with_locations(&[(definition.line, definition.column)]),
        );
    }

    errors
}

fn matched_operation_index(
    document: &ParsedDocument,
    operation_name: Option<&str>,
) -> Option<usize> {
    match operation_name {
        Some(name) => document
            .operations
            .iter()
            .position(|operation| operation.name.as_deref() == Some(name)),
        None if document.operations.len() == 1 => Some(0),
        None => None,
    }
}

fn variable_coercion_errors(request: &ExecutionRequest) -> Vec<GraphQlError> {
    let Some(document) = request.document.as_ref() else {
        return Vec::new();
    };
    let Ok(operation) = matched_operation(document, request.operation_name.as_deref()) else {
        return Vec::new();
    };
    let mut errors = Vec::new();

    for definition in &operation.variables {
        let non_null = definition.type_ref.ends_with('!');

        match request.variables.get(&definition.name) {
            None if non_null && !definition.has_default => {
                errors.push(GraphQlError::variable_coercion(format!(
                    "Variable \"${}\" of required type \"{}\" was not provided.",
                    definition.name, definition.type_ref
                )))
            }
            None => {}
            Some(Value::Null) if non_null => errors.push(GraphQlError::variable_coercion(format!(
                "Variable \"${}\" of non-null type \"{}\" must not be null.",
                definition.name, definition.type_ref
            ))),
            Some(Value::Null) => {}
            Some(value) => {
                if let Some(error) = scalar_coercion_error(definition, value) {
                    errors.push(error);
                }
            }
        }
    }

    errors
}

fn declared_scalar(type_ref: &str) -> Option<&'static str> {
    let stripped = type_ref.replace('!', "");
    let trimmed = stripped.trim();

    if trimmed.starts_with('[') || trimmed.ends_with(']') {
        return None;
    }

    match trimmed {
        "Int" => Some("Int"),
        "String" => Some("String"),
        "ID" => Some("ID"),
        "Boolean" => Some("Boolean"),
        _ => None,
    }
}

fn scalar_coercion_error(definition: &VariableDefinition, value: &Value) -> Option<GraphQlError> {
    let scalar = declared_scalar(&definition.type_ref)?;
    let accepted = match scalar {
        "Int" => match value {
            Value::Number(number) => {
                number.is_i64()
                    || number.is_u64()
                    || number.as_f64().is_some_and(|n| n.fract() == 0.0)
            }
            _ => false,
        },
        "String" => value.is_string(),
        "ID" => match value {
            Value::String(_) => true,
            Value::Number(number) => {
                number.is_i64()
                    || number.is_u64()
                    || number.as_f64().is_some_and(|n| n.fract() == 0.0)
            }
            _ => false,
        },
        _ => value.is_boolean(),
    };

    if accepted {
        return None;
    }

    let detail = match scalar {
        "Int" => format!(
            "Int cannot represent non-integer value: {}",
            print_value(value)
        ),
        "String" => format!(
            "String cannot represent a non string value: {}",
            print_value(value)
        ),
        "ID" => format!("ID cannot represent value: {}", print_value(value)),
        _ => format!(
            "Boolean cannot represent a non boolean value: {}",
            print_value(value)
        ),
    };

    Some(GraphQlError::variable_coercion(detail))
}

fn print_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => serde_json::to_string(text).unwrap_or_else(|_| String::from("\"\"")),
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(print_value)
                .collect::<Vec<String>>()
                .join(", ")
        ),
        Value::Object(entries) => {
            if entries.is_empty() {
                return "{}".to_string();
            }

            format!(
                "{{ {} }}",
                entries
                    .iter()
                    .map(|(key, item)| format!("{key}: {}", print_value(item)))
                    .collect::<Vec<String>>()
                    .join(", ")
            )
        }
    }
}

fn parse_document(
    query: &str,
    variables: &Value,
    lenient_variables: bool,
) -> Result<ParsedDocument, GraphQlError> {
    let mut parser = Parser::new(query, lenient_variables);

    parser.parse_definitions(variables)
}

struct Parser<'a> {
    input: &'a [u8],
    position: usize,
    field_lits: Vec<(String, Vec<ArgumentNode>)>,
    lenient_variables: bool,
    unresolved_variables: Vec<UnresolvedVariable>,
    used_variables: Vec<String>,
    operation: Option<usize>,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str, lenient_variables: bool) -> Self {
        Self {
            input: input.as_bytes(),
            position: 0,
            field_lits: Vec::new(),
            lenient_variables,
            unresolved_variables: Vec::new(),
            used_variables: Vec::new(),
            operation: None,
        }
    }

    fn line_column(&self, at: usize) -> (usize, usize) {
        let before = &self.input[..at.min(self.input.len())];
        let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
        let column = before
            .iter()
            .rev()
            .take_while(|byte| **byte != b'\n')
            .count()
            + 1;

        (line, column)
    }

    fn parse_error_at(&self, message: String, at: usize) -> GraphQlError {
        let (line, column) = self.line_column(at);

        GraphQlError::parse(message).with_location(line, column)
    }

    fn parse_error(&self, message: String) -> GraphQlError {
        self.parse_error_at(message, self.position)
    }

    fn unexpected(&self) -> GraphQlError {
        self.parse_error(format!(
            "Syntax Error: Unexpected {}.",
            self.describe_current()
        ))
    }

    fn peek_byte(&self) -> Option<u8> {
        self.input.get(self.position).copied()
    }

    fn advance(&mut self) {
        self.position += 1;
    }

    fn skip_insignificant(&mut self) {
        loop {
            match self.peek_byte() {
                Some(byte) if byte.is_ascii_whitespace() || byte == b',' => {
                    self.advance();
                }
                Some(b'#') => {
                    while let Some(byte) = self.peek_byte() {
                        self.advance();

                        if byte == b'\n' || byte == b'\r' {
                            break;
                        }
                    }
                }
                _ => return,
            }
        }
    }

    fn expect_byte(&mut self, byte: u8) -> Result<(), GraphQlError> {
        self.skip_insignificant();

        if self.peek_byte() == Some(byte) {
            self.advance();

            return Ok(());
        }

        Err(self.parse_error(format!(
            "Syntax Error: Expected \"{}\", found {}.",
            byte as char,
            self.describe_current()
        )))
    }

    fn peek_byte_after_skipping(&mut self) -> Option<u8> {
        self.skip_insignificant();

        self.peek_byte()
    }

    fn describe_current(&self) -> String {
        match self.peek_byte() {
            None => "<EOF>".to_string(),
            Some(byte) if NAME_START.contains(&byte) => {
                let mut end = self.position + 1;

                while self
                    .input
                    .get(end)
                    .is_some_and(|rest| Self::is_word_char(*rest))
                {
                    end += 1;
                }

                let word = String::from_utf8_lossy(&self.input[self.position..end]);

                format!("Name \"{word}\"")
            }
            Some(byte) => format!("\"{}\"", byte as char),
        }
    }

    fn starts_with(&self, text: &str) -> bool {
        self.input[self.position..].starts_with(text.as_bytes())
    }

    fn is_word_char(byte: u8) -> bool {
        NAME_START.contains(&byte) || NAME_REST_EXTRA.contains(&byte)
    }

    fn read_name(&mut self) -> Result<String, GraphQlError> {
        self.skip_insignificant();

        let start = self.position;

        match self.peek_byte() {
            Some(byte) if NAME_START.contains(&byte) => self.advance(),
            _ => {
                return Err(self.parse_error_at(
                    format!(
                        "Syntax Error: Expected Name, found {}.",
                        self.describe_current()
                    ),
                    start,
                ));
            }
        }

        while let Some(byte) = self.peek_byte() {
            if NAME_START.contains(&byte) || NAME_REST_EXTRA.contains(&byte) {
                self.advance();
            } else {
                break;
            }
        }

        match std::str::from_utf8(&self.input[start..self.position]) {
            Ok(name) => Ok(name.to_string()),
            Err(_) => Err(GraphQlError::parse("Syntax Error: Invalid UTF-8 in name.")),
        }
    }

    fn parse_definitions(&mut self, variables: &Value) -> Result<ParsedDocument, GraphQlError> {
        let mut operations: Vec<ParsedOperation> = Vec::new();
        let mut fragments: HashMap<String, FragmentDefinition> = HashMap::new();

        loop {
            self.skip_insignificant();

            let byte = match self.peek_byte() {
                Some(byte) => byte,
                None => break,
            };

            if self.starts_with("fragment")
                && self
                    .input
                    .get(self.position + "fragment".len())
                    .is_none_or(|rest| !Self::is_word_char(*rest))
            {
                self.operation = None;
                self.parse_fragment_definition(&mut fragments, variables)?;
                continue;
            }

            if byte != b'{' && !NAME_START.contains(&byte) {
                return Err(self.unexpected());
            }

            let start = self.position;
            let index = operations.len();
            self.operation = Some(index);

            let operation = if byte == b'{' {
                let mut scope = Scope::default();

                self.selection_set(&mut scope, variables)?;

                let (line, column) = self.line_column(start);

                ParsedOperation {
                    kind: OperationKind::Query,
                    name: None,
                    fields: scope.fields,
                    variables: Vec::new(),
                    line,
                    column,
                }
            } else {
                self.parse_operation_definition(variables, start)?
            };

            operations.push(operation);
        }

        if operations.is_empty() && fragments.is_empty() {
            return Err(self.unexpected());
        }

        if operations.is_empty() {
            return Err(GraphQlError::validation(
                "Must provide an operation to execute.",
            ));
        }

        for operation in &mut operations {
            let resolved = resolve_spreads(&operation.fields, &fragments, 0)?;

            operation.fields = resolved;
        }

        let used = std::mem::take(&mut self.used_variables);

        for operation in &mut operations {
            for definition in &mut operation.variables {
                definition.used = used.contains(&definition.name);
            }
        }

        Ok(ParsedDocument {
            unresolved_variables: std::mem::take(&mut self.unresolved_variables),
            root_arg_lits: std::mem::take(&mut self.field_lits),
            operations,
            fragments,
        })
    }

    fn parse_fragment_definition(
        &mut self,
        fragments: &mut HashMap<String, FragmentDefinition>,
        variables: &Value,
    ) -> Result<(), GraphQlError> {
        for _ in 0.."fragment".len() {
            self.advance();
        }

        let name = self.read_name()?;

        self.skip_insignificant();

        let mut type_condition = None;

        if self.starts_with("on")
            && self
                .input
                .get(self.position + 2)
                .is_none_or(|byte| !Self::is_word_char(*byte))
        {
            self.advance();
            self.advance();
            type_condition = Some(self.read_name()?);
        }

        self.skip_directives()?;

        let mut scope = Scope::default();

        self.selection_set(&mut scope, variables)?;

        fragments.insert(
            name,
            FragmentDefinition {
                fields: scope.fields,
                spreads: scope.spreads,
                type_condition,
            },
        );

        Ok(())
    }

    fn parse_operation_definition(
        &mut self,
        variables: &Value,
        start: usize,
    ) -> Result<ParsedOperation, GraphQlError> {
        let keyword = self.read_name()?;

        let kind = match keyword.as_str() {
            "query" => OperationKind::Query,
            "mutation" => OperationKind::Mutation,
            "subscription" => OperationKind::Subscription,
            _ => {
                return Err(self.parse_error_at(
                    format!("Syntax Error: Unexpected Name \"{keyword}\"."),
                    start,
                ));
            }
        };

        let mut scope = Scope::default();

        let mut name = None;

        if self
            .peek_byte_after_skipping()
            .is_some_and(|byte| NAME_START.contains(&byte))
        {
            name = Some(self.read_name()?);
        }

        if self.peek_byte_after_skipping() == Some(b'(') {
            self.advance();
            self.parse_variable_definitions(&mut scope, variables)?;
        }

        self.skip_directives()?;

        self.selection_set(&mut scope, variables)?;

        let (line, column) = self.line_column(start);

        Ok(ParsedOperation {
            variables: scope.definitions,
            kind,
            name,
            fields: scope.fields,
            line,
            column,
        })
    }

    fn parse_variable_definitions(
        &mut self,
        scope: &mut Scope,
        variables: &Value,
    ) -> Result<(), GraphQlError> {
        loop {
            if self.peek_byte_after_skipping() == Some(b')') {
                self.advance();

                return Ok(());
            }

            let start = self.position;

            self.expect_byte(b'$')?;

            let name = self.read_name()?;

            self.expect_byte(b':')?;
            let (type_ref, type_at) = self.parse_type()?;

            self.skip_directives()?;

            let mut default = None;

            if self.peek_byte_after_skipping() == Some(b'=') {
                self.advance();

                default = Some(self.parse_lit(variables, true, &scope.variables)?.value);
            }

            let (line, column) = self.line_column(start);
            let (type_line, type_column) = self.line_column(type_at);

            scope
                .variables
                .push((name.clone(), default.clone().unwrap_or(Value::Null)));
            scope.definitions.push(VariableDefinition {
                has_default: default.is_some(),
                used: false,
                name,
                type_ref,
                type_line,
                type_column,
                line,
                column,
            });
        }
    }

    fn parse_type(&mut self) -> Result<(String, usize), GraphQlError> {
        self.skip_insignificant();

        let at;
        let mut rendered = if self.peek_byte() == Some(b'[') {
            self.advance();
            let (inner, inner_at) = self.parse_type()?;
            self.expect_byte(b']')?;

            at = inner_at;
            format!("[{inner}]")
        } else {
            at = self.position;
            self.read_name()?
        };

        if self.peek_byte_after_skipping() == Some(b'!') {
            self.advance();
            rendered.push('!');
        }

        Ok((rendered, at))
    }

    fn skip_directives(&mut self) -> Result<(), GraphQlError> {
        loop {
            if self.peek_byte_after_skipping() != Some(b'@') {
                return Ok(());
            }

            self.advance();
            self.read_name()?;

            if self.peek_byte_after_skipping() == Some(b'(') {
                self.parse_arguments(&Value::Null, true, &Vec::new())?;
            }
        }
    }

    fn selection_set(&mut self, scope: &mut Scope, variables: &Value) -> Result<(), GraphQlError> {
        self.expect_byte(b'{')?;

        loop {
            self.skip_insignificant();

            match self.peek_byte() {
                Some(b'}') => {
                    self.advance();

                    return Ok(());
                }
                Some(b'.') => {
                    self.expect_byte(b'.')?;
                    self.expect_byte(b'.')?;
                    self.expect_byte(b'.')?;

                    if self
                        .peek_byte_after_skipping()
                        .is_some_and(|byte| byte != b'{')
                    {
                        if self.starts_with("on")
                            && self
                                .input
                                .get(self.position + 2)
                                .is_none_or(|byte| !Self::is_word_char(*byte))
                        {
                            self.advance();
                            self.advance();
                            let condition = self.read_name()?;
                            self.skip_directives()?;

                            let mut nested_scope = Scope {
                                variables: scope.variables.clone(),
                                fields: Vec::new(),
                                spreads: Vec::new(),
                                definitions: Vec::new(),
                            };

                            self.selection_set(&mut nested_scope, variables)?;

                            for mut field in nested_scope.fields {
                                if field.type_condition.is_none() {
                                    field.type_condition = Some(condition.clone());
                                }

                                scope.fields.push(field);
                            }

                            scope.spreads.extend(nested_scope.spreads);

                            continue;
                        }

                        let fragment_name = self.read_name()?;

                        scope.spreads.push(fragment_name);
                        continue;
                    }

                    self.skip_directives()?;
                    self.selection_set(scope, variables)?;
                }
                _ => {
                    let field = self.parse_field(scope, variables)?;

                    scope.fields.push(field);
                }
            }
        }
    }

    fn parse_field(
        &mut self,
        scope: &mut Scope,
        variables: &Value,
    ) -> Result<FieldSelection, GraphQlError> {
        let start = self.position;
        let prefix = &self.input[..start];
        let line = prefix.iter().filter(|byte| **byte == b'\n').count() + 1;
        let column = prefix
            .iter()
            .rev()
            .take_while(|byte| **byte != b'\n')
            .count()
            + 1;
        let mut alias = None;

        let mut name = self.read_name()?;

        if self.peek_byte_after_skipping() == Some(b':') {
            self.advance();
            alias = Some(name);
            name = self.read_name()?;
        }

        let mut arguments: Vec<(String, Value)> = Vec::new();

        if self.peek_byte_after_skipping() == Some(b'(') {
            let nodes = self.parse_arguments(variables, false, &scope.variables)?;
            self.field_lits.push((name.clone(), nodes.clone()));
            arguments = nodes
                .into_iter()
                .map(|node| (node.name, node.value.value))
                .collect();
        }

        self.skip_directives()?;

        let mut selection = Vec::new();
        let mut spreads = Vec::new();

        if self.peek_byte_after_skipping() == Some(b'{') {
            let mut nested_scope = Scope {
                variables: scope.variables.clone(),
                fields: Vec::new(),
                spreads: Vec::new(),
                definitions: Vec::new(),
            };

            self.selection_set(&mut nested_scope, variables)?;

            selection = nested_scope.fields;
            spreads = nested_scope.spreads;
        }

        Ok(FieldSelection {
            alias,
            name,
            line,
            column,
            arguments,
            selection,
            spreads,
            type_condition: None,
        })
    }

    fn parse_arguments(
        &mut self,
        variables: &Value,
        allow_unresolved: bool,
        scope_variables: &[(String, Value)],
    ) -> Result<Vec<ArgumentNode>, GraphQlError> {
        self.expect_byte(b'(')?;

        let mut arguments = Vec::new();

        loop {
            self.skip_insignificant();

            if self.peek_byte() == Some(b')') {
                self.advance();

                return Ok(arguments);
            }

            let (line, column) = self.line_column(self.position);
            let name = self.read_name()?;

            self.expect_byte(b':')?;
            self.skip_insignificant();

            let (value_line, value_column) = self.line_column(self.position);
            let value = self.parse_lit(variables, allow_unresolved, scope_variables)?;

            arguments.push(ArgumentNode {
                name,
                value,
                line,
                column,
                value_line,
                value_column,
            });
        }
    }

    fn parse_lit(
        &mut self,
        variables: &Value,
        allow_unresolved: bool,
        scope_variables: &[(String, Value)],
    ) -> Result<Lit, GraphQlError> {
        self.skip_insignificant();

        let (line, column) = self.line_column(self.position);

        let scalar = |value: Value, quoted: bool| Lit {
            value,
            quoted,
            items: Vec::new(),
            fields: Vec::new(),
            line,
            column,
            ..Lit::default()
        };

        match self.peek_byte() {
            Some(b'$') => {
                let use_start = self.position;

                self.advance();

                let name = self.read_name()?;

                self.used_variables.push(name.clone());

                if let Some(value) = variables.get(&name).cloned() {
                    return Ok(scalar(value, false));
                }

                if let Some((_, value)) = scope_variables
                    .iter()
                    .find(|(candidate, _)| *candidate == name)
                {
                    return Ok(scalar(value.clone(), false));
                }

                if allow_unresolved {
                    return Ok(scalar(Value::Null, false));
                }

                let (line, column) = self.line_column(use_start);

                if self.lenient_variables {
                    self.unresolved_variables.push(UnresolvedVariable {
                        operation: self.operation,
                        column,
                        line,
                        name,
                    });

                    return Ok(scalar(Value::Null, false));
                }

                Err(
                    GraphQlError::validation(format!("Variable \"${name}\" is not defined."))
                        .with_location(line, column),
                )
            }
            Some(b'[') => {
                self.advance();

                let mut items: Vec<Lit> = Vec::new();

                loop {
                    self.skip_insignificant();

                    if self.peek_byte() == Some(b']') {
                        self.advance();

                        let value =
                            Value::Array(items.iter().map(|lit| lit.value.clone()).collect());

                        return Ok(Lit {
                            value,
                            quoted: false,
                            items,
                            fields: Vec::new(),
                            line,
                            column,
                            ..Lit::default()
                        });
                    }

                    items.push(self.parse_lit(variables, allow_unresolved, scope_variables)?);
                }
            }
            Some(b'{') => {
                self.advance();

                let mut fields: Vec<(String, Lit)> = Vec::new();

                loop {
                    self.skip_insignificant();

                    if self.peek_byte() == Some(b'}') {
                        self.advance();

                        let mut object = serde_json::Map::new();

                        for (key, lit) in &fields {
                            object.insert(key.clone(), lit.value.clone());
                        }

                        return Ok(Lit {
                            value: Value::Object(object),
                            quoted: false,
                            items: Vec::new(),
                            fields,
                            line,
                            column,
                            ..Lit::default()
                        });
                    }

                    let (key_line, key_column) = self.line_column(self.position);

                    let name = self.read_name()?;

                    self.expect_byte(b':')?;

                    self.skip_insignificant();

                    let (value_line, value_column) = self.line_column(self.position);

                    let mut value = self.parse_lit(variables, allow_unresolved, scope_variables)?;

                    value.key_line = key_line;
                    value.key_column = key_column;
                    value.line = value_line;
                    value.column = value_column;

                    fields.push((name, value));
                }
            }
            Some(b'"') => Ok(scalar(self.parse_string()?, true)),
            Some(byte) if byte == b'-' || byte.is_ascii_digit() => {
                Ok(scalar(self.parse_number()?, false))
            }
            Some(byte) if NAME_START.contains(&byte) => {
                let name = self.read_name()?;

                let value = match name.as_str() {
                    "true" => json!(true),
                    "false" => json!(false),
                    "null" => Value::Null,
                    _ => Value::String(name),
                };

                Ok(scalar(value, false))
            }
            _ => Err(self.unexpected()),
        }
    }

    fn parse_string(&mut self) -> Result<Value, GraphQlError> {
        self.expect_byte(b'"')?;

        let mut result = String::new();

        loop {
            let byte = match self.peek_byte() {
                Some(byte) => byte,
                None => {
                    return Err(self.parse_error("Syntax Error: Unterminated string.".to_string()));
                }
            };

            self.advance();

            match byte {
                b'"' => return Ok(Value::String(result)),
                b'\\' => {
                    let escape = match self.peek_byte() {
                        Some(byte) => byte,
                        None => {
                            return Err(GraphQlError::parse("Syntax Error: Unterminated escape."))
                        }
                    };

                    self.advance();

                    match escape {
                        b'"' => result.push('"'),
                        b'\\' => result.push('\\'),
                        b'/' => result.push('/'),
                        b'b' => result.push('\u{0008}'),
                        b'f' => result.push('\u{000C}'),
                        b'n' => result.push('\n'),
                        b'r' => result.push('\r'),
                        b't' => result.push('\t'),
                        b'u' => {
                            let mut code = 0u32;

                            for _ in 0..4 {
                                let digit = match self.peek_byte() {
                                    Some(byte) => byte,
                                    None => {
                                        return Err(GraphQlError::parse(
                                            "Syntax Error: Invalid unicode escape.",
                                        ))
                                    }
                                };

                                self.advance();

                                let value = (digit as char).to_digit(16).ok_or_else(|| {
                                    GraphQlError::parse("Syntax Error: Invalid unicode escape.")
                                })?;

                                code = code * 16 + value;
                            }

                            let character = char::from_u32(code).ok_or_else(|| {
                                GraphQlError::parse("Syntax Error: Invalid unicode escape.")
                            })?;

                            result.push(character);
                        }
                        _ => {
                            return Err(GraphQlError::parse(
                                "Syntax Error: Invalid escape sequence.",
                            ))
                        }
                    }
                }
                _ => {
                    let start = self.position - 1;

                    let extra = utf8_sequence_length(byte);

                    for _ in 1..extra {
                        self.advance();
                    }

                    let end = self.position;

                    let slice = std::str::from_utf8(&self.input[start..end]).map_err(|_| {
                        GraphQlError::parse("Syntax Error: Invalid UTF-8 in string.")
                    })?;

                    result.push_str(slice);
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<Value, GraphQlError> {
        let start = self.position;

        if self.peek_byte() == Some(b'-') {
            self.advance();
        }

        while let Some(byte) = self.peek_byte() {
            let previous = self
                .position
                .checked_sub(1)
                .and_then(|index| self.input.get(index));

            let continues = byte.is_ascii_digit()
                || byte == b'.'
                || byte == b'e'
                || byte == b'E'
                || ((byte == b'+' || byte == b'-')
                    && previous.is_some_and(|value| *value == b'e' || *value == b'E'));

            if continues {
                self.advance();
            } else {
                break;
            }
        }

        let raw = std::str::from_utf8(&self.input[start..self.position])
            .map_err(|_| GraphQlError::parse("Syntax Error: Invalid number."))?;

        if let Ok(integer) = raw.parse::<i64>() {
            return Ok(json!(integer));
        }

        raw.parse::<f64>()
            .map(|value| json!(value))
            .map_err(|_| GraphQlError::parse(format!("Syntax Error: Invalid number {raw}.")))
    }
}

fn resolve_spreads(
    fields: &[FieldSelection],
    fragments: &HashMap<String, FragmentDefinition>,
    depth: usize,
) -> Result<Vec<FieldSelection>, GraphQlError> {
    if depth > 8 {
        return Err(GraphQlError::validation(
            "Too many nested fragment spreads.",
        ));
    }

    let mut resolved = Vec::new();

    for field in fields {
        let mut clone = field.clone();

        clone.selection = resolve_spreads(&field.selection, fragments, depth + 1)?;

        for spread in &field.spreads {
            for fragment_field in expand_fragment(spread, fragments, depth + 1)? {
                if !clone
                    .selection
                    .iter()
                    .any(|existing| same_response(existing, &fragment_field))
                {
                    clone.selection.push(fragment_field);
                }
            }
        }

        resolved.push(clone);
    }

    Ok(resolved)
}

fn expand_fragment(
    spread: &str,
    fragments: &HashMap<String, FragmentDefinition>,
    depth: usize,
) -> Result<Vec<FieldSelection>, GraphQlError> {
    let Some(fragment) = fragments.get(spread) else {
        return Err(GraphQlError::validation(format!(
            "Unknown fragment \"{spread}\"."
        )));
    };

    let mut expanded = resolve_spreads(&fragment.fields, fragments, depth)?;

    for spread in &fragment.spreads {
        for fragment_field in expand_fragment(spread, fragments, depth + 1)? {
            if !expanded
                .iter()
                .any(|existing| same_response(existing, &fragment_field))
            {
                expanded.push(fragment_field);
            }
        }
    }

    if let Some(condition) = &fragment.type_condition {
        for field in &mut expanded {
            if field.type_condition.is_none() {
                field.type_condition = Some(condition.clone());
            }
        }
    }

    Ok(expanded)
}

fn same_response(left: &FieldSelection, right: &FieldSelection) -> bool {
    left.response_key() == right.response_key() && left.type_condition == right.type_condition
}

fn utf8_sequence_length(first_byte: u8) -> usize {
    if first_byte < 0x80 {
        1
    } else if first_byte >= 0xF0 {
        4
    } else if first_byte >= 0xE0 {
        3
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::errors::OPERATION_RESOLUTION_FAILURE;
    use super::super::errors::OPERATION_RESOLUTION_MESSAGE;
    use super::*;

    fn parse(query: &str, variables: Value) -> Result<ParsedDocument, GraphQlError> {
        parse_document(query, &variables, false)
    }

    fn parse_lenient(query: &str, variables: Value) -> Result<ParsedDocument, GraphQlError> {
        parse_document(query, &variables, true)
    }

    #[test]
    fn parses_mutation_with_inline_arguments() {
        let document = parse(
            "mutation { createOneObject(input: { object: { nameSingular: \"rocket\" } }) { id } }",
            json!({}),
        )
        .unwrap();

        assert_eq!(document.operations.len(), 1);
        assert_eq!(document.operations[0].kind, OperationKind::Mutation);
        assert_eq!(document.operations[0].fields.len(), 1);
        assert_eq!(document.operations[0].fields[0].name, "createOneObject");
        assert_eq!(
            document.operations[0].fields[0].argument("input"),
            Some(&json!({ "object": { "nameSingular": "rocket" } }))
        );
        assert_eq!(document.operations[0].fields[0].selection[0].name, "id");
    }

    #[test]
    fn parses_operation_with_variables_and_default() {
        let document = parse(
            "mutation Create($input: CreateOneObjectInput, $limit: Int = 5) { updateOneObject(input: $input, limit: $limit) { id } }",
            json!({ "input": { "id": "one" } }),
        )
        .unwrap();

        assert_eq!(document.operations[0].name.as_deref(), Some("Create"));
        assert_eq!(document.operations[0].fields[0].name, "updateOneObject");
        assert_eq!(
            document.operations[0].fields[0].argument("input"),
            Some(&json!({ "id": "one" }))
        );
        assert_eq!(
            document.operations[0].fields[0].argument("limit"),
            Some(&json!(5))
        );
    }

    #[test]
    fn anonymous_query_is_supported() {
        let document = parse(
            "{ objects(filter: { isActive: { eq: true } }) { edges { node { id } } } }",
            json!({}),
        )
        .unwrap();

        assert_eq!(document.operations[0].kind, OperationKind::Query);
        assert_eq!(document.operations[0].fields[0].name, "objects");
    }

    #[test]
    fn field_locations_track_line_and_column() {
        let document = parse("query nope { nonexistentField }", json!({})).unwrap();
        let field = &document.operations[0].fields[0];
        assert_eq!(field.line, 1);
        assert_eq!(field.column, 14);
    }

    #[test]
    fn aliases_are_tracked() {
        let document = parse(
            "query Q { first: objects { edges { node { id } } } }",
            json!({}),
        )
        .unwrap();

        assert_eq!(
            document.operations[0].fields[0].alias.as_deref(),
            Some("first")
        );
        assert_eq!(document.operations[0].fields[0].response_key(), "first");
    }

    #[test]
    fn enum_and_list_literals_are_captured() {
        let document = parse(
            "mutation { createOneIndex(input: { objectMetadataId: \"u\", fields: [{ fieldMetadataId: \"f\" }], indexType: GIN }) { id } }",
            json!({}),
        )
        .unwrap();

        assert_eq!(
            document.operations[0].fields[0].argument("input"),
            Some(&json!({
                "objectMetadataId": "u",
                "fields": [{ "fieldMetadataId": "f" }],
                "indexType": "GIN"
            }))
        );
    }

    #[test]
    fn strings_with_escapes_are_decoded() {
        let document = parse(
            "mutation { deleteOneObject(input: { id: \"a\\u0062c\" }) { id } }",
            json!({}),
        )
        .unwrap();

        assert_eq!(
            document.operations[0].fields[0].argument("input"),
            Some(&json!({ "id": "abc" }))
        );
    }

    #[test]
    fn comments_and_commas_are_insignificant() {
        let document = parse(
            "query X {, objects { edges { node { id, } }, }, }",
            json!({}),
        )
        .unwrap();

        assert_eq!(document.operations[0].fields[0].name, "objects");
    }

    #[test]
    fn variable_without_value_is_undefined() {
        let error = parse(
            "query Q { objects(filter: $missing) { edges { node { id } } } }",
            json!({}),
        )
        .expect_err("undefined variables must fail");

        assert_eq!(error.code, "GRAPHQL_VALIDATION_FAILED");
    }

    #[test]
    fn named_fragment_spreads_are_expanded() {
        let document = parse(
            "query Q { objects { edges { node { ...ObjectParts } } } } fragment ObjectParts on ObjectMetadataDTO { id nameSingular }",
            json!({}),
        )
        .unwrap();

        let node = &document.operations[0].fields[0].selection[0].selection[0];

        assert_eq!(node.name, "node");

        let names: Vec<&str> = node
            .selection
            .iter()
            .map(|field| field.name.as_str())
            .collect();

        assert_eq!(names, vec!["id", "nameSingular"]);
    }

    #[test]
    fn inline_fragments_merge_selections() {
        let document = parse(
            "query Q { objects { edges { node { ... { id } } } } }",
            json!({}),
        )
        .unwrap();

        let node = &document.operations[0].fields[0].selection[0].selection[0];

        assert_eq!(node.selection[0].name, "id");
    }

    #[test]
    fn an_inline_fragment_keeps_its_type_condition() {
        let document = parse(
            "query Q { objects { edges { node { ... on Person { name } } } } }",
            json!({}),
        )
        .unwrap();

        let node = &document.operations[0].fields[0].selection[0].selection[0];

        assert_eq!(node.selection[0].name, "name");
        assert_eq!(node.selection[0].type_condition.as_deref(), Some("Person"));
    }

    #[test]
    fn a_named_fragment_stamps_its_type_condition_on_the_expanded_fields() {
        let document = parse(
            "query Q { objects { edges { node { ...Parts } } } } fragment Parts on Person { name }",
            json!({}),
        )
        .unwrap();

        let node = &document.operations[0].fields[0].selection[0].selection[0];

        assert_eq!(node.selection[0].name, "name");
        assert_eq!(node.selection[0].type_condition.as_deref(), Some("Person"));
        assert_eq!(
            document
                .fragments
                .get("Parts")
                .map(|f| f.type_condition.as_deref()),
            Some(Some("Person"))
        );
    }

    #[test]
    fn a_plain_field_keeps_no_type_condition() {
        let document = parse("query Q { objects { edges { node { id } } } }", json!({})).unwrap();

        let node = &document.operations[0].fields[0].selection[0].selection[0];

        assert_eq!(node.selection[0].name, "id");
        assert_eq!(node.selection[0].type_condition, None);
    }

    #[test]
    fn unknown_operation_name_is_reported() {
        let body = GraphqlRequestBody {
            query: Some("query A { objects { edges { node { id } } } } query B { fields { edges { node { id } } } }".to_string()),
            operation_name: Some("C".to_string()),
            variables: None,
            extensions: None,
        };

        let request = parse_request(body).unwrap();
        let error = select_operation(&request).expect_err("unknown operation");

        assert_eq!(error.code, OPERATION_RESOLUTION_FAILURE);
        assert_eq!(error.message, OPERATION_RESOLUTION_MESSAGE);
    }

    #[test]
    fn multiple_operations_require_operation_name() {
        let body = GraphqlRequestBody {
            query: Some("query A { objects { edges { node { id } } } } query B { fields { edges { node { id } } } }".to_string()),
            operation_name: None,
            variables: None,
            extensions: None,
        };

        let request = parse_request(body).unwrap();
        let error = select_operation(&request).expect_err("must name operation");

        assert_eq!(error.code, OPERATION_RESOLUTION_FAILURE);
        assert_eq!(
            error.message, OPERATION_RESOLUTION_MESSAGE,
            "the reference names one resolution failure, not one per cause"
        );
    }

    #[test]
    fn operation_name_selects_the_named_operation() {
        let body = GraphqlRequestBody {
            query: Some("query A { objects { edges { node { id } } } } query B { fields { edges { node { id } } } }".to_string()),
            operation_name: Some("B".to_string()),
            variables: None,
            extensions: None,
        };

        let request = parse_request(body).unwrap();
        let selected = select_operation(&request).unwrap();

        assert_eq!(selected.kind, OperationKind::Query);
        assert_eq!(selected.field.name, "fields");
    }

    #[test]
    fn subscription_operations_parse_for_the_event_stream() {
        let request = parse_request(GraphqlRequestBody {
            query: Some(
                "subscription OnEventSubscription($eventStreamId: String!) { onEventSubscription(eventStreamId: $eventStreamId) { eventStreamId } }"
                    .to_string(),
            ),
            operation_name: Some("OnEventSubscription".to_string()),
            variables: Some(json!({"eventStreamId": "stream-1"})),
            extensions: None,
        })
        .unwrap();
        let selected = select_operation(&request).unwrap();

        assert_eq!(selected.kind, OperationKind::Subscription);
        assert_eq!(selected.field.name, "onEventSubscription");
        assert_eq!(
            selected.field.argument("eventStreamId"),
            Some(&json!("stream-1"))
        );
    }

    #[test]
    fn empty_query_string_is_reported() {
        let error = parse("", json!({})).expect_err("empty document");

        assert_eq!(error.code, "GRAPHQL_PARSE_FAILED");
    }

    #[test]
    fn request_body_variables_must_be_an_object() {
        let body = GraphqlRequestBody {
            query: None,
            operation_name: None,
            variables: Some(json!([1, 2])),
            extensions: None,
        };

        let error = parse_request(body).expect_err("non-object variables");

        assert_eq!(error.code, "GRAPHQL_VALIDATION_FAILED");
    }

    #[test]
    fn an_explicit_null_variable_map_is_read_as_absent() {
        let parsed = request("{ __typename }", Value::Null);

        assert!(
            parsed.document.is_some(),
            "the reference treats a null variable map like an omitted one"
        );
    }

    fn request(query: &str, variables: Value) -> ExecutionRequest {
        parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        })
        .expect("the document parses")
    }

    fn deferred_request(query: &str, variables: Value) -> ExecutionRequest {
        parse_request_lenient(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        })
        .expect("the document parses")
    }

    fn extension_keys(error: &GraphQlError) -> String {
        let mut keys = error.to_json()["extensions"]
            .as_object()
            .expect("extensions are an object")
            .keys()
            .cloned()
            .collect::<Vec<_>>();

        keys.sort();

        keys.join(",")
    }

    fn error_locations(error: &GraphQlError) -> Value {
        error.to_json()["locations"].clone()
    }

    #[test]
    fn a_truncated_argument_list_reports_the_reference_end_of_input_rule() {
        let query = "query { getView(id:";

        let error = parse(query, json!({})).expect_err("a value is required after the colon");

        assert_eq!(error.code, "GRAPHQL_PARSE_FAILED");
        assert_eq!(error.message, "Syntax Error: Unexpected <EOF>.");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.len() + 1 }])
        );
    }

    #[test]
    fn a_truncated_object_literal_expects_a_field_name() {
        let query = "query { objects(paging: { first: 1";

        let error = parse(query, json!({})).expect_err("an object literal needs a next field");

        assert_eq!(error.message, "Syntax Error: Expected Name, found <EOF>.");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.len() + 1 }])
        );
    }

    #[test]
    fn a_truncated_selection_set_expects_a_field_name() {
        let query = "query { currentUser {";

        let error =
            parse(query, json!({})).expect_err("a selection set cannot end at end of input");

        assert_eq!(error.message, "Syntax Error: Expected Name, found <EOF>.");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.len() + 1 }])
        );
    }

    #[test]
    fn a_truncated_document_reports_the_missing_selection_brace() {
        let query = "query";

        let error = parse(query, json!({})).expect_err("an operation needs a selection set");

        assert_eq!(error.message, "Syntax Error: Expected \"{\", found <EOF>.");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.len() + 1 }])
        );
    }

    #[test]
    fn a_truncated_variable_list_reports_the_missing_sigil() {
        let query = "query Two($a: String,";

        let error = parse(query, json!({})).expect_err("a comma demands another definition");

        assert_eq!(error.message, "Syntax Error: Expected \"$\", found <EOF>.");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.len() + 1 }])
        );
    }

    #[test]
    fn a_truncated_variable_type_expects_a_name() {
        let query = "query Two($a: ";

        let error = parse(query, json!({})).expect_err("a type reference cannot be empty");

        assert_eq!(error.message, "Syntax Error: Expected Name, found <EOF>.");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.len() + 1 }])
        );
    }

    #[test]
    fn a_pending_name_is_named_by_the_token_that_stands_in_its_place() {
        let query = "query { getView(id: $) { id } }";

        let error = parse(query, json!({})).expect_err("a sigil needs a name");

        assert_eq!(error.message, "Syntax Error: Expected Name, found \")\".");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.find('$').expect("sigil") + 2 }])
        );
    }

    #[test]
    fn a_multi_line_truncation_reports_line_and_column() {
        let error = parse("query {\n  currentUser {\n    id", json!({}))
            .expect_err("the document ends inside a nested selection");

        assert_eq!(error.message, "Syntax Error: Expected Name, found <EOF>.");
        assert_eq!(error_locations(&error), json!([{ "line": 3, "column": 7 }]));
    }

    #[test]
    fn a_pending_value_reports_the_token_that_blocks_it() {
        let query = "query { getView(id: ) { id } }";

        let error = parse(query, json!({})).expect_err("a colon demands a value");

        assert_eq!(error.message, "Syntax Error: Unexpected \")\".");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.find(')').expect("paren") + 1 }])
        );
    }

    #[test]
    fn a_leading_word_that_is_not_a_definition_is_named_in_the_error() {
        let error = parse("banana", json!({})).expect_err("a bare word cannot start a document");

        assert_eq!(error.message, "Syntax Error: Unexpected Name \"banana\".");
        assert_eq!(error_locations(&error), json!([{ "line": 1, "column": 1 }]));
    }

    #[test]
    fn a_pending_selection_brace_names_the_word_in_its_place() {
        let error = parse("query foo bar { currentUser { id } }", json!({}))
            .expect_err("a second word cannot follow an operation name");

        assert_eq!(
            error.message,
            "Syntax Error: Expected \"{\", found Name \"bar\"."
        );
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": 11 }])
        );
    }

    #[test]
    fn a_stray_closing_brace_at_the_document_level_is_unexpected() {
        let query = "query { currentUser { id } } }";

        let error = parse(query, json!({})).expect_err("no definition starts with a closing brace");

        assert_eq!(error.message, "Syntax Error: Unexpected \"}\".");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.rfind('}').expect("brace") + 1 }])
        );
    }

    #[test]
    fn an_unterminated_string_is_located_at_the_end_of_input() {
        let query = "query { getView(id: \"abc) { id } }";

        let error = parse(query, json!({})).expect_err("the string never closes");

        assert_eq!(error.message, "Syntax Error: Unterminated string.");
        assert_eq!(
            error_locations(&error),
            json!([{ "line": 1, "column": query.len() + 1 }])
        );
    }

    #[test]
    fn an_unused_variable_definition_is_a_validation_error() {
        let request = request(
            "query($n:Int!){ objects(paging:{first:1}){ edges{ node{ id } } } }",
            json!({}),
        );

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("an unused definition is rejected by validation, not by coercion")
        };

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "Variable \"$n\" is never used.");
        assert_eq!(errors[0].code, "GRAPHQL_VALIDATION_FAILED");
        assert_eq!(extension_keys(&errors[0]), "code");
        assert_eq!(
            error_locations(&errors[0]),
            json!([{ "line": 1, "column": 7 }])
        );
    }

    #[test]
    fn a_null_supplied_for_a_non_null_variable_is_a_coercion_rejection() {
        let request = request(
            "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({ "n": null }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("a null for a non-null type is rejected while coercing variables")
        };

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            "Variable \"$n\" of non-null type \"Int!\" must not be null."
        );
        assert_eq!(errors[0].code, "BAD_USER_INPUT");
        assert_eq!(extension_keys(&errors[0]), "code,http,userFriendlyMessage");

        let extensions = errors[0].to_json()["extensions"].clone();

        assert_eq!(extensions["http"], json!({ "status": 400 }));
        assert_eq!(
            extensions["userFriendlyMessage"],
            json!("An error occurred.")
        );
    }

    #[test]
    fn a_non_null_variable_the_client_omits_is_reported_as_not_provided() {
        let request = request(
            "query($n:[Int!]!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({}),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("a missing required variable is a coercion failure")
        };

        assert_eq!(
            errors[0].message,
            "Variable \"$n\" of required type \"[Int!]!\" was not provided."
        );
    }

    #[test]
    fn a_non_null_variable_with_a_default_is_not_reported_as_missing() {
        let request = request(
            "query($n:Int!=1){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({}),
        );

        assert!(
            matches!(variable_rules(&request), VariableRules::Valid),
            "a defaulted variable satisfies the required type"
        );
    }

    #[test]
    fn variable_validation_runs_before_variable_coercion() {
        let request = request(
            "query($a:Int!,$b:Int!){ objects(paging:{first:$a}){ edges{ node{ id } } } }",
            json!({ "a": null, "b": null }),
        );

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("the unused definition must be reported before the null coercion")
        };

        assert_eq!(
            errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>(),
            ["Variable \"$b\" is never used."]
        );
    }

    #[test]
    fn an_undeclared_variable_type_is_named_before_the_unused_variable() {
        let request = request(
            "query Q($x: DefinitelyNotAType123!) { __typename }",
            json!({}),
        );

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("a variable whose type is not declared is a validation failure")
        };

        assert_eq!(
            errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>(),
            [
                "Unknown type \"DefinitelyNotAType123\".",
                "Variable \"$x\" is never used in operation \"Q\".",
            ]
        );
        assert_eq!(
            error_locations(&errors[0]),
            json!([{ "line": 1, "column": "query Q($x: ".chars().count() + 1 }])
        );
    }

    #[test]
    fn the_metadata_plane_still_declares_the_input_type_its_own_root_takes() {
        let request = request(
            "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { objectMetadataId } }",
            json!({ "targets": [] }),
        );

        assert!(
            matches!(variable_rules(&request), VariableRules::Valid),
            "the metadata plane declares RecordTargetInput, so a type diagnostic here would re-open \
             the closed metadata legs"
        );
    }

    #[test]
    fn a_lenient_parse_defers_undefined_variables_to_the_validation_list() {
        let query = "query{ objects(paging:{ first: $undeclaredN }){ edges{ node{ id } } } }";
        let request = deferred_request(query, json!({}));

        let unresolved = &request
            .document
            .as_ref()
            .expect("document")
            .unresolved_variables;

        assert_eq!(unresolved.len(), 1);
        assert_eq!(unresolved[0].name, "undeclaredN");
        assert_eq!(unresolved[0].line, 1);
        assert_eq!(unresolved[0].column, query.find('$').expect("sigil") + 1);
        assert_eq!(unresolved[0].operation, Some(0));

        let errors = variable_validation_errors(&request);

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            "Variable \"$undeclaredN\" is not defined."
        );
        assert_eq!(errors[0].code, "GRAPHQL_VALIDATION_FAILED");
        assert_eq!(
            error_locations(&errors[0]),
            json!([
                { "line": 1, "column": query.find('$').expect("sigil") + 1 },
                { "line": 1, "column": 1 }
            ])
        );
    }

    #[test]
    fn a_named_operation_names_itself_in_the_unused_variable_rule() {
        let request = request(
            "query Two($a: String, $b: Int) { currentUser { id } }",
            json!({}),
        );

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("two unused definitions are reported by validation")
        };

        assert_eq!(
            errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>(),
            [
                "Variable \"$a\" is never used in operation \"Two\".",
                "Variable \"$b\" is never used in operation \"Two\".",
            ]
        );
        assert_eq!(
            errors.iter().map(error_locations).collect::<Vec<_>>(),
            vec![
                json!([{ "line": 1, "column": 11 }]),
                json!([{ "line": 1, "column": 23 }]),
            ]
        );
    }

    #[test]
    fn an_anonymous_operation_drops_the_operation_from_the_unused_variable_rule() {
        let request = request("query ($id: String) { currentUser { id } }", json!({}));

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("an unused definition is reported by validation")
        };

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "Variable \"$id\" is never used.");
        assert_eq!(
            error_locations(&errors[0]),
            json!([{ "line": 1, "column": 8 }])
        );
    }

    #[test]
    fn an_unused_definition_on_a_later_line_carries_that_line() {
        let request = request(
            "query Two($a: String,\n  $b: Int) {\n  currentUser { id }\n}",
            json!({}),
        );

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("both definitions are unused")
        };

        assert_eq!(errors.len(), 2);
        assert_eq!(
            error_locations(&errors[0]),
            json!([{ "line": 1, "column": 11 }])
        );
        assert_eq!(
            error_locations(&errors[1]),
            json!([{ "line": 2, "column": 3 }])
        );
    }

    #[test]
    fn an_undeclared_variable_points_at_its_use_then_the_operation_head() {
        let request = deferred_request(
            "query Named($unused: Int) { getView(id: $missing) { id } }",
            json!({}),
        );

        let errors = variable_validation_errors(&request);

        assert_eq!(
            errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>(),
            [
                "Variable \"$missing\" is not defined by operation \"Named\".",
                "Variable \"$unused\" is never used in operation \"Named\".",
            ]
        );
        assert_eq!(
            error_locations(&errors[0]),
            json!([
                { "line": 1, "column": 41 },
                { "line": 1, "column": 1 }
            ])
        );
        assert_eq!(
            error_locations(&errors[1]),
            json!([{ "line": 1, "column": 13 }])
        );
    }

    #[test]
    fn an_undeclared_variable_is_reported_once_for_every_use() {
        let query = "query N($x: Int) { objects(paging: { first: $a, after: $a }) { edges { node { id } } } }";
        let request = deferred_request(query, json!({}));

        let errors = variable_validation_errors(&request);

        let uses = query
            .match_indices("$a")
            .map(|(index, _)| index + 1)
            .collect::<Vec<_>>();

        assert_eq!(uses.len(), 2);
        assert_eq!(errors.len(), 3);
        assert_eq!(
            errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>(),
            [
                "Variable \"$a\" is not defined by operation \"N\".",
                "Variable \"$a\" is not defined by operation \"N\".",
                "Variable \"$x\" is never used in operation \"N\".",
            ]
        );
        assert_eq!(
            error_locations(&errors[0]),
            json!([{ "line": 1, "column": uses[0] }, { "line": 1, "column": 1 }])
        );
        assert_eq!(
            error_locations(&errors[1]),
            json!([{ "line": 1, "column": uses[1] }, { "line": 1, "column": 1 }])
        );
    }

    #[test]
    fn a_root_typename_selects_alongside_the_data_root() {
        let request = request(
            "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }",
            json!({}),
        );

        let root = select_metadata_root(&request).expect("the typename is metadata, not a root");

        assert_eq!(root.root.field.name, "objects");
        assert_eq!(root.kind, OperationKind::Query);
        assert_eq!(root.type_names, vec!["__typename".to_string()]);
    }

    #[test]
    fn aliased_and_repeated_root_typenames_collapse_to_one_key_each() {
        let request = request(
            "query{ meta: __typename objects(paging:{first:1}){ edges{ node{ id } } } __typename __typename }",
            json!({}),
        );

        let root = select_metadata_root(&request).expect("typename siblings");

        assert_eq!(root.root.field.name, "objects");
        assert_eq!(
            root.type_names,
            vec!["meta".to_string(), "__typename".to_string()]
        );
    }

    #[test]
    fn a_typename_only_operation_keeps_the_single_root_shape() {
        let request = request("query{ __typename }", json!({}));

        let root = select_metadata_root(&request).expect("typename root");

        assert_eq!(root.root.field.name, "__typename");
        assert!(root.type_names.is_empty());
    }

    #[test]
    fn two_data_roots_are_rejected_even_with_a_typename() {
        let request = request(
            "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } fields{ edges{ node{ id } } } }",
            json!({}),
        );

        let error = select_metadata_root(&request).expect_err("two data roots");

        assert_eq!(
            error.message,
            "Operation \"query\" has more than one root field."
        );
    }

    #[test]
    fn a_typename_with_a_selection_is_not_treated_as_metadata() {
        let request = request(
            "query{ __typename{ nope } objects(paging:{first:1}){ edges{ node{ id } } } }",
            json!({}),
        );

        let error = select_metadata_root(&request).expect_err("a selected __typename is a root");

        assert_eq!(
            error.message,
            "Operation \"query\" has more than one root field."
        );
    }

    #[test]
    fn a_typename_root_with_a_selection_reports_the_reference_leaf_error() {
        let request = request("query{ __typename { nope } }", json!({}));
        let errors = root_typename_field_errors(&request);

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            "Field \"__typename\" must not have a selection since type \"String!\" has no subfields."
        );
        assert_eq!(errors[0].code, "GRAPHQL_VALIDATION_FAILED");
        assert_eq!(extension_keys(&errors[0]), "code");
    }

    #[test]
    fn a_typename_root_with_an_argument_reports_the_reference_argument_error() {
        let request = request(
            "query{ __typename(bogus: 1) objects(paging:{first:1}){ edges{ node{ id } } } }",
            json!({}),
        );
        let errors = root_typename_field_errors(&request);

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            "Unknown argument \"bogus\" on field \"Query.__typename\"."
        );
    }

    #[test]
    fn a_mutation_typename_root_names_the_mutation_type() {
        let request = request("mutation{ __typename(bogus: 1) }", json!({}));
        let errors = root_typename_field_errors(&request);

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            "Unknown argument \"bogus\" on field \"Mutation.__typename\"."
        );
    }

    #[test]
    fn a_bare_typename_root_reports_no_field_error() {
        let request = request(
            "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }",
            json!({}),
        );

        assert!(root_typename_field_errors(&request).is_empty());
    }

    #[test]
    fn an_unused_variable_still_rejects_a_typename_only_root() {
        let request = request("query($n:Int!){ __typename }", json!({}));

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("a root __typename does not skip the variable rules")
        };

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "Variable \"$n\" is never used.");
    }

    #[test]
    fn a_string_variable_given_a_number_is_a_coercion_rejection() {
        let request = request(
            "query($n:String!){ isApplicationStopped(applicationUniversalIdentifier:$n) }",
            json!({ "n": 5 }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("a mistyped value fails while coercing variables")
        };

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            "String cannot represent a non string value: 5"
        );
        assert_eq!(errors[0].code, "BAD_USER_INPUT");
        assert_eq!(extension_keys(&errors[0]), "code,http,userFriendlyMessage");
    }

    #[test]
    fn an_id_variable_given_a_boolean_is_a_coercion_rejection() {
        let request = request(
            "query($n:ID!){ appConnection(id:$n){ __typename } }",
            json!({ "n": true }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("an id is not a boolean")
        };

        assert_eq!(errors[0].message, "ID cannot represent value: true");
    }

    #[test]
    fn an_id_variable_given_a_whole_number_still_coerces() {
        let request = request(
            "query($n:ID!){ appConnection(id:$n){ __typename } }",
            json!({ "n": 7 }),
        );

        assert!(matches!(variable_rules(&request), VariableRules::Valid));
    }

    #[test]
    fn a_boolean_variable_given_a_string_is_a_coercion_rejection() {
        let request = request(
            "query($n:Boolean!){ billingPortalSession(forPaymentMethodUpdate:$n) }",
            json!({ "n": "x" }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("a string is not a boolean")
        };

        assert_eq!(
            errors[0].message,
            "Boolean cannot represent a non boolean value: \"x\""
        );
    }

    #[test]
    fn an_int_variable_given_a_whole_float_still_coerces() {
        let request = request(
            "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({ "n": 2.0 }),
        );

        assert!(matches!(variable_rules(&request), VariableRules::Valid));
    }

    #[test]
    fn a_nullable_variable_still_rejects_a_mistyped_value() {
        let request = request(
            "query($n:Int){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({ "n": "abc" }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("a provided value is coerced whatever its nullability")
        };

        assert_eq!(
            errors[0].message,
            "Int cannot represent non-integer value: \"abc\""
        );
    }

    #[test]
    fn coercion_details_print_an_object_like_the_reference() {
        let request = request(
            "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({ "n": { "a": 1, "b": "x" } }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("an object is not an integer")
        };

        assert_eq!(
            errors[0].message,
            "Int cannot represent non-integer value: { a: 1, b: \"x\" }"
        );
    }

    #[test]
    fn coercion_details_print_an_array_like_the_reference() {
        let request = request(
            "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({ "n": [1] }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("an array is not an integer")
        };

        assert_eq!(
            errors[0].message,
            "Int cannot represent non-integer value: [1]"
        );
    }

    #[test]
    fn a_string_variable_given_an_empty_array_is_a_coercion_rejection() {
        let request = request(
            "query($n:String!){ isApplicationStopped(applicationUniversalIdentifier:$n) }",
            json!({ "n": [] }),
        );

        let VariableRules::Coercion(errors) = variable_rules(&request) else {
            panic!("an array is not a string")
        };

        assert_eq!(
            errors[0].message,
            "String cannot represent a non string value: []"
        );
    }

    #[test]
    fn a_list_variable_keeps_its_items_out_of_the_scalar_gate() {
        let request = request(
            "query($n:[Int!]){ objects(paging:{first:1}){ edges{ node{ id } } } }",
            json!({ "n": ["abc"] }),
        );

        let VariableRules::Validation(errors) = variable_rules(&request) else {
            panic!("an unused list variable is caught before any coercion")
        };

        assert_eq!(errors[0].message, "Variable \"$n\" is never used.");
    }

    #[test]
    fn select_operation_still_rejects_a_typename_sibling() {
        let request = request(
            "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }",
            json!({}),
        );

        let error = select_operation(&request).expect_err("the single-root contract stands");

        assert_eq!(
            error.message,
            "Operation \"query\" has more than one root field."
        );
    }

    #[test]
    fn an_int_variable_carrying_a_whole_float_reaches_execution_as_an_integer() {
        let request = request(
            "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({ "n": 2.0 }),
        );

        assert!(request.variables["n"].is_i64());
        assert_eq!(request.variables["n"], json!(2));
        assert!(matches!(variable_rules(&request), VariableRules::Valid));
    }

    #[test]
    fn a_fractional_int_variable_and_a_mistyped_named_variable_keep_their_values() {
        let fractional = request(
            "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
            json!({ "n": 2.5 }),
        );

        assert_eq!(fractional.variables["n"], json!(2.5));

        let named = request(
            "query($first:String!){ objects(paging:{first:$first}){ edges{ node{ id } } } }",
            json!({ "first": 2.0 }),
        );

        assert_eq!(named.variables["first"], json!(2.0));
    }
}
