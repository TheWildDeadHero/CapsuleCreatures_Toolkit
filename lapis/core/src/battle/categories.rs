//! The move categories a change to the types or the categories has to keep right.

use super::kinds::Kind;
use super::project::{BattleProject, STRUCTURE_FILE};
use crate::compilers::battle::stats::{
   CATEGORY_BY_TYPE_KEY, HIT_CATEGORY_KEY, compile_categories, is_damaging,
};
use crate::error::Outcome;
use crate::json::{Json, JsonArray, plain};

impl BattleProject {
   /// Whether types decide the category of moves.
   pub fn has_type_categories(&self) -> bool {
      self
         .value(CATEGORY_BY_TYPE_KEY)
         .is_some_and(|rule| rule.as_object().is_some())
   }

   /// The category a move has: the one it states, else its type's, else the first.
   pub fn move_category(&self, entry: &Json) -> Option<String> {
      if let Some(stated) = entry.get("category") {
         return Some(plain(stated));
      }

      let rule = self.value(CATEGORY_BY_TYPE_KEY);
      let of_type = rule
         .as_ref()
         .and_then(|rule| rule.get(entry.text("type")?))
         .map(plain);
      of_type.or_else(|| self.names(Kind::Categories).into_iter().next())
   }

   /// The names of the categories whose moves do damage.
   pub fn damaging_categories(&self) -> Outcome<Vec<String>> {
      let shape = |stat: &Json| {
         let is_pool = stat.get("pool").and_then(Json::as_bool) == Some(true);
         let name = stat.get("name").cloned().unwrap_or_default();
         Json::object([("name", name), ("pool", is_pool.into())])
      };
      let is_object = |entry: &&Json| entry.as_object().is_some();
      let stats: JsonArray = self.list("stats").iter().filter(is_object).map(shape).collect();
      let list = self.list(Kind::Categories.key());
      let categories: JsonArray = list.iter().filter(is_object).cloned().collect();
      let compiled = compile_categories(&categories, &stats, STRUCTURE_FILE)?;
      let damaging = categories
         .iter()
         .enumerate()
         .filter(|(index, _)| is_damaging(&compiled, *index as i64));
      Ok(damaging
         .filter_map(|(_, category)| category.text("name").map(str::to_string))
         .collect())
   }

   /// Gives a new type the first damaging category, where types decide categories.
   pub(super) fn give_type_categories(&self, name: &str) -> Outcome<()> {
      for key in [CATEGORY_BY_TYPE_KEY, HIT_CATEGORY_KEY] {
         let lacks = self
            .value(key)
            .is_some_and(|rule| rule.as_object().is_some_and(|rule| !rule.contains_key(name)));

         if !lacks {
            continue;
         }

         if let Some(first) = self.damaging_categories()?.into_iter().next() {
            self.amend(key, |data| data.object_or_new(key).set(name, first));
         }
      }

      Ok(())
   }

   /// Writes the category moves had by default into them, after another category became the first. Gives the number
   /// of moves changed.
   pub(super) fn keep_default_category(&self, before: &str) -> usize {
      let categories = self.list(Kind::Categories.key());
      let first = categories.iter().find(|entry| entry.as_object().is_some());
      let is_kept = first.is_none_or(|first| first.text("name") == Some(before));
      drop(categories);

      if self.has_type_categories() || is_kept {
         return 0;
      }

      self.amend(Kind::Moves.key(), |data| {
         let moves = data.list_mut(Kind::Moves.key()).into_iter().flatten();
         let without = moves.filter(|entry| entry.as_object().is_some() && !entry.has("category"));
         without.map(|entry| entry.set("category", before)).count()
      })
   }
}
