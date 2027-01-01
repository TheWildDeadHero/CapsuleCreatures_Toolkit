//! Compiles effect sources that belong together.

use super::bank::Bank;
use super::catalog::Catalog;
use super::compiler::Compiler;
use super::messages::{Diagnostic, Severity, SourceError};
use super::parser::parse_with_positions;
use crate::error::Outcome;
use crate::json::Json;

/// Sources with what was found in them.
pub struct Unit {
   /// The sources that could be read: name and tree.
   pub sources: Vec<(String, Json)>,
   /// What was found.
   pub diagnostics: Vec<Diagnostic>,
   /// The compiled logic, when there is no error.
   pub bank: Option<Bank>,
}

impl Unit {
   /// Reads sources (name and text) and compiles them against a battle's names.
   pub fn new(sources: &[(String, String)], structure: &Json, compiles: bool) -> Outcome<Self> {
      let catalog = Catalog::new(structure).map_err(SourceError::into_refusal)?;
      let mut unit = Self {
         sources: Vec::new(),
         diagnostics: Vec::new(),
         bank: None,
      };
      let mut owners = Vec::new();

      for (file, text) in sources {
         match parse_with_positions(text, file) {
            Ok(tree) => {
               owners.extend(tree.entries("owners").iter().cloned());
               unit.sources.push((file.clone(), tree));
            }
            Err(error) => unit.diagnostics.push(error.into()),
         }
      }

      if !compiles || !unit.is_fine() {
         return Ok(unit);
      }

      let file = match sources {
         [(file, _)] => file.as_str(),
         _ => "",
      };
      let compiler = Compiler::new(&owners, &catalog, file)
         .run()
         .map_err(SourceError::into_refusal)?;
      unit.diagnostics.extend(compiler.diagnostics.iter().cloned());
      unit.bank = unit.is_fine().then(|| Bank::new(&compiler));
      Ok(unit)
   }

   /// Whether there is no error.
   pub fn is_fine(&self) -> bool {
      !self
         .diagnostics
         .iter()
         .any(|diagnostic| diagnostic.severity == Severity::Error)
   }
}

/// The bank of a tree. All errors in one when it has some.
pub fn compile(tree: &Json, catalog: &Catalog) -> Result<Bank, SourceError> {
   let compiler = Compiler::new(tree.entries("owners"), catalog, "").run()?;

   match compiler.error_text() {
      Some(errors) => Err(SourceError::placeless(errors)),
      None => Ok(Bank::new(&compiler)),
   }
}
