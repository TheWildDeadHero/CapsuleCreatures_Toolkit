//! The functions of a bestiary: what the engine computes of its entries.

use indexmap::IndexSet;

use super::super::fraction::Fraction;
use super::super::manifests::shown;
use super::checks::{check_keys, list_of, name_of};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// The kinds of functions.
pub const FUNCTION_KINDS: [&str; 4] = [HABITAT_KIND, REVEAL_KIND, HELD_ITEMS_KIND, RESEARCH_KIND];

/// Where each entry's species is met.
pub const HABITAT_KIND: &str = "habitat";

/// What an entry shows, by what the player knows of it.
pub const REVEAL_KIND: &str = "reveal";

/// The items an entry's species may hold when nobody owns it.
pub const HELD_ITEMS_KIND: &str = "held_items";

/// Tasks whose counters events raise, and levels their points reach.
pub const RESEARCH_KIND: &str = "research";

/// The number of the first function among what a reveal rule shows; the parameters come before.
pub const FIRST_FUNCTION: usize = 0x80;

/// Most tiers of a habitat.
const MAX_TIERS: usize = 32;

/// A spawn-rarity tier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tier {
   /// Its name.
   pub name: String,
   /// The least share of a table it needs.
   pub least: Fraction,
}

/// A function as declared; the parts that name parameters or entries are read later.
#[derive(Clone, Debug)]
pub struct Function {
   /// Its name.
   pub name: String,
   /// One of [`FUNCTION_KINDS`].
   pub kind: &'static str,
   /// A habitat's tiers, the most common first.
   pub tiers: Vec<Tier>,
   /// The declaration.
   pub given: Json,
}

/// The function of a kind.
pub fn of_kind<'a>(functions: &'a [Function], kind: &str) -> Option<&'a Function> {
   functions.iter().find(|function| function.kind == kind)
}

/// Reads the functions.
pub fn functions(bestiary: &Json, file: &str) -> Outcome<Vec<Function>> {
   let mut names = IndexSet::new();
   let mut found: Vec<Function> = Vec::new();
   let Some(given) = bestiary.given("functions") else {
      return Ok(found);
   };
   let message = format!("{file}: functions is a list");

   for (i, function) in list_of(Some(given), 0, usize::MAX, &message)?.iter().enumerate() {
      let at = format!("{file}: functions[{i}]");

      if function.as_object().is_none() {
         refuse!("{at}: expected an object");
      }

      let name = name_of(function, "name", &at, &mut names)?;
      let given_kind = function.text("kind");
      let Some(kind) = FUNCTION_KINDS.into_iter().find(|kind| Some(*kind) == given_kind) else {
         refuse!("{at} ({name}): kind must be one of {}", FUNCTION_KINDS.join(", "));
      };
      let allowed: &[&str] = match kind {
         HABITAT_KIND => &["kind", "name", "tiers"],
         REVEAL_KIND => &["kind", "name", "rules"],
         RESEARCH_KIND => &["kind", "levels", "name", "tasks"],
         _ => &["kind", "name"],
      };
      check_keys(function, allowed, &at)?;

      if of_kind(&found, kind).is_some() {
         refuse!("{at} ({name}): a bestiary has at most one {kind} function");
      }

      let tiers = match kind {
         HABITAT_KIND => tiers(function.given("tiers"), &format!("{at} ({name}) tiers"))?,
         _ => Vec::new(),
      };
      found.push(Function {
         name,
         kind,
         tiers,
         given: function.clone(),
      });
   }

   Ok(found)
}

fn tiers(value: Option<&Json>, at: &str) -> Outcome<Vec<Tier>> {
   let mut names = IndexSet::new();
   let mut found: Vec<Tier> = Vec::new();
   let Some(given) = value else {
      return Ok(found);
   };
   let message = format!("{at}: lists 1 to {MAX_TIERS} tiers, most common first");

   for (i, tier) in list_of(Some(given), 1, MAX_TIERS, &message)?.iter().enumerate() {
      let at = format!("{at}[{i}]");
      check_keys(tier, &["min", "name"], &at)?;
      let name = name_of(tier, "name", &at, &mut names)?;
      let at = format!("{at} ({name})");

      if !tier.has("min") {
         refuse!("{at}: needs a min (the least share of a table, e.g. \"20%\", \"1/5\", 0.2 or 0)");
      }

      let least = Fraction::read(tier.get("min"), &format!("{at} min"))?;

      if least > Fraction::ONE {
         refuse!(
            "{at}: min {} is above the whole table (1, \"100%\")",
            shown(tier.get("min"))
         );
      }

      if let Some(before) = found.last().filter(|before| least >= before.least) {
         refuse!(
            "{at}: min must be below the tier before's ({}); tiers go from the most common to the rarest",
            before.name
         );
      }

      found.push(Tier { name, least });
   }

   Ok(found)
}

/// The tier a share of a table falls in: the first whose least share it reaches, else the rarest.
pub fn tier_of(share: Fraction, tiers: &[Tier]) -> usize {
   let reached = tiers.iter().position(|tier| share >= tier.least);
   reached.unwrap_or(tiers.len().saturating_sub(1))
}
