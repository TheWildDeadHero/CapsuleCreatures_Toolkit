//! The steps of a move route: their words, and what each does.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use crate::engine;

const ON_OFF: &[&str] = &["on", "off"];

/// The words that start a step, each with the words its first argument may be; without any it is a number or a name.
pub const STEPS: [(&str, &[&str]); 27] = [
   ("up", &[]),
   ("down", &[]),
   ("left", &[]),
   ("right", &[]),
   ("random", &[]),
   ("toward", &[]),
   ("away", &[]),
   ("forward", &[]),
   ("backward", &[]),
   ("jump", &[]),
   ("wait", &[]),
   (
      "face",
      &["up", "down", "left", "right", "toward", "away", "original"],
   ),
   ("turn", &["right", "left", "around", "random"]),
   ("set", &[]),
   ("clear", &[]),
   ("speed", &[]),
   ("frequency", &[]),
   ("walk_anim", ON_OFF),
   ("step_anim", ON_OFF),
   ("direction_fix", ON_OFF),
   ("through", ON_OFF),
   ("on_top", ON_OFF),
   ("sprite", &[]),
   ("show", &[]),
   ("hide", &[]),
   ("in_place", &["up", "down", "left", "right"]),
   ("step", &[]),
];

/// How the steps are written, and what they do.
const FORMS: [(&str, &str); 16] = [
   ("up | down | left | right [n]", "n cells (1-255, default 1)"),
   (
      "random | toward | away",
      "one step: at random, towards / away from the player",
   ),
   (
      "forward | backward",
      "one step the way it faces / backwards (facing kept)",
   ),
   ("jump dx dy", "to a cell up to 8 away (jump 0 0: in place)"),
   ("wait n", "n frames (1-65535)"),
   ("face up | down | left | right | toward | away", ""),
   ("turn right | left | around | random", ""),
   ("set FLAG | clear FLAG", "a flag of the scripts manifest"),
   ("speed n", "1-4 (2 = walking)"),
   ("frequency n", "1-5 (3 = default)"),
   (
      "walk_anim | step_anim | direction_fix | through | on_top",
      "on | off",
   ),
   ("sprite sprite:NAME", ""),
   ("show | hide", ""),
   (
      "in_place up | down | left | right [speed]",
      "one step's time walking in place facing there (speed 1-4)",
   ),
   ("face original", "back to the facing of its page (map objects)"),
   (
      "step NAME [arg]",
      "a game route step (`step NAME;` declarations of the scripts; arg 0-255)",
   ),
];

/// Columns of a step's form before what it does.
const FORM_COLUMNS: usize = 31;

/// The engine header whose table says what each step does at run time.
const ROUTE_HEADER: &str = "include/capsule/script/route.h";

/// The columns of a row of that table: the steps, their arguments and what they do.
const HEADER_COLUMNS: usize = 3;

/// What steps do at run time that the header's table does not say.
const RUNTIME_NOTES: [(&str, &str); 1] = [(
   "in_place",
   "the mover walks in place: its walk animation plays for the step's time",
)];

/// The help of the steps by their words.
type StepHelp = Rc<HashMap<&'static str, String>>;

thread_local! {
   /// The steps' help, with the engine whose header it is from.
   static HELP: RefCell<Option<(Option<PathBuf>, StepHelp)>> = const { RefCell::new(None) };
}

/// The words the first argument of a step may be.
pub fn arguments(step: &str) -> &'static [&'static str] {
   let found = STEPS.iter().find(|(word, _)| *word == step);
   found.map_or(&[], |(_, arguments)| arguments)
}

/// What a step does: how it is written, and what it does at run time.
pub fn step_help(step: &str) -> Option<String> {
   let root = engine::root().ok();
   let known = HELP.with_borrow(|known| {
      known
         .as_ref()
         .filter(|(from, _)| *from == root)
         .map(|(_, help)| help.clone())
   });
   let help = known.unwrap_or_else(|| {
      let help = Rc::new(read_help(root.clone()));
      HELP.replace(Some((root, help.clone())));
      help
   });
   help.get(step).cloned()
}

/// What every step does, for the tip of a box with steps.
pub fn all_steps_help() -> String {
   let mut helps: Vec<String> = Vec::new();

   for (step, _) in STEPS {
      helps.extend(step_help(step).filter(|help| !helps.contains(help)));
   }

   format!("Steps, one per line:\n{}", helps.join("\n"))
}

fn read_help(root: Option<PathBuf>) -> HashMap<&'static str, String> {
   let mut help: HashMap<&'static str, Vec<String>> = HashMap::new();
   let mut add = |word: &str, line: String| {
      let step = STEPS.iter().find(|(step, _)| *step == word);

      if let Some((step, _)) = step {
         let lines = help.entry(step).or_default();

         if !lines.contains(&line) {
            lines.push(line);
         }
      }
   };

   for (form, action) in FORMS {
      let line = format!("{form:FORM_COLUMNS$}  {action}").trim_end().to_string();

      for part in form.split('|') {
         add(part.split_whitespace().next().unwrap_or_default(), line.clone());
      }
   }

   let header = root.and_then(|root| fs::read_to_string(root.join(ROUTE_HEADER)).ok());

   for (steps, action) in header
      .iter()
      .flat_map(|header| header.lines())
      .filter_map(table_row)
   {
      for step in steps.split('/') {
         add(&with_underscores(step.trim()), format!("runs: {action}"));
      }
   }

   for (word, note) in RUNTIME_NOTES {
      add(word, note.to_string());
   }

   help
      .into_iter()
      .map(|(word, lines)| (word, lines.join("\n")))
      .collect()
}

/// The first and the last column of a table's row in a header's comment.
fn table_row(line: &str) -> Option<(&str, &str)> {
   let row = line.trim().strip_prefix("///")?.trim();
   let row = row.strip_prefix('|')?.strip_suffix('|')?;
   let columns: Vec<&str> = row.split('|').map(str::trim).collect();
   match columns[..] {
      [steps, _, action] if columns.len() == HEADER_COLUMNS => Some((steps, action)),
      _ => None,
   }
}

/// "InPlace" as "in_place".
fn with_underscores(name: &str) -> String {
   let mut out = String::new();

   for c in name.chars() {
      if c.is_ascii_uppercase() && out.ends_with(|last: char| last.is_ascii_lowercase()) {
         out.push('_');
      }

      out.push(c.to_ascii_lowercase());
   }

   out
}
