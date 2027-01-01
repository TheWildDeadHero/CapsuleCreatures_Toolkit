//! The forms of a species: what they override, and when it takes them.

use super::{LIST_SEPARATOR, tick_trigger, trigger_checks, triggers_text};
use crate::battle::species_growth::{FormRow, WHEN_KEY};
use crate::battle::structure::comma_words;
use crate::error::Outcome;
use crate::json::Json;
use crate::json::plain;
use crate::refuse;
use crate::studio::battle::{Desk, row};
use crate::studio::form::{CellForm, Element, Input, Row};

/// The question before a form that saved records may name goes.
pub const REMOVE: &str = "form.remove";

const TRIGGER: &str = "form.on.";

/// The field of a form's triggers.
const ON_KEY: &str = "on";

/// What a form shows that no rule chooses.
const NO_RULE: &str = "(effect logic)";

const COLUMNS: [&str; 5] = ["Form", "Name", "Overrides", "When", "On"];

/// The forms and the one being edited.
#[derive(Default)]
pub struct Forms {
   species: Option<String>,
   chosen: Option<String>,
   name: String,
   types: String,
   base: String,
   front: String,
   when: String,
   on: Vec<String>,
}

/// The value of a field: null for an empty text.
fn given(text: &str) -> Json {
   let text = text.trim();
   if text.is_empty() { Json::Null } else { text.into() }
}

impl Forms {
   /// Follows the species shown.
   pub fn refresh(&mut self, desk: &Desk, species: Option<&str>) {
      if self.species.as_deref() != species {
         self.species = species.map(str::to_string);
         self.chosen = None;
      }

      let forms = species.and_then(|species| desk.project.forms(species).ok());
      let is_there = |name: &String| forms.iter().flatten().any(|form| form.name == *name);
      self.chosen = self.chosen.take().filter(is_there);
   }

   /// What the tab shows.
   pub fn form(&self, desk: &Desk, species: &str) -> Vec<Element> {
      let forms = desk.project.forms(species).unwrap_or_default();
      let shown = |form: &FormRow| {
         let overrides = form.overrides.join(LIST_SEPARATOR);
         Row::new(
            &form.name,
            [
               form.number.to_string(),
               form.name.clone(),
               if overrides.is_empty() {
                  "-".to_string()
               } else {
                  overrides
               },
               form.when.clone().unwrap_or(NO_RULE.to_string()),
               triggers_text(form.on.as_ref()),
            ],
         )
      };
      let rows = forms.iter().map(shown).collect();
      let columns = COLUMNS.map(|title| (title, CellForm::Text));
      let chosen = self.chosen.as_deref().unwrap_or_default();
      let line =
         |id: &str, label: &str, value: &str, hint: &str| Element::line(id, label, value).with_hint(hint);
      let button =
         |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(self.chosen.is_some());
      let buttons = vec![
         Element::button(
            "form.add",
            "Add",
            "Add the form above (name base: the rule back to the species' own form)",
         ),
         button("form.apply", "Apply", "Change the selected form to the one above"),
         button(
            "form.rename",
            "Rename",
            "Rename the selected form (its effect logic follows)",
         ),
         button("form.remove", "Remove", "Remove the selected form"),
      ];
      let users = self.chosen.as_ref().map(|name| {
         let users = desk.project.form_users(name).map(|users| users.join(", "));
         let users = users.unwrap_or_else(|problem| problem.to_string());
         let users = if users.is_empty() { "none" } else { &users };
         format!("Effect logic naming it: {users}")
      });
      vec![
         Element::table("form.table", chosen, columns, rows),
         line("form.name", "Name", &self.name, ""),
         line("form.types", "Types", &self.types, "types (empty: the species')"),
         line(
            "form.base",
            "Base",
            &self.base,
            "base stats, one per stat (empty: the species')",
         ),
         line(
            "form.front",
            "Front",
            &self.front,
            "front sprite (empty: the species')",
         ),
         line(
            "form.when",
            "When",
            &self.when,
            "when (empty: only effect logic `form WHO NAME` chooses it)",
         ),
         row("form.triggers", trigger_checks(TRIGGER, &self.on)),
         row("form.buttons", buttons),
         Element::text("form.users", users.unwrap_or_default()),
      ]
   }

   fn choose(&mut self, desk: &Desk, species: &str, name: &str) {
      let Ok(form) = desk.project.form(species, name) else {
         return;
      };
      let list = |key: &str| {
         let texts = form.entries(key).iter().map(plain);
         texts.collect::<Vec<_>>().join(LIST_SEPARATOR)
      };
      let text = |key: &str| form.text(key).unwrap_or_default().to_string();
      self.chosen = Some(name.to_string());
      self.name = name.to_string();
      self.types = list("types");
      self.base = list("base");
      self.front = text("front");
      self.when = text(WHEN_KEY);
      self.on = form.entries(ON_KEY).iter().map(plain).collect();
   }

   /// What the edited form has of its own; null: the species' own.
   fn overrides(&self) -> Outcome<[(&'static str, Json); 3]> {
      let types = comma_words(&self.types);
      let is_number = |word: &String| word.bytes().all(|byte| byte.is_ascii_digit());
      let base = comma_words(&self.base);

      if !base.iter().all(is_number) {
         refuse!("base: whole numbers, comma separated");
      }

      let base: Vec<i64> = base.iter().filter_map(|word| word.parse().ok()).collect();
      let types = types.iter().map(String::as_str);
      let listed = |list: Json| {
         let is_empty = list.as_array().is_none_or(Vec::is_empty);
         if is_empty { Json::Null } else { list }
      };
      Ok([
         ("types", listed(Json::array(types))),
         ("base", listed(Json::array(base))),
         ("front", given(&self.front)),
      ])
   }

   fn add(&mut self, desk: &mut Desk, species: &str) {
      let when = Some(self.when.trim()).filter(|when| !when.is_empty());
      let on = self.on.join(LIST_SEPARATOR);
      let on = Some(on.as_str()).filter(|on| when.is_some() && !on.is_empty());
      desk.edit("Add form", |project| {
         let own: Vec<_> = self.overrides()?.into_iter().collect();
         let own: Vec<_> = own.into_iter().filter(|(_, value)| !value.is_null()).collect();
         project.add_form(species, &self.name, when, on, &own)
      });
   }

   fn apply(&mut self, desk: &mut Desk, species: &str, name: &str) {
      let is_base = desk
         .project
         .forms(species)
         .unwrap_or_default()
         .iter()
         .any(|form| form.name == name && form.is_base());
      let on = if self.on.is_empty() {
         Json::Null
      } else {
         Json::array(self.on.iter().map(String::as_str))
      };
      desk.edit("Set form", |project| {
         if !is_base {
            for (key, value) in self.overrides()? {
               project.set_form(species, name, key, value)?;
            }
         }

         project.set_form(species, name, WHEN_KEY, given(&self.when))?;

         if !self.when.trim().is_empty() {
            project.set_form(species, name, ON_KEY, on)?;
         }

         Ok(())
      });
   }

   /// Removes the chosen form.
   pub fn remove(&mut self, desk: &mut Desk, species: &str) {
      if let Some(name) = self.chosen.clone() {
         desk.edit("Remove form", |project| project.remove_form(species, &name));
      }
   }

   fn press(&mut self, desk: &mut Desk, species: &str, part: &str) {
      let Some(name) = self.chosen.clone().filter(|_| part != "add") else {
         if part == "add" {
            self.add(desk, species);
         }

         return;
      };

      match part {
         "apply" => self.apply(desk, species, &name),
         "rename" => {
            let new = self.name.trim().to_string();
            let done = desk.edit("Rename form", |project| project.rename_form(species, &name, &new));

            if done.is_some() {
               self.chosen = Some(new);
            }
         }
         "remove" => match desk.project.form_removal_warning(species, &name) {
            Ok(Some(warning)) => {
               let question = format!("{warning}\n\nRemove it anyway?");
               desk.ask_yes(&format!("growth.{REMOVE}"), "Remove form", &question);
            }
            _ => self.remove(desk, species),
         },
         _ => {}
      }
   }

   /// Takes what the user did; `part` is an element's name after "form.".
   pub fn input(&mut self, desk: &mut Desk, species: &str, part: &str, input: &Input) {
      let text = input.text().unwrap_or_default().to_string();

      match part {
         "table" => self.choose(desk, species, &text),
         "name" => self.name = text,
         "types" => self.types = text,
         "base" => self.base = text,
         "front" => self.front = text,
         "when" => self.when = text,
         _ => match part.strip_prefix("on.") {
            Some(trigger) => tick_trigger(&mut self.on, trigger, input.flag()),
            None => self.press(desk, species, part),
         },
      }
   }
}
