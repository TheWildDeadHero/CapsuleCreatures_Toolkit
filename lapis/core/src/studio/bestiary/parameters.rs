//! The Parameters tab: what every entry has a value of, and each parameter's settings.

use std::collections::BTreeMap;

use super::source::{Part, Source, keep_or_first, text_of};
use crate::bestiary::{
   Bestiary, ItemKind, KINDS, Settings, format_value, parse_value, setting_keys, split_names,
};
use crate::compilers::bestiary::parameters::{LIST_KIND, SAVE_STORAGE, STORAGES};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::python_text::{stripped, whole_number};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask};
use crate::studio::worlds::{LIST_WIDTH, buttons, choice_of};

/// The settings in the form's order, with what the user reads.
const FIELDS: [(&str, &str); 9] = [
   ("storage", "Storage"),
   ("bits", "Bits"),
   ("min", "Lowest"),
   ("max", "Highest / most characters"),
   ("choices", "Choices (a, b)"),
   ("flags", "Flags (a, b)"),
   ("of", "Item kind"),
   ("length", "Most items"),
   ("default", "Default"),
];

/// The settings that are whole numbers.
const NUMBER_FIELDS: [&str; 4] = ["bits", "min", "max", "length"];

/// The settings that are names.
const NAME_FIELDS: [&str; 2] = ["choices", "flags"];

/// The questions.
const ADD: &str = "parameter.add";
const RENAME: &str = "parameter.rename";

/// Before a setting's key in the names of the form's controls.
const FIELD: &str = "setting:";

/// The Parameters tab.
#[derive(Default)]
pub struct Parameters {
   chosen: String,
   /// The form: the kind and the settings as text.
   kind: String,
   fields: BTreeMap<&'static str, String>,
   drops_values: bool,
   /// The parameter and the revision the form was filled from.
   filled: Option<(String, u64)>,
}

/// The kinds a list's items can have.
fn item_kinds() -> impl Iterator<Item = &'static str> {
   KINDS.into_iter().filter(|kind| *kind != LIST_KIND)
}

impl Parameters {
   fn fill(&mut self, bestiary: &Bestiary) {
      let own = bestiary
         .item(ItemKind::Parameter, &self.chosen)
         .unwrap_or_default();
      self.kind = text_of(&own, "kind");
      self.drops_values = false;
      let field = |(key, _): (&'static str, &str)| {
         let value = own.given(key);
         let text = match key {
            "storage" => value.map_or(STORAGES[0].to_string(), plain),
            "of" => value.map_or_else(|| item_kinds().next().unwrap_or_default().to_string(), plain),
            "default" => format_value(&own, value),
            _ if NAME_FIELDS.contains(&key) => {
               let names: Vec<String> = own.entries(key).iter().map(plain).collect();
               names.join(", ")
            }
            _ => value.map(plain).unwrap_or_default(),
         };
         (key, text)
      };
      self.fields = FIELDS.into_iter().map(field).collect();
   }

   /// The form's settings. An empty field takes the setting away, so its default counts.
   fn settings(&self) -> Outcome<Settings> {
      let keys = setting_keys(&self.kind)?;
      let of = self.fields.get("of").map(String::as_str).unwrap_or_default();
      let mut settings = Settings::new();

      for (key, _) in FIELDS.into_iter().filter(|(key, _)| keys.contains(key)) {
         let given = self.fields.get(key).map(String::as_str).unwrap_or_default();
         let text = stripped(given);
         let value = match key {
            _ if text.is_empty() => None,
            // The first storage is the default: it is not written.
            "storage" if text != SAVE_STORAGE => None,
            "storage" | "of" => Some(text.into()),
            "default" => {
               let mut own = Json::object([("kind", self.kind.as_str().into())]);

               if keys.contains(&"of") {
                  own.set("of", of);
               }

               Some(parse_value(&own, text)?)
            }
            _ if NUMBER_FIELDS.contains(&key) => {
               let number = whole_number(text, 0).and_then(|number| i64::try_from(number).ok());
               let number = number.ok_or_else(|| {
                  StudioError::new(format!("{key}: a whole number, got {}", repr_text(text)))
               })?;
               Some(number.into())
            }
            _ => Some(Json::array(
               split_names(text).iter().map(|name| Json::from(name.as_str())),
            )),
         };
         settings.push((key.to_string(), value));
      }

      Ok(settings)
   }

   fn apply(&mut self, source: &mut Source) {
      if self.chosen.is_empty() {
         source.explain("Apply", "parameter");
         return;
      }

      let Some(settings) = source.typed("Apply", self.settings()) else {
         return;
      };
      let (name, kind, drops) = (&self.chosen, self.kind.as_str(), self.drops_values);
      source.run(&format!("Parameter {name}"), |bestiary| {
         bestiary.set_parameter(name, Some(kind), settings, drops)
      });
   }

   fn on_chosen(
      &self,
      source: &mut Source,
      action: &str,
      change: impl FnOnce(&Bestiary, &str) -> Outcome<usize>,
   ) -> bool {
      if self.chosen.is_empty() {
         source.explain(action, "parameter");
         return false;
      }

      source
         .run(action, |bestiary| change(bestiary, &self.chosen))
         .is_some()
   }

   fn settings_form(&self) -> Element {
      let keys = setting_keys(&self.kind).unwrap_or_default();
      let mut elements = vec![choice_of("kind", "Kind", &self.kind, KINDS)];

      for (key, label) in FIELDS.into_iter().filter(|(key, _)| keys.contains(key)) {
         let value = self.fields.get(key).map(String::as_str).unwrap_or_default();
         let id = format!("{FIELD}{key}");
         elements.push(match key {
            "storage" => choice_of(&id, label, value, STORAGES),
            "of" => choice_of(&id, label, value, item_kinds()),
            _ => Element::line(id, label, value).with_hint("(the default)"),
         });
      }

      let drop = Element::check("drop", "Drop every entry's value of it", self.drops_values);
      elements.push(drop.with_tip("Without it a change the existing values do not fit is refused"));
      elements.push(buttons(
         "apply_row",
         [("apply", "Apply", "Change the parameter (checked by the compiler)")],
      ));
      Element::group(Kind::Scroll, "settings", elements)
         .growing()
         .when(!self.chosen.is_empty())
   }
}

impl Part for Parameters {
   fn id(&self) -> &'static str {
      "parameters"
   }

   fn title(&self) -> &'static str {
      "Parameters"
   }

   fn form(&self, _source: &Source, bestiary: &Bestiary) -> Element {
      let row = |own: &Json| {
         let name = text_of(own, "name");
         let is_saved = own.text("storage") == Some(SAVE_STORAGE);
         let mark = if is_saved { " (save)" } else { "" };
         let shown = format!("{name}: {}{mark}", text_of(own, "kind"));
         Row::new(name, [shown])
      };
      let rows = bestiary.items(ItemKind::Parameter).iter().map(row).collect();
      let list = vec![
         Element::text("parameters_label", "Parameters (every entry has each)"),
         Element::rows("parameters", &self.chosen, rows).growing(),
         buttons(
            "parameter_buttons",
            [
               ("add", "Add", "A new parameter"),
               ("rename", "Rename", "Every entry's value follows"),
               ("remove", "Remove", "With every entry's value of it"),
               ("up", "Up", ""),
               ("down", "Down", ""),
            ],
         ),
      ];
      Element::group(
         Kind::Split,
         "parameters_page",
         vec![
            Element::group(Kind::Column, "parameter_list", list).wide(LIST_WIDTH),
            self.settings_form(),
         ],
      )
   }

   fn input(&mut self, source: &mut Source, id: &str, input: Input) {
      match (id, input.text()) {
         ("parameters", Some(name)) => self.chosen = name.to_string(),
         ("kind", Some(kind)) => self.kind = kind.to_string(),
         ("drop", _) => self.drops_values = input.flag(),
         ("apply", _) => self.apply(source),
         ("add", _) => {
            let kind = choice_of("kind", "Kind:", KINDS[0], KINDS);
            let name = Element::line("name", "Name of the new parameter:", "");
            source
               .desk
               .ask(Ask::form(ADD, "Add parameter", "OK", vec![name, kind]));
         }
         ("rename", _) if self.chosen.is_empty() => source.explain("Rename parameter", "parameter"),
         ("rename", _) => {
            source
               .desk
               .ask_name(RENAME, "Rename parameter", "New name:", &self.chosen);
         }
         ("remove", _) => {
            self.on_chosen(source, "Remove parameter", |bestiary, name| {
               bestiary.remove_parameter(name)
            });
         }
         ("up" | "down", _) => {
            let by = if id == "up" { -1 } else { 1 };
            self.on_chosen(source, "Move parameter", |bestiary, name| {
               bestiary.move_parameter(name, by)
            });
         }
         (_, Some(text)) => {
            let known = id
               .strip_prefix(FIELD)
               .and_then(|key| FIELDS.iter().find(|(own, _)| *own == key));

            if let Some((key, _)) = known {
               self.fields.insert(key, text.to_string());
            }
         }
         _ => {}
      }
   }

   fn answer(&mut self, source: &mut Source, id: &str, answer: &Answer) {
      let Some(name) = answer.name("name") else {
         return;
      };
      let is_done = match id {
         ADD => {
            let kind = answer.value("kind").unwrap_or(KINDS[0]);
            source
               .run("Add parameter", |bestiary| {
                  bestiary.add_parameter(name, kind, Settings::new(), None)
               })
               .is_some()
         }
         RENAME => self.on_chosen(source, "Rename parameter", |bestiary, old| {
            bestiary.rename_parameter(old, name)
         }),
         _ => false,
      };

      if is_done {
         self.chosen = name.to_string();
      }
   }

   fn refresh(&mut self, _source: &Source, bestiary: &Bestiary) {
      keep_or_first(&mut self.chosen, &bestiary.names(ItemKind::Parameter));
      let now = Some((self.chosen.clone(), bestiary.document().edits()));

      if self.filled != now {
         self.fill(bestiary);
         self.filled = now;
      }
   }
}
