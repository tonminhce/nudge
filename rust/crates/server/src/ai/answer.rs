use serde_json::{json, Value};
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::OperationContext;

use super::{access, chat, credits, errors, llm, step_loop, stream, turns};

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

        if optional_text(entry, "description").is_none() {
            return None;
        }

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

fn argument_uuid(ctx: &OperationContext<'_>, name: &str) -> Result<Uuid, GraphQlError> {
    let raw = argument(ctx, name)
        .and_then(Value::as_str)
        .ok_or_else(|| GraphQlError::validation(format!("{name} must be a UUID string")))?;

    Uuid::parse_str(raw)
        .map_err(|_| GraphQlError::validation(format!("{name} must be a valid UUID")))
}

pub async fn answer_tool_call(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let s = chat::session(ctx)?;
    let thread_id = argument_uuid(ctx, "threadId")?;
    let tool_call_id = argument(ctx, "toolCallId")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| GraphQlError::validation("toolCallId must be a non-empty string"))?;
    let response = argument(ctx, "response")
        .filter(|value| value.is_object())
        .cloned()
        .ok_or_else(|| GraphQlError::validation("response must be an object"))?;
    let requested_model = argument(ctx, "modelId").and_then(Value::as_str);

    let head = turns::read_thread_head(s.pool, &s.schema, thread_id).await?;
    let part = turns::find_tool_part(s.pool, &s.schema, thread_id, tool_call_id).await?;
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

    if is_last_answer {
        if turns::close_pending_question(s.pool, &s.schema, thread_id, part.message_id).await? {
            turns::end_waiting_turn(s.pool, &s.schema, part.message_id, turns::TURN_COMPLETED)
                .await?;
        }
    }

    let answer_text = build_answer_text(&call, &answers);
    let answer_message_id = Uuid::new_v4();
    let answer_turn_id = Uuid::new_v4();
    let placement = answer_turn_placement(false, is_last_answer);
    let parts = turns::ui_parts(&answer_text, &[]);

    chat::write_member_message(
        &s,
        thread_id,
        answer_message_id,
        Some(answer_turn_id),
        placement,
        Some(model.as_str()),
        &parts,
        &answer_text,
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

    fn keys_of(value: Value) -> Vec<String> {
        let Some(object) = value.as_object() else {
            return Vec::new();
        };

        let mut keys: Vec<String> = object.keys().cloned().collect();
        keys.sort();
        keys
    }
}
