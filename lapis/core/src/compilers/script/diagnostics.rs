//! Places in script sources, and what the compiler reports there.

use std::fmt;
use std::rc::Rc;

use crate::StudioError;

/// A place in a source; line 0 when it is not known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
   /// The source as the manifest names it (empty: the manifest itself).
   pub file: Rc<str>,
   /// The line, counted from 1.
   pub line: usize,
   /// The column, counted from 1.
   pub column: usize,
}

/// A source or manifest that cannot be read further.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptError {
   /// What is wrong.
   pub message: String,
   /// Where.
   pub place: Place,
}

impl ScriptError {
   /// The error as the Studio reports it.
   pub fn into_studio(self) -> StudioError {
      StudioError::new(self.to_string())
   }

   /// An error of the manifest.
   pub fn of_manifest(message: impl Into<String>) -> Self {
      Self {
         message: message.into(),
         place: Place::default(),
      }
   }

   /// An error at a place.
   pub fn at(place: &Place, message: impl Into<String>) -> Self {
      Self {
         message: message.into(),
         place: place.clone(),
      }
   }
}

impl fmt::Display for ScriptError {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      write!(out, "{}: {}", self.place, self.message)
   }
}

impl fmt::Display for Place {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      out.write_str(if self.file.is_empty() {
         "manifest"
      } else {
         &self.file
      })?;

      if self.line == 0 {
         return Ok(());
      }

      write!(out, ":{}:{}", self.line, self.column)
   }
}

/// How bad a [`Diagnostic`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
   /// It does not compile.
   Error,
   /// It compiles, but something may be a mistake.
   Warning,
}

impl fmt::Display for Severity {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      out.write_str(match self {
         Self::Error => "error",
         Self::Warning => "warning",
      })
   }
}

/// One error or warning of a compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
   /// How bad it is.
   pub severity: Severity,
   /// What it says.
   pub message: String,
   /// Where.
   pub place: Place,
}

impl fmt::Display for Diagnostic {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      write!(out, "{}: {}: {}", self.place, self.severity, self.message)
   }
}
