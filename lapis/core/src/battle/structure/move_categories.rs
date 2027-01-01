//! The move categories: the stats their damage uses, and where a damaging move's category comes from.

use super::place_in;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::stats::{CATEGORY_BY_TYPE_KEY, HIT_CATEGORY_KEY, MAX_CATEGORIES};
use crate::error::Outcome;
use crate::json::{Json, JsonObject, plain, repr_text};
use crate::refuse;

const CATEGORIES_KEY: &str = "categories";
const CATEGORY_KEY: &str = "category";
const NAME_KEY: &str = "name";
const OFFENSE_KEY: &str = "offense";
const DEFENSE_KEY: &str = "defense";

/// Where a damaging move's category comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategorySource {
   /// The move names it.
   Move,
   /// Its type has it.
   Type,
}

impl CategorySource {
   /// The words for both.
   pub const WORDS: [&'static str; 2] = ["move", "type"];

   /// Its word.
   pub fn word(self) -> &'static str {
      Self::WORDS[self as usize]
   }

   /// The source of a word.
   pub fn of(word: &str) -> Outcome<Self> {
      match word {
         "move" => Ok(Self::Move),
         "type" => Ok(Self::Type),
         _ => refuse!(
            "unknown mode {} (one of {})",
            repr_text(word),
            Self::WORDS.join(", ")
         ),
      }
   }
}

/// A category.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryRow {
   /// Its name.
   pub name: String,
   /// The stat its damage attacks with.
   pub offense: Option<String>,
   /// The stat its damage meets.
   pub defense: Option<String>,
   /// Whether it does damage.
   pub is_damaging: bool,
   /// The moves that have it.
   pub moves: usize,
   /// Whether battlers hurt themselves with it.
   pub is_self_hit: bool,
   /// The types that have it.
   pub types: Vec<String>,
}

/// A type's category.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeCategory {
   /// The type.
   pub type_name: String,
   /// Its category.
   pub category: Option<String>,
   /// The type's damaging moves.
   pub moves: usize,
}

impl CategoryRow {
   fn line(&self, index: usize) -> String {
      let stat = |stat: &Option<String>| stat.clone().unwrap_or("None".to_string());
      let damage = if self.is_damaging {
         format!("{} vs {}", stat(&self.offense), stat(&self.defense))
      } else {
         "no formula damage".to_string()
      };
      let self_hit = if self.is_self_hit { ", rules.self_hit" } else { "" };
      let types = if self.types.is_empty() {
         String::new()
      } else {
         format!("; types {}", self.types.join(", "))
      };
      format!(
         "{index} {}: {damage}; {} move(s){self_hit}{types}",
         self.name, self.moves
      )
   }
}

/// Whether a value is a category's name.
fn is_named(value: &Json, name: &str) -> bool {
   value.as_text() == Some(name)
}

impl BattleProject {
   /// The stats a category can name.
   pub fn damage_stats(&self) -> Vec<String> {
      let stats = self.list("stats");
      let usable = stats
         .iter()
         .filter(|stat| stat.get("pool") != Some(&Json::Bool(true)));
      usable
         .filter_map(|stat| stat.text(NAME_KEY).map(str::to_string))
         .collect()
   }

   /// Where a damaging move's category comes from.
   pub fn category_source(&self) -> CategorySource {
      if self.has_type_categories() {
         CategorySource::Type
      } else {
         CategorySource::Move
      }
   }

   /// A table of the structure that names a category for each type.
   fn type_table(&self, key: &str) -> Option<JsonObject> {
      self.value(key)?.as_object().cloned()
   }

   /// The categories.
   pub fn categories(&self) -> Vec<CategoryRow> {
      let moves = self.list(Kind::Moves.key());
      let moves: Vec<Option<String>> = moves
         .iter()
         .filter(|entry| entry.as_object().is_some())
         .map(|entry| self.move_category(entry))
         .collect();
      let rule = self.type_table(CATEGORY_BY_TYPE_KEY).unwrap_or_default();
      let rules = self.value("rules");
      let self_hit = rules
         .as_ref()
         .and_then(|rules| rules.get("self_hit")?.get(CATEGORY_KEY));
      let row = |entry: &Json| {
         let name = entry.get(NAME_KEY).map_or("None".to_string(), plain);
         let of_name = rule.iter().filter(|(_, category)| is_named(category, &name));
         CategoryRow {
            offense: entry.given(OFFENSE_KEY).map(plain),
            defense: entry.given(DEFENSE_KEY).map(plain),
            is_damaging: entry.has(OFFENSE_KEY),
            moves: moves.iter().flatten().filter(|own| **own == name).count(),
            is_self_hit: self_hit.is_some_and(|own| is_named(own, &name)),
            types: of_name.map(|(type_name, _)| type_name.clone()).collect(),
            name,
         }
      };
      let entries = self.list(CATEGORIES_KEY);
      let entries = entries.iter().filter(|entry| entry.as_object().is_some());
      entries.map(row).collect()
   }

   /// The category of each type, where types decide them.
   pub fn type_categories(&self) -> Outcome<Vec<TypeCategory>> {
      let Some(rule) = self.type_table(CATEGORY_BY_TYPE_KEY) else {
         return Ok(Vec::new());
      };
      let damaging = self.damaging_categories()?;
      let moves = self.list(Kind::Moves.key());
      let count = |type_name: &str| {
         let own = moves.iter().filter(|entry| entry.text("type") == Some(type_name));
         own.filter(|entry| {
            let category = self.move_category(entry);
            category.is_some_and(|category| damaging.contains(&category))
         })
         .count()
      };
      let row = |type_name: String| TypeCategory {
         category: rule.get(&type_name).filter(|own| !own.is_null()).map(plain),
         moves: count(&type_name),
         type_name,
      };
      Ok(self.names(Kind::Types).into_iter().map(row).collect())
   }

   /// Whether the category of a hit follows the hit's type.
   pub fn has_hit_categories(&self) -> bool {
      self.type_table(HIT_CATEGORY_KEY).is_some()
   }

   /// The category a hit of each type has, where that follows the hit's type.
   pub fn hit_categories(&self) -> Vec<(String, Option<String>)> {
      let Some(table) = self.type_table(HIT_CATEGORY_KEY) else {
         return Vec::new();
      };
      let types = self.names(Kind::Types).into_iter();
      types
         .map(|name| {
            let category = table.get(&name).filter(|own| !own.is_null()).map(plain);
            (name, category)
         })
         .collect()
   }

   /// Writes a table of types right after the categories.
   fn place_type_table(&self, key: &str, table: JsonObject) {
      self.amend(key, |data| {
         data.remove(key);
         let Some(entries) = data.as_object_mut() else {
            return;
         };
         let after = entries.get_index_of(CATEGORIES_KEY).map(|index| index + 1);
         let at = after.unwrap_or(entries.len());
         entries.shift_insert(at, key.to_string(), Json::Object(table));
      });
   }

   /// The damaging categories, when there is one and `default` is one of them.
   fn choosable_categories(&self, default: Option<&str>) -> Outcome<Vec<String>> {
      let damaging = self.damaging_categories()?;

      if damaging.is_empty() {
         refuse!("no damaging category (one with offense and defense) for the types to name");
      }

      if let Some(default) = default {
         check_damaging(default, &damaging)?;
      }

      Ok(damaging)
   }

   /// The damaging category most of each type's moves have; a type without damaging moves takes the default.
   fn usual_type_categories(&self, damaging: &[String], default: Option<&str>) -> JsonObject {
      let moves = self.list(Kind::Moves.key());
      let usual = |type_name: &String| {
         let own = moves.iter().filter(|entry| entry.text("type") == Some(type_name));
         let taken: Vec<String> = own.filter_map(|entry| self.move_category(entry)).collect();
         let counts = damaging
            .iter()
            .map(|category| taken.iter().filter(|own| *own == category).count());
         let counts: Vec<usize> = counts.collect();
         let most = counts.iter().copied().max().unwrap_or_default();
         let place = counts.iter().position(|count| *count == most).unwrap_or_default();

         if most > 0 {
            damaging[place].as_str()
         } else {
            default.unwrap_or(&damaging[0])
         }
      };
      let names = self.names(Kind::Types);
      names
         .iter()
         .map(|name| (name.clone(), Json::from(usual(name))))
         .collect()
   }

   /// Chooses where damaging moves have their category from, inside a step of the battle. Gives how many moves take
   /// another one.
   pub fn set_category_source(&self, source: CategorySource, default: Option<&str>) -> Outcome<usize> {
      if source == self.category_source() {
         return Ok(0);
      }

      let taken = {
         let moves = self.list(Kind::Moves.key());
         let taken = moves.iter().map(|entry| self.move_category(entry));
         taken.collect::<Vec<_>>()
      };

      if source == CategorySource::Move {
         let first = self.names(Kind::Categories).into_iter().next();
         self.amend(Kind::Moves.key(), |data| {
            let moves = data.list_mut(Kind::Moves.key()).into_iter().flatten();

            for (entry, taken) in moves.zip(taken) {
               if entry.as_object().is_some() && !entry.has(CATEGORY_KEY) && taken != first {
                  entry.set(CATEGORY_KEY, taken);
               }
            }
         });
         self.amend(CATEGORY_BY_TYPE_KEY, |data| data.remove(CATEGORY_BY_TYPE_KEY));
         return Ok(0);
      }

      let damaging = self.choosable_categories(default)?;
      let rule = self.usual_type_categories(&damaging, default);
      self.amend(HIT_CATEGORY_KEY, |data| data.remove(HIT_CATEGORY_KEY));
      let changed = self.amend(Kind::Moves.key(), |data| {
         let moves = data.list_mut(Kind::Moves.key()).into_iter().flatten();
         let mut changed = 0;

         for (entry, taken) in moves.zip(taken) {
            if entry.as_object().is_none() {
               continue;
            }

            match taken {
               Some(taken) if damaging.contains(&taken) => {
                  let own = entry.text("type").and_then(|own| rule.get(own)?.as_text());
                  changed += usize::from(own != Some(taken.as_str()));
                  entry.remove(CATEGORY_KEY);
               }
               taken => entry.set(CATEGORY_KEY, taken),
            }
         }

         changed
      });
      self.place_type_table(CATEGORY_BY_TYPE_KEY, rule);
      Ok(changed)
   }

   fn check_type_and_category(&self, type_name: &str, category: &str) -> Outcome<Vec<String>> {
      if !self.has_entry(Kind::Types, type_name) {
         refuse!("no type {}", repr_text(type_name));
      }

      let damaging = self.damaging_categories()?;
      check_damaging(category, &damaging)?;
      Ok(damaging)
   }

   /// Sets the category of a type's damaging moves, inside a step of the battle. Gives how many moves that named
   /// another one follow.
   pub fn set_type_category(&self, type_name: &str, category: &str) -> Outcome<usize> {
      if !self.has_type_categories() {
         refuse!("moves name their category: switch to the type mode first");
      }

      let damaging = self.check_type_and_category(type_name, category)?;
      self.amend(CATEGORY_BY_TYPE_KEY, |data| {
         data.object_or_new(CATEGORY_BY_TYPE_KEY).set(type_name, category)
      });
      Ok(self.amend(Kind::Moves.key(), |data| {
         let moves = data.list_mut(Kind::Moves.key()).into_iter().flatten();
         let mut changed = 0;

         for entry in moves.filter(|entry| entry.text("type") == Some(type_name)) {
            let own = entry.text(CATEGORY_KEY).map(str::to_string);

            if let Some(own) = own.filter(|own| damaging.contains(own)) {
               changed += usize::from(own != category);
               entry.remove(CATEGORY_KEY);
            }
         }

         changed
      }))
   }

   /// Lets the category of a hit follow the hit's type, or not, inside a step of the battle. Tells whether that
   /// changed anything.
   pub fn use_hit_categories(&self, is_on: bool, default: Option<&str>) -> Outcome<bool> {
      if !is_on {
         let old = self.amend(HIT_CATEGORY_KEY, |data| data.remove(HIT_CATEGORY_KEY));
         return Ok(old.is_some_and(|old| !old.is_null()));
      }

      if self.has_hit_categories() {
         return Ok(false);
      }

      if self.has_type_categories() {
         refuse!(
            "{CATEGORY_BY_TYPE_KEY} already gives the hit types' categories (the category comes from the type)"
         );
      }

      let damaging = self.choosable_categories(default)?;
      let table = self.usual_type_categories(&damaging, default);
      self.place_type_table(HIT_CATEGORY_KEY, table);
      Ok(true)
   }

   /// Sets the category of hits of a type, inside a step of the battle.
   pub fn set_hit_category(&self, type_name: &str, category: &str) -> Outcome<()> {
      if !self.has_hit_categories() {
         refuse!("the structure gives no hit types' categories: turn them on first");
      }

      self.check_type_and_category(type_name, category)?;
      self.amend(HIT_CATEGORY_KEY, |data| {
         data.object_or_new(HIT_CATEGORY_KEY).set(type_name, category)
      });
      Ok(())
   }

   /// Checks the stats of a category's damage: both or none.
   fn check_damage(&self, offense: Option<&str>, defense: Option<&str>) -> Outcome<()> {
      if offense.is_none() != defense.is_none() {
         refuse!("a damaging category names both offense and defense (neither: non-damaging)");
      }

      let usable = self.damage_stats();

      for (what, stat) in [(OFFENSE_KEY, offense), (DEFENSE_KEY, defense)] {
         if let Some(stat) = stat.filter(|stat| !usable.iter().any(|own| own == stat)) {
            refuse!(
               "{what} is a stat other than the pool stat ({}; got {})",
               usable.join(", "),
               repr_text(stat)
            );
         }
      }

      Ok(())
   }

   /// Adds a category, inside a step of the battle. Gives its place.
   pub fn add_category(
      &self,
      name: &str,
      damage: (Option<&str>, Option<&str>),
      index: Option<i64>,
   ) -> Outcome<usize> {
      let name = name.trim();

      if name.is_empty() {
         refuse!("names can't be empty");
      }

      if self.has_entry(Kind::Categories, name) {
         refuse!("there is already a category {}", repr_text(name));
      }

      if self.categories().len() >= MAX_CATEGORIES {
         refuse!("at most {MAX_CATEGORIES} categories (the engine's limit)");
      }

      self.check_damage(damage.0, damage.1)?;
      let mut entry = Json::object([(NAME_KEY, name.into())]);

      if let (Some(offense), Some(defense)) = damage {
         entry.set(OFFENSE_KEY, offense);
         entry.set(DEFENSE_KEY, defense);
      }

      Ok(self.amend(CATEGORIES_KEY, |data| {
         let categories = data.list_or_new(CATEGORIES_KEY);
         let at = place_in(categories.len(), index);
         categories.insert(at, entry);
         at
      }))
   }

   /// Sets the stats a category's damage uses, inside a step of the battle; without them it does none.
   pub fn set_category_damage(
      &self,
      name: &str,
      offense: Option<&str>,
      defense: Option<&str>,
   ) -> Outcome<()> {
      drop(self.entry(Kind::Categories, name)?);
      self.check_damage(offense, defense)?;

      for key in [CATEGORY_BY_TYPE_KEY, HIT_CATEGORY_KEY] {
         let table = self.type_table(key).unwrap_or_default();
         let users = table.iter().filter(|(_, category)| is_named(category, name));
         let users: Vec<&str> = users.map(|(type_name, _)| type_name.as_str()).collect();

         if offense.is_none() && !users.is_empty() {
            refuse!(
               "category {} is the damaging category of type(s) {} ({key})",
               repr_text(name),
               users.join(", ")
            );
         }
      }

      self.amend_entry(Kind::Categories, name, |entry| {
         if let (Some(offense), Some(defense)) = (offense, defense) {
            entry.set(OFFENSE_KEY, offense);
            entry.set(DEFENSE_KEY, defense);
         } else {
            entry.remove(OFFENSE_KEY);
            entry.remove(DEFENSE_KEY);
         }
      })
   }

   /// Removes a category nothing names, inside a step of the battle. The first one is also what moves without a
   /// category have.
   pub fn remove_category(&self, name: &str) -> Outcome<()> {
      let first = self.categories().into_iter().next();

      if let Some(first) = first.filter(|first| first.name == name && first.moves > 0) {
         refuse!(
            "category {} is the first: {} move(s) take it (by name or by default)",
            repr_text(name),
            first.moves
         );
      }

      self.remove_entry(Kind::Categories, name)
   }

   /// The categories as text, with how many of the most there are and where moves have theirs from.
   pub fn category_lines(&self) -> Outcome<Vec<String>> {
      let rows = self.categories();
      let mut lines: Vec<String> = rows
         .iter()
         .enumerate()
         .map(|(index, row)| row.line(index))
         .collect();
      let source = match self.category_source() {
         CategorySource::Type => "comes from its type (category_by_type)",
         CategorySource::Move => "comes from the move",
      };
      lines.push(format!(
         "{}/{MAX_CATEGORIES} categories; a damaging move's category {source}",
         rows.len()
      ));
      let or_none = |category: Option<String>| category.unwrap_or("None".to_string());

      for row in self.type_categories()? {
         lines.push(format!(
            "  {}: {} ({} damaging move(s))",
            row.type_name,
            or_none(row.category),
            row.moves
         ));
      }

      let hits = self.hit_categories();

      if !hits.is_empty() {
         lines.push(format!(
            "a hit whose type is not its move's own takes that type's category ({HIT_CATEGORY_KEY}):"
         ));
         let hits = hits.into_iter();
         lines.extend(hits.map(|(name, category)| format!("  {name}: {}", or_none(category))));
      }

      Ok(lines)
   }
}

fn check_damaging(category: &str, damaging: &[String]) -> Outcome<()> {
   if !damaging.iter().any(|own| own == category) {
      refuse!(
         "{} is not a damaging category ({})",
         repr_text(category),
         damaging.join(", ")
      );
   }

   Ok(())
}
