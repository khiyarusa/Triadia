use serde::{Deserialize, Serialize};
use std::fmt;

/// Bilingual, actionable asset pipeline error. Every failure is atomic: no
/// partial file or provenance record is left behind by the caller.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub suggestion_fa: String,
    pub suggestion_en: String,
}

impl AssetError {
    pub fn new(
        code: impl Into<String>,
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
        }
    }
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message_en)
    }
}

impl std::error::Error for AssetError {}
