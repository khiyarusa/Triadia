use ir::validate::ValidationIssue;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Typed command-bus error with human fa/en wording and a recovery suggestion.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BusError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub suggestion_fa: String,
    pub suggestion_en: String,
    #[serde(default)]
    pub issues: Vec<ValidationIssue>,
}

impl BusError {
    pub fn new(
        code: &str,
        message_fa: impl Into<String>,
        message_en: impl Into<String>,
        suggestion_fa: impl Into<String>,
        suggestion_en: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: message_fa.into(),
            message_en: message_en.into(),
            suggestion_fa: suggestion_fa.into(),
            suggestion_en: suggestion_en.into(),
            issues: Vec::new(),
        }
    }

    pub fn with_issues(mut self, issues: Vec<ValidationIssue>) -> Self {
        self.issues = issues;
        self
    }
}

impl fmt::Display for BusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} / {}",
            self.code, self.message_fa, self.message_en
        )
    }
}

impl std::error::Error for BusError {}

pub type BusResult<T> = Result<T, BusError>;
