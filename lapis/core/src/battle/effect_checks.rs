//! What is wrong with the effect logic of all sources together, and what its handlers cost.

use std::rc::Rc;

use super::effect_owners::owner_list;
use super::effect_sources::{ParsedSource, owner_name};
use super::project::BattleProject;
use crate::compilers::battle::logic::GLOBAL_KIND;
use crate::compilers::effects::primitives::{
   EFFECT_LOCALS, EFFECT_STACK, EVENTS_PER_STEP, HOOK_EVENT_BUDGET,
};
use crate::compilers::effects::{
   Compiler, Diagnostic, POSITION, PROGRAM_ASKS, PROGRAM_DRAWS, PROGRAM_YIELDS, Severity, SourceError,
   TreePath, range_in_handler,
};
use crate::compilers::ruleset::Range;
use crate::error::Outcome;
use crate::json::{Json, repr_text};

/// The code of a finding the effect compiler does not make itself: logic of an entry the battle does not have.
pub const UNKNOWN_OWNER: &str = "unknown-owner";

/// The code of a finding the effect compiler does not make itself: an owner with logic in two places.
pub const DUPLICATE_OWNER: &str = "duplicate-owner";

/// The steps from an owner to one of its handlers.
pub const HANDLER_STEPS: usize = 2;

/// What names the logic in messages about no source in particular.
const NO_SOURCE: &str = "logic";

/// What a handler costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandlerBudget {
   /// Its place among the owner's handlers; comments count.
   pub index: usize,
   /// The operand stack it needs with its subs, and the most there is.
   pub stack: i64,
   /// The limit of `stack`.
   pub stack_limit: i64,
   /// The most events of a run, or of a step when it can yield.
   pub events: i64,
   /// The limit of `events`.
   pub events_limit: i64,
   /// Whether it can draw random numbers.
   pub draws: bool,
   /// Whether it can yield.
   pub yields: bool,
   /// Whether it can ask.
   pub asks: bool,
   /// The locals it needs with its subs.
   pub locals: i64,
   /// The limit of `locals`.
   pub locals_limit: i64,
}

/// The costs of the handlers of a source's owner.
struct OwnerBudgets {
   file: String,
   owner: usize,
   handlers: Vec<HandlerBudget>,
}

/// What compiling all logic together found.
pub struct LogicCheck {
   /// The findings, in the order of the sources and their lines.
   pub diagnostics: Vec<Diagnostic>,
   /// The costs; nothing when the logic has errors.
   budgets: Option<Vec<OwnerBudgets>>,
}

/// A finding as a line: "FILE:LINE:COLUMN: error: MESSAGE".
pub fn diagnostic_line(diagnostic: &Diagnostic) -> String {
   let file = if diagnostic.file.is_empty() {
      NO_SOURCE
   } else {
      &diagnostic.file
   };
   let place = if diagnostic.line == 0 {
      String::new()
   } else {
      format!(":{}:{}", diagnostic.line, diagnostic.column)
   };
   format!(
      "{file}{place}: {}: {}",
      diagnostic.severity.word(),
      diagnostic.message
   )
}

/// Moves the places of a tree's nodes down some lines.
fn shift_lines(node: &mut Json, lines: i64) {
   match node {
      Json::Array(items) => items.iter_mut().for_each(|item| shift_lines(item, lines)),
      Json::Object(entries) => {
         for (key, value) in entries.iter_mut() {
            if key != POSITION {
               shift_lines(value, lines);
            } else if let Some(line) = value.as_array_mut().and_then(|place| place.first_mut())
               && let Some(own) = line.as_integer()
            {
               *line = (own + lines).into();
            }
         }
      }
      _ => {}
   }
}

/// The costs of an owner's handlers, from the programs made of them.
fn owner_budgets(owner: &Json, compiler: &Compiler<'_>) -> Vec<HandlerBudget> {
   let handlers = owner.entries("handlers").iter().enumerate();
   let budget = |(index, handler): (usize, &Json)| {
      let mut budget = HandlerBudget {
         index,
         stack: 0,
         stack_limit: EFFECT_STACK,
         events: 0,
         events_limit: HOOK_EVENT_BUDGET,
         draws: false,
         yields: false,
         asks: false,
         locals: 0,
         locals_limit: EFFECT_LOCALS,
      };

      // A point's handler is a function without a program.
      if handler.has("point") {
         return Some(budget);
      }

      let mut programs = compiler.programs.iter();
      let program = programs.find(|program| std::ptr::eq(program.node, handler))?;
      budget.stack = program.max_stack;
      budget.events = program.events;
      budget.draws = program.flags & PROGRAM_DRAWS != 0;
      budget.yields = program.flags & PROGRAM_YIELDS != 0;
      budget.asks = program.flags & PROGRAM_ASKS != 0;
      budget.locals = program.locals;

      if program.yields {
         budget.events_limit = EVENTS_PER_STEP;
      }

      Some(budget)
   };
   handlers.filter_map(budget).collect()
}

impl BattleProject {
   /// What compiling all logic finds, kept until a document changes.
   pub fn check_logic(&self) -> Outcome<Rc<LogicCheck>> {
      let revisions = self.revisions();

      if let Some((known, check)) = &*self.logic_check.borrow()
         && *known == revisions
      {
         return Ok(check.clone());
      }

      let check = Rc::new(self.compile_all_logic()?);
      *self.logic_check.borrow_mut() = Some((revisions, check.clone()));
      Ok(check)
   }

   /// The findings about the logic: mistakes of the syntax alone when there are any.
   pub fn logic_diagnostics(&self) -> Outcome<Vec<Diagnostic>> {
      Ok(self.check_logic()?.diagnostics.clone())
   }

   /// What is wrong with the owners as entries of the battle: unknown ones, and ones with logic twice.
   fn owner_problems(&self, sources: &[Rc<ParsedSource>]) -> Vec<Diagnostic> {
      let mut found = Vec::new();
      let mut seen: Vec<((&str, &str), &str)> = Vec::new();

      for source in sources {
         for (owner, span) in &source.owners {
            let (kind, name) = owner_name(owner);
            let shown = repr_text(name);
            let mut report = |code, message| {
               found.push(Diagnostic {
                  code,
                  severity: Severity::Error,
                  message,
                  file: source.relative.clone(),
                  line: span.line,
                  column: 1,
               });
            };
            let other = seen.iter_mut().find(|(own, _)| *own == (kind, name));

            if let Some((_, file)) = other {
               let message = format!("{kind} {shown} has logic twice (also in {file})");
               report(DUPLICATE_OWNER, message);
               *file = &source.relative;
            } else {
               seen.push(((kind, name), &source.relative));
            }

            if kind == GLOBAL_KIND {
               continue;
            }

            let list = owner_list(kind).unwrap_or_default();

            if !self
               .list(list)
               .iter()
               .any(|entry| entry.text("name") == Some(name))
            {
               let message =
                  format!("logic of an unknown {kind} {shown} (not in the battle manifest's {list})");
               report(UNKNOWN_OWNER, message);
            }
         }
      }

      found
   }

   fn compile_all_logic(&self) -> Outcome<LogicCheck> {
      let files: Vec<String> = self.effects().keys().cloned().collect();
      let mut mistakes = Vec::new();

      for file in &files {
         if let Some(mistake) = self.source_problem(file)? {
            mistakes.push(Diagnostic {
               file: file.clone(),
               ..mistake.into()
            });
         }
      }

      if !mistakes.is_empty() {
         return Ok(LogicCheck {
            diagnostics: mistakes,
            budgets: None,
         });
      }

      // All owners compile as one source: the lines of each file come after those of the files before it, so a
      // finding's line tells its file.
      let sources = self.shared_sources()?;
      let mut diagnostics = self.owner_problems(&sources);
      let mut owners = Vec::new();
      let mut places = Vec::new();
      let mut starts = Vec::new();
      let mut start = 0;

      for source in &sources {
         starts.push((start, source.relative.as_str()));

         for (index, (owner, _)) in source.owners.iter().enumerate() {
            let mut owner = owner.clone();
            shift_lines(&mut owner, start);
            owners.push(owner);
            places.push((source.relative.clone(), index));
         }

         start += source.text.split('\n').count() as i64;
      }

      let catalog = self.effect_catalog()?;
      let compiler = Compiler::new(&owners, &catalog, "")
         .run()
         .map_err(SourceError::into_refusal)?;

      for finding in &compiler.diagnostics {
         let file = starts.iter().rev().find(|(start, _)| finding.line > *start);
         let (start, file) = file.copied().unwrap_or_default();
         diagnostics.push(Diagnostic {
            file: file.to_string(),
            line: finding.line - start,
            ..finding.clone()
         });
      }

      let order = |file: &str| {
         let place = files.iter().position(|own| own == file);
         place.unwrap_or(files.len())
      };
      diagnostics.sort_by_key(|own| (order(&own.file), own.line, own.column));
      let has_errors = compiler.errors().next().is_some();
      let budgets = (!has_errors).then(|| {
         let owners = owners.iter().zip(places);
         owners
            .map(|(tree, (file, owner))| OwnerBudgets {
               file,
               owner,
               handlers: owner_budgets(tree, &compiler),
            })
            .collect()
      });
      Ok(LogicCheck { diagnostics, budgets })
   }

   /// What each handler of an owner costs; nothing when the logic has errors.
   pub fn handler_budgets(&self, reference: &str) -> Outcome<Option<Vec<HandlerBudget>>> {
      let check = self.check_logic()?;
      let Some(budgets) = &check.budgets else {
         return Ok(None);
      };
      let (source, index) = self.find_owner(reference)?;
      let own = budgets
         .iter()
         .find(|own| own.file == source.relative && own.owner == index);
      Ok(own.map(|own| own.handlers.clone()))
   }

   /// The values an expression at a place in an owner's tree can have, or another one put there; nothing when that
   /// cannot be told.
   pub fn expression_range(
      &self,
      reference: &str,
      path: &TreePath,
      expression: Option<&Json>,
   ) -> Outcome<Option<Range>> {
      let owner = self.owner_tree(reference)?;

      if path.len() <= HANDLER_STEPS || !path.starts_with(&TreePath::default().key("handlers")) {
         return Ok(None);
      }

      let handler = path.first(HANDLER_STEPS).node(&owner);
      let (Some(handler), Some(own)) = (handler, expression.or_else(|| path.node(&owner))) else {
         return Ok(None);
      };
      let place = path.without_first(HANDLER_STEPS);
      Ok(range_in_handler(handler, &place, own, &self.effect_catalog()?))
   }
}
