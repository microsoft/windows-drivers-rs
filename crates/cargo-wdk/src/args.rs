// Copyright (c) Microsoft Corporation
// License: MIT OR Apache-2.0

//! Types to represent plain and sensitive string arguments.

use std::fmt;

/// A wrapper for sensitive values (such as passwords) whose `Debug` and
/// `Display` implementations print a redacted value instead of the inner
/// value.
#[derive(Clone, PartialEq, Eq)]
pub struct SensitiveString(String);

impl SensitiveString {
    /// Text printed in place of the inner value when formatting or logging.
    pub const REDACTED_STR: &str = "<redacted>";

    /// Wraps a sensitive string value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the unredacted inner string.
    #[must_use]
    pub fn unredacted(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SensitiveString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(Self::REDACTED_STR, f)
    }
}

impl fmt::Display for SensitiveString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::REDACTED_STR)
    }
}

/// String argument that can be either plain text or sensitive
#[derive(Clone, PartialEq, Eq)]
pub enum StringArg {
    /// A plaintext argument that can be logged verbatim.
    Plain(String),
    /// A sensitive argument that must be redacted in logs and errors.
    Sensitive(SensitiveString),
}

impl StringArg {
    /// Returns the plain string or the redacted string for
    /// sensitive arguments.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Plain(s) => s,
            Self::Sensitive(_) => SensitiveString::REDACTED_STR,
        }
    }

    /// Returns the unredacted inner string.
    #[must_use]
    pub fn unredacted(&self) -> &str {
        match self {
            Self::Plain(s) => s.as_str(),
            Self::Sensitive(s) => s.unredacted(),
        }
    }
}

impl fmt::Debug for StringArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for StringArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{SensitiveString, StringArg};

    #[test]
    fn sensitive_string_debug_and_display_redact_inner_value() {
        let sensitive = SensitiveString::new("MyPassword123");
        let debug_formatted = format!("{sensitive:?}");
        let display_formatted = format!("{sensitive}");

        assert_eq!(debug_formatted, r#""<redacted>""#);
        assert_eq!(display_formatted, "<redacted>");
        assert!(!debug_formatted.contains("MyPassword123"));
        assert!(!display_formatted.contains("MyPassword123"));
        assert_eq!(sensitive.unredacted(), "MyPassword123");
    }

    #[test]
    fn string_arg_debug_display_and_as_str_redact_sensitive_variant() {
        let plain = StringArg::Plain("/fd".to_string());
        let sensitive = StringArg::Sensitive(SensitiveString::new("MyPassword123"));

        assert_eq!(plain.as_str(), "/fd");
        assert_eq!(plain.unredacted(), "/fd");
        assert_eq!(format!("{plain:?}"), r#""/fd""#);
        assert_eq!(format!("{plain}"), "/fd");
        assert_eq!(sensitive.as_str(), SensitiveString::REDACTED_STR);
        assert_eq!(sensitive.unredacted(), "MyPassword123");
        assert_eq!(format!("{sensitive:?}"), r#""<redacted>""#);
        assert_eq!(format!("{sensitive}"), "<redacted>");
    }
}
