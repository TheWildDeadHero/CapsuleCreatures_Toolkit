//! The Encounters tab: the world's encounter settings, each map's tables and the shared ones, and how often every
//! entry comes up while chosen conditions hold.

mod parts;

use std::rc::Rc;

use super::shown_map::{FOLLOW, ShownMap};
use crate::compilers::manifest_paths::relative_to_folder;
use crate::compilers::world::rules::vehicle_names;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::map_contents::encounters::{
   self as encounters, DEFAULT_RATE, EntryFields, Kind as NameKind, MAX_SLOTS, TableChange, Vehicles,
};
use crate::python_text::{DECIMAL, stripped, whole_number};
use crate::studio::GameRef;
use crate::studio::form::{Element, Input};
use crate::studio::page::{Answer, Ask};
use crate::studio::worlds::{Desk, Panel, choice_of};
use crate::worlds::{Diagnostic, World};
use crate::{refuse, studio::form::Row};

/// Key of the shared tables in the list of files; no map is called so.
const SHARED: &str = "\u{0}shared";

/// Level and weight of a new entry.
const NEW_LEVEL: i64 = 5;
const NEW_WEIGHT: i64 = 10;

/// The trigger of the methods that steps start.
const STEP: &str = encounters::TRIGGERS[0];

/// Titles of the entries' columns, which also name the steps that change them.
const ENTRY_COLUMNS: [&str; 7] = [
   "Species",
   "Levels",
   "Weight",
   "Requires",
   "Excludes",
   "Modifiers",
   "Share",
];

/// Ids of the questions.
const ADD_METHOD: &str = "add_method";
const EDIT_METHOD: &str = "edit_method";
const ADD_CONDITION: &str = "add_condition";
const RENAME_METHOD: &str = "rename_method";
const RENAME_CONDITION: &str = "rename_condition";
const RENAME_SHARED: &str = "rename_shared";
const ADD_SHARED: &str = "add_shared";
const LINK_SHARED: &str = "link_shared";
const REPLACE_ENTRIES: &str = "replace_entries";
const BATTLE: &str = "battle";

/// Starts the ids of the movement modes in the question about a method.
const VEHICLE_PREFIX: &str = "vehicle:";

/// What is read from the world's files, kept until one changes.
#[derive(Default)]
struct Known {
   /// The revisions and the file it was read for.
   key: String,
   /// The line about the battle data.
   battle: String,
   species: Vec<String>,
   files: Vec<Row>,
   problems: Vec<Diagnostic>,
}

/// The Encounters tab.
pub struct EncountersPanel {
   desk: Desk,
   map: ShownMap,
   /// Whether the shared tables are shown in place of a map's.
   is_shared: bool,
   method: Option<String>,
   condition: Option<String>,
   table: usize,
   entry: Option<usize>,
   /// The conditions the shares are for.
   active: Vec<String>,
   known: Known,
   /// The shared table that waits for the user's word that it may replace the entries.
   shared: Option<String>,
}

/// A table with its file and place.
struct Chosen {
   document: DocumentRef,
   index: i64,
   table: Json,
}

/// A rate as its field shows it.
fn rate_text(rate: Option<&Json>) -> String {
   match rate {
      None | Some(Json::Null) => String::new(),
      Some(Json::Array(parts)) if parts.len() == 2 => format!("{}/{}", plain(&parts[0]), plain(&parts[1])),
      Some(rate) => plain(rate),
   }
}

/// Reads levels: "5" or "3-5".
fn read_levels(text: &str) -> Outcome<Json> {
   let compact = text.replace(' ', "");
   let number = |text: &str| whole_number(text, DECIMAL).and_then(|number| i64::try_from(number).ok());
   let levels = match compact.split_once('-') {
      Some((lowest, highest)) => number(lowest)
         .zip(number(highest))
         .map(|(lowest, highest)| Json::array([lowest, highest])),
      None => number(&compact).map(Json::from),
   };
   let Some(levels) = levels else {
      refuse!("levels look like 5 or 3-5, got {}", crate::json::repr_text(text));
   };
   Ok(levels)
}

/// Reads names between commas.
fn read_names(text: &str) -> Vec<String> {
   let names = text.split(',').map(stripped).filter(|name| !name.is_empty());
   names.map(str::to_string).collect()
}

/// Reads what was typed into a cell of the entries.
fn entry_fields(column: usize, text: &str) -> Outcome<EntryFields> {
   let mut fields = EntryFields::default();

   match column {
      0 => fields.species = Some(text.to_string()),
      1 => fields.levels = Some(read_levels(text)?),
      2 => {
         let weight = whole_number(text, DECIMAL).and_then(|weight| i64::try_from(weight).ok());
         let Some(weight) = weight else {
            refuse!(
               "invalid literal for int() with base 10: {}",
               crate::json::repr_text(text)
            );
         };
         fields.weight = Some(weight);
      }
      3 => fields.requires = Some(read_names(text)),
      4 => fields.excludes = Some(read_names(text)),
      _ => fields.modifiers = Some(encounters::parse_modifiers(text)?),
   }

   Ok(fields)
}

impl EncountersPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         map: ShownMap::default(),
         is_shared: false,
         method: None,
         condition: None,
         table: 0,
         entry: None,
         active: Vec::new(),
         known: Known::default(),
         shared: None,
      }
   }

   /// The map shown; none while the shared tables are.
   fn shown_map(&self) -> Option<&str> {
      self.map.name.as_deref().filter(|_| !self.is_shared)
   }

   /// The file shown, if it exists.
   fn file(&self) -> Option<DocumentRef> {
      let world = &self.desk.world;
      match self.shown_map() {
         Some(map) => encounters::map_document(world, map),
         None => encounters::shared_document(world),
      }
      .ok()?
   }

   fn chosen(&self) -> Option<Chosen> {
      let document = self.file()?;
      let table = encounters::tables(&document.data()).get(self.table)?.clone();
      Some(Chosen {
         document,
         index: self.table as i64,
         table,
      })
   }

   /// The table chosen, for an action that needs one.
   fn chosen_for(&mut self, action: &str) -> Option<Chosen> {
      let chosen = self.chosen();

      if chosen.is_none() {
         self.desk.explain(action, "table");
      }

      chosen
   }

   /// The shared table's name chosen, for an action that needs one.
   fn shared_for(&mut self, action: &str) -> Option<String> {
      let chosen = self.chosen().filter(|chosen| chosen.table.has("name"));

      if chosen.is_none() {
         self.desk.explain(action, "shared table");
      }

      chosen.and_then(|chosen| chosen.table.get("name").map(plain))
   }

   /// The entry chosen; none for a table that uses a shared one.
   fn entry_for(&mut self, action: &str) -> Option<(Chosen, i64)> {
      let chosen = self.chosen().filter(|chosen| !chosen.table.has("table"));
      let found = chosen.and_then(|chosen| {
         let count = encounters::entry_count(&chosen.table);
         let entry = self.entry.filter(|entry| *entry < count)?;
         Some((chosen, entry as i64))
      });

      if found.is_none() {
         self.desk.explain(action, "entry");
      }

      found
   }

   fn change(
      &mut self,
      label: &str,
      file: &DocumentRef,
      change: impl FnOnce(&mut Json) -> Outcome<()>,
   ) -> bool {
      self.desk.step(label, file, || file.edit(label, change)).is_some()
   }

   fn show_file(&mut self, key: &str) {
      self.is_shared = key == SHARED;

      if !self.is_shared {
         self.map.choose(key, &self.desk.game);
      }

      self.entry = None;
   }

   // -- the world's settings ------------------------------------------------------------------------------------------

   fn ask_method(&mut self) {
      let triggers = [
         (STEP, "step (arriving on an encounter cell)"),
         (
            encounters::TRIGGERS[1],
            "script (game code: a lure, a search, ...)",
         ),
      ];
      self.desk.ask(Ask::form(
         ADD_METHOD,
         "Add method",
         "OK",
         vec![
            Element::line("name", "Method name (e.g. walk, swim, lure):", ""),
            Element::choice("trigger", "Rolled by:", STEP, triggers),
         ],
      ));
   }

   fn ask_method_change(&mut self) {
      let world = self.desk.world.file().data();
      let methods = encounters::methods(&world);
      let is_chosen = |method: &&Json| method.get("name").map(plain) == self.method;
      let Some(method) = methods.iter().find(is_chosen).filter(|_| self.method.is_some()) else {
         drop(world);
         self.desk.say("Pick a method first");
         return;
      };
      let classes = vehicle_names(&world);
      let own: Vec<String> = method.entries("vehicles").iter().map(plain).collect();
      let is_ticked = |class: &String| own.is_empty() || own.contains(class);
      let mut elements = vec![choice_of(
         "trigger",
         "Rolled by",
         &encounters::trigger_of(method),
         encounters::TRIGGERS,
      )];
      elements.push(Element::text("classes", "Vehicle classes"));
      elements.extend(
         classes
            .iter()
            .map(|class| Element::check(format!("{VEHICLE_PREFIX}{class}"), class, is_ticked(class))),
      );
      drop(world);
      let title = format!("Method {}", self.method.as_deref().unwrap_or_default());
      self.desk.ask(Ask::form(EDIT_METHOD, &title, "OK", elements));
   }

   fn change_method(&mut self, answer: &Answer) {
      let (Some(name), Some(trigger), Some(ticked)) = (
         self.method.clone(),
         answer.value("trigger"),
         answer.ticked(VEHICLE_PREFIX),
      ) else {
         return;
      };
      let classes = vehicle_names(&self.desk.world.file().data());
      let chosen: Vec<String> = classes
         .iter()
         .filter(|class| ticked.contains(class))
         .cloned()
         .collect();
      let vehicles = match trigger != STEP || chosen.len() == classes.len() {
         true => Vehicles::All,
         false => Vehicles::Named(&chosen),
      };
      self.desk.edit("Method", |world| {
         encounters::set_method(world, &name, Some(trigger), vehicles)
      });
   }

   /// The method or condition chosen; says to pick one otherwise.
   fn name_of(&mut self, kind: NameKind) -> Option<String> {
      let name = match kind {
         NameKind::Method => self.method.clone(),
         _ => self.condition.clone(),
      };

      if name.is_none() {
         self.desk.say(format!("Pick a {} first", kind.text()));
      }

      name
   }

   fn ask_rename(&mut self, id: &str, kind: NameKind) {
      if let Some(old) = self.name_of(kind) {
         let title = format!("Rename {}", kind.text());
         self
            .desk
            .ask_name(id, &title, &format!("New name for {old}:"), &old);
      }
   }

   fn rename(&mut self, kind: NameKind, old: Option<String>, new: &str) {
      let world = Rc::clone(&self.desk.world);
      let Some(old) = old.filter(|old| old != new) else {
         return;
      };
      let renamed = self
         .desk
         .attempt("Encounters", || encounters::rename(&world, kind, &old, new));

      if renamed.is_some() {
         match kind {
            NameKind::Method => self.method = Some(new.to_string()),
            NameKind::Condition => {
               self.condition = Some(new.to_string());
               self
                  .active
                  .iter_mut()
                  .filter(|name| **name == old)
                  .for_each(|name| *name = new.to_string());
            }
            NameKind::Shared => {}
         }
      }
   }

   fn remove(&mut self, kind: NameKind, name: Option<String>) {
      let world = Rc::clone(&self.desk.world);

      if let Some(name) = name {
         self
            .desk
            .attempt("Encounters", || encounters::remove(&world, kind, &name));
      }
   }

   // -- tables ---------------------------------------------------------------------------------------------------------

   /// Takes a field of the chosen table.
   fn change_table(&mut self, id: &str, input: &Input) {
      let Some(chosen) = self.chosen() else {
         return;
      };
      let table = &chosen.table;
      let text = stripped(input.text().unwrap_or_default());

      if table.has("name") {
         if id == "rate" && !text.is_empty() && text != rate_text(table.get("rate")) {
            let index = chosen.index;
            self.change("Rate", &chosen.document, |file| {
               encounters::set_shared_rate(file, index, text.into())
            });
         }

         return;
      }

      let mut change = TableChange::default();
      let is_other = match id {
         "slot" => {
            change.slot = input.number();
            change.slot.map(Json::from).as_ref() != table.get("slot")
         }
         "method" => {
            change.method = Some(text.to_string());
            table.text("method") != Some(text)
         }
         "label" => {
            change.label = Some(text.to_string());
            encounters::label(table) != text
         }
         _ => {
            change.rate = Some((!text.is_empty()).then(|| text.into()));
            rate_text(table.get("rate")) != text
         }
      };

      if is_other {
         self.change("Table", &chosen.document, |file| {
            encounters::set_table(file, chosen.index, &change)
         });
      }
   }

   /// Adds a table on the first free slot, one with encounter cells if there is one.
   fn add_table(&mut self) {
      let Some(map) = self.shown_map().map(str::to_string) else {
         self.desk.explain("Add table", "map");
         return;
      };
      let world = Rc::clone(&self.desk.world);
      let method = self
         .chosen()
         .and_then(|chosen| chosen.table.text("method").map(str::to_string))
         .or_else(|| encounters::method_names(&world.file().data()).into_iter().next())
         .unwrap_or_default();
      let used: Vec<i64> = self.file().map_or_else(Vec::new, |file| {
         let data = file.data();
         let own = encounters::tables(&data)
            .iter()
            .filter(|table| table.text("method") == Some(&method));
         own.filter_map(|table| table.integer("slot")).collect()
      });
      let Some(cells) = self.desk.attempt("Add table", || {
         Ok(encounters::slot_cells(&world.map(&map)?.data()))
      }) else {
         return;
      };
      let slots = cells.keys().copied().chain(0..MAX_SLOTS);
      let Some(slot) = slots.into_iter().find(|slot| !used.contains(slot)) else {
         self.desk.say(format!("Every slot has a {method} table"));
         return;
      };
      let Some(file) = self
         .desk
         .attempt("Add table", || encounters::map_document_or_new(&world, &map))
      else {
         return;
      };
      let added = self.desk.step("Add table", &file, || {
         file.edit("Add table", |file| {
            encounters::add_table(file, slot, &method, Some(DEFAULT_RATE.into()), None, None)
         })
      });
      self.table = added.unwrap_or(self.table);
      self.entry = None;
   }

   fn ask_shared(&mut self) {
      let shared = encounters::shared_document(&self.desk.world).ok().flatten();
      let names: Vec<String> = shared.map_or_else(Vec::new, |shared| {
         let data = shared.data();
         let names = encounters::tables(&data)
            .iter()
            .filter_map(|table| table.get("name"));
         names.map(plain).collect()
      });
      let Some((_, first)) = self.chosen().zip(names.first().cloned()) else {
         self
            .desk
            .say("Pick a table, and add shared tables first (Shared tables in the list)");
         return;
      };
      let elements = vec![choice_of("name", "Shared table:", &first, names)];
      self
         .desk
         .ask(Ask::form(LINK_SHARED, "Use shared table", "OK", elements));
   }

   /// Lets the chosen table roll a shared one's entries. Entries of its own are only replaced once the user agreed.
   fn link_shared(&mut self, name: &str) {
      let Some(chosen) = self.chosen_for("Use shared table") else {
         return;
      };

      if encounters::entry_count(&chosen.table) > 0 {
         const TEXT: &str = "This table's own entries are replaced (Undo brings them back).";
         self.shared = Some(name.to_string());
         self.desk.ask(Ask::form(
            REPLACE_ENTRIES,
            "Use shared table",
            "Yes",
            vec![Element::text("text", TEXT)],
         ));
      } else {
         self.replace_entries(&chosen, name);
      }
   }

   fn replace_entries(&mut self, chosen: &Chosen, name: &str) {
      self.change("Use shared table", &chosen.document, |file| {
         encounters::link_shared(file, chosen.index, name)
      });
   }

   fn unlink_shared(&mut self) {
      let Some(chosen) = self.chosen().filter(|chosen| chosen.table.has("table")) else {
         self.desk.say("Pick a table that uses a shared table");
         return;
      };
      let world = Rc::clone(&self.desk.world);
      self.desk.step("Copy shared table", &chosen.document, || {
         encounters::unlink_shared(&world, &chosen.document, chosen.index)
      });
   }

   fn add_shared(&mut self, name: &str) {
      let world = Rc::clone(&self.desk.world);
      let Some(file) = self
         .desk
         .attempt("Add shared table", || encounters::shared_document_or_new(&world))
      else {
         return;
      };
      let added = self.desk.step("Add shared table", &file, || {
         file.edit("Add shared table", |file| {
            encounters::add_shared(file, name, DEFAULT_RATE.into())
         })
      });
      self.table = added.unwrap_or(self.table);
      self.entry = None;
   }

   // -- entries --------------------------------------------------------------------------------------------------------

   fn add_entry(&mut self) {
      let Some(chosen) = self.chosen() else {
         self.desk.say("Pick or add a table first");
         return;
      };

      if let Some(shared) = chosen.table.get("table") {
         self.desk.say(format!(
            "This table rolls the shared table {}: edit that one (Shared tables), or Copy shared here",
            plain(shared)
         ));
         return;
      }

      let Some(species) = self.known.species.first().cloned() else {
         self
            .desk
            .say("Name the world's battle data first (Battle data...): entries name its species");
         return;
      };
      let fields = EntryFields {
         species: Some(species),
         levels: Some(NEW_LEVEL.into()),
         weight: Some(NEW_WEIGHT),
         ..EntryFields::default()
      };
      let mut place = None;
      let is_added = self.change("Add entry", &chosen.document, |file| {
         place = Some(encounters::add_entry(file, chosen.index, &fields)?);
         Ok(())
      });
      self.entry = place.filter(|_| is_added).or(self.entry);
   }

   fn change_entry(&mut self, row: &str, column: usize, text: &str) {
      let (Some(chosen), Ok(entry)) = (self.chosen(), row.parse::<usize>()) else {
         return;
      };

      let is_there = entry < encounters::entry_count(&chosen.table);

      if chosen.table.has("table") || !is_there || column + 1 >= ENTRY_COLUMNS.len() {
         return;
      }

      match entry_fields(column, stripped(text)) {
         Ok(fields) => {
            self.change(ENTRY_COLUMNS[column], &chosen.document, |file| {
               encounters::set_entry(file, chosen.index, entry as i64, &fields)
            });
         }
         Err(refused) => self.desk.say(refused.message()),
      }
   }

   fn move_entry(&mut self, by: i64) {
      if let Some((chosen, entry)) = self.entry_for("Move entry") {
         let mut place = entry;
         self.change("Move entry", &chosen.document, |file| {
            place = encounters::move_entry(file, chosen.index, entry, by)?;
            Ok(())
         });
         self.entry = usize::try_from(place).ok();
      }
   }
}

impl Panel for EncountersPanel {
   fn id(&self) -> &'static str {
      "encounters"
   }

   fn title(&self) -> &'static str {
      "Encounters"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      self.desk.last_edited().or_else(|| self.file())
   }

   fn shown(&mut self) {
      if self.map.follow(&self.desk.game) {
         self.is_shared = false;
         self.table = 0;
         self.entry = None;
      }

      self.refresh();
   }

   fn refresh(&mut self) {
      self.map.refresh(&self.desk.world);
      self.is_shared |= self.map.name.is_none();
      self.know();
      let world = self.desk.world.file().data();
      let methods = encounters::method_names(&world);
      let conditions = encounters::conditions(&world);
      drop(world);
      self.method.take_if(|name| !methods.contains(name));
      self.condition.take_if(|name| !conditions.contains(name));
      self.active.retain(|name| conditions.contains(name));
      let count = self
         .file()
         .map_or(0, |file| encounters::tables(&file.data()).len());
      self.table = self.table.min(count.saturating_sub(1));
      let entries = self
         .chosen()
         .map_or(0, |chosen| encounters::entry_count(&chosen.table));
      self.entry.take_if(|entry| *entry >= entries);
   }

   fn form(&self) -> Element {
      self.shown_form()
   }

   fn input(&mut self, id: &str, input: Input) {
      let key = input.text().filter(|text| !text.is_empty()).map(str::to_string);

      match (id, &input) {
         ("files", Input::Value(key)) => self.show_file(key),
         (FOLLOW, _) => {
            if self.map.follow_changed(&input, &self.desk.game) {
               self.is_shared = false;
               self.entry = None;
            }
         }
         ("battle_file", _) => {
            self.desk.ask_file(BATTLE, "Battle data", &["*.json", "*"]);
         }
         ("methods", _) => self.method = key,
         ("conditions", _) => self.condition = key,
         (ADD_METHOD, _) => self.ask_method(),
         (EDIT_METHOD, _) => self.ask_method_change(),
         (RENAME_METHOD, _) => self.ask_rename(RENAME_METHOD, NameKind::Method),
         ("remove_method", _) => {
            let name = self.name_of(NameKind::Method);
            self.remove(NameKind::Method, name);
         }
         (ADD_CONDITION, _) => self.desk.ask_name(
            ADD_CONDITION,
            "Add condition",
            "Condition name (e.g. night, rain, swarm):",
            "",
         ),
         (RENAME_CONDITION, _) => self.ask_rename(RENAME_CONDITION, NameKind::Condition),
         ("remove_condition", _) => {
            let name = self.name_of(NameKind::Condition);
            self.remove(NameKind::Condition, name);
         }
         ("tables", _) => {
            self.table = key.and_then(|key| key.parse().ok()).unwrap_or(self.table);
            self.entry = None;
         }
         ("slot" | "method" | "label" | "rate", _) => self.change_table(id, &input),
         ("add_table", _) => self.add_table(),
         ("remove_table", _) => {
            if let Some(chosen) = self.chosen_for("Remove table") {
               self.change("Remove table", &chosen.document, |file| {
                  encounters::remove_table(file, chosen.index)
               });
            }
         }
         (LINK_SHARED, _) => self.ask_shared(),
         ("unlink_shared", _) => self.unlink_shared(),
         ("show_on_map", _) => match self.shown_map() {
            Some(map) => {
               self.desk.game.choose_map(Some(map));
               self.desk.game.show_tab("map");
            }
            None => self.desk.explain("Show on map", "map"),
         },
         (ADD_SHARED, _) => self.desk.ask_name(
            ADD_SHARED,
            "Add shared table",
            "Name (maps refer to it by name):",
            "",
         ),
         (RENAME_SHARED, _) => {
            if let Some(name) = self.shared_for("Rename shared table") {
               let label = format!("New name for {name}:");
               self
                  .desk
                  .ask_name(RENAME_SHARED, "Rename shared table", &label, &name);
            }
         }
         ("remove_shared", _) => {
            let name = self.shared_for("Remove shared table");
            self.remove(NameKind::Shared, name);
         }
         ("entries", Input::EditCell(row, column, text)) => self.change_entry(row, *column, text),
         ("entries", _) => self.entry = key.and_then(|key| key.parse().ok()),
         ("add_entry", _) => self.add_entry(),
         ("remove_entry", _) => {
            if let Some((chosen, entry)) = self.entry_for("Remove entry") {
               self.change("Remove entry", &chosen.document, |file| {
                  encounters::remove_entry(file, chosen.index, entry)
               });
            }
         }
         ("entry_up", _) => self.move_entry(-1),
         ("entry_down", _) => self.move_entry(1),
         _ => {
            if let Some(condition) = id.strip_prefix(parts::PREVIEW_PREFIX) {
               self.active.retain(|name| name != condition);

               if input.flag() {
                  self.active.push(condition.to_string());
               }
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      match id {
         EDIT_METHOD => return self.change_method(answer),
         REPLACE_ENTRIES => {
            let agreed = self.shared.take().filter(|_| matches!(answer, Answer::Accept(_)));

            if let (Some(name), Some(chosen)) = (agreed, self.chosen()) {
               self.replace_entries(&chosen, &name);
            }

            return;
         }
         BATTLE => {
            if let Some(path) = answer.value("path").filter(|path| !path.is_empty()) {
               let folder = self.desk.world.file().folder().to_path_buf();
               let path = relative_to_folder(path.as_ref(), &folder);
               self.desk.edit("Battle data", |world| {
                  encounters::set_battle(world, Some(&path));
                  Ok(())
               });
            }

            return;
         }
         _ => {}
      }

      let Some(name) = answer.name("name") else {
         return;
      };

      match id {
         ADD_METHOD => {
            let trigger = answer.value("trigger").unwrap_or(STEP);
            self.desk.edit("Add method", |world| {
               encounters::add_method(world, name, trigger, None)
            });
         }
         ADD_CONDITION => {
            self
               .desk
               .edit("Add condition", |world| encounters::add_condition(world, name));
         }
         RENAME_METHOD => self.rename(NameKind::Method, self.method.clone(), name),
         RENAME_CONDITION => self.rename(NameKind::Condition, self.condition.clone(), name),
         RENAME_SHARED => {
            let old = self.shared_for("Rename shared table");
            self.rename(NameKind::Shared, old, name);
         }
         ADD_SHARED => self.add_shared(name),
         LINK_SHARED => self.link_shared(name),
         _ => {}
      }
   }
}
