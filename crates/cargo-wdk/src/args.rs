// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0
//! Types to represent plain and sensitive string arguments.

use std::fmt;

/// A string wrapper for sensitive values (such as passwords) whose `Debug`
/// implementation prints [`Self::REDACTED`] instead of the inner value.
#[derive(Clone, PartialEq, Eq)]
pub struct SensitiveString(String);

impl SensitiveString {
    /// Text printed in place of the inner value when formatting or logging.
    pub const REDACTED: &str = "<hidden>";

    /// Wraps a sensitive string value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the unredacted inner string.
    #[must_use]
    pub fn extract_string(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SensitiveString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(Self::REDACTED, f)
    }
}

/// Type representing a single string argument that can be either plain text or
/// sensitive.
#[derive(Clone, PartialEq, Eq)]
pub enum StringArg {
    /// A regular argument that can be logged verbatim.
    Plain(String),
    /// A sensitive argument that must be redacted in logs and errors.
    Sensitive(SensitiveString),
}

impl StringArg {
    /// Creates a plain (non-sensitive) string argument.
    pub fn plain(value: impl Into<String>) -> Self {
        Self::Plain(value.into())
    }

    /// Creates a sensitive string argument whose value is redacted in logs and
    /// errors.
    pub fn sensitive(value: impl Into<String>) -> Self {
        Self::Sensitive(SensitiveString::new(value))
    }

    /// Returns a log-safe string representation (`"<hidden>"` for sensitive
    /// arguments).
    #[must_use]
    pub fn as_log_str(&self) -> &str {
        match self {
            Self::Plain(s) => s,
            Self::Sensitive(_) => SensitiveString::REDACTED,
        }
    }
}

impl fmt::Debug for StringArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_log_str(), f)
    }
}

#[cfg(test)]
mod tests {
    use super::{SensitiveString, StringArg};

    #[test]
    fn sensitive_string_debug_redacts_inner_value() {
        let secret = SensitiveString::new("TopSecret123");
        let formatted = format!("{secret:?}");
        assert_eq!(formatted, r#""<hidden>""#);
        assert!(!formatted.contains("TopSecret123"));
        assert_eq!(secret.extract_string(), "TopSecret123");
    }

    #[test]
    fn string_arg_debug_and_log_str_redact_sensitive_variant() {
        let plain = StringArg::plain("/fd");
        let sensitive = StringArg::sensitive("TopSecret123");

        assert_eq!(plain.as_log_str(), "/fd");
        assert_eq!(format!("{plain:?}"), r#""/fd""#);
        assert_eq!(sensitive.as_log_str(), SensitiveString::REDACTED);
        assert_eq!(format!("{sensitive:?}"), r#""<hidden>""#);
    }
}
