use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Error categories shared with the renderer. Messages are sanitized: they never include
/// raw SQL, document bodies or filesystem paths.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProblemCode {
    Validation,
    Denied,
    Missing,
    Conflict,
    Busy,
    Io,
    Locked,
    Corrupt,
    Cancelled,
    Unavailable,
}

impl ProblemCode {
    fn retryable(self) -> bool {
        matches!(
            self,
            ProblemCode::Busy | ProblemCode::Io | ProblemCode::Locked | ProblemCode::Unavailable
        )
    }
}

/// Typed failure returned to the renderer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub code: ProblemCode,
    pub retryable: bool,
    pub correlation_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub message: String,
}

impl Problem {
    pub fn new(code: ProblemCode, message: impl Into<String>) -> Self {
        Self {
            code,
            retryable: code.retryable(),
            correlation_id: random_correlation_id(),
            field: None,
            message: message.into(),
        }
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }
}

fn random_correlation_id() -> String {
    Uuid::new_v4().simple().to_string()[..12].to_string()
}

#[derive(Debug, Error)]
pub enum KivoError {
    #[error("{message}")]
    Validation {
        field: Option<String>,
        message: String,
    },
    #[error("{0}")]
    Denied(String),
    #[error("{0}")]
    Missing(String),
    #[error("{message}")]
    Conflict {
        field: Option<String>,
        message: String,
    },
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Io(String),
    #[error("{0}")]
    Locked(String),
    #[error("{0}")]
    Corrupt(String),
    #[error("The operation was cancelled.")]
    Cancelled,
    #[error("{0}")]
    Unavailable(String),
}

impl KivoError {
    pub fn validation(field: &str, message: impl Into<String>) -> Self {
        KivoError::Validation {
            field: Some(field.to_string()),
            message: message.into(),
        }
    }

    pub fn conflict(field: Option<&str>, message: impl Into<String>) -> Self {
        KivoError::Conflict {
            field: field.map(|f| f.to_string()),
            message: message.into(),
        }
    }

    pub fn code(&self) -> ProblemCode {
        match self {
            KivoError::Validation { .. } => ProblemCode::Validation,
            KivoError::Denied(_) => ProblemCode::Denied,
            KivoError::Missing(_) => ProblemCode::Missing,
            KivoError::Conflict { .. } => ProblemCode::Conflict,
            KivoError::Busy(_) => ProblemCode::Busy,
            KivoError::Io(_) => ProblemCode::Io,
            KivoError::Locked(_) => ProblemCode::Locked,
            KivoError::Corrupt(_) => ProblemCode::Corrupt,
            KivoError::Cancelled => ProblemCode::Cancelled,
            KivoError::Unavailable(_) => ProblemCode::Unavailable,
        }
    }

    pub fn problem(&self) -> Problem {
        let message = match self {
            KivoError::Validation { message, .. } => message.clone(),
            KivoError::Conflict { message, .. } => message.clone(),
            KivoError::Denied(m)
            | KivoError::Missing(m)
            | KivoError::Busy(m)
            | KivoError::Io(m)
            | KivoError::Locked(m)
            | KivoError::Corrupt(m)
            | KivoError::Unavailable(m) => m.clone(),
            KivoError::Cancelled => "The operation was cancelled.".to_string(),
        };
        let field = match self {
            KivoError::Validation { field, .. } | KivoError::Conflict { field, .. } => {
                field.clone()
            }
            _ => None,
        };
        Problem {
            code: self.code(),
            retryable: self.code().retryable(),
            correlation_id: random_correlation_id(),
            field,
            message,
        }
    }

    pub fn problem_code(&self) -> ProblemCode {
        self.code()
    }
}

impl From<sqlx::Error> for KivoError {
    fn from(error: sqlx::Error) -> Self {
        match &error {
            sqlx::Error::RowNotFound => {
                KivoError::Missing("The requested record was not found.".into())
            }
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed => {
                KivoError::Busy("The workspace is busy. Try again.".into())
            }
            sqlx::Error::Database(db) => {
                let message = db.message().to_ascii_lowercase();
                if message.contains("unique") {
                    KivoError::Conflict {
                        field: None,
                        message: "A record with this value already exists.".into(),
                    }
                } else if message.contains("foreign key") {
                    KivoError::validation("topicId", "Choose an existing topic.")
                } else if message.contains("busy") || message.contains("locked") {
                    KivoError::Busy("The workspace is busy. Try again.".into())
                } else if message.contains("readonly") || message.contains("read-only") {
                    KivoError::Io("The workspace storage is read-only.".into())
                } else {
                    KivoError::Io("A storage error occurred.".into())
                }
            }
            _ => KivoError::Io("A storage error occurred.".into()),
        }
    }
}

impl From<std::io::Error> for KivoError {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::PermissionDenied => {
                KivoError::Denied("Kivo cannot access that folder.".into())
            }
            std::io::ErrorKind::NotFound => {
                KivoError::Missing("That folder is not available.".into())
            }
            _ => KivoError::Io("A file operation failed.".into()),
        }
    }
}

pub type KivoResult<T> = Result<T, KivoError>;
