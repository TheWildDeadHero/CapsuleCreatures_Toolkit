//! What a check of the scripts found: the problems, a line about the bank, and an outline of the declarations.

use std::collections::HashMap;
use std::rc::Rc;

use crate::compilers::script::declarations::{Declared, Table, Variable};
use crate::compilers::script::save_shape::SAVED_LIFETIMES;
use crate::compilers::script::tree::{NativeDeclaration, Trigger};
use crate::compilers::script::{CompiledScripts, Declarations, Diagnostic, Severity};

/// The arrow between a map trigger's kind (and condition) and its script.
const TRIGGER_ARROW: &str = "->";

/// What a declaration declares, in the outline's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutlineKind {
   /// A script.
   Script,
   /// A flag.
   Flag,
   /// A variable.
   Variable,
   /// A constant.
   Constant,
   /// A function of the game.
   Native,
   /// The scripts of a map.
   Map,
   /// A named move route.
   Movement,
   /// A list of goods.
   Mart,
   /// A route step of the game.
   Step,
}

impl OutlineKind {
   /// Every kind, in the outline's order.
   pub const ALL: [Self; 9] = [
      Self::Script,
      Self::Flag,
      Self::Variable,
      Self::Constant,
      Self::Native,
      Self::Map,
      Self::Movement,
      Self::Mart,
      Self::Step,
   ];

   /// Its word, as the language and the commands spell it.
   pub fn word(self) -> &'static str {
      match self {
         Self::Script => "script",
         Self::Flag => "flag",
         Self::Variable => "var",
         Self::Constant => "const",
         Self::Native => "native",
         Self::Map => "map",
         Self::Movement => "movement",
         Self::Mart => "mart",
         Self::Step => "step",
      }
   }

   /// What a list of them is called.
   pub fn heading(self) -> &'static str {
      match self {
         Self::Script => "Scripts",
         Self::Flag => "Flags",
         Self::Variable => "Variables",
         Self::Constant => "Constants",
         Self::Native => "Natives",
         Self::Map => "Maps",
         Self::Movement => "Movements",
         Self::Mart => "Marts",
         Self::Step => "Route steps",
      }
   }
}

/// A declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineItem {
   /// Its name.
   pub name: String,
   /// The source, as the manifest names it.
   pub file: String,
   /// The line, counted from 1.
   pub line: usize,
   /// A short description.
   pub detail: String,
}

/// The declarations of every kind, each kind in the sources' order.
#[derive(Clone, Debug, Default)]
pub struct Outline {
   items: HashMap<OutlineKind, Vec<OutlineItem>>,
}

impl Outline {
   /// The outline of the declarations; the sources tell the conditions of the maps' triggers.
   fn of(declared: &Declarations, texts: &HashMap<String, String>) -> Self {
      let mut outline = Self::default();
      outline.add(OutlineKind::Script, &declared.scripts, |_, _| String::new());
      outline.add(OutlineKind::Flag, &declared.flags, |_, lifetime| lifetime.clone());
      outline.add(OutlineKind::Variable, &declared.variables, |_, variable| {
         variable_detail(variable)
      });
      outline.add(OutlineKind::Constant, &declared.constants, |_, value| {
         value.to_string()
      });
      outline.add(OutlineKind::Native, &declared.natives, |_, native| {
         native_detail(native)
      });
      outline.add(OutlineKind::Map, &declared.maps, |_, triggers| {
         map_detail(triggers, texts)
      });
      outline.add(OutlineKind::Movement, &declared.movements, |_, steps| {
         format!("{} steps", steps.len())
      });
      outline.add(OutlineKind::Mart, &declared.marts, |_, goods| {
         format!("{} items", goods.len())
      });
      outline.add(OutlineKind::Step, &declared.steps, |id, ()| format!("id {id}"));
      outline
   }

   fn add<T>(&mut self, kind: OutlineKind, table: &Table<T>, detail: impl Fn(usize, &T) -> String) {
      let item = |(at, (name, declared)): (usize, (&String, &Rc<Declared<T>>))| OutlineItem {
         name: name.clone(),
         file: declared.place.file.to_string(),
         line: declared.place.line,
         detail: detail(at, &declared.value),
      };
      let mut items: Vec<OutlineItem> = table.iter().enumerate().map(item).collect();
      items.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
      self.items.insert(kind, items);
   }

   /// The declarations of a kind.
   pub fn items(&self, kind: OutlineKind) -> &[OutlineItem] {
      self.items.get(&kind).map_or(&[], Vec::as_slice)
   }

   /// The names of a kind.
   pub fn names(&self, kind: OutlineKind) -> Vec<String> {
      self.items(kind).iter().map(|item| item.name.clone()).collect()
   }

   /// Where a name is declared; the first kind that has it.
   pub fn find(&self, name: &str) -> Option<(OutlineKind, &OutlineItem)> {
      OutlineKind::ALL.into_iter().find_map(|kind| {
         let item = self.items(kind).iter().find(|item| item.name == name)?;
         Some((kind, item))
      })
   }
}

fn variable_detail(variable: &Variable) -> String {
   format!(
      "{} {} {}..{}",
      variable.type_name, variable.lifetime, variable.lowest, variable.highest
   )
}

fn native_detail(native: &NativeDeclaration) -> String {
   format!(
      "({}){}{}",
      native.parameters.join(", "),
      if native.returns { " -> value" } else { "" },
      if native.waits { " waits" } else { "" }
   )
}

/// Each entry of a map's scripts as its kind, its condition and its script.
fn map_detail(triggers: &[Trigger], texts: &HashMap<String, String>) -> String {
   let shown = |trigger: &Trigger| {
      let condition = trigger
         .condition
         .as_ref()
         .and_then(|_| condition_text(trigger, texts))
         .map(|condition| format!(" {condition}"))
         .unwrap_or_default();
      format!(
         "{}{condition} {TRIGGER_ARROW} {}",
         trigger.kind.text, trigger.script
      )
   };
   triggers.iter().map(shown).collect::<Vec<String>>().join(", ")
}

/// The source between a trigger's kind and its arrow.
fn condition_text<'a>(trigger: &Trigger, texts: &'a HashMap<String, String>) -> Option<&'a str> {
   let source = texts.get(&*trigger.place.file)?;
   let line = source.split('\n').nth(trigger.place.line.checked_sub(1)?)?;
   let kind = &line[line.find(&trigger.kind.text)?..];
   Some(kind[trigger.kind.text.len()..kind.find(TRIGGER_ARROW)?].trim())
}

/// What a check found.
#[derive(Clone, Debug)]
pub struct CheckResult {
   /// What the compiler gave.
   pub compiled: CompiledScripts,
   /// The declarations, also with errors: whatever could be read.
   pub outline: Outline,
}

impl CheckResult {
   /// What a compile of some sources found.
   pub fn new(compiled: CompiledScripts, texts: &HashMap<String, String>) -> Self {
      let outline = Outline::of(&compiled.declarations, texts);
      Self { compiled, outline }
   }

   /// The errors.
   pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
      self.compiled.errors()
   }

   /// The warnings.
   pub fn warnings(&self) -> impl Iterator<Item = &Diagnostic> {
      let all = self.compiled.diagnostics.iter();
      all.filter(|found| found.severity == Severity::Warning)
   }

   /// Whether the scripts compile.
   pub fn is_sound(&self) -> bool {
      self.errors().next().is_none()
   }

   /// One line about the bank, or about how many problems there are.
   pub fn summary(&self) -> String {
      let (errors, warnings) = (self.errors().count(), self.warnings().count());
      let (0, Some(bank)) = (errors, &self.compiled.bank) else {
         return format!("{errors} error(s), {warnings} warning(s)");
      };
      let saved = |bytes: &[i64]| bytes.iter().take(SAVED_LIFETIMES.len()).sum::<i64>();
      let mut line = format!(
         "{} scripts, {} flags, {} variables, {} B code, {} B save",
         bank.script_count,
         bank.flag_names.len(),
         bank.variables.len(),
         bank.code.len(),
         saved(&bank.flag_bytes) + saved(&bank.variable_bytes) + bank.name_bytes
      );

      if warnings > 0 {
         line.push_str(&format!(", {warnings} warning(s)"));
      }

      line
   }
}
