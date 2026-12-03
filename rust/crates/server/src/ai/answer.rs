use serde_json::{json, Value};
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::OperationContext;

use super::{access, chat, credits, errors, llm, step_loop, stream, turns};

#[cfg(test)]
pub const ANSWER_RESULT_KEYS: [&str; 1] = ["streamId"];
pub const ANSWER_SHAPE_MESSAGE: &str = "The answer does not match the question.";
pub const DUPLICATE_OPTION_MESSAGE: &str = "Each option can be selected only once.";
pub const UNKNOWN_OPTION_MESSAGE: &str = "The answer references an unknown option.";
pub const SINGLE_SELECTION_MESSAGE: &str = "This question allows only one selection.";
pub const EMPTY_ANSWER_MESSAGE: &str = "Provide an answer.";
pub const UNKNOWN_QUESTION_MESSAGE: &str = "Answer references an unknown question.";
pub const DUPLICATE_QUESTION_MESSAGE: &str = "Each question can be answered only once.";
pub const NO_MULTI_ANSWER_MESSAGE: &str = "Provide at least one answer.";
pub const ASK_QUESTION_ANSWERED_MESSAGE: &str = "User answered the question.";
pub const ASK_QUESTIONS_ANSWERED_MESSAGE: &str = "User answered the questions.";
pub const TOOL_STATUS_ANSWERED: &str = "answered";

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub raw: Value,
    pub text: String,
    pub options: Vec<String>,
    pub allow_multi_select: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PausingCall {
    Ask(Question),
    Asks {
        raw: Value,
        questions: Vec<Question>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub question_index: Option<usize>,
    pub selected: Vec<i64>,
    pub free_text: Option<String>,
}

impl Answer {
    pub fn to_value(&self) -> Value {
        let mut value = json!({ "selectedOptionIndices": self.selected });

        if let Some(free_text) = self.free_text.as_ref() {
            value["freeText"] = json!(free_text);
        }

        value
    }
}

fn as_object(value: Option<&Value>) -> Option<serde_json::Map<String, Value>> {
    value.and_then(Value::as_object).cloned()
}

fn required_text(object: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    object.get(key).and_then(Value::as_str).map(str::to_string)
}

fn optional_text(object: &serde_json::Map<String, Value>, key: &str) -> Option<Option<String>> {
    match object.get(key) {
        None | Some(Value::Null) => Some(None),
        Some(value) => value.as_str().map(|text| Some(text.to_string())),
    }
}

fn optional_flag(object: &serde_json::Map<String, Value>, key: &str) -> Option<Option<bool>> {
    match object.get(key) {
        None | Some(Value::Null) => Some(None),
        Some(value) => value.as_bool().map(Some),
    }
}

fn parse_options(
    object: &serde_json::Map<String, Value>,
    trim_labels: bool,
) -> Option<Vec<String>> {
    let options = object.get("options")?.as_array()?;

    if options.len() < 2 || options.len() > 4 {
        return None;
    }

    let mut labels = Vec::with_capacity(options.len());
    let mut recommended = 0_usize;

    for option in options {
        let entry = option.as_object()?;
        let label = entry.get("label").and_then(Value::as_str)?;
        let label = if trim_labels { label.trim() } else { label };

        if trim_labels && label.is_empty() {
            return None;
        }

        optional_text(entry, "description")?;

        recommended += usize::from(optional_flag(entry, "isRecommended")?.unwrap_or(false));
        labels.push(label.to_string());
    }

    if recommended > 1 {
        return None;
    }

    Some(labels)
}

pub fn parse_question(raw: &Value, trim_labels: bool) -> Option<Question> {
    let object = raw.as_object()?;
    let text = required_text(object, "question")?;
    required_text(object, "header")?;
    let options = parse_options(object, trim_labels)?;
    let allow_multi_select = optional_flag(object, "allowMultiSelect")?.unwrap_or(false);

    Some(Question {
        raw: raw.clone(),
        text,
        options,
        allow_multi_select,
    })
}

pub fn parse_pausing_tool_call(
    tool_name: Option<&str>,
    tool_input: Option<&Value>,
) -> Option<PausingCall> {
    match (tool_name?, tool_input?) {
        (step_loop::ASK_QUESTION_TOOL_NAME, input) => {
            parse_question(input, true).map(PausingCall::Ask)
        }
        (step_loop::ASK_QUESTIONS_TOOL_NAME, input) => {
            let object = input.as_object()?;
            let questions = object.get("questions")?.as_array()?;

            if questions.len() > 4 {
                return None;
            }

            let mut parsed = Vec::with_capacity(questions.len());

            for question in questions {
                parsed.push(parse_question(question, false)?);
            }

            if parsed.is_empty() {
                return None;
            }

            Some(PausingCall::Asks {
                raw: input.clone(),
                questions: parsed,
            })
        }
        _ => None,
    }
}

fn integer_list(value: Option<&Value>) -> Option<Vec<i64>> {
    let values = value?.as_array()?;
    let mut indices = Vec::with_capacity(values.len());

    for item in values {
        let number = item.as_i64()?;
        indices.push(number);
    }

    Some(indices)
}

fn read_answer(object: &serde_json::Map<String, Value>) -> Option<(Vec<i64>, Option<String>)> {
    let selected = integer_list(object.get("selectedOptionIndices"))?;
    let free_text = optional_text(object, "freeText")?;

    Some((selected, free_text))
}

pub fn validate_answer(question: &Question, response: &Value) -> Result<Answer, String> {
    let Some(object) = as_object(Some(response)) else {
        return Err(ANSWER_SHAPE_MESSAGE.to_string());
    };
    let Some((selected, free_text)) = read_answer(&object) else {
        return Err(ANSWER_SHAPE_MESSAGE.to_string());
    };

    let mut issues: Vec<&str> = Vec::new();
    let mut seen: Vec<i64> = Vec::with_capacity(selected.len());

    for index in &selected {
        if seen.contains(index) {
            issues.push(DUPLICATE_OPTION_MESSAGE);
            break;
        }

        seen.push(*index);
    }

    if selected.iter().any(|index| {
        *index < 0 || usize::try_from(*index).unwrap_or(usize::MAX) >= question.options.len()
    }) {
        issues.push(UNKNOWN_OPTION_MESSAGE);
    }

    if !question.allow_multi_select && selected.len() > 1 {
        issues.push(SINGLE_SELECTION_MESSAGE);
    }

    let has_free_text = free_text
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty());

    if !has_free_text && selected.is_empty() {
        issues.push(EMPTY_ANSWER_MESSAGE);
    }

    if !issues.is_empty() {
        return Err(issues.join(" "));
    }

    Ok(Answer {
        question_index: None,
        selected,
        free_text,
    })
}

pub fn validate_answers(questions: &[Question], response: &Value) -> Result<Vec<Answer>, String> {
    let Some(object) = as_object(Some(response)) else {
        return Err(ANSWER_SHAPE_MESSAGE.to_string());
    };
    let raw_answers = object.get("answers").and_then(Value::as_array);

    let Some(raw_answers) = raw_answers else {
        return Err(ANSWER_SHAPE_MESSAGE.to_string());
    };

    let mut issues: Vec<&str> = Vec::new();
    let mut answers: Vec<Answer> = Vec::with_capacity(raw_answers.len());
    let mut answered: Vec<i64> = Vec::with_capacity(raw_answers.len());

    for entry in raw_answers {
        let Some(entry) = entry.as_object() else {
            return Err(ANSWER_SHAPE_MESSAGE.to_string());
        };
        let Some(question_index) = entry.get("questionIndex").and_then(Value::as_i64) else {
            return Err(ANSWER_SHAPE_MESSAGE.to_string());
        };
        let Some((selected, free_text)) = read_answer(entry) else {
            return Err(ANSWER_SHAPE_MESSAGE.to_string());
        };

        let index = usize::try_from(question_index).ok().and_then(|index| {
            questions
                .get(index)
                .map(|question| (question.clone(), index))
        });

        let Some((question, _)) = index else {
            issues.push(UNKNOWN_QUESTION_MESSAGE);

            answers.push(Answer {
                question_index: Some(usize::try_from(question_index).unwrap_or(usize::MAX)),
                selected,
                free_text,
            });

            continue;
        };

        if answered.contains(&question_index) {
            issues.push(DUPLICATE_QUESTION_MESSAGE);
        }

        answered.push(question_index);

        if selected.iter().any(|option| {
            *option < 0 || usize::try_from(*option).unwrap_or(usize::MAX) >= question.options.len()
        }) {
            issues.push(UNKNOWN_OPTION_MESSAGE);
        }

        if !question.allow_multi_select && selected.len() > 1 {
            issues.push(SINGLE_SELECTION_MESSAGE);
        }

        answers.push(Answer {
            question_index: Some(usize::try_from(question_index).unwrap_or(usize::MAX)),
            selected,
            free_text,
        });
    }

    if !answers.iter().any(answer_has_content) {
        issues.push(NO_MULTI_ANSWER_MESSAGE);
    }

    if !issues.is_empty() {
        return Err(issues.join(" "));
    }

    Ok(answers)
}

pub fn answer_has_content(answer: &Answer) -> bool {
    answer
        .free_text
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty())
        || !answer.selected.is_empty()
}

fn answer_value(question: &Question, answer: &Answer) -> String {
    let free_text = answer.free_text.as_deref().unwrap_or("").trim();

    if !free_text.is_empty() {
        return free_text.to_string();
    }

    answer
        .selected
        .iter()
        .filter_map(|index| usize::try_from(*index).ok())
        .filter_map(|index| question.options.get(index))
        .cloned()
        .collect::<Vec<String>>()
        .join(", ")
}

pub fn build_answer_text(call: &PausingCall, answers: &[Answer]) -> String {
    match call {
        PausingCall::Ask(question) => answers
            .first()
            .map(|answer| format!("{}\n{}", question.text, answer_value(question, answer)))
            .unwrap_or_default(),
        PausingCall::Asks { questions, .. } => answers
            .iter()
            .filter_map(|answer| {
                let question = questions.get(answer.question_index.unwrap_or(usize::MAX))?;
                let value = answer_value(question, answer);

                if value.is_empty() {
                    return None;
                }

                Some(format!("{}\n{}", question.text, value))
            })
            .collect::<Vec<String>>()
            .join("\n\n"),
    }
}

pub fn build_answered_output(call: &PausingCall, answers: &[Answer]) -> Value {
    match call {
        PausingCall::Ask(question) => json!({
            "success": true,
            "message": ASK_QUESTION_ANSWERED_MESSAGE,
            "result": {
                "question": question.raw,
                "status": TOOL_STATUS_ANSWERED,
                "answer": answers.first().map(Answer::to_value).unwrap_or(json!([])),
            }
        }),
        PausingCall::Asks { raw, .. } => json!({
            "success": true,
            "message": ASK_QUESTIONS_ANSWERED_MESSAGE,
            "result": {
                "questions": raw,
                "status": TOOL_STATUS_ANSWERED,
                "answers": answers.iter().map(|answer| {
                    let mut value = answer.to_value();

                    if let Some(index) = answer.question_index {
                        value["questionIndex"] = json!(index);
                    }

                    value
                }).collect::<Vec<Value>>(),
            }
        }),
    }
}

pub fn is_last_answer(awaiting: &[turns::ToolPartRow]) -> bool {
    awaiting.len() == 1
}

pub fn answer_turn_placement(is_wake_up: bool, is_last_answer: bool) -> &'static str {
    if is_wake_up || !is_last_answer {
        turns::TURN_COMPLETED
    } else {
        turns::TURN_RUNNING
    }
}

pub fn answer_result(stream_id: Option<&str>) -> Value {
    json!({ "streamId": stream_id })
}

pub fn not_pending() -> GraphQlError {
    GraphQlError::new(
        errors::TOOL_CALL_NOT_PENDING_MESSAGE,
        crate::metadata::api::errors::BAD_USER_INPUT,
    )
    .with_sub_code(errors::TOOL_CALL_NOT_PENDING)
}

fn argument<'a>(ctx: &'a OperationContext<'_>, name: &str) -> Option<&'a Value> {
    ctx.selection
        .arguments
        .iter()
        .find(|(argument, _)| argument == name)
        .map(|(_, value)| value)
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnswerInput {
    pub thread_id: Uuid,
    pub tool_call_id: String,
    pub response: Value,
    pub model_id: Option<String>,
}

fn scalar_text<'a>(
    input: &'a Value,
    name: &str,
    type_label: &str,
) -> Result<&'a str, GraphQlError> {
    match input.get(name) {
        None => Err(GraphQlError::validation(format!(
            "Field \"{}.{name}\" of required type \"{type_label}\" was not provided.",
            errors::ANSWER_INPUT_TYPE
        ))),
        Some(Value::String(text)) => Ok(text.as_str()),
        Some(Value::Null) => Err(GraphQlError::validation(format!(
            "Expected value of type \"{type_label}\", found null."
        ))),
        Some(value) => Err(GraphQlError::validation(format!(
            "String cannot represent a non string value: {value}"
        ))),
    }
}

fn scalar_json<'a>(input: &'a Value, name: &str) -> Result<&'a Value, GraphQlError> {
    match input.get(name) {
        None => Err(GraphQlError::validation(format!(
            "Field \"{}.{name}\" of required type \"JSON!\" was not provided.",
            errors::ANSWER_INPUT_TYPE
        ))),
        Some(Value::Null) => Err(GraphQlError::validation(
            "Expected value of type \"JSON!\", found null.",
        )),
        Some(value) => Ok(value),
    }
}

fn optional_scalar_text(input: &Value, name: &str) -> Result<Option<String>, GraphQlError> {
    match input.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(value) => Err(GraphQlError::validation(format!(
            "String cannot represent a non string value: {value}"
        ))),
    }
}

pub fn answer_input_violations(
    thread_raw: &str,
    tool_call_raw: &str,
    response: &Value,
) -> Vec<&'static str> {
    let mut violations = Vec::new();

    if Uuid::parse_str(thread_raw).is_err() {
        violations.push(errors::ANSWER_THREAD_ID_UUID_MESSAGE);
    }
    if tool_call_raw.is_empty() {
        violations.push(errors::ANSWER_TOOL_CALL_ID_EMPTY_MESSAGE);
    }
    if !response.is_object() {
        violations.push(errors::ANSWER_RESPONSE_OBJECT_MESSAGE);
    }

    violations
}

pub fn parse_answer_input(input: &Value) -> Result<AnswerInput, GraphQlError> {
    let thread_raw = match input.get("threadId") {
        None => Err(GraphQlError::validation(format!(
            "Field \"{}.threadId\" of required type \"UUID!\" was not provided.",
            errors::ANSWER_INPUT_TYPE
        ))),
        Some(Value::String(text)) => Ok(text.as_str()),
        Some(Value::Null) => Err(GraphQlError::validation(
            "Expected value of type \"UUID!\", found null.",
        )),
        Some(_) => Err(GraphQlError::validation(errors::ANSWER_UUID_SCALAR_MESSAGE)),
    }?;
    let tool_call_raw = scalar_text(input, "toolCallId", "String!")?;
    let response = scalar_json(input, "response")?.clone();
    let model_id = optional_scalar_text(input, "modelId")?;
    let violations = answer_input_violations(thread_raw, tool_call_raw, &response);

    if !violations.is_empty() {
        return Err(errors::input_rejected(violations.join(", ")));
    }

    Ok(AnswerInput {
        thread_id: Uuid::parse_str(thread_raw)
            .map_err(|_| errors::input_rejected(errors::ANSWER_THREAD_ID_UUID_MESSAGE))?,
        tool_call_id: tool_call_raw.to_string(),
        response,
        model_id,
    })
}

pub fn read_answer_input(ctx: &OperationContext<'_>) -> Result<AnswerInput, GraphQlError> {
    match argument(ctx, "input") {
        None => match ctx
            .selection
            .arguments
            .iter()
            .find(|(name, _)| name != "input")
        {
            Some((name, _)) => Err(GraphQlError::validation(format!(
                "Unknown argument \"{name}\" on field \"{}\".",
                errors::ANSWER_FIELD_LABEL
            ))),
            None => Err(GraphQlError::validation(format!(
                "Field \"answerToolCall\" argument \"input\" of type \"{}\" is required, but it was not provided.",
                errors::ANSWER_INPUT_TYPE_LABEL
            ))),
        },
        Some(value) if !value.is_object() => Err(GraphQlError::validation(format!(
            "Expected value of type \"{}\", found {value}.",
            errors::ANSWER_INPUT_TYPE_LABEL
        ))),
        Some(value) => parse_answer_input(value),
    }
}

pub async fn answer_tool_call(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let s = chat::session(ctx)?;
    let AnswerInput {
        thread_id,
        tool_call_id,
        response,
        model_id,
    } = read_answer_input(ctx)?;
    let requested_model = model_id.as_deref();

    let head = turns::read_thread_head(s.pool, &s.schema, thread_id).await?;
    let part = turns::find_tool_part(s.pool, &s.schema, thread_id, &tool_call_id).await?;
    let call = match (&head, &part) {
        (Some(head), Some(part)) => {
            parse_pausing_tool_call(part.tool_name.as_deref(), part.tool_input.as_ref()).map(
                |call| {
                    (
                        head.pending_question_message_id,
                        head.active_stream_id.clone(),
                        part.clone(),
                        call,
                    )
                },
            )
        }
        _ => None,
    };

    let Some((pending_message_id, active_stream_id, part, call)) = call else {
        return Err(errors::tool_call_not_found());
    };

    let is_tool_call_pending = pending_message_id == Some(part.message_id)
        && step_loop::is_awaiting_pausing_tool_output(part.tool_output.as_ref());

    access::assert_caller_has_ai_flag(s.state, s.auth)
        .await
        .map_err(|_| errors::answer_requires_permission(access::AI_PERMISSION_FLAG))?;

    let model = llm::resolve_model(requested_model)?;

    if is_tool_call_pending {
        credits::assert_ai_execution_allowed(s.redis, s.pool, s.workspace_id, s.user_workspace_id)
            .await?;
    }

    access::assert_thread_writable(s.state, s.auth, thread_id).await?;
    authorize_tool_call_resolution(&s, thread_id, part.message_id).await?;

    if !is_tool_call_pending {
        return Err(not_pending());
    }

    let answers = validate_call(&call, &response).map_err(errors::invalid_tool_call_output)?;

    chat::reap_dead_stream(
        s.pool,
        &s.schema,
        s.redis,
        s.workspace_id,
        thread_id,
        active_stream_id.as_deref(),
    )
    .await?;

    let stream_id = stream::new_stream_id();
    stream::mark_claimed(s.redis, &stream_id).await?;

    if !stream::try_claim_stream_where_pending_question(
        s.pool,
        &s.schema,
        thread_id,
        &stream_id,
        part.message_id,
    )
    .await?
    {
        stream::clear_heartbeat(s.redis, &stream_id).await;

        return Err(errors::tool_call_not_pending(
            errors::TOOL_CALL_BUSY_MESSAGE,
            errors::TOOL_CALL_BUSY_FRIENDLY,
        ));
    }

    let awaiting = turns::awaiting_tool_parts(s.pool, &s.schema, part.message_id).await?;

    if !awaiting.iter().any(|row| row.id == part.id) {
        release_after_claim_failure(&s, thread_id, &stream_id).await?;

        return Err(not_pending());
    }

    let is_last_answer = is_last_answer(&awaiting);
    let output = build_answered_output(&call, &answers);

    turns::record_tool_call_answer(s.pool, &s.schema, part.id, &output).await?;

    if is_last_answer
        && turns::close_pending_question(s.pool, &s.schema, thread_id, part.message_id).await?
    {
        turns::end_waiting_turn(s.pool, &s.schema, part.message_id, turns::TURN_COMPLETED).await?;
    }

    let answer_text = build_answer_text(&call, &answers);
    let answer_message_id = Uuid::new_v4();
    let answer_turn_id = Uuid::new_v4();
    let placement = answer_turn_placement(false, is_last_answer);
    let parts = turns::ui_parts(&answer_text, &[]);

    chat::write_member_message(
        &s,
        &chat::MemberMessage {
            thread_id,
            message_id: answer_message_id,
            turn_id: Some(answer_turn_id),
            placement,
            model_id: Some(model.as_str()),
            parts: &parts,
            text: &answer_text,
        },
    )
    .await?;

    chat::publish(
        &s,
        thread_id,
        &json!({ "type": "tool-call-resolved", "toolCallId": tool_call_id }),
        false,
    )
    .await;

    if !is_last_answer {
        chat::release_stream(&s, thread_id, &stream_id, None, None).await?;

        return Ok(answer_result(None));
    }

    let provider = llm::provider_from_env();
    let result = chat::run_reply_stream(
        &s,
        provider.as_ref(),
        thread_id,
        answer_turn_id,
        &stream_id,
        &model,
    )
    .await;

    match result {
        Ok(_) => Ok(answer_result(Some(&stream_id))),
        Err(error) => {
            let payload = chat::turn_error_json(&error);

            chat::release_stream(
                &s,
                thread_id,
                &stream_id,
                Some(turns::TURN_FAILED),
                Some(&payload),
            )
            .await?;
            chat::publish(&s, thread_id, &chat::stream_error_event(&error), false).await;

            Err(error)
        }
    }
}

fn validate_call(call: &PausingCall, response: &Value) -> Result<Vec<Answer>, String> {
    match call {
        PausingCall::Ask(question) => {
            validate_answer(question, response).map(|answer| vec![answer])
        }
        PausingCall::Asks { questions, .. } => validate_answers(questions, response),
    }
}

async fn release_after_claim_failure(
    s: &chat::Session<'_>,
    thread_id: Uuid,
    stream_id: &str,
) -> Result<(), GraphQlError> {
    chat::release_stream(s, thread_id, stream_id, None, None).await?;
    stream::reset_owned_stream_state(s.redis, thread_id, stream_id).await?;
    stream::clear_heartbeat(s.redis, stream_id).await;

    Ok(())
}

async fn authorize_tool_call_resolution(
    s: &chat::Session<'_>,
    thread_id: Uuid,
    message_id: Uuid,
) -> Result<(), GraphQlError> {
    let turn_id = turns::tool_call_message_turn_id(s.pool, &s.schema, thread_id, message_id)
        .await?
        .ok_or_else(|| errors::message_not_found(errors::TOOL_CALL_TURN_NOT_FOUND_MESSAGE))?;
    let prompt_application =
        turns::turn_prompt_sender_application_id(s.pool, &s.schema, thread_id, turn_id).await?;

    if prompt_application != chat::sender_application_id(s.auth, s.member_id) {
        return Err(errors::tool_call_resolution_forbidden(
            errors::TOOL_CALL_CONTEXT_REQUIRED_MESSAGE,
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREAD_ID: &str = "e0000000-0000-4000-8000-000000000000";

    fn question(option_count: usize, allow_multi_select: bool) -> Question {
        let options: Vec<Value> = (0..option_count)
            .map(|index| json!({"label": format!("Option {index}")}))
            .collect();

        parse_question(
            &json!({
                "header": "Email type",
                "question": "Which kind of email is this?",
                "options": options,
                "allowMultiSelect": allow_multi_select,
            }),
            true,
        )
        .expect("fixture question parses")
    }

    fn pending_output(question: &Value) -> Value {
        step_loop::pending_pausing_output(step_loop::ASK_QUESTION_TOOL_NAME, question)
            .expect("ask_question has a pending output")
    }

    #[test]
    fn the_question_input_schema_keeps_two_to_four_options_and_one_recommendation() {
        assert!(parse_question(
            &json!({"header": "h", "question": "q", "options": [{"label": "a"}]}),
            true
        )
        .is_none());
        assert!(parse_question(
            &json!({"header": "h", "question": "q", "options": [
                {"label": "a"}, {"label": "b"}, {"label": "c"}, {"label": "d"}, {"label": "e"}
            ]}),
            true
        )
        .is_none());
        assert!(parse_question(
            &json!({"header": "h", "question": "q", "options": [
                {"label": "a", "isRecommended": true}, {"label": "b", "isRecommended": true}
            ]}),
            true
        )
        .is_none());
        assert_eq!(
            parse_question(
                &json!({"header": "h", "question": "q", "options": [
                    {"label": " a "}, {"label": "b"}
                ]}),
                true,
            )
            .map(|parsed| parsed.options),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        assert!(parse_question(
            &json!({"header": "h", "question": "q", "options": [{"label": " "}, {"label": "b"}]}),
            true
        )
        .is_none());
        assert!(parse_question(
            &json!({"question": "q", "options": [{"label": "a"}, {"label": "b"}]}),
            true
        )
        .is_none());
    }

    #[test]
    fn ask_questions_trims_nothing_and_allows_one_to_four_questions() {
        let PausingCall::Asks { questions, .. } = parse_pausing_tool_call(
            Some(step_loop::ASK_QUESTIONS_TOOL_NAME),
            Some(&json!({"questions": [
                {"header": "h", "question": "q1", "options": [{"label": " a "}, {"label": "b"}]}
            ]})),
        )
        .expect("one question parses") else {
            panic!("fixture is an ask_questions call");
        };

        assert_eq!(
            questions[0].options,
            vec![" a ".to_string(), "b".to_string()]
        );
        assert!(parse_pausing_tool_call(
            Some(step_loop::ASK_QUESTIONS_TOOL_NAME),
            Some(&json!({"questions": []})),
        )
        .is_none());
        assert!(parse_pausing_tool_call(
            Some(step_loop::REQUEST_FORM_TOOL_NAME),
            Some(&json!({"fields": []})),
        )
        .is_none());
        assert_eq!(
            step_loop::pending_pausing_output(
                step_loop::WAIT_FOR_DURATION_TOOL_NAME,
                &json!({"fields": []})
            ),
            None
        );
        assert_eq!(
            step_loop::pending_pausing_output(
                step_loop::REQUEST_FORM_TOOL_NAME,
                &json!({"fields": []})
            )
            .map(|output| output["message"].as_str().map(str::to_string)),
            Some(Some(step_loop::REQUEST_FORM_PENDING_MESSAGE.to_string()))
        );
        assert_eq!(
            step_loop::pending_pausing_output(
                step_loop::PROPOSE_TOOL_CALL_TOOL_NAME,
                &json!({"toolName": "update_company"})
            ),
            None
        );
    }

    #[test]
    fn a_pending_pausing_output_is_the_tool_result_the_loop_pauses_on() {
        let output = pending_output(&json!({"header": "h", "question": "q", "options": [
            {"label": "a"}, {"label": "b"}
        ]}));

        assert_eq!(output["message"], step_loop::ASK_QUESTION_PENDING_MESSAGE);
        assert_eq!(output["result"]["status"], step_loop::TOOL_STATUS_PENDING);
        assert_eq!(output["success"], true);
        assert!(step_loop::is_awaiting_pausing_tool_output(Some(&output)));

        let mut parts = vec![
            json!({"type": "text", "text": "sure"}),
            json!({
                "type": "tool-ask_question",
                "toolName": "ask_question",
                "toolCallId": "call-1",
                "input": {"header": "h", "question": "q", "options": [{"label": "a"}, {"label": "b"}]},
                "state": "input-streaming"
            }),
        ];
        let settled = step_loop::settle_paused_parts(
            &mut parts,
            Some(&step_loop::ToolCall {
                tool_call_id: "call-1".to_string(),
                tool_name: step_loop::ASK_QUESTION_TOOL_NAME.to_string(),
                input: json!({"header": "h", "question": "q", "options": [{"label": "a"}, {"label": "b"}]}),
            }),
        );

        assert_eq!(settled, 1);
        assert_eq!(parts[1]["state"], step_loop::PART_STATE_OUTPUT_AVAILABLE);
        assert!(step_loop::is_awaiting_pausing_tool_output(Some(
            &parts[1]["output"]
        )));
    }

    #[test]
    fn the_four_custom_answer_issues_carry_the_reference_wordings() {
        let single = question(3, false);

        assert_eq!(
            validate_answer(&single, &json!({"selectedOptionIndices": [1, 1]})).err(),
            Some(format!(
                "{DUPLICATE_OPTION_MESSAGE} {SINGLE_SELECTION_MESSAGE}"
            ))
        );
        assert_eq!(
            validate_answer(&single, &json!({"selectedOptionIndices": [7]})).err(),
            Some(UNKNOWN_OPTION_MESSAGE.to_string())
        );
        assert_eq!(
            validate_answer(&single, &json!({"selectedOptionIndices": []})).err(),
            Some(EMPTY_ANSWER_MESSAGE.to_string())
        );
        assert_eq!(
            validate_answer(&single, &json!({"selectedOptionIndices": "0"})).err(),
            Some(ANSWER_SHAPE_MESSAGE.to_string())
        );
        assert_eq!(
            validate_answer(
                &single,
                &json!({"freeText": "  ", "selectedOptionIndices": []})
            )
            .err(),
            Some(EMPTY_ANSWER_MESSAGE.to_string())
        );
        assert_eq!(
            validate_answer(
                &question(3, true),
                &json!({"selectedOptionIndices": [0, 2], "freeText": "other"})
            )
            .err(),
            None
        );
    }

    #[test]
    fn the_multi_answer_issues_are_collected_in_the_reference_order() {
        let PausingCall::Asks { questions, .. } = parse_pausing_tool_call(
            Some(step_loop::ASK_QUESTIONS_TOOL_NAME),
            Some(&json!({"questions": [
                {"header": "a", "question": "one?", "options": [{"label": "x"}, {"label": "y"}]},
                {"header": "b", "question": "two?", "options": [{"label": "p"}, {"label": "q"}]}
            ]})),
        )
        .expect("two questions parse") else {
            panic!("fixture is an ask_questions call");
        };

        assert_eq!(
            validate_answers(
                &questions,
                &json!({"answers": [
                    {"questionIndex": 0, "selectedOptionIndices": [0]},
                    {"questionIndex": 0, "selectedOptionIndices": [0, 1]}
                ]}),
            )
            .err(),
            Some(format!(
                "{DUPLICATE_QUESTION_MESSAGE} {SINGLE_SELECTION_MESSAGE}"
            ))
        );
        assert_eq!(
            validate_answers(
                &questions,
                &json!({"answers": [{"questionIndex": 5, "selectedOptionIndices": []}]})
            )
            .err(),
            Some(format!(
                "{UNKNOWN_QUESTION_MESSAGE} {NO_MULTI_ANSWER_MESSAGE}"
            ))
        );
        assert_eq!(
            validate_answers(
                &questions,
                &json!({"answers": [{"questionIndex": 1, "selectedOptionIndices": [3]}]})
            )
            .err(),
            Some(UNKNOWN_OPTION_MESSAGE.to_string())
        );
        assert_eq!(
            validate_answers(&questions, &json!({"answers": []})).err(),
            Some(NO_MULTI_ANSWER_MESSAGE.to_string())
        );
        assert!(validate_answers(
            &questions,
            &json!({"answers": [{"questionIndex": 1, "selectedOptionIndices": [0]}]})
        )
        .is_ok());
    }

    #[test]
    fn the_answer_text_prefers_free_text_then_the_chosen_labels() {
        let single = question(3, false);
        let answered = validate_answer(&single, &json!({"selectedOptionIndices": [0, 2]}));

        assert!(answered.is_err());

        let chosen =
            validate_answer(&single, &json!({"selectedOptionIndices": [2]})).unwrap_or(Answer {
                question_index: None,
                selected: Vec::new(),
                free_text: None,
            });

        assert_eq!(
            build_answer_text(
                &PausingCall::Ask(single.clone()),
                std::slice::from_ref(&chosen)
            ),
            format!("{}\nOption 2", single.text)
        );

        let free = Answer {
            question_index: None,
            selected: vec![1],
            free_text: Some("  by email  ".to_string()),
        };

        assert_eq!(
            build_answer_text(&PausingCall::Ask(single), std::slice::from_ref(&free)),
            "Which kind of email is this?\nby email"
        );
    }

    #[test]
    fn a_multi_answer_text_joins_only_the_answered_questions() {
        let PausingCall::Asks { questions, raw } = parse_pausing_tool_call(
            Some(step_loop::ASK_QUESTIONS_TOOL_NAME),
            Some(&json!({"questions": [
                {"header": "a", "question": "one?", "options": [{"label": "x"}, {"label": "y"}]},
                {"header": "b", "question": "two?", "options": [{"label": "p"}, {"label": "q"}]}
            ]})),
        )
        .expect("two questions parse") else {
            panic!("fixture is an ask_questions call");
        };
        let answers = validate_answers(
            &questions,
            &json!({"answers": [
                {"questionIndex": 0, "selectedOptionIndices": [1]},
                {"questionIndex": 1, "selectedOptionIndices": []}
            ]}),
        )
        .expect("one answered question");

        assert_eq!(
            build_answer_text(&PausingCall::Asks { raw, questions }, &answers),
            "one?\ny"
        );
    }

    #[test]
    fn the_answered_output_keeps_the_reference_result_shape() {
        let single = question(2, false);
        let answer = Answer {
            question_index: None,
            selected: vec![1],
            free_text: None,
        };
        let output =
            build_answered_output(&PausingCall::Ask(single), std::slice::from_ref(&answer));

        assert_eq!(output["message"], ASK_QUESTION_ANSWERED_MESSAGE);
        assert_eq!(output["result"]["status"], TOOL_STATUS_ANSWERED);
        assert_eq!(
            output["result"]["answer"]["selectedOptionIndices"],
            json!([1])
        );
        assert!(output["result"]["answer"].get("freeText").is_none());
        assert_eq!(output["result"]["question"]["header"], "Email type");
        assert!(!step_loop::is_awaiting_pausing_tool_output(Some(&output)));

        let PausingCall::Asks { questions, raw } = parse_pausing_tool_call(
            Some(step_loop::ASK_QUESTIONS_TOOL_NAME),
            Some(&json!({"questions": [
                {"header": "a", "question": "one?", "options": [{"label": "x"}, {"label": "y"}]}
            ]})),
        )
        .expect("one question parses") else {
            panic!("fixture is an ask_questions call");
        };
        let answer = Answer {
            question_index: Some(0),
            selected: Vec::new(),
            free_text: Some("typed".to_string()),
        };
        let multi = build_answered_output(
            &PausingCall::Asks { raw, questions },
            std::slice::from_ref(&answer),
        );

        assert_eq!(multi["message"], ASK_QUESTIONS_ANSWERED_MESSAGE);
        assert_eq!(multi["result"]["answers"][0]["questionIndex"], 0);
        assert_eq!(multi["result"]["answers"][0]["freeText"], "typed");
    }

    #[test]
    fn only_the_last_answer_of_a_message_keeps_the_stream_for_the_reply() {
        let part = |id: Uuid| turns::ToolPartRow {
            id,
            message_id: Uuid::new_v4(),
            tool_name: Some(step_loop::ASK_QUESTION_TOOL_NAME.to_string()),
            tool_input: None,
            tool_output: None,
        };

        assert!(is_last_answer(&[part(Uuid::new_v4())]));
        assert!(!is_last_answer(&[
            part(Uuid::new_v4()),
            part(Uuid::new_v4())
        ]));
        assert_eq!(answer_turn_placement(false, true), turns::TURN_RUNNING);
        assert_eq!(answer_turn_placement(false, false), turns::TURN_COMPLETED);
        assert_eq!(answer_turn_placement(true, true), turns::TURN_COMPLETED);
    }

    #[test]
    fn the_answer_answers_only_the_stream_id_field() {
        assert_eq!(
            keys_of(answer_result(Some("stream-1"))),
            vec!["streamId".to_string()]
        );
        assert_eq!(answer_result(Some("stream-1"))["streamId"], "stream-1");
        assert!(answer_result(None)["streamId"].is_null());
        assert_eq!(ANSWER_RESULT_KEYS, keys_of(answer_result(None)).as_slice());
    }

    #[test]
    fn the_not_pending_exception_has_no_user_friendly_message() {
        let error = not_pending();

        let value = serde_json::to_value(&error).expect("serializable");

        assert_eq!(
            crate::ai::errors::ai_code(&error),
            Some(errors::TOOL_CALL_NOT_PENDING)
        );
        assert_eq!(value["extensions"]["code"], "BAD_USER_INPUT");
        assert_eq!(
            value["extensions"]["subCode"],
            Value::from(errors::TOOL_CALL_NOT_PENDING)
        );
        assert_eq!(
            errors::extension_keys(&error),
            vec!["code".to_string(), "subCode".to_string()]
        );
        assert!(value["extensions"].get("userFriendlyMessage").is_none());
    }

    #[test]
    fn the_answer_claim_requires_the_still_pending_call() {
        let sql = stream::claim_where_pending_question_sql("workspace_test");

        assert!(sql.contains("SET \"activeStreamId\" = $2"));
        assert!(sql.contains("WHERE id = $1 AND \"activeStreamId\" IS NULL"));
        assert!(sql.contains("AND \"pendingQuestionMessageId\" = $3"));
        assert!(sql.ends_with("RETURNING id"));
    }

    #[test]
    fn the_awaiting_part_filter_reads_the_pending_output_of_a_pausing_call() {
        let filter = turns::awaiting_part_filter(&step_loop::pausing_tool_names());

        assert!(filter.contains("'ask_question'"));
        assert!(filter.contains("'ask_questions'"));
        assert!(filter.contains("'propose_tool_call'"));
        assert!(filter.contains("'request_form'"));
        assert!(filter.contains("p.\"toolOutput\"->'result'->>'status' = 'pending'"));
    }

    fn envelope(error: &GraphQlError) -> (String, String, Vec<String>) {
        let value = serde_json::to_value(error).expect("a serializable error");

        (
            error.message.clone(),
            value["extensions"]["code"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            errors::extension_keys(error),
        )
    }

    fn rejected(input: &Value) -> (String, String, Vec<String>) {
        let error = parse_answer_input(input).expect_err("the input is refused");

        envelope(&error)
    }

    fn friendly(code: &str) -> (String, Vec<String>) {
        let error = errors::input_rejected(code);

        (code.to_string(), errors::extension_keys(&error))
    }

    #[test]
    fn the_answer_input_scalar_ladder_matches_the_measured_reference() {
        let validation = ["code".to_string()].to_vec();

        assert_eq!(
            rejected(&json!({ "toolCallId": "tc-1", "response": {} })),
            (
                "Field \"AnswerToolCallInput.threadId\" of required type \"UUID!\" was not provided."
                    .to_string(),
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                validation.clone()
            )
        );
        assert_eq!(
            rejected(&json!({ "threadId": null, "toolCallId": "tc-1", "response": {} })),
            (
                "Expected value of type \"UUID!\", found null.".to_string(),
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                validation.clone()
            )
        );
        assert_eq!(
            rejected(&json!({ "threadId": 5, "toolCallId": "tc-1", "response": {} })),
            (
                errors::ANSWER_UUID_SCALAR_MESSAGE.to_string(),
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                validation.clone()
            )
        );
        assert_eq!(
            rejected(&json!({ "threadId": THREAD_ID, "toolCallId": 5, "response": {} })),
            (
                "String cannot represent a non string value: 5".to_string(),
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                validation.clone()
            )
        );
        assert_eq!(
            rejected(&json!({ "threadId": THREAD_ID, "toolCallId": null, "response": {} })),
            (
                "Expected value of type \"String!\", found null.".to_string(),
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                validation.clone()
            )
        );
        assert_eq!(
            rejected(&json!({ "threadId": THREAD_ID, "toolCallId": "tc-1", "response": null })),
            (
                "Expected value of type \"JSON!\", found null.".to_string(),
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                validation.clone()
            )
        );
        assert_eq!(
            rejected(&json!({
                "threadId": THREAD_ID, "toolCallId": "tc-1", "response": {}, "modelId": {}
            })),
            (
                "String cannot represent a non string value: {}".to_string(),
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                validation
            )
        );
    }

    #[test]
    fn the_answer_input_pipe_violations_join_in_declaration_order() {
        let refused = rejected(&json!({
            "threadId": "not-a-uuid", "toolCallId": "", "response": "plain"
        }));

        assert_eq!(
            refused.0,
            format!(
                "{}, {}, {}",
                errors::ANSWER_THREAD_ID_UUID_MESSAGE,
                errors::ANSWER_TOOL_CALL_ID_EMPTY_MESSAGE,
                errors::ANSWER_RESPONSE_OBJECT_MESSAGE
            )
        );
        assert_eq!(refused.1, "BAD_USER_INPUT");
        assert_eq!(
            refused.2,
            vec!["code".to_string(), "userFriendlyMessage".to_string()]
        );
        assert_eq!(
            rejected(&json!({ "threadId": "", "toolCallId": "tc-1", "response": {} })).0,
            errors::ANSWER_THREAD_ID_UUID_MESSAGE
        );
        assert_eq!(
            rejected(&json!({ "threadId": THREAD_ID, "toolCallId": "tc-1", "response": [1] })).0,
            errors::ANSWER_RESPONSE_OBJECT_MESSAGE
        );
        assert_eq!(
            parse_answer_input(
                &json!({ "threadId": THREAD_ID.to_uppercase(), "toolCallId": "tc-1", "response": {} })
            )
            .expect("an uppercase uuid is a uuid")
            .thread_id
            .to_string(),
            THREAD_ID
        );
        assert_eq!(
            parse_answer_input(&json!({
                "threadId": THREAD_ID, "toolCallId": "tc-1", "response": {"freeText": "x"},
                "modelId": "openai/gpt-4o-mini"
            }))
            .expect("a complete input"),
            AnswerInput {
                thread_id: Uuid::parse_str(THREAD_ID).expect("a lane uuid"),
                tool_call_id: "tc-1".to_string(),
                response: json!({ "freeText": "x" }),
                model_id: Some("openai/gpt-4o-mini".to_string()),
            }
        );
    }

    #[test]
    fn a_refused_answer_input_carries_the_bare_reference_envelope() {
        let (message, keys) = friendly("threadId must be a UUID");

        assert_eq!(message, "threadId must be a UUID");
        assert_eq!(
            keys,
            vec!["code".to_string(), "userFriendlyMessage".to_string()]
        );

        let error = errors::input_rejected("threadId must be a UUID");
        let value = serde_json::to_value(&error).expect("a serializable error");

        assert_eq!(
            value["extensions"]["userFriendlyMessage"],
            Value::from("An error occurred.")
        );
        assert!(value["extensions"].get("subCode").is_none());
        assert_eq!(error.code, crate::metadata::api::errors::BAD_USER_INPUT);
    }

    fn keys_of(value: Value) -> Vec<String> {
        let Some(object) = value.as_object() else {
            return Vec::new();
        };

        let mut keys: Vec<String> = object.keys().cloned().collect();
        keys.sort();
        keys
    }
}

#[cfg(test)]
mod live_tests {
    use sqlx::Row;

    use super::*;
    use crate::auth::middleware::AuthContext;
    use crate::metadata::api::graphql::{
        parse_request, select_operation, GraphqlRequestBody, OperationKind,
    };
    use crate::metadata::api::service::load_flat_maps;
    use crate::query::entry::graphql::core_operation;
    use crate::query::entry::graphql::core_root_field;
    use crate::query::entry::schema::WorkspaceSchema;
    use crate::query::runner::test_support::SeededWorkspace;
    use crate::query::runner::test_support::{drop_workspace, seeded_workspace, DB_TEST_LOCK};

    fn pin_mock_provider() {
        std::env::set_var(llm::ENV_MODEL_IDS, "openai/gpt-4o-mini");
        std::env::set_var(llm::ENV_DEFAULT_MODEL_ID, "openai/gpt-4o-mini");
        std::env::remove_var(llm::ENV_BASE_URL);
        std::env::remove_var(llm::ENV_API_KEY);
    }

    struct Ready {
        auth: AuthContext,
        member_id: Uuid,
    }

    async fn ready_caller(seeded: &SeededWorkspace) -> Ready {
        let (role_id, application_id) = access::db_tests::fixture_role(seeded).await;
        let object_id = access::db_tests::thread_object_id(seeded).await;
        let caller = access::db_tests::seed_caller(seeded, role_id, application_id).await;
        access::db_tests::grant_ai_flag(seeded, role_id, application_id).await;
        access::db_tests::grant_object_operations(
            seeded,
            role_id,
            application_id,
            object_id,
            true,
            true,
        )
        .await;
        access::db_tests::refresh_permissions(seeded);

        Ready {
            auth: access::db_tests::auth(seeded, &caller),
            member_id: caller.workspace_member_id,
        }
    }

    async fn run(
        seeded: &SeededWorkspace,
        auth: &AuthContext,
        query: &str,
    ) -> Result<Value, GraphQlError> {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parses the answer mutation");
        let selected = select_operation(&request).expect("selects the answer operation");
        let ctx = OperationContext {
            state: &seeded.state,
            workspace_id: seeded.workspace_id,
            auth: Some(auth),
            selection: &selected.field,
            variables: &request.variables,
            is_query: selected.kind == OperationKind::Query,
        };

        crate::ai::dispatch(&ctx).await
    }

    async fn run_core(
        seeded: &SeededWorkspace,
        auth: &AuthContext,
        query: &str,
        variables: Value,
    ) -> Result<Value, GraphQlError> {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        })
        .expect("parses the core-plane document");
        let selected = select_operation(&request).expect("selects the core-plane operation");
        let maps = load_flat_maps(&seeded.state, seeded.workspace_id)
            .await
            .expect("workspace maps");
        let schema = WorkspaceSchema::build(&maps);

        core_operation(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            auth,
            &selected,
            &request.variables,
        )
        .await
    }

    async fn message_count(seeded: &SeededWorkspace, thread_id: Uuid) -> i64 {
        sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{}\".\"{}\" WHERE \"threadId\" = $1",
            seeded.schema_name,
            turns::MESSAGE_TABLE
        )))
        .bind(thread_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting the thread messages")
    }

    fn question_input(header: &str) -> Value {
        json!({
            "header": header,
            "question": format!("{header} question"),
            "options": [{"label": "Cold"}, {"label": "Hot", "isRecommended": true}],
        })
    }

    fn paused_part(call_id: &str, header: &str) -> Value {
        let input = question_input(header);
        let output = step_loop::pending_pausing_output(step_loop::ASK_QUESTION_TOOL_NAME, &input)
            .expect("ask_question has a pending output shape");

        json!({
            "type": format!("tool-{}", step_loop::ASK_QUESTION_TOOL_NAME),
            "toolName": step_loop::ASK_QUESTION_TOOL_NAME,
            "toolCallId": call_id,
            "input": input,
            "output": output,
            "state": step_loop::PART_STATE_OUTPUT_AVAILABLE,
        })
    }

    async fn pause_thread(
        seeded: &SeededWorkspace,
        member_id: Uuid,
        thread_id: Uuid,
        message_id: Uuid,
        turn_id: Uuid,
        calls: &[(&str, &str)],
    ) {
        let pool = &seeded.state.core_pool;
        let schema = seeded.schema_name.as_str();
        let parts: Vec<Value> = calls
            .iter()
            .map(|(call_id, header)| paused_part(call_id, header))
            .collect();

        turns::insert_turn(
            pool,
            schema,
            turn_id,
            Some(thread_id),
            turns::TURN_WAITING_FOR_INPUT,
            Some("openai/gpt-4o-mini"),
            turns::TurnActor::member(member_id),
        )
        .await
        .expect("opening a waiting turn");
        turns::insert_message(
            pool,
            schema,
            &turns::NewMessage {
                message_id: Uuid::new_v4(),
                thread_id,
                turn_id: Some(turn_id),
                role: turns::ROLE_USER,
                status: Some(turns::MESSAGE_SENT),
                sender_workspace_member_id: Some(member_id),
                sender_application_id: None,
            },
        )
        .await
        .expect("the waiting turn was opened by a member prompt");
        turns::insert_message(
            pool,
            schema,
            &turns::NewMessage {
                message_id,
                thread_id,
                turn_id: Some(turn_id),
                role: turns::ROLE_ASSISTANT,
                status: None,
                sender_workspace_member_id: None,
                sender_application_id: None,
            },
        )
        .await
        .expect("an assistant message holds the paused calls");
        turns::insert_parts(pool, schema, message_id, &parts)
            .await
            .expect("two paused ask_question parts");
        turns::set_pending_question(pool, schema, thread_id, message_id)
            .await
            .expect("the thread waits on that message");
    }

    async fn head(seeded: &SeededWorkspace, thread_id: Uuid) -> (Option<Uuid>, Option<String>) {
        let row = turns::read_thread_head(&seeded.state.core_pool, &seeded.schema_name, thread_id)
            .await
            .expect("reading the thread head")
            .expect("the thread row");

        (row.pending_question_message_id, row.active_stream_id)
    }

    async fn claim_thread(seeded: &SeededWorkspace, thread_id: Uuid, stream_id: &str) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE \"{}\".\"{}\" SET \"activeStreamId\" = $2 WHERE id = $1",
            seeded.schema_name,
            turns::THREAD_TABLE
        )))
        .bind(thread_id)
        .bind(stream_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("claiming the thread for a foreign stream");
    }

    async fn part_rows(
        seeded: &SeededWorkspace,
        message_id: Uuid,
    ) -> Vec<(String, Option<String>)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT type, \"textContent\" AS text FROM \"{}\".\"{}\" \
             WHERE \"messageId\" = $1 ORDER BY \"orderIndex\" ASC",
            seeded.schema_name,
            turns::PART_TABLE
        )))
        .bind(message_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reading the part rows");

        rows.iter()
            .map(|row| {
                (
                    row.try_get::<String, _>("type").expect("a part type"),
                    row.try_get::<Option<String>, _>("text")
                        .expect("a readable text column"),
                )
            })
            .collect()
    }

    async fn answered_output(seeded: &SeededWorkspace, call_id: &str) -> Value {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT \"toolOutput\" AS out, state FROM \"{}\".\"{}\" WHERE \"toolCallId\" = $1",
            seeded.schema_name,
            turns::PART_TABLE
        )))
        .bind(call_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("the answered part row");

        assert_eq!(
            row.try_get::<Option<String>, _>("state")
                .expect("a readable state"),
            Some(step_loop::PART_STATE_OUTPUT_AVAILABLE.to_string()),
            "recording an answer leaves the part in output-available"
        );

        row.try_get::<Option<Value>, _>("out")
            .expect("a readable output")
            .expect("the answered tool output")
    }

    async fn turn_statuses(
        seeded: &SeededWorkspace,
        thread_id: Uuid,
    ) -> Vec<(String, Option<Uuid>)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT t.status, m.id AS message_id FROM \"{}\".\"{}\" t \
             LEFT JOIN \"{}\".\"{}\" m ON m.\"turnId\" = t.id \
             WHERE t.\"threadId\" = $1 ORDER BY t.\"startedAt\" ASC, t.id ASC",
            seeded.schema_name,
            turns::TURN_TABLE,
            seeded.schema_name,
            turns::MESSAGE_TABLE
        )))
        .bind(thread_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reading the turn rows");

        rows.iter()
            .map(|row| {
                (
                    row.try_get::<String, _>("status").expect("a turn status"),
                    row.try_get::<Option<Uuid>, _>("message_id")
                        .expect("a readable message id"),
                )
            })
            .collect()
    }

    const ANSWER_ONE: &str = "selectedOptionIndices: [1]";
    const ANSWER_ZERO: &str = "selectedOptionIndices: [0]";

    fn answer_mutation(thread_id: Uuid, call_id: &str, answer_literal: &str) -> String {
        format!(
            "mutation {{ answerToolCall(input: {{threadId: \"{thread_id}\", toolCallId: \
             \"{call_id}\", response: {{{answer_literal}}}}}) {{ streamId }} }}"
        )
    }

    fn envelope(error: &GraphQlError) -> (String, Vec<String>) {
        let value = serde_json::to_value(error).expect("a serializable error");

        (
            value["extensions"]["code"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            errors::extension_keys(error),
        )
    }

    fn friendly(error: &GraphQlError) -> String {
        let value = serde_json::to_value(error).expect("a serializable error");

        value["extensions"]["userFriendlyMessage"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    fn sorted_keys(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value
            .as_object()
            .map(|object| object.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();
        keys
    }

    #[tokio::test]
    async fn two_paused_ask_question_parts_answer_through_the_root_in_order() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded answer workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = Uuid::new_v4();
        let message_id = Uuid::new_v4();
        let turn_id = Uuid::new_v4();
        access::db_tests::insert_thread(&seeded, thread_id, Some(caller.member_id), false).await;
        pause_thread(
            &seeded,
            caller.member_id,
            thread_id,
            message_id,
            turn_id,
            &[("call-1", "Tone"), ("call-2", "Channel")],
        )
        .await;

        let first = run(
            &seeded,
            &caller.auth,
            answer_mutation(thread_id, "call-1", ANSWER_ONE).as_str(),
        )
        .await
        .expect("the first answer of a pair is accepted");

        assert_eq!(
            sorted_keys(&first),
            vec!["streamId".to_string()],
            "the answerToolCall result carries only streamId"
        );
        assert_eq!(
            first["streamId"],
            Value::Null,
            "a paused call that still has an unanswered sibling starts no stream"
        );

        let answered = answered_output(&seeded, "call-1").await;

        assert_eq!(
            sorted_keys(&answered),
            vec!["message", "result", "success"],
            "the answered output keeps the reference three-key shape"
        );
        assert_eq!(answered["success"], Value::Bool(true));
        assert_eq!(
            answered["message"],
            Value::from(ASK_QUESTION_ANSWERED_MESSAGE)
        );
        assert_eq!(
            answered["result"]["status"],
            Value::from(TOOL_STATUS_ANSWERED),
            "the answered part reports the reference result status"
        );
        assert_eq!(
            answered["result"]["answer"],
            json!({ "selectedOptionIndices": [1] }),
            "the answer round-trips in the selectedOptionIndices shape the reference sends back"
        );
        assert_eq!(
            answered["result"]["question"],
            question_input("Tone"),
            "the answered output echoes the question the agent asked"
        );
        assert_eq!(
            head(&seeded, thread_id).await,
            (Some(message_id), None),
            "one call left pending keeps the thread waiting on the same message"
        );

        let waiting_before = turn_statuses(&seeded, thread_id)
            .await
            .into_iter()
            .find(|(_, owner)| *owner == Some(message_id))
            .expect("the turn owning the paused message");

        assert_eq!(
            waiting_before.0,
            turns::TURN_WAITING_FOR_INPUT,
            "the turn only leaves waiting_for_input once the last call is answered"
        );

        let second = run(
            &seeded,
            &caller.auth,
            answer_mutation(thread_id, "call-2", ANSWER_ZERO).as_str(),
        )
        .await
        .expect("the last answer starts the continuation");

        let stream_id = second["streamId"].as_str().unwrap_or_default().to_string();
        assert!(
            !stream_id.is_empty(),
            "answering the last paused call returns the continuation stream id"
        );
        assert_eq!(
            head(&seeded, thread_id).await,
            (None, None),
            "a drained continuation releases the pending question and the thread claim"
        );

        let waiting_after = turn_statuses(&seeded, thread_id)
            .await
            .into_iter()
            .find(|(_, owner)| *owner == Some(message_id))
            .expect("the turn owning the paused message");

        assert_eq!(
            waiting_after.0,
            turns::TURN_COMPLETED,
            "the last answer settles the turn the paused calls waited on"
        );

        let assistant_id = llm::assistant_message_id(stream_id.as_str());
        assert_eq!(
            part_rows(&seeded, assistant_id).await,
            vec![("text".to_string(), Some("mock reply".to_string()))],
            "the continuation runs through the provider seam and persists its text part"
        );

        let replay = run(
            &seeded,
            &caller.auth,
            answer_mutation(thread_id, "call-1", ANSWER_ZERO).as_str(),
        )
        .await
        .expect_err("an answered call is no longer pending");

        assert_eq!(
            replay.message, "This tool call is no longer waiting for an answer",
            "build-tool-call-not-pending-exception.util.ts:8 is the wording a replayed answer hits"
        );
        assert_eq!(
            errors::ai_code(&replay),
            Some(errors::TOOL_CALL_NOT_PENDING),
            "the refusal names TOOL_CALL_NOT_PENDING as its subCode"
        );
        assert_eq!(
            envelope(&replay),
            (
                "BAD_USER_INPUT".to_string(),
                vec!["code".to_string(), "subCode".to_string()]
            ),
            "not_pending carries the measured two-key envelope, no userFriendlyMessage"
        );

        let unknown = run(
            &seeded,
            &caller.auth,
            answer_mutation(thread_id, "call-9", ANSWER_ZERO).as_str(),
        )
        .await
        .expect_err("an unknown call id is not answerable");

        assert_eq!(unknown.message, errors::TOOL_CALL_NOT_FOUND_MESSAGE);
        assert_eq!(
            errors::ai_code(&unknown),
            Some(errors::TOOL_CALL_NOT_FOUND),
            "the reference answers a missing call with the not-found contract"
        );
        assert_eq!(
            envelope(&unknown),
            (
                "NOT_FOUND".to_string(),
                vec![
                    "code".to_string(),
                    "subCode".to_string(),
                    "userFriendlyMessage".to_string()
                ]
            )
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn the_core_plane_answers_a_paused_pair_through_the_registered_arm() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded answer workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = Uuid::new_v4();
        let message_id = Uuid::new_v4();
        let turn_id = Uuid::new_v4();
        access::db_tests::insert_thread(&seeded, thread_id, Some(caller.member_id), false).await;
        pause_thread(
            &seeded,
            caller.member_id,
            thread_id,
            message_id,
            turn_id,
            &[("call-1", "Tone"), ("call-2", "Channel")],
        )
        .await;
        let messages_before = message_count(&seeded, thread_id).await;

        assert!(
            core_root_field("answerToolCall"),
            "the core /graphql route serves the root the reference declares with @CoreResolver"
        );

        let first = run_core(
            &seeded,
            &caller.auth,
            answer_mutation(thread_id, "call-1", ANSWER_ONE).as_str(),
            json!({}),
        )
        .await
        .expect("the core plane dispatches the answer root");

        assert_eq!(
            sorted_keys(&first),
            vec!["streamId".to_string()],
            "the core plane returns the resolver's own result shape"
        );
        assert_eq!(
            first["streamId"],
            Value::Null,
            "a call with an unanswered sibling still starts no continuation"
        );

        let answered = answered_output(&seeded, "call-1").await;
        assert_eq!(
            answered["result"]["answer"],
            json!({ "selectedOptionIndices": [1] }),
            "the core-plane answer is written to the part row in the harness database"
        );
        assert_eq!(
            message_count(&seeded, thread_id).await,
            messages_before + 1,
            "answering through the core plane writes the member answer message"
        );
        assert_eq!(
            head(&seeded, thread_id).await,
            (Some(message_id), None),
            "one call left pending keeps the thread waiting on the same message"
        );

        let second = run_core(
            &seeded,
            &caller.auth,
            "mutation Answer($input: AnswerToolCallInput!) { answerToolCall(input: $input) \
             { streamId } }",
            json!({
                "input": {
                    "threadId": thread_id.to_string(),
                    "toolCallId": "call-2",
                    "response": { "selectedOptionIndices": [0] },
                }
            }),
        )
        .await
        .expect("a variable-supplied input resolves on the core plane");
        let stream_id = second["streamId"].as_str().unwrap_or_default().to_string();

        assert!(
            !stream_id.is_empty(),
            "the variable form answers the last paused call and starts the continuation"
        );
        assert_eq!(
            head(&seeded, thread_id).await,
            (None, None),
            "the drained continuation releases the pending question and the thread claim"
        );
        let assistant_id = llm::assistant_message_id(stream_id.as_str());
        assert_eq!(
            part_rows(&seeded, assistant_id).await,
            vec![("text".to_string(), Some("mock reply".to_string()))],
            "the continuation reached the provider seam through the core registration"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn the_core_plane_keeps_the_answer_root_on_the_mutation_type_only() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded answer workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = Uuid::new_v4();
        access::db_tests::insert_thread(&seeded, thread_id, Some(caller.member_id), false).await;

        let missing = run_core(
            &seeded,
            &caller.auth,
            answer_mutation(Uuid::new_v4(), "call-1", ANSWER_ONE).as_str(),
            json!({}),
        )
        .await
        .expect_err("an unknown thread has no tool call to answer");

        assert_eq!(missing.message, errors::TOOL_CALL_NOT_FOUND_MESSAGE);
        assert_eq!(
            envelope(&missing),
            (
                "NOT_FOUND".to_string(),
                vec![
                    "code".to_string(),
                    "subCode".to_string(),
                    "userFriendlyMessage".to_string()
                ]
            ),
            "the core-plane envelope matches the measured reference answer"
        );
        assert_eq!(
            friendly(&missing),
            "This request for input could not be found.",
            "the reference userFriendlyMessage survives the core-plane hop"
        );

        let as_query = run_core(
            &seeded,
            &caller.auth,
            answer_mutation(thread_id, "call-1", ANSWER_ONE)
                .replace("mutation", "query")
                .as_str(),
            json!({}),
        )
        .await
        .expect_err("the reference declares the root as a mutation");

        assert_eq!(
            as_query.message, "Cannot query field \"answerToolCall\" on type \"Query\".",
            "the refusal names the operation type the request actually used"
        );
        assert_eq!(
            envelope(&as_query),
            (
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                vec!["code".to_string()]
            ),
            "the field refusal carries only the code extension"
        );

        for sibling in ["createChatThread", "stopAgentChatStream"] {
            assert!(
                !core_root_field(sibling),
                "{sibling} stays a metadata-plane root, absent from the reference core plane"
            );
            let refused = run_core(
                &seeded,
                &caller.auth,
                format!("mutation {{ {sibling} {{ id }} }}").as_str(),
                json!({}),
            )
            .await
            .expect_err("the metadata-plane siblings do not resolve on core");

            assert_eq!(
                refused.message,
                format!("Cannot query field \"{sibling}\" on type \"Mutation\"."),
                "measured on the reference core /graphql with an empty selection"
            );
        }

        let query_typename = run_core(&seeded, &caller.auth, "query { __typename }", json!({}))
            .await
            .expect("the core plane answers __typename for a query");
        let mutation_typename =
            run_core(&seeded, &caller.auth, "mutation { __typename }", json!({}))
                .await
                .expect("the core plane answers __typename for a mutation");

        assert_eq!(query_typename, json!("Query"));
        assert_eq!(mutation_typename, json!("Mutation"));

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn an_answer_on_a_thread_claimed_by_a_live_stream_is_refused_as_busy() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url).await.expect("seeded busy workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = Uuid::new_v4();
        let message_id = Uuid::new_v4();
        let turn_id = Uuid::new_v4();
        let foreign_stream = "lane-live-stream";
        access::db_tests::insert_thread(&seeded, thread_id, Some(caller.member_id), false).await;
        pause_thread(
            &seeded,
            caller.member_id,
            thread_id,
            message_id,
            turn_id,
            &[("call-1", "Tone")],
        )
        .await;
        claim_thread(&seeded, thread_id, foreign_stream).await;
        stream::mark_claimed(&seeded.state.redis, foreign_stream)
            .await
            .expect("the foreign stream stays alive in redis");

        let refused = run(
            &seeded,
            &caller.auth,
            answer_mutation(thread_id, "call-1", ANSWER_ONE).as_str(),
        )
        .await
        .expect_err("a live stream holds the thread claim");

        assert_eq!(
            refused.message, "The conversation is busy with another answer or response",
            "tool-call-answer.service.ts:164 raises the claim-conflict message"
        );
        assert_eq!(
            envelope(&refused),
            (
                "BAD_USER_INPUT".to_string(),
                vec![
                    "code".to_string(),
                    "subCode".to_string(),
                    "userFriendlyMessage".to_string()
                ]
            ),
            "the busy refusal is a tool_call_not_pending build with the friendly text"
        );
        assert_eq!(
            errors::ai_code(&refused),
            Some(errors::TOOL_CALL_NOT_PENDING),
            "the claim conflict keeps the not-pending subCode, tool-call-answer.service.ts:165"
        );
        assert_eq!(
            friendly(&refused),
            "This conversation is busy. Try again.",
            "tool-call-answer.service.ts:166 pins the friendly wording"
        );
        assert_eq!(
            head(&seeded, thread_id).await,
            (Some(message_id), Some(foreign_stream.to_string())),
            "a refused claim leaves both the pending question and the foreign stream untouched"
        );
        assert_eq!(
            turn_statuses(&seeded, thread_id)
                .await
                .into_iter()
                .find(|(_, owner)| *owner == Some(message_id))
                .expect("the turn owning the paused message")
                .0,
            turns::TURN_WAITING_FOR_INPUT,
            "the refusal never settles the waiting turn"
        );

        stream::clear_heartbeat(&seeded.state.redis, foreign_stream).await;
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn the_answer_root_reads_only_the_input_object() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded shape workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = Uuid::new_v4();
        access::db_tests::insert_thread(&seeded, thread_id, Some(caller.member_id), false).await;

        let flat = run(
            &seeded,
            &caller.auth,
            format!(
                "mutation {{ answerToolCall(threadId: \"{thread_id}\", toolCallId: \"call-1\", \
                 response: {{}}) {{ streamId }} }}"
            )
            .as_str(),
        )
        .await
        .expect_err("the reference takes one input object, not flat arguments");

        assert_eq!(
            flat.message, "Unknown argument \"threadId\" on field \"Mutation.answerToolCall\".",
            "graphql-js reports the first unknown argument before the missing required one"
        );
        assert_eq!(
            envelope(&flat),
            (
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                vec!["code".to_string()]
            )
        );

        let absent = run(
            &seeded,
            &caller.auth,
            "mutation { answerToolCall { streamId } }",
        )
        .await
        .expect_err("input is required");

        assert_eq!(
            absent.message,
            format!(
                "Field \"answerToolCall\" argument \"input\" of type \"{}\" is required, but it was not provided.",
                errors::ANSWER_INPUT_TYPE_LABEL
            )
        );
        assert_eq!(
            errors::extension_keys(&absent),
            vec!["code".to_string()],
            "a missing required argument carries no subCode"
        );

        let scalar = run(
            &seeded,
            &caller.auth,
            "mutation { answerToolCall(input: \"x\") { streamId } }",
        )
        .await
        .expect_err("a string is not an AnswerToolCallInput");

        assert_eq!(
            scalar.message,
            "Expected value of type \"AnswerToolCallInput!\", found \"x\"."
        );

        drop_workspace(&seeded).await;
    }
}
