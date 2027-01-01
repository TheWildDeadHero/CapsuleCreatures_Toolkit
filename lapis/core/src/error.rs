//! The one error of the core: something was refused, and the message says where and why.

use std::fmt;
use std::path::Path;

use crate::json::repr_text;

/// An edit was refused, a manifest breaks a rule, or a file cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioError {
   message: String,
}

/// What a function that may refuse gives back.
pub type Outcome<T> = Result<T, StudioError>;

impl StudioError {
   /// An error with a message for the user.
   pub fn new(message: impl Into<String>) -> Self {
      Self {
         message: message.into(),
      }
   }

   /// The message.
   pub fn message(&self) -> &str {
      &self.message
   }
}

impl fmt::Display for StudioError {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      out.write_str(&self.message)
   }
}

impl std::error::Error for StudioError {}

/// Why the system refused a file, in the C library's words.
pub fn system_reason(error: &std::io::Error) -> String {
   let text = error.to_string();
   text
      .split_once(" (os error")
      .map_or(text.clone(), |(reason, _)| reason.to_string())
}

/// A system error about a file, as Python shows it.
pub fn system_message(error: &std::io::Error, path: &Path) -> String {
   match error.raw_os_error() {
      Some(number) => format!(
         "[Errno {number}] {}: {}",
         system_reason(error),
         repr_text(&path.to_string_lossy())
      ),
      None => error.to_string(),
   }
}

/// Returns an error with a formatted message.
#[macro_export]
macro_rules! refuse {
   ($($part:tt)*) => {
      return Err($crate::StudioError::new(format!($($part)*)))
   };
}
