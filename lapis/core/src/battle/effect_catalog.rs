//! What effect logic is made of, for pickers and help: the hooks, the ruleset's points, what can be read, the
//! functions, and the words of the language.

use super::effect_owners::{check_owner_kind, owner_kinds};
use crate::compilers::battle::logic::{GLOBAL_HOOKS, GLOBAL_KIND};
use crate::compilers::effects::hooks::{
   HOOKS, MOVE_PHASES, OWNER_KINDS, PER_FOE_HOOKS, PER_FOE_WORD, YIELD_HOOKS, YIELD_PHASES, is_condition_kind,
};
use crate::compilers::effects::primitives::{
   ASK_KINDS, Argument, BATTLER_SETS, FUNCTIONS, MODIFY_MODES, PRIMITIVES, STATEMENT_WORDS, SWITCH_MODES,
};
use crate::compilers::effects::references::{
   BATTLER_REFS, BATTLER_SUBJECTS, FIELD_REFS, GLOBAL_REFS, MOVE_REFS, NONE_WORD, Reference, SIDE_REFS,
};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// Stands for more arguments in a function's help.
const MORE_ARGUMENTS: &str = "...";

/// The function whose last arguments are battlers, the place of the first of them, and who they are by default.
const ODDS_FUNCTION: &str = "odds";
const ODDS_FIRST_BATTLER: usize = 2;
const ODDS_BATTLERS: [&str; 2] = ["user", "target"];

/// Flags of statements that are words of their own somewhere.
const FLAG_WORDS: [&str; 6] = [
   "typed",
   "quiet",
   "no_faint_check",
   "add_layer",
   "free",
   "every_slot",
];

/// Other words between the arguments of statements.
const OTHER_WORDS: [&str; 7] = ["true", "false", "announce", "at", "about", "value", "heal"];

/// Words that read the field and a side.
const FIELD_WORDS: [&str; 2] = ["field", "side"];

/// The names of a function's arguments (the optional ones last), and what it gives.
const FUNCTION_HELP: [(&str, &[&str], &str); 12] = [
   ("min", &["a", "b"], "the smaller of a and b"),
   ("max", &["a", "b"], "the larger of a and b"),
   ("clamp", &["v", "lo", "hi"], "v kept within [lo, hi]"),
   ("abs", &["v"], "v without its sign"),
   (
      "pick",
      &["i", "a", "b", MORE_ARGUMENTS],
      "the i-th of the values after it (from 0)",
   ),
   ("scale", &["v", "q8"], "v times q8 / 256"),
   (
      "chance",
      &["n", "m"],
      "true n times in m (draws a random number unless certain)",
   ),
   ("between", &["lo", "hi"], "a random number from lo to hi"),
   ("rand", &["n"], "a random number from 0 to n - 1"),
   ("is_foe", &["a", "b"], "whether battler b is a foe of battler a"),
   (
      "is_ally",
      &["a", "b"],
      "whether battler b is an ally of battler a",
   ),
   (
      ODDS_FUNCTION,
      &["n", "m", "by", "on"],
      "true n times in m as the ruleset's effect_odds pipeline scales them, by battler `by` on battler `on` (default \
       user on target; the pipeline reads the odds stat of both); without the pipeline: the plain odds, as chance()",
   ),
];

/// A hook or a move phase as a battle's owners can handle it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRow {
   /// Its name.
   pub name: &'static str,
   /// The kinds of owners that can handle it, sorted.
   pub owners: Vec<&'static str>,
   /// What holder, other, user, target and value are in it.
   pub binds: &'static str,
   /// The range of its value; nothing when there is none to modify.
   pub value: Option<(i64, i64)>,
   /// The verdicts its handlers can give, sorted.
   pub results: Vec<&'static str>,
   /// The engine's own draws around it.
   pub draws: &'static str,
   /// Whether a handler can yield or ask.
   pub yields: bool,
   /// Whether it is a move's phase.
   pub is_phase: bool,
   /// Whether a handler can run once per foe.
   pub per_foe: bool,
}

/// A function of the language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionRow {
   /// Its name.
   pub name: &'static str,
   /// The fewest arguments.
   pub least: usize,
   /// The most arguments.
   pub most: usize,
   /// How it is written, such as "odds(n, m[, by, on])".
   pub signature: String,
   /// What it gives.
   pub help: &'static str,
}

/// The words of the language, by class; each class is sorted but the hooks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageWords {
   /// Words of statements and handlers.
   pub keywords: Vec<&'static str>,
   /// Statements that act on the battle.
   pub primitives: Vec<&'static str>,
   /// Kinds of owners.
   pub owners: Vec<&'static str>,
   /// Hooks and move phases.
   pub hooks: Vec<&'static str>,
   /// Functions.
   pub functions: Vec<&'static str>,
   /// Subjects and what can be read without one.
   pub context: Vec<&'static str>,
   /// Flags and modes.
   pub modes: Vec<&'static str>,
}

/// The hooks a battle's owners can handle, of one kind or all.
pub fn hook_catalog(kind: Option<&str>) -> Outcome<Vec<HookRow>> {
   kind.map_or(Ok(()), check_owner_kind)?;
   let kinds = owner_kinds();
   let mut rows = Vec::new();

   for hook in &HOOKS {
      let can_hold = |own: &&str| {
         let is_dispatched = *own != GLOBAL_KIND || GLOBAL_HOOKS.contains(&hook.name);
         kinds.contains(own) && is_dispatched
      };
      let mut owners: Vec<&str> = hook.owners.iter().copied().filter(can_hold).collect();
      owners.sort_unstable();

      if owners.is_empty() || kind.is_some_and(|kind| !owners.contains(&kind)) {
         continue;
      }

      let mut results = hook.results.to_vec();
      results.sort_unstable();

      // The language lets conditions suspend in their residual hooks, the engine does not yet.
      let suspends = YIELD_HOOKS.contains(&hook.name) && !owners.iter().any(|own| is_condition_kind(own));
      rows.push(HookRow {
         name: hook.name,
         owners,
         binds: hook.binds,
         value: hook.value,
         results,
         draws: hook.draws,
         yields: YIELD_PHASES.contains(&hook.name) || suspends,
         is_phase: MOVE_PHASES.contains(&hook.name),
         per_foe: PER_FOE_HOOKS.contains(&hook.name),
      });
   }

   Ok(rows)
}

/// The functions of the language, by name.
pub fn function_catalog() -> Vec<FunctionRow> {
   let mut rows: Vec<FunctionRow> = FUNCTIONS
      .iter()
      .map(|&(name, (least, most))| {
         let help = FUNCTION_HELP.iter().find(|(own, ..)| *own == name);
         let (_, arguments, help) = help.copied().unwrap_or((name, &[], ""));
         let named = arguments.iter().filter(|own| **own != MORE_ARGUMENTS).count();
         let mut optional = arguments[least.min(named)..most.min(named)].to_vec();

         if arguments.contains(&MORE_ARGUMENTS) {
            optional.push(MORE_ARGUMENTS);
         }

         let rest = if optional.is_empty() {
            String::new()
         } else {
            format!("[, {}]", optional.join(", "))
         };
         let needed = arguments[..least.min(named)].join(", ");
         FunctionRow {
            name,
            least,
            most,
            signature: format!("{name}({needed}{rest})"),
            help,
         }
      })
      .collect();
   rows.sort_unstable_by_key(|row| row.name);
   rows
}

/// A call to put into logic, with plain numbers as arguments; the battlers of [`ODDS_FUNCTION`] are the given ones
/// in turn, or its own.
pub fn function_text(name: &str, count: usize, battlers: &[&str]) -> Outcome<String> {
   let Some((_, (least, most))) = FUNCTIONS.iter().find(|(own, _)| *own == name) else {
      let known: Vec<&str> = function_catalog().iter().map(|row| row.name).collect();
      refuse!(
         "unknown function {} (functions: {})",
         repr_text(name),
         known.join(", ")
      );
   };
   let mut arguments = vec!["1"; count.clamp(*least, *most)];

   if name == ODDS_FUNCTION {
      let battlers = if battlers.is_empty() {
         &ODDS_BATTLERS[..]
      } else {
         battlers
      };
      arguments[1] = "2";

      for (argument, battler) in arguments[ODDS_FIRST_BATTLER..]
         .iter_mut()
         .zip(battlers.iter().cycle())
      {
         *argument = battler;
      }
   }

   Ok(format!("{name}({})", arguments.join(", ")))
}

/// What logic can read, by what it is read of.
pub fn reference_catalog() -> [(&'static str, &'static [Reference]); 5] {
   [
      ("battler", &BATTLER_REFS),
      ("move", &MOVE_REFS),
      ("field", &FIELD_REFS),
      ("side", &SIDE_REFS),
      ("global", &GLOBAL_REFS),
   ]
}

fn sorted(words: impl IntoIterator<Item = &'static str>) -> Vec<&'static str> {
   let words: std::collections::BTreeSet<&str> = words.into_iter().collect();
   words.into_iter().collect()
}

/// The words of the language.
pub fn language_words() -> LanguageWords {
   let flags = PRIMITIVES
      .iter()
      .flat_map(|(_, arguments)| arguments.iter())
      .filter_map(|(_, argument)| match argument {
         Argument::Flags(words) => Some(*words),
         _ => None,
      })
      .flatten()
      .copied();
   let modes = MODIFY_MODES
      .into_iter()
      .chain(SWITCH_MODES)
      .chain(FLAG_WORDS)
      .chain(BATTLER_SETS)
      .chain(ASK_KINDS)
      .chain(OTHER_WORDS)
      .chain([PER_FOE_WORD])
      .chain(flags);
   let globals = GLOBAL_REFS.iter().map(|reference| reference.name);
   LanguageWords {
      keywords: sorted(STATEMENT_WORDS),
      primitives: sorted(PRIMITIVES.iter().map(|(name, _)| *name)),
      owners: sorted(OWNER_KINDS.iter().map(|(kind, _)| *kind)),
      hooks: HOOKS.iter().map(|hook| hook.name).collect(),
      functions: sorted(FUNCTIONS.iter().map(|(name, _)| *name)),
      context: sorted(
         BATTLER_SUBJECTS
            .into_iter()
            .chain(globals)
            .chain(FIELD_WORDS)
            .chain([NONE_WORD]),
      ),
      modes: sorted(modes),
   }
}
