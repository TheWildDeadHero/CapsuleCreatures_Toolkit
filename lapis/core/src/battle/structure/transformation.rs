//! How creatures change and grow in general: what stops a transformation, the values the game gives its rules, and
//! what training gains.

use super::{PLACE, comma_words, listed, set_or_remove};
use crate::battle::formulas::named_formulas;
use crate::battle::project::BattleProject;
use crate::battle::rules::role_name;
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::pair_of;
use crate::compilers::battle::growth::{
   CONTEXT_SOURCES, GAIN_ARGUMENTS, MAX_CONTEXT_VALUES, MAX_TRAINING, TIME_OF_DAY, TRIGGERS, UNCANCELLABLE,
   as_whole, compile_transformation,
};
use crate::compilers::battle::layout::{highest, is_retired};
use crate::error::Outcome;
use crate::json::{self, Json, repr, repr_text};
use crate::refuse;

/// The structure's key of the section about transformations.
pub const TRANSFORMATION_KEY: &str = "transformation";

/// The structure's key of the section about training.
pub const TRAINING_KEY: &str = "training";

/// The key of the values the game gives rules.
const CONTEXTS_KEY: &str = "context_values";

/// The key of the triggers a player can stop.
pub const CANCEL_KEY: &str = "cancel";

/// The key of whether a transformed creature learns its new species' moves.
pub const LEARN_KEY: &str = "learn";

/// The key of the expression that blocks every transformation.
pub const BLOCKED_KEY: &str = "blocked";

/// The key of the role a record's form is in.
pub const FORM_ROLE_KEY: &str = "form_role";

/// The fields of the section about transformations.
pub const TRANSFORMATION_FIELDS: [&str; 4] = [CANCEL_KEY, BLOCKED_KEY, LEARN_KEY, FORM_ROLE_KEY];

/// The key of a context value's names.
pub const CONTEXT_VALUES_KEY: &str = "values";

/// The key of a context value's lowest and highest number.
pub const RANGE_KEY: &str = "range";

/// The key of what a context value is when the game gives none.
pub const DEFAULT_KEY: &str = "default";

/// The fields of a context value.
pub const CONTEXT_FIELDS: [&str; 3] = [CONTEXT_VALUES_KEY, RANGE_KEY, DEFAULT_KEY];

/// The key of the formula of what a defeated foe trains.
pub const GAIN_KEY: &str = "gain";

/// The key of the most one stat can train.
pub const STAT_CAP_KEY: &str = "stat_cap";

/// The key of the most all stats can train.
pub const TOTAL_CAP_KEY: &str = "total_cap";

/// The key of the species field each stat's training comes from.
pub const YIELDS_KEY: &str = "yields";

/// The key of the ruleset point each gain goes through.
pub const POINT_KEY: &str = "point";

/// The fields of the section about training, besides the yields.
pub const TRAINING_FIELDS: [&str; 4] = [GAIN_KEY, STAT_CAP_KEY, TOTAL_CAP_KEY, POINT_KEY];

/// The role training values are in.
const TRAINING_ROLE: &str = "stat_training";

/// A value the game gives growth rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextRow {
   /// Its place in the list.
   pub index: usize,
   /// Its name.
   pub name: String,
   /// The names of its values, from 0.
   pub values: Vec<String>,
   /// Its lowest and its highest value.
   pub range: (i64, i64),
   /// What it is when the game gives none.
   pub default: i64,
   /// Who gives it: one of [`CONTEXT_SOURCES`].
   pub source: &'static str,
   /// The rules that read it.
   pub readers: Vec<String>,
}

/// The triggers a player can stop a transformation of.
pub fn cancellable() -> Vec<&'static str> {
   TRIGGERS
      .into_iter()
      .filter(|trigger| *trigger != UNCANCELLABLE)
      .collect()
}

/// A growth rule of the battle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthRuleRow {
   /// Whose it is.
   pub owner: String,
   /// Its expression.
   pub when: String,
   /// The triggers it can hold on.
   pub on: Vec<String>,
   /// What it reads.
   pub reads: Vec<String>,
}

/// The texts of a list.
fn texts(value: Option<&Json>) -> Vec<String> {
   let entries = value.and_then(Json::as_array).into_iter().flatten();
   entries.filter_map(Json::as_text).map(str::to_string).collect()
}

/// A given value as text; "none" for nothing.
fn or_none(value: Option<&Json>) -> String {
   value
      .filter(|value| value.is_true())
      .map_or("none".to_string(), json::plain)
}

fn has_contexts(section: &Json) -> bool {
   section
      .list(CONTEXTS_KEY)
      .is_some_and(|contexts| !contexts.is_empty())
}

impl BattleProject {
   /// A section of the structure; empty when it has none.
   fn growth_section(&self, key: &str) -> Json {
      let section = self.value(key).filter(|section| section.as_object().is_some());
      section.map_or(Json::object([]), |section| section.clone())
   }

   /// The section about transformations as the structure writes it.
   pub fn transformation(&self) -> Json {
      self.growth_section(TRANSFORMATION_KEY)
   }

   /// Compiles the section about transformations on its own.
   pub fn check_transformation(&self) -> Outcome<()> {
      let layout = self.compile_record()?;
      let section = self.merged();
      let section = section
         .get(TRANSFORMATION_KEY)
         .filter(|section| section.as_object().is_some());
      compile_transformation(section, &layout, PLACE)?;
      Ok(())
   }

   fn change_growth<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      self.guarded_section(|| self.check_transformation(), change)
   }

   /// Changes a section, inside a step; the section about transformations goes when it is empty afterwards.
   fn amend_growth(&self, key: &str, change: impl FnOnce(&mut Json)) {
      self.amend(key, |data| {
         change(data.object_or_new(key));
         let is_empty = data
            .get(key)
            .and_then(Json::as_object)
            .is_some_and(|own| own.is_empty());

         if key == TRANSFORMATION_KEY && is_empty {
            data.remove(key);
         }
      });
   }

   /// The values the game gives growth rules, with the rules that read them.
   pub fn context_rows(&self) -> Vec<ContextRow> {
      let battle = self.compile(None).ok();
      let battle = battle.as_deref();
      let section = self.transformation();
      let read = |(index, entry): (usize, &Json)| {
         let name = entry.text("name")?;
         let values = texts(entry.get(CONTEXT_VALUES_KEY));
         let range = entry
            .get(RANGE_KEY)
            .filter(|range| range.as_array().is_some_and(|own| own.len() == 2));
         let last = values.len().saturating_sub(1) as i64;
         let range = range.map_or((0, last), pair_of);
         let default = match entry.get(DEFAULT_KEY) {
            Some(Json::Text(word)) => {
               let place = values.iter().position(|value| value == word);
               place.map_or(range.0, |place| place as i64)
            }
            Some(value) => as_whole(value).unwrap_or(range.0),
            None => range.0,
         };
         Some(ContextRow {
            index,
            name: name.to_string(),
            values,
            range,
            default,
            source: CONTEXT_SOURCES[usize::from(name == TIME_OF_DAY)],
            readers: battle.map_or(Vec::new(), |battle| context_readers(battle, name)),
         })
      };
      section
         .entries(CONTEXTS_KEY)
         .iter()
         .enumerate()
         .filter_map(read)
         .collect()
   }

   /// The names of the values the game gives growth rules.
   pub fn context_names(&self) -> Vec<String> {
      let section = self.transformation();
      let names = section
         .entries(CONTEXTS_KEY)
         .iter()
         .filter_map(|entry| entry.text("name"));
      names.map(str::to_string).collect()
   }

   /// The roles that can hold a record's form: the game's own with one element.
   pub fn form_role_choices(&self) -> Vec<String> {
      let layout = self.layout_value();
      let layout = layout.as_ref();
      let entries = layout.and_then(|layout| layout.as_array().or_else(|| layout.list("roles")));
      let is_choice = |entry: &&Json| match entry {
         Json::Text(name) => is_retired(name),
         entry => entry.has("custom") && entry.get("count").is_none_or(|count| *count == 1.into()),
      };
      let names = entries
         .into_iter()
         .flatten()
         .filter(is_choice)
         .filter_map(role_name);
      names.map(str::to_string).collect()
   }

   /// The section about training with its caps as the engine has them; nothing without one.
   pub fn training(&self) -> Option<Json> {
      self
         .value(TRAINING_KEY)
         .filter(|section| section.as_object().is_some())?;
      let mut section = self.growth_section(TRAINING_KEY);

      if let Ok(battle) = self.compile(None) {
         for key in [STAT_CAP_KEY, TOTAL_CAP_KEY] {
            section.set(key, battle.transform.training.get(key).cloned());
         }
      }

      Some(section)
   }

   /// The highest cap a stat's training value can have; 0 when the record holds none.
   pub fn stat_cap_max(&self) -> i64 {
      let is_held = self.role_names().iter().any(|name| name == TRAINING_ROLE);

      if is_held {
         self
            .role_max(TRAINING_ROLE)
            .min(MAX_TRAINING)
            .min(highest(i64::from(u8::BITS)))
      } else {
         0
      }
   }

   /// The formulas that can be a training gain: those with as many arguments as it is given.
   pub fn gain_formulas(&self) -> Vec<String> {
      let ruleset = self.ruleset().data();
      let takes_all = |name: &String| {
         let arguments = ruleset.get("formulas")?.get(name)?.get("args")?;
         let count = match arguments {
            Json::Array(arguments) => arguments.len(),
            Json::Object(arguments) => arguments.len(),
            _ => return None,
         };
         (count == GAIN_ARGUMENTS.len()).then_some(())
      };
      named_formulas(&ruleset)
         .into_iter()
         .filter(|name| takes_all(name).is_some())
         .collect()
   }

   /// The points a training gain can run.
   pub fn training_points(&self) -> Vec<String> {
      let battle = self.compile(None).ok();
      battle.map_or(Vec::new(), |battle| {
         battle.ruleset.points.keys().cloned().collect()
      })
   }

   /// Sets one of [`TRANSFORMATION_FIELDS`]; null takes it away.
   pub fn set_transformation(&self, field: &str, value: Json) -> Outcome<()> {
      if !TRANSFORMATION_FIELDS.contains(&field) {
         refuse!(
            "a transformation field is one of {} (got {})",
            TRANSFORMATION_FIELDS.join(", "),
            repr_text(field)
         );
      }

      let value = match (field, value) {
         (CANCEL_KEY, value) => {
            let triggers = match value {
               Json::Text(words) => comma_words(&words).into_iter().map(Json::from).collect(),
               Json::Array(triggers) => triggers,
               Json::Null | Json::Bool(false) => Vec::new(),
               other => vec![other],
            };
            let wrong = |trigger: &&Json| {
               trigger
                  .as_text()
                  .is_none_or(|trigger| !cancellable().contains(&trigger))
            };

            if let Some(wrong) = triggers.iter().find(wrong) {
               refuse!(
                  "cancel: triggers among {} (got {}; an item's own logic transforms or fails)",
                  cancellable().join(", "),
                  repr(wrong)
               );
            }

            Some(triggers)
               .filter(|triggers| !triggers.is_empty())
               .map(Json::Array)
         }
         (_, Json::Null) => None,
         (BLOCKED_KEY, Json::Text(text)) => Some(text.trim()).filter(|text| !text.is_empty()).map(Json::from),
         (FORM_ROLE_KEY, value) => {
            let choices = self.form_role_choices();

            if !choices.iter().any(|name| value.as_text() == Some(name)) {
               refuse!("form_role: a custom role of one element ({})", listed(&choices));
            }

            Some(value)
         }
         (LEARN_KEY, value) if value.as_bool().is_none() => refuse!("learn: true or false"),
         (_, value) => Some(value),
      };
      self.change_growth(|| {
         self.amend_growth(TRANSFORMATION_KEY, |section| set_or_remove(section, field, value));
         Ok(())
      })
   }

   fn context_place(&self, name: &str) -> Outcome<usize> {
      let section = self.transformation();
      let place = section
         .entries(CONTEXTS_KEY)
         .iter()
         .position(|entry| entry.text("name") == Some(name));

      match place {
         Some(index) => Ok(index),
         None => refuse!(
            "no context value {} (context values: {})",
            repr_text(name),
            listed(&self.context_names())
         ),
      }
   }

   /// Adds a value the game gives growth rules. Gives its place.
   pub fn add_context(
      &self,
      name: &str,
      values: &[String],
      range: Option<(i64, i64)>,
      default: Option<Json>,
   ) -> Outcome<usize> {
      let index = self.transformation().entries(CONTEXTS_KEY).len();

      if index >= MAX_CONTEXT_VALUES {
         refuse!("at most {MAX_CONTEXT_VALUES} context values (the engine's limit)");
      }

      let mut entry = Json::object([("name", name.trim().into())]);

      if !values.is_empty() {
         entry.set(CONTEXT_VALUES_KEY, Json::array(values.iter().map(String::as_str)));
      }

      if let Some((low, high)) = range {
         entry.set(RANGE_KEY, Json::array([low, high]));
      }

      if let Some(default) = default.filter(|default| !default.is_null()) {
         entry.set(DEFAULT_KEY, default);
      }

      self.change_growth(|| {
         self.amend_growth(TRANSFORMATION_KEY, |section| {
            section.list_or_new(CONTEXTS_KEY).push(entry)
         });
         Ok(index)
      })
   }

   /// Removes a context value no rule reads.
   pub fn remove_context(&self, name: &str) -> Outcome<()> {
      let index = self.context_place(name)?;
      let rows = self.context_rows();
      let readers = rows
         .iter()
         .find(|row| row.name == name)
         .map_or(&[][..], |row| &row.readers);

      if !readers.is_empty() {
         refuse!(
            "{} is read by {}: change those rules first",
            repr_text(name),
            readers.join(", ")
         );
      }

      self.change_growth(|| {
         self.amend_growth(TRANSFORMATION_KEY, |section| {
            section.list_or_new(CONTEXTS_KEY).remove(index);

            if !has_contexts(section) {
               section.remove(CONTEXTS_KEY);
            }
         });
         Ok(())
      })
   }

   /// Sets one of [`CONTEXT_FIELDS`]; null takes it away.
   pub fn set_context(&self, name: &str, field: &str, value: Json) -> Outcome<()> {
      let index = self.context_place(name)?;

      if !CONTEXT_FIELDS.contains(&field) {
         refuse!(
            "a context value's field is one of {} (got {})",
            CONTEXT_FIELDS.join(", "),
            repr_text(field)
         );
      }

      let value = match value {
         Json::Text(words) if field != DEFAULT_KEY => Json::array(comma_words(&words)),
         value => value,
      };
      let is_nothing = |value: &Json| value.is_null() || value.as_array().is_some_and(|own| own.is_empty());
      let value = match value {
         value if is_nothing(&value) => None,
         value if field == RANGE_KEY => {
            let numbers = value
               .as_array()
               .map(|own| own.iter().map(as_whole).collect::<Outcome<Vec<i64>>>());

            match numbers {
               Some(Ok(numbers)) => Some(Json::array(numbers)),
               _ => refuse!("range: two whole numbers lo,hi (got {})", repr(&value)),
            }
         }
         value => Some(value),
      };
      self.change_growth(|| {
         self.amend_growth(TRANSFORMATION_KEY, |section| {
            set_or_remove(&mut section.list_or_new(CONTEXTS_KEY)[index], field, value)
         });
         Ok(())
      })
   }

   /// What other names of a context value would mean for the numbers the game's code uses; nothing when they stay.
   pub fn context_order_warning(&self, name: &str, values: &Json) -> Option<String> {
      let row = self.context_rows().into_iter().find(|row| row.name == name)?;
      let new: Vec<String> = match values {
         Json::Null => return None,
         Json::Text(words) => comma_words(words),
         values => texts(Some(values)),
      };
      let mut moved = Vec::new();
      let mut gone = Vec::new();

      for (index, value) in row.values.iter().enumerate() {
         match new.iter().position(|own| own == value) {
            Some(place) if place != index => moved.push(format!("{} {index} -> {place}", repr_text(value))),
            Some(_) => {}
            None => gone.push(repr_text(value)),
         }
      }

      let parts = [("moved: ", moved), ("gone: ", gone)];
      let parts = parts.iter().filter(|(_, words)| !words.is_empty());
      let parts: Vec<String> = parts
         .map(|(what, words)| format!("{what}{}", words.join(", ")))
         .collect();
      (!parts.is_empty()).then(|| {
         format!(
            "{name}'s values are numbered by position, and the game's port answers with numbers: {} (the game's code \
             and saved variables keep the old numbers)",
            parts.join("; ")
         )
      })
   }

   fn require_training(&self) -> Outcome<()> {
      if self
         .value(TRAINING_KEY)
         .is_none_or(|section| section.as_object().is_none())
      {
         refuse!("the structure has no training (enable it first)");
      }

      Ok(())
   }

   /// Gives the structure training values.
   pub fn enable_training(&self, gain: &str) -> Outcome<()> {
      if self.require_training().is_ok() {
         refuse!("the structure already has training (set its gain instead)");
      }

      self.change_growth(|| {
         self.amend_growth(TRAINING_KEY, |section| section.set(GAIN_KEY, gain));
         Ok(())
      })
   }

   /// Takes the training values away.
   pub fn disable_training(&self) -> Outcome<()> {
      self.change_growth(|| {
         self.amend(TRAINING_KEY, |data| data.remove(TRAINING_KEY));
         Ok(())
      })
   }

   /// Sets one of [`TRAINING_FIELDS`]; null puts the engine's own back.
   pub fn set_training(&self, field: &str, value: Json) -> Outcome<()> {
      self.require_training()?;

      if !TRAINING_FIELDS.contains(&field) {
         refuse!(
            "a training field is one of {} (got {})",
            TRAINING_FIELDS.join(", "),
            repr_text(field)
         );
      }

      let is_number = ![GAIN_KEY, POINT_KEY].contains(&field);
      let value = match value {
         Json::Null => None,
         value if is_number => match as_whole(&value) {
            Ok(value) => Some(value.into()),
            Err(_) => refuse!("{field}: a whole number (got {})", repr(&value)),
         },
         value => Some(value),
      };
      self.change_growth(|| {
         self.amend_growth(TRAINING_KEY, |section| set_or_remove(section, field, value));
         Ok(())
      })
   }

   /// Names the species field a stat's training gain comes from, or none.
   pub fn set_yield_field(&self, stat: &str, field: Option<&str>) -> Outcome<()> {
      self.require_training()?;
      let stats = self.stat_keys();

      if !stats.iter().any(|own| own == stat) {
         refuse!("no stat {} ({})", repr_text(stat), stats.join(", "));
      }

      if let Some(field) = field
         && !self.species_field_names().iter().any(|own| own == field)
      {
         refuse!(
            "no species field {} (Structure > Species fields)",
            repr_text(field)
         );
      }

      self.change_growth(|| {
         self.amend_growth(TRAINING_KEY, |section| {
            let mut given = section.get(YIELDS_KEY).cloned().unwrap_or(Json::object([]));
            set_or_remove(&mut given, stat, field.map(Json::from));
            let own = stats
               .iter()
               .filter_map(|stat| Some((stat.clone(), given.get(stat)?.clone())));
            let own = Some(Json::Object(own.collect())).filter(Json::is_true);
            set_or_remove(section, YIELDS_KEY, own);
         });
         Ok(())
      })
   }

   /// Every growth rule of the battle, by its number.
   pub fn growth_rules(&self) -> Vec<GrowthRuleRow> {
      let Ok(battle) = self.compile(None) else {
         return Vec::new();
      };
      let row = |rule: &crate::compilers::battle::growth::Rule| GrowthRuleRow {
         owner: rule.owner.clone(),
         when: rule.text.clone(),
         on: trigger_names(rule.triggers),
         reads: rule.used.clone(),
      };
      battle.transform.rules.iter().map(row).collect()
   }

   /// Both sections as text.
   pub fn transformation_lines(&self) -> Vec<String> {
      let section = self.transformation();
      let learns = section.get(LEARN_KEY).is_none_or(Json::is_true);
      let cancel = texts(section.get(CANCEL_KEY));
      let mut lines = vec![
         format!(
            "cancel: {} (stoppable: {})",
            listed(&cancel),
            cancellable().join(", ")
         ),
         format!("blocked: {}", or_none(section.get(BLOCKED_KEY))),
         format!("learn: {}", if learns { "yes" } else { "no" }),
         format!("form role: {}", or_none(section.get(FORM_ROLE_KEY))),
      ];

      for row in self.context_rows() {
         let named = if row.values.is_empty() {
            format!("range {}..{}", row.range.0, row.range.1)
         } else {
            format!("values {}", row.values.join(", "))
         };
         let readers = if row.readers.is_empty() {
            "no rule".to_string()
         } else {
            row.readers.join(", ")
         };
         lines.push(format!(
            "context {} {} ({}): {named}, default {}; read by {readers}",
            row.index, row.name, row.source, row.default
         ));
      }

      let Some(training) = self.training() else {
         lines.push("training: none".to_string());
         return lines;
      };
      let shown = |key: &str| json::plain(training.get(key).unwrap_or(&Json::Null));
      lines.push(format!(
         "training: gain {}({}), stat cap {}, total cap {}",
         shown(GAIN_KEY),
         GAIN_ARGUMENTS.join(", "),
         shown(STAT_CAP_KEY),
         shown(TOTAL_CAP_KEY)
      ));
      let yields = training
         .get(YIELDS_KEY)
         .and_then(Json::as_object)
         .into_iter()
         .flatten();
      lines.extend(yields.map(|(stat, field)| format!("yield {stat}: species field {}", json::plain(field))));
      lines
   }
}

/// The names of the triggers in a mask.
pub fn trigger_names(mask: i64) -> Vec<String> {
   let set = (0..).zip(TRIGGERS).filter(|(bit, _)| mask >> bit & 1 != 0);
   set.map(|(_, trigger)| trigger.to_string()).collect()
}

/// The rules and combinations that read a context value.
fn context_readers(battle: &CompiledBattle, name: &str) -> Vec<String> {
   let reads = |used: &[String]| used.iter().any(|own| own == name);
   let rules = battle.transform.rules.iter().filter(|rule| reads(&rule.used));
   let rules = rules.map(|rule| rule.owner.clone());
   let expressions = battle
      .combine
      .expressions
      .iter()
      .filter(|expression| reads(&expression.used));
   rules
      .chain(expressions.map(|expression| format!("combine_methods: {}", expression.owner)))
      .collect()
}
