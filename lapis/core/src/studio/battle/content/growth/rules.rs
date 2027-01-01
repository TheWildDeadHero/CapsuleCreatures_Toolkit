//! The transformation rules of a species, with what they do to a record.

use std::collections::BTreeMap;

use super::{LIST_SEPARATOR, tick_trigger, trigger_checks, triggers_text};
use crate::battle::Kind;
use crate::battle::species_growth::{NewTransform, TRANSFORM_FIELDS, change_text};
use crate::compilers::battle::growth::TRIGGERS;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::studio::battle::{Desk, NONE_TEXT, choice_of, chosen, row};
use crate::studio::form::{CellForm, Element, Input, Row};

const TRIGGER: &str = "rule.on.";
const CONTEXT: &str = "rule.context.";

const COLUMNS: [&str; 7] = [
   "#",
   "Becomes",
   "When",
   "On (given)",
   "Looked at on",
   "Item used up",
   "Also",
];

/// The rules, the one being edited, and the record they are tried on.
#[derive(Default)]
pub struct Rules {
   species: Option<String>,
   chosen: Option<usize>,
   into: String,
   when: String,
   on: Vec<String>,
   takes_item: bool,
   also: String,
   trigger: String,
   item: String,
   level: i64,
   /// What was set of the game's values, by name: a number or a word.
   context: BTreeMap<String, Json>,
   roles: String,
}

/// Reads "ROLE=NUMBER ROLE.STAT=NUMBER".
fn assignments(text: &str) -> Outcome<Vec<(String, Option<String>, i64)>> {
   let read = |part: &str| {
      let number = part.split_once('=').filter(|(name, _)| !name.is_empty());
      let number = number.and_then(|(name, value)| Some((name, value.parse::<i64>().ok()?)));
      let Some((name, number)) = number else {
         refuse!("roles: ROLE=NUMBER or ROLE.STAT=NUMBER (got {})", repr_text(part));
      };
      Ok(match name.split_once('.') {
         Some((role, stat)) => (role.to_string(), Some(stat.to_string()), number),
         None => (name.to_string(), None, number),
      })
   };
   text.split_whitespace().map(read).collect()
}

impl Rules {
   /// Follows the species shown; what is named and gone gives way to the first there is.
   pub fn refresh(&mut self, desk: &Desk, species: Option<&str>) {
      let project = &desk.project;

      if self.species.as_deref() != species {
         self.species = species.map(str::to_string);
         self.chosen = None;
      }

      let count = species.map_or(0, |species| project.transform_count(species));
      self.chosen = self.chosen.filter(|at| *at < count);

      if !project.has_entry(Kind::Species, &self.into) {
         let first = project.names(Kind::Species).into_iter().next();
         self.into = first.unwrap_or_default();
      }

      if self.trigger.is_empty() {
         self.trigger = TRIGGERS[0].to_string();
      }

      self.level = self.level.clamp(1, project.level_max());
   }

   fn record(&self) -> Outcome<Json> {
      let mut record = Json::object([("level", self.level.into())]);

      for (role, stat, number) in assignments(&self.roles)? {
         match stat {
            Some(stat) => record.object_or_new(&role).set(&stat, number),
            None => record.set(&role, number),
         }
      }

      Ok(record)
   }

   fn context_values(&self, desk: &Desk) -> Json {
      let mut values = Json::object([]);

      for known in desk.project.context_rows() {
         let usual = usize::try_from(known.default)
            .ok()
            .and_then(|at| known.values.get(at));
         let usual = usual.map_or(Json::from(known.default), |word| word.as_str().into());
         let set = self
            .context
            .get(&known.name)
            .filter(|value| match value.as_text() {
               Some(word) => known.values.iter().any(|own| own == word),
               None => known.values.is_empty(),
            });
         values.set(&known.name, set.cloned().unwrap_or(usual));
      }

      values
   }

   fn preview(&self, desk: &Desk, species: &str) -> Vec<Element> {
      let preview = self.record().and_then(|record| {
         let context = self.context_values(desk);
         desk
            .project
            .preview_growth(species, &record, &self.trigger, chosen(&self.item), &context)
      });
      let preview = match preview {
         Ok(preview) => preview,
         Err(problem) => return vec![Element::text("rule.result", format!("({problem})"))],
      };
      let result = format!("{species} {}", change_text(preview.change.as_ref()));
      let rules = preview.rules.iter().enumerate().map(|(at, rule)| {
         let state = if rule.holds { "holds" } else { "does not hold" };
         let heard = if rule.listens {
            String::new()
         } else {
            format!(" (not looked at on {})", self.trigger)
         };
         Element::text(
            format!("rule.result.{at}"),
            format!("{}: {} {state}{heard}", rule.owner, rule.when),
         )
      });
      std::iter::once(Element::heading("rule.result", result))
         .chain(rules)
         .collect()
   }

   fn preview_row(&self, desk: &Desk) -> Element {
      let project = &desk.project;
      let items = with_none(project.names(Kind::Items));
      let item = chosen(&self.item).unwrap_or(NONE_TEXT);
      let mut elements = vec![
         choice_of("rule.trigger", "Preview: on", &self.trigger, TRIGGERS),
         choice_of("rule.item", "item", item, items),
         Element::number("rule.level", "level", self.level, 1, project.level_max()),
      ];
      let values = self.context_values(desk);
      elements.extend(project.context_rows().iter().map(|known| {
         let id = format!("{CONTEXT}{}", known.name);
         let value = values.get(&known.name);

         match value.and_then(Json::as_text) {
            Some(word) => choice_of(&id, &known.name, word, &known.values),
            None => {
               let number = value.and_then(Json::as_integer).unwrap_or_default();
               let (lowest, highest) = known.range;
               Element::number(id, &known.name, number, lowest, highest)
            }
         }
      }));
      elements.push(
         Element::line("rule.roles", "other roles", &self.roles)
            .with_hint("other roles: friendship=220 stat_training.attack=4"),
      );
      row("rule.try", elements)
   }

   /// What the tab shows.
   pub fn form(&self, desk: &Desk, species: &str) -> Vec<Element> {
      let rules = desk.project.transforms(species).unwrap_or_default();
      let rows = rules.iter().enumerate().map(|(at, rule)| {
         let used = if rule.takes_item { "yes" } else { "" };
         Row::new(
            at.to_string(),
            [
               at.to_string(),
               rule.into.clone(),
               rule.when.clone(),
               triggers_text(rule.on.as_ref()),
               rule.triggers.join(LIST_SEPARATOR),
               used.to_string(),
               rule.also.clone().unwrap_or_default(),
            ],
         )
      });
      let is_chosen = self.chosen.is_some();
      let chosen_key = self.chosen.map(|at| at.to_string()).unwrap_or_default();
      let columns = COLUMNS.map(|title| (title, CellForm::Text));
      let names = desk.project.names(Kind::Species);
      let also = chosen(&self.also).unwrap_or(NONE_TEXT);
      let edit = vec![
         choice_of("rule.into", "Becomes", &self.into, &names),
         Element::line("rule.when", "when", &self.when)
            .with_hint("e.g. level >= 16, item == fire_stone, time_of_day == night")
            .growing(),
         Element::check("rule.takes_item", "held item used up", self.takes_item),
         choice_of("rule.also", "also", also, with_none(names.clone())),
      ];
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(is_chosen);
      let mut buttons = trigger_checks(TRIGGER, &self.on);
      buttons.extend([
         Element::button("rule.add", "Add", "Add the rule above as the last one"),
         button("rule.apply", "Apply", "Change the selected rule to the one above"),
         button("rule.remove", "Remove", "Remove the selected rule"),
         button("rule.up", "Up", "Looked at earlier"),
         button("rule.down", "Down", "Looked at later"),
      ]);
      let mut elements = vec![
         Element::table("rule.table", chosen_key, columns, rows.collect()),
         row("rule.edit", edit),
         row("rule.buttons", buttons),
         self.preview_row(desk),
      ];
      elements.extend(self.preview(desk, species));
      elements
   }

   /// Shows a rule in the elements that edit it.
   fn choose(&mut self, desk: &Desk, species: &str, at: Option<usize>) {
      self.chosen = at;
      let rules = desk.project.transforms(species).unwrap_or_default();

      if let Some(rule) = at.and_then(|at| rules.into_iter().nth(at)) {
         self.into = rule.into;
         self.when = rule.when;
         self.on = rule.on.unwrap_or_default();
         self.takes_item = rule.takes_item;
         self.also = rule.also.unwrap_or_default();
      }
   }

   fn value_of(&self, field: &str) -> Json {
      match field {
         "into" => self.into.as_str().into(),
         "when" => self.when.trim().into(),
         "on" if self.on.is_empty() => Json::Null,
         "on" => Json::array(self.on.iter().map(String::as_str)),
         "takes_item" => self.takes_item.into(),
         _ => chosen(&self.also).map_or(Json::Null, Json::from),
      }
   }

   fn press(&mut self, desk: &mut Desk, species: &str, part: &str) {
      if part == "add" {
         let on = self.on.join(LIST_SEPARATOR);
         let new = NewTransform {
            into: &self.into,
            when: self.when.trim(),
            on: Some(on.as_str()).filter(|on| !on.is_empty()),
            takes_item: self.takes_item,
            also: chosen(&self.also),
         };
         desk.edit("Add transformation", |project| {
            project.add_transform(species, &new, None)
         });
         return;
      }

      let Some(at) = self.chosen else {
         return;
      };
      let index = at as i64;

      match part {
         "apply" => {
            desk.edit("Set transformation", |project| {
               TRANSFORM_FIELDS
                  .into_iter()
                  .try_for_each(|field| project.set_transform(species, index, field, self.value_of(field)))
            });
         }
         "remove" => {
            desk.edit("Remove transformation", |project| {
               project.remove_transform(species, index)
            });
         }
         "up" | "down" => {
            let distance = if part == "up" { -1 } else { 1 };
            let moved = desk.edit("Move transformation", |project| {
               project.move_transform(species, index, distance)
            });

            if moved == Some(true) {
               self.chosen = at.checked_add_signed(distance);
            }
         }
         _ => {}
      }
   }

   /// Takes what the user did; `part` is an element's name after "rule.".
   pub fn input(&mut self, desk: &mut Desk, species: &str, part: &str, input: &Input) {
      let text = input.text().unwrap_or_default().to_string();

      match part {
         "table" => {
            if let Input::Value(key) = input {
               self.choose(desk, species, key.parse().ok());
            }
         }
         "into" => self.into = text,
         "when" => self.when = text,
         "takes_item" => self.takes_item = input.flag(),
         "also" => self.also = text,
         "trigger" => self.trigger = text,
         "item" => self.item = text,
         "level" => self.level = input.number().unwrap_or(self.level),
         "roles" => self.roles = text,
         _ => {
            if let Some(trigger) = part.strip_prefix("on.") {
               tick_trigger(&mut self.on, trigger, input.flag());
            } else if let Some(name) = part.strip_prefix("context.") {
               let known = desk.project.context_rows();
               let is_named = known
                  .iter()
                  .any(|known| known.name == name && !known.values.is_empty());
               let value = if is_named {
                  text.as_str().into()
               } else {
                  input.number().map_or(Json::Null, Json::from)
               };
               self.context.insert(name.to_string(), value);
            } else {
               self.press(desk, species, part);
            }
         }
      }
   }
}

/// Names after a choice for none.
fn with_none(names: Vec<String>) -> Vec<String> {
   std::iter::once(NONE_TEXT.to_string()).chain(names).collect()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_the_roles_of_a_record() {
      let read = assignments("friendship=220 stat_training.attack=-4").expect("they are fine");
      assert_eq!(read[0], ("friendship".to_string(), None, 220));
      assert_eq!(
         read[1],
         ("stat_training".to_string(), Some("attack".to_string()), -4)
      );
      let problem = assignments("friendship").expect_err("no number");
      assert_eq!(
         problem.message(),
         "roles: ROLE=NUMBER or ROLE.STAT=NUMBER (got 'friendship')"
      );
   }
}
