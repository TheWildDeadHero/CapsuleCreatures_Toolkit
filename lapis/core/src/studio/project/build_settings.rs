//! The Build settings tab: what the engine is built with for this game.

use std::collections::HashMap;

use super::desk::{Desk, Panel, row};
use crate::json::Json;
use crate::project::build_settings::{SETTINGS, Setting, WAIT_FIELDS, WAITCNT, WaitChoice, WaitField};
use crate::project::{self, SettingRow};
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind};

const HINT: &str = "Unchecked settings use the engine's default. A CMake cache variable of the same name (for example \
                    CAPSULE_VRAM_BUDGET_CYCLES) overrides every game's value.";

/// What the ids of a setting's check box, its value and a WAITCNT field start with; the name follows.
const USE: &str = "use:";
const VALUE: &str = "value:";
const FIELD: &str = "field:";

/// What a step of the arrows multiplies or divides a power of two by.
const POWER_STEP: i64 = 2;

/// What the WAITCNT fields are for.
const FIELD_LABELS: [(&str, &str); WAIT_FIELDS.len()] = [
   ("sram", "SRAM wait states"),
   ("ws0_first", "ROM (WS0) first access"),
   ("ws0_second", "ROM (WS0) sequential access"),
   ("ws1_first", "WS1 first access"),
   ("ws1_second", "WS1 sequential access"),
   ("ws2_first", "WS2 first access"),
   ("ws2_second", "WS2 sequential access"),
   ("phi", "PHI terminal output"),
   ("prefetch", "Prefetch buffer"),
];

/// The Build settings tab.
pub struct BuildSettingsPanel {
   desk: Desk,
   /// The values that settings had before they were unchecked: checking them again brings them back.
   remembered: HashMap<&'static str, String>,
}

/// A number after the user changed it. The arrows beside it step by one: then it goes to the next value the setting
/// takes.
fn stepped(setting: &Setting, old: i64, new: i64) -> i64 {
   let wanted = match new - old {
      1 if setting.is_power_of_two => old * POWER_STEP,
      -1 if setting.is_power_of_two => old / POWER_STEP,
      1 => old + setting.multiple,
      -1 => old - setting.multiple,
      _ => return new,
   };
   wanted.clamp(setting.lowest, setting.highest)
}

impl BuildSettingsPanel {
   /// The tab for a game.
   pub fn new(game: &GameRef) -> Self {
      Self {
         desk: Desk::new(game),
         remembered: HashMap::new(),
      }
   }

   fn rows(&self) -> Result<Vec<SettingRow>, String> {
      let Some(project) = self.desk.project() else {
         return Ok(Vec::new());
      };
      let rows = project::setting_rows(&project.data());
      rows.map_err(|refused| refused.message().to_string())
   }

   fn row_of(&self, key: &str) -> Option<SettingRow> {
      let rows = self.rows().ok()?;
      rows.into_iter().find(|row| row.setting.key == key)
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   /// The lines of a setting; without a row the manifest has to be mended by hand first.
   fn setting_lines(setting: &'static Setting, shown: Option<&SettingRow>) -> Vec<Element> {
      let key = setting.key;
      let is_given = shown.is_some_and(|row| row.is_given);
      let value = shown.map_or(setting.default, |row| row.value);
      let wrong = shown.and_then(|row| row.error.clone());
      let tip = wrong.unwrap_or_else(|| {
         format!(
            "Set {key} for this game (unchecked: engine default {})",
            setting.show(setting.default)
         )
      });
      let id = format!("{VALUE}{key}");
      let editor = if setting.is_hex {
         Element::line(id, "", setting.show(value))
      } else {
         let number = Element::number(id, "", value, setting.lowest, setting.highest);

         if setting.is_power_of_two {
            number.with_tip("A power of two (the arrows double and halve it)")
         } else {
            number
         }
      };
      let mut lines = vec![row(
         &format!("setting:{key}"),
         vec![
            Element::check(format!("{USE}{key}"), key, is_given)
               .with_tip(tip)
               .when(shown.is_some()),
            editor.when(is_given),
         ],
      )];

      if let Some(error) = shown.and_then(|row| row.error.as_deref()) {
         lines.push(Element::problem(format!("error:{key}"), error));
      }

      lines.push(Element::note(
         format!("about:{key}"),
         format!("{}. Default {}.", setting.text, setting.show(setting.default)),
      ));
      lines
   }

   fn field_choice(field: &WaitField, value: i64, is_given: bool) -> Element {
      let label = FIELD_LABELS.iter().find(|(name, _)| *name == field.name);
      let shown = |choice: &WaitChoice| match choice {
         WaitChoice::Cycles(1) => "1 cycle".to_string(),
         WaitChoice::Cycles(cycles) => format!("{cycles} cycles"),
         WaitChoice::Word(word) => (*word).to_string(),
      };
      Element::choice(
         format!("{FIELD}{}", field.name),
         label.map_or(field.name, |(_, label)| label),
         field.of(value).to_string(),
         field
            .choices
            .iter()
            .map(|choice| (choice.to_string(), shown(choice))),
      )
      .when(is_given)
   }

   // -- what the user does -------------------------------------------------------------------------------------------

   fn use_setting(&mut self, key: &str, is_used: bool) {
      let Some((shown, project)) = self.row_of(key).zip(self.desk.project()) else {
         return;
      };

      if is_used {
         let value = self.remembered.get(key).cloned().unwrap_or_else(|| shown.shown());
         self.set(key, &value);
      } else {
         self.remembered.insert(shown.setting.key, shown.shown());
         self.desk.attempt(&format!("Use the default {key}"), || {
            project::clear_setting(&project, key)
         });
      }
   }

   fn change(&mut self, key: &str, typed: &str) {
      let typed = typed.trim();
      let Some(shown) = self.row_of(key).filter(|row| row.is_given) else {
         return;
      };

      if typed == shown.shown() || typed == shown.value.to_string() {
         return;
      }

      match typed.parse::<i64>() {
         Ok(number) if !shown.setting.is_hex => {
            let value = stepped(shown.setting, shown.value, number);
            self.set(key, &value.to_string());
         }
         _ => self.set(key, typed),
      }
   }

   fn set(&mut self, key: &str, value: &str) {
      if let Some(project) = self.desk.project() {
         let value: Json = value.into();
         self.desk.attempt(&format!("Set {key}"), || {
            project::set_setting(&project, key, &value)
         });
      }
   }

   fn set_field(&mut self, name: &str, chosen: &str) {
      let field = WAIT_FIELDS.iter().find(|field| field.name == name);
      let choice = field.and_then(|field| {
         let mut choices = field.choices.iter();
         choices.find(|choice| choice.to_string() == chosen)
      });

      if let Some((choice, project)) = choice.zip(self.desk.project()) {
         self.desk.attempt(&format!("Set WAITCNT {name}"), || {
            project::set_wait_fields(&project, &[(name.to_string(), choice.json())])
         });
      }
   }
}

impl Panel for BuildSettingsPanel {
   fn id(&self) -> &'static str {
      "build"
   }

   fn title(&self) -> &'static str {
      "Build settings"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let rows = self.rows();
      let row_of = |key: &str| {
         let mut rows = rows.iter().flatten();
         rows.find(|row| row.setting.key == key)
      };
      let mut lines = vec![
         Element::heading("title", "Runtime build settings"),
         Element::note("hint", HINT),
      ];
      lines.extend(
         SETTINGS
            .iter()
            .flat_map(|setting| Self::setting_lines(setting, row_of(setting.key))),
      );

      let wait_states = row_of(WAITCNT);
      let value = wait_states.map_or(0, |row| row.value);
      let is_given = wait_states.is_some_and(|row| row.is_given);
      let fields = WAIT_FIELDS
         .iter()
         .map(|field| Self::field_choice(field, value, is_given));
      lines.push(Element::section(
         "fields",
         "WAITCNT fields (GBA)",
         true,
         fields.collect(),
      ));

      match &rows {
         Err(problem) => lines.push(Element::problem("problem", format!("error: {problem}"))),
         Ok(_) => {
            let project = self.desk.project();
            let problems = project.map(|project| project::setting_problems(&project.data()));

            for (i, problem) in problems.unwrap_or_default().into_iter().enumerate() {
               let text = format!("{}: {}", problem.severity(), problem.message);
               lines.push(Element::problem(format!("problem:{i}"), text));
            }
         }
      }

      Element::group(Kind::Scroll, "build_settings", lines)
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default();

      if let Some(key) = id.strip_prefix(USE) {
         self.use_setting(key, input.flag());
      } else if let Some(key) = id.strip_prefix(VALUE) {
         self.change(key, text);
      } else if let Some(name) = id.strip_prefix(FIELD) {
         self.set_field(name, text);
      }
   }
}
