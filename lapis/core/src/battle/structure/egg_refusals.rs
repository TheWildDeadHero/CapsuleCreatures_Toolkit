//! The parts of a battle that refuse eggs unless they say otherwise, and what happens to eggs that come from another
//! game.

use super::nursery_rules::{NURSERY_FIELDS, NurseryRow};
use super::{listed, set_or_remove};
use crate::battle::project::BattleProject;
use crate::battle::renames::records_of;
use crate::compilers::battle::nursery::{
   ALLOW_EGGS, DEFAULT_EGG_NAME, EGG_KEYS, TRANSFER_EGGS, TRANSFER_EGGS_KEY,
};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The sections that take or refuse eggs as a whole, and what they are called.
const SECTIONS: [(&str, &str); 4] = [
   ("rules", "battle setup"),
   ("recruit", "recruitment"),
   ("lead", "encounter lead"),
   ("transformation", "transformation"),
];

/// The sections that need not be there to take eggs.
const CREATED_SECTIONS: [&str; 2] = ["rules", "lead"];

/// The lists each entry of which takes or refuses eggs, and what an entry is called.
const LISTS: [(&str, &str); 4] = [
   ("field_actions", "field action"),
   ("items", "item"),
   ("combine_methods", "combination method"),
   ("step_effects", "step effect"),
];

/// What can take eggs, by the key of its section or list.
pub fn egg_systems() -> impl Iterator<Item = &'static str> {
   SECTIONS.into_iter().chain(LISTS).map(|(key, _)| key)
}

/// Whether an entry has to be named to tell whether a system takes eggs.
pub fn is_egg_list(system: &str) -> bool {
   LISTS.iter().any(|(key, _)| *key == system)
}

/// Something that takes or refuses eggs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EggRefusal {
   /// The key of its section or list.
   pub system: &'static str,
   /// What it is called.
   pub title: &'static str,
   /// The entry; empty for a section.
   pub name: String,
   /// Whether it takes eggs.
   pub takes_eggs: bool,
}

fn takes_eggs(holder: &Json) -> bool {
   holder.get(ALLOW_EGGS).and_then(Json::as_bool) == Some(true)
}

impl BattleProject {
   /// Everything that takes or refuses eggs.
   pub fn egg_refusals(&self) -> Vec<EggRefusal> {
      let mut found = Vec::new();

      for (system, title) in SECTIONS {
         let section = self.value(system);
         let section = section.as_deref().filter(|section| section.as_object().is_some());

         if section.is_some() || CREATED_SECTIONS.contains(&system) {
            found.push(EggRefusal {
               system,
               title,
               name: String::new(),
               takes_eggs: section.is_some_and(takes_eggs),
            });
         }
      }

      for (system, title) in LISTS {
         for entry in self.list(system).iter() {
            if let Some(name) = entry.text("name") {
               found.push(EggRefusal {
                  system,
                  title,
                  name: name.to_string(),
                  takes_eggs: takes_eggs(entry),
               });
            }
         }
      }

      found
   }

   /// Whether a section of the structure takes eggs as a whole.
   pub fn section_takes_eggs(&self, system: &str) -> bool {
      self.value(system).is_some_and(|section| takes_eggs(&section))
   }

   /// Sets whether a section, or an entry of a list, takes eggs.
   pub fn set_egg_refusal(&self, system: &str, name: &str, takes: bool) -> Outcome<()> {
      let title = |all: &[(&'static str, &'static str)]| {
         let found = all.iter().find(|(key, _)| *key == system);
         found.map(|(_, title)| *title)
      };
      let flag = takes.then_some(Json::Bool(true));

      if let Some(title) = title(&SECTIONS) {
         let is_there = self
            .value(system)
            .is_some_and(|section| section.as_object().is_some());

         if !is_there && !takes {
            return Ok(());
         }

         if !is_there && !CREATED_SECTIONS.contains(&system) {
            refuse!("the structure states no {system} section ({title})");
         }

         return self.guarded(|| {
            self.amend(system, |data| {
               set_or_remove(data.object_or_new(system), ALLOW_EGGS, flag)
            });
            Ok(())
         });
      }

      let Some(title) = title(&LISTS) else {
         refuse!(
            "no egg refusal on {} (systems: {})",
            repr_text(system),
            egg_systems().collect::<Vec<_>>().join(", ")
         );
      };
      let is_entry = |entry: &Json| entry.text("name") == Some(name);

      if !self.list(system).iter().any(is_entry) {
         refuse!("no {title} {}", repr_text(name));
      }

      self.guarded(|| {
         self.amend(system, |data| {
            if let Some(entry) = records_of(data, system).find(|entry| is_entry(entry)) {
               set_or_remove(entry, ALLOW_EGGS, flag);
            }
         });
         Ok(())
      })
   }

   /// What happens to an egg from another game when the record has no role for it.
   pub fn transferred_eggs(&self) -> &'static str {
      let rule = self.value(TRANSFER_EGGS_KEY);
      let rule = rule.as_deref().and_then(Json::as_text);
      let known = TRANSFER_EGGS.into_iter().find(|own| Some(*own) == rule);
      known.unwrap_or(TRANSFER_EGGS[0])
   }

   /// Sets it.
   pub fn set_transferred_eggs(&self, rule: &str) -> Outcome<()> {
      if !TRANSFER_EGGS.contains(&rule) {
         refuse!("transfer_eggs: one of {}", TRANSFER_EGGS.join(", "));
      }

      self.guarded(|| {
         self.structure().amend(|structure| {
            let rule = (rule != TRANSFER_EGGS[0]).then(|| rule.into());
            set_or_remove(structure, TRANSFER_EGGS_KEY, rule);
         });
         Ok(())
      })
   }

   /// The rules for eggs, the nurseries and the refusals in lines.
   pub fn nursery_lines(&self) -> Vec<String> {
      let mut lines = Vec::new();

      match self.eggs() {
         None => lines.push("eggs: none".to_string()),
         Some(eggs) => {
            let shown = |key: &str| {
               let empty = if key == "name" { DEFAULT_EGG_NAME } else { "-" };
               let value = eggs.text(key).filter(|value| !value.is_empty());
               format!("{key} {}", value.unwrap_or(empty))
            };
            let methods = self.egg_methods();
            let methods = methods
               .iter()
               .map(|(name, steps)| format!("{name} ({steps} steps a cycle)"));
            lines.push(format!("eggs: {}", EGG_KEYS.map(shown).join(", ")));
            lines.push(format!("egg methods: {}", listed(&methods.collect::<Vec<_>>())));
         }
      }

      let names = self.nursery_names();

      if names.is_empty() {
         lines.push("nursery: none".to_string());
      }

      for row in names.iter().filter_map(|name| self.nursery_row(Some(name))) {
         let title = if self.has_named_nurseries() {
            format!("nursery {}", row.name)
         } else {
            "nursery".to_string()
         };
         lines.push(format!("{title}: {}", fields_text(&row)));
      }

      let refusals = self.egg_refusals().into_iter().map(|refusal| {
         let holder = format!("{} {}", refusal.title, refusal.name);
         let does = if refusal.takes_eggs { "takes" } else { "refuses" };
         format!("{} {does} eggs", holder.trim())
      });
      let refusals: Vec<String> = refusals.collect();
      lines.push(format!("refusals: {}", refusals.join("; ")));
      lines.push(format!("transferred eggs: {}", self.transferred_eggs()));
      lines
   }
}

/// The values of a nursery in a line.
fn fields_text(row: &NurseryRow) -> String {
   let shown = |value: &Json| match value {
      Json::Bool(value) => value.to_string(),
      value => plain(value),
   };
   let values = [
      shown(&row.slots),
      row.method.clone(),
      row.check.clone(),
      shown(&row.odds_scale),
      row.gain.text(),
      row.fee.text(),
   ];
   let fields = NURSERY_FIELDS.iter().zip(values);
   let fields: Vec<String> = fields.map(|(key, value)| format!("{key} {value}")).collect();
   fields.join(", ")
}
