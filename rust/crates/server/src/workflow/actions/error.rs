#![allow(dead_code)]

use std::fmt;

pub const STANDARD_ERROR_MESSAGE: &str = "An error occurred.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowStepExecutorErrorCode {
    ScopedWorkspaceNotFound,
    InvalidStepType,
    InvalidStepInput,
    StepNotFound,
    Forbidden,
    InternalError,
}

pub const WORKFLOW_STEP_EXECUTOR_ERROR_CODES: [WorkflowStepExecutorErrorCode; 6] = [
    WorkflowStepExecutorErrorCode::ScopedWorkspaceNotFound,
    WorkflowStepExecutorErrorCode::InvalidStepType,
    WorkflowStepExecutorErrorCode::InvalidStepInput,
    WorkflowStepExecutorErrorCode::StepNotFound,
    WorkflowStepExecutorErrorCode::Forbidden,
    WorkflowStepExecutorErrorCode::InternalError,
];

pub const USER_FACING_WORKFLOW_STEP_EXECUTOR_ERROR_CODES: [WorkflowStepExecutorErrorCode; 4] = [
    WorkflowStepExecutorErrorCode::InvalidStepType,
    WorkflowStepExecutorErrorCode::InvalidStepInput,
    WorkflowStepExecutorErrorCode::StepNotFound,
    WorkflowStepExecutorErrorCode::Forbidden,
];

impl WorkflowStepExecutorErrorCode {
    pub fn is_user_facing(self) -> bool {
        USER_FACING_WORKFLOW_STEP_EXECUTOR_ERROR_CODES.contains(&self)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ScopedWorkspaceNotFound => "SCOPED_WORKSPACE_NOT_FOUND",
            Self::InvalidStepType => "INVALID_STEP_TYPE",
            Self::InvalidStepInput => "INVALID_STEP_INPUT",
            Self::StepNotFound => "STEP_NOT_FOUND",
            Self::Forbidden => "FORBIDDEN",
            Self::InternalError => "INTERNAL_ERROR",
        }
    }

    pub fn user_friendly_message(self) -> &'static str {
        match self {
            Self::ScopedWorkspaceNotFound => "Workspace not found.",
            Self::InvalidStepType => "Invalid workflow step type.",
            Self::StepNotFound => "Workflow step not found.",
            Self::InvalidStepInput => "Invalid workflow step input.",
            Self::Forbidden => {
                "This workflow step is not allowed with the permissions of the workflow."
            }
            Self::InternalError => STANDARD_ERROR_MESSAGE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowStepExecutorError {
    pub message: String,
    pub code: WorkflowStepExecutorErrorCode,
    pub user_friendly_message: String,
}

impl WorkflowStepExecutorError {
    pub fn new(
        message: impl Into<String>,
        code: WorkflowStepExecutorErrorCode,
    ) -> WorkflowStepExecutorError {
        WorkflowStepExecutorError {
            message: message.into(),
            code,
            user_friendly_message: code.user_friendly_message().to_string(),
        }
    }

    pub fn with_user_friendly_message(
        message: impl Into<String>,
        code: WorkflowStepExecutorErrorCode,
        user_friendly_message: impl Into<String>,
    ) -> WorkflowStepExecutorError {
        WorkflowStepExecutorError {
            message: message.into(),
            code,
            user_friendly_message: user_friendly_message.into(),
        }
    }

    pub fn invalid_step_input(message: impl Into<String>) -> WorkflowStepExecutorError {
        Self::new(message, WorkflowStepExecutorErrorCode::InvalidStepInput)
    }

    pub fn forbidden(message: impl Into<String>) -> WorkflowStepExecutorError {
        Self::new(message, WorkflowStepExecutorErrorCode::Forbidden)
    }

    pub fn internal(message: impl Into<String>) -> WorkflowStepExecutorError {
        Self::new(message, WorkflowStepExecutorErrorCode::InternalError)
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "message": self.message,
            "code": self.code.as_str(),
            "userFriendlyMessage": self.user_friendly_message,
        })
    }
}

impl fmt::Display for WorkflowStepExecutorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for WorkflowStepExecutorError {}
