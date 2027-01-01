//! What the effect compiler says about a source: where, how grave, and in words.

use std::fmt;

use crate::error::StudioError;

/// The name a message uses for a node that is in no file.
const NO_FILE: &str = "manifest";

/// Writes `file:line:column`, or the file alone when the line is not known.
fn write_place(out: &mut fmt::Formatter<'_>, file: &str, line: i64, column: i64) -> fmt::Result {
   out.write_str(if file.is_empty() { NO_FILE } else { file })?;

   if line == 0 {
      return Ok(());
   }

   write!(out, ":{line}:{column}")
}

/// A source that cannot be read: the first place that breaks the syntax.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceError {
   /// What is wrong.
   pub message: String,
   /// The source's name.
   pub file: String,
   /// The line, from 1; 0 when it is not known.
   pub line: i64,
   /// The column, from 1.
   pub column: i64,
}

impl SourceError {
   /// An error that is at no place of a source.
   pub fn placeless(message: impl Into<String>) -> Self {
      Self {
         message: message.into(),
         file: String::new(),
         line: 0,
         column: 0,
      }
   }
}

impl fmt::Display for SourceError {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      write_place(out, &self.file, self.line, self.column)?;
      write!(out, ": {}", self.message)
   }
}

impl std::error::Error for SourceError {}

impl SourceError {
   /// The error as every other refusal: a message with its place.
   pub fn into_refusal(self) -> StudioError {
      StudioError::new(self.to_string())
   }
}

/// How grave a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
   /// The logic cannot run.
   Error,
   /// The logic runs, but probably not as meant.
   Warning,
}

impl Severity {
   /// Its word in messages.
   pub fn word(self) -> &'static str {
      match self {
         Severity::Error => "error",
         Severity::Warning => "warning",
      }
   }
}

/// A finding about a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
   /// A stable word for the kind of finding.
   pub code: &'static str,
   /// How grave it is.
   pub severity: Severity,
   /// What is wrong.
   pub message: String,
   /// The source's name; empty when it is not known.
   pub file: String,
   /// The line, from 1; 0 when it is not known.
   pub line: i64,
   /// The column, from 1.
   pub column: i64,
}

impl fmt::Display for Diagnostic {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      write_place(out, &self.file, self.line, self.column)?;
      write!(out, ": {}: {}", self.severity.word(), self.message)
   }
}

impl From<SourceError> for Diagnostic {
   fn from(error: SourceError) -> Self {
      Self {
         code: "syntax",
         severity: Severity::Error,
         message: error.message,
         file: error.file,
         line: error.line,
         column: error.column,
      }
   }
}
