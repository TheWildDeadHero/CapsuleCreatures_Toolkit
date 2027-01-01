//! What a record of some values becomes: its computed roles, and the record after it was sent to this game.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use crate::battle::project::BattleProject;
use crate::compilers::battle::common::{default_page, name_of, number};
use crate::compilers::battle::compiling::{CompileOptions, compile_battle};
use crate::compilers::battle::progression::{DERIVED, kind_of, role_inputs};
use crate::compilers::battle::record_transfer::flag_names;
use crate::compilers::battle::transfer::{compile_transfer, stat_transfers};
use crate::compilers::battle::{CompiledBattle, layout::Layout};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The role with a record's species.
const SPECIES_ROLE: &str = "species_key";

/// How messages name a battle whose record is sent.
const PLACE: &str = "preview";

/// How a computed role is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DerivedState {
   /// From the record.
   Stored,
   /// Computed each time: the role says so.
   Unstored,
   /// Computed each time: the layout leaves the engine's role out.
   NotHeld,
}

impl DerivedState {
   /// Its words.
   pub fn word(self) -> &'static str {
      match self {
         Self::Stored => "stored",
         Self::Unstored => "unstored",
         Self::NotHeld => "not held",
      }
   }

   fn of(layout: &Layout, role: &str) -> Self {
      if layout.role(role).is_some() {
         Self::Stored
      } else if layout.is_unstored(role) {
         Self::Unstored
      } else {
         Self::NotHeld
      }
   }
}

/// A computed role of a record.
#[derive(Clone, Debug, PartialEq)]
pub struct DerivedRow {
   /// The place of its entry in the generation.
   pub index: usize,
   /// The role.
   pub role: String,
   /// Its expression.
   pub expression: String,
   /// How it is read.
   pub state: DerivedState,
   /// What reading it gives.
   pub value: Json,
   /// What the engine writes into a stored one.
   pub rederived: Option<Json>,
}

/// A record after it was sent to this game.
#[derive(Clone, Debug, PartialEq)]
pub struct TransferPreview {
   /// The record.
   pub record: Json,
   /// The record before its computed roles are computed again.
   pub plain: Json,
   /// What the sender sent.
   pub sent: Json,
   /// What happened to it.
   pub flags: Vec<&'static str>,
   /// The roles it held.
   pub received: Vec<String>,
   /// The computed roles that were computed again.
   pub rederived: Vec<String>,
   /// The bytes it travelled in.
   pub bytes: usize,
}

/// A record's value as shown.
pub fn value_text(value: &Json) -> String {
   match value {
      Json::Object(values) => {
         let values: Vec<String> = values
            .iter()
            .map(|(name, value)| format!("{name} {}", plain(value)))
            .collect();
         values.join(" ")
      }
      Json::Array(values) => values.iter().map(plain).collect::<Vec<String>>().join(" "),
      Json::Null => String::new(),
      value => plain(value),
   }
}

/// The entries of the generation that compute a role, with their places.
fn derived_entries(battle: &CompiledBattle) -> impl Iterator<Item = (usize, &Json)> {
   let entries = battle.generation.entries.iter().enumerate();
   entries.filter(|(_, entry)| kind_of(entry) == DERIVED)
}

fn role_of(entry: &Json) -> &str {
   entry.text("role").unwrap_or_default()
}

/// A record of some values and a species.
fn record_of(battle: &CompiledBattle, species: Option<&str>, values: &[(String, i64)]) -> Outcome<Json> {
   let mut record = Json::object([]);

   for (role, value) in values {
      record.set(role, *value);
   }

   if let Some(name) = species {
      let Some(species) = battle.species.iter().find(|own| name_of(own) == name) else {
         refuse!("no species {}", repr_text(name));
      };
      record.set(SPECIES_ROLE, number(species, "key"));
   }

   Ok(record)
}

/// Lines for the computed roles of a record.
pub fn derived_lines(rows: &[DerivedRow]) -> Vec<String> {
   let line = |row: &DerivedRow| {
      let written = row.rederived.as_ref().filter(|written| **written != row.value);
      let written = written.map(|written| format!(" (rederive() writes {})", value_text(written)));
      format!(
         "{} {} ({}): {}{}",
         row.index,
         row.role,
         row.state.word(),
         value_text(&row.value),
         written.unwrap_or_default()
      )
   };
   rows.iter().map(line).collect()
}

impl TransferPreview {
   /// The record in lines.
   pub fn lines(&self) -> Vec<String> {
      let mut lines = vec![
         format!(
            "{} transfer bytes; flags: {}",
            self.bytes,
            super::listed(&self.flags)
         ),
         format!("re-derived: {}", super::listed(&self.rederived)),
      ];
      let values = self.record.as_object().into_iter().flatten();
      lines.extend(values.map(|(role, value)| format!("{role} {}", value_text(value))));
      lines
   }
}

impl BattleProject {
   /// The roles the computed ones read, in record order: what a preview asks for besides the species.
   pub fn preview_roles(&self) -> Vec<String> {
      let Ok(battle) = self.compile(None) else {
         return Vec::new();
      };
      let formulas = derived_entries(&battle).filter_map(|(_, entry)| battle.generation.formula(entry));
      let used: Vec<&String> = formulas.flat_map(|formula| &formula.used).collect();
      let mut roles: Vec<String> = Vec::new();

      for (name, input) in role_inputs(&battle.layout) {
         if used.contains(&&name) && !roles.contains(&input.role) && input.role != SPECIES_ROLE {
            roles.push(input.role);
         }
      }

      roles
   }

   /// Every computed role of a record: what reading it gives and what the engine writes. Roles without a value are 0.
   pub fn derived_rows(&self, species: Option<&str>, values: &[(String, i64)]) -> Outcome<Vec<DerivedRow>> {
      let battle = self.compiled_for_preview()?;
      let record = record_of(&battle, species, values)?;
      let read = battle.derived_values(&record)?;
      let written = battle.rederive(&record, &[])?;
      let row = |(index, entry): (usize, &Json)| {
         let role = role_of(entry);
         let state = DerivedState::of(&battle.layout, role);
         let formula = battle.generation.formula(entry);
         DerivedRow {
            index,
            role: role.to_string(),
            expression: formula.map(|formula| formula.text.clone()).unwrap_or_default(),
            state,
            value: read.get(role).cloned().unwrap_or_default(),
            rederived: written
               .get(role)
               .filter(|_| state == DerivedState::Stored)
               .cloned(),
         }
      };
      Ok(derived_entries(&battle).map(row).collect())
   }

   /// A record another battle sends, as this one keeps it; without a sender this battle sends it itself. Values for
   /// roles the sender does not hold are left out.
   pub fn transfer_preview(
      &self,
      species: Option<&str>,
      values: &[(String, i64)],
      sender: Option<&Path>,
   ) -> Outcome<TransferPreview> {
      let battle = self.compiled_for_preview()?;
      let from = match sender {
         None => battle.clone(),
         Some(path) => compiled_sender(path)?,
      };
      let table =
         |battle: &CompiledBattle| compile_transfer(&battle.layout, &stat_transfers(&battle.stats), PLACE);
      let (sending, receiving) = (table(&from)?, table(&battle)?);
      let mut sent = record_of(&from, species, values)?;

      if let Some(values) = sent.as_object_mut() {
         values.retain(|role, _| from.layout.role(role).is_some());
      }

      let data = sending.export_record(&sent)?;
      let plain = receiving.import_record(&data)?.record;
      let imported = battle.import_rederived(&receiving, &data)?;
      let computed = derived_entries(&battle).map(|(_, entry)| role_of(entry).to_string());
      let is_computed = |role: &String| !imported.received.contains(role) && imported.record.has(role);
      Ok(TransferPreview {
         rederived: computed.filter(is_computed).collect(),
         flags: flag_names(imported.flags),
         record: imported.record,
         received: imported.received,
         bytes: data.len(),
         plain,
         sent,
      })
   }
}

/// Another game's battle, compiled from its files.
fn compiled_sender(path: &Path) -> Outcome<Rc<CompiledBattle>> {
   let options = CompileOptions {
      sources: &HashMap::new(),
      page: default_page()?,
      platform: None,
      scripts: None,
   };
   let compiled = compile_battle(path, &options, &mut Vec::new());
   compiled.map(Rc::new).map_err(|problem| {
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      StudioError::new(format!("the sending battle data {name}: {}", problem.message()))
   })
}
