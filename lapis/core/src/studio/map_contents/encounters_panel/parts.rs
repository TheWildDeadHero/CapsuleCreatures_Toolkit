//! What the Encounters tab shows.

use super::*;
use crate::studio::form::{CellForm, Kind};
use crate::studio::map_contents::problems_text;
use crate::studio::worlds::{buttons, choices};

/// Starts the ids of the check boxes for the shares' conditions.
pub(super) const PREVIEW_PREFIX: &str = "preview:";

/// Widths the panes start with, in pixels.
const FILES_WIDTH: i32 = 260;
const TABLES_WIDTH: i32 = 460;

/// Shares are shown in percent.
const PERCENT: f64 = 100.0;

/// The columns of a map's tables, and of the shared ones.
const TABLE_COLUMNS: [&str; 6] = ["Slot", "Method", "Label", "Rate", "Entries", "Cells"];
const SHARED_COLUMNS: [&str; 3] = ["Label", "Rate", "Entries"];

const ENTRIES_TIP: &str = "Levels: 5 or 3-5. Requires / Excludes: condition names (a, b). Modifiers: 'rain x0, night \
                           x2'. Share: how often the entry comes up under the preview conditions below";

const RATE_TIP: &str = "Odds that a step (or a script roll) starts an encounter: \"1/10\", \"12.5%\", 1 = always. \
                        Empty on a shared reference: the shared table's";

fn levels_text(levels: Option<&Json>) -> String {
   match levels {
      Some(Json::Array(levels)) if levels.len() == 2 => {
         format!("{}-{}", plain(&levels[0]), plain(&levels[1]))
      }
      levels => plain(levels.unwrap_or(&Json::Null)),
   }
}

fn joined(names: &[Json]) -> String {
   names.iter().map(plain).collect::<Vec<_>>().join(", ")
}

impl EncountersPanel {
   /// Reads what takes long to find, once for every change of the world.
   pub(super) fn know(&mut self) {
      let world = &self.desk.world;
      let shown = self.shown_map().unwrap_or(SHARED).to_string();
      let key = |shown: &str| format!("{shown}|{}", world.revisions());

      if self.known.key == key(&shown) {
         return;
      }

      let named = world.file().data().given("battle").map(plain);
      let species = encounters::species(world);
      let battle = match (&species, named) {
         (Ok((names, highest)), Some(file)) => format!(
            "Battle data: {file} ({} species, levels up to {highest})",
            names.len()
         ),
         (Ok(_), None) => "Battle data: none yet (species can't be checked)".to_string(),
         (Err(problem), _) => format!("Battle data: {}", problem.message()),
      };
      let map = self.shown_map();
      let mut problems = encounters::diagnostics(world, map)
         .unwrap_or_else(|problem| vec![Diagnostic::new(crate::worlds::Severity::Error, problem.message())]);

      if map.is_none() {
         problems.retain(|problem| problem.map.is_none());
      }

      let files = self.file_rows();
      self.known = Known {
         // Looking may have opened files.
         key: key(&shown),
         battle,
         species: species.map(|(names, _)| names).unwrap_or_default(),
         files,
         problems,
      };
   }

   fn file_rows(&self) -> Vec<Row> {
      let world = &self.desk.world;
      let count = |file: &DocumentRef| encounters::tables(&file.data()).len();
      let shared = match encounters::shared_document(world) {
         Ok(Some(file)) => format!("Shared tables ({})", count(&file)),
         Ok(None) => "Shared tables (none yet)".to_string(),
         Err(problem) => format!("Shared tables ({})", problem.message()),
      };
      let map_row = |map: String| {
         let text = match encounters::map_document(world, &map) {
            Ok(Some(file)) => format!("{map}  ({} tables)", count(&file)),
            Ok(None) => format!("{map}  (no encounters)"),
            Err(problem) => format!("{map}  ({})", problem.message()),
         };
         Row::new(map, [text])
      };
      let maps = world.map_names().into_iter().map(map_row);
      [Row::new(SHARED, [shared])].into_iter().chain(maps).collect()
   }

   pub(super) fn shown_form(&self) -> Element {
      Element::group(
         Kind::Split,
         "encounters_page",
         vec![
            self.world_pane().wide(FILES_WIDTH),
            self.tables_pane().wide(TABLES_WIDTH),
            self.entries_pane().growing(),
         ],
      )
   }

   fn world_pane(&self) -> Element {
      let world = self.desk.world.file().data();
      let method_row = |method: &Json| {
         let vehicles = method.entries("vehicles");
         let vehicles = match vehicles.is_empty() {
            true => String::new(),
            false => format!(": {}", joined(vehicles)),
         };
         let name = plain(method.get("name").unwrap_or(&Json::Null));
         let text = format!("{name}  ({}{vehicles})", encounters::trigger_of(method));
         Row::new(name, [text])
      };
      let methods = encounters::methods(&world).iter().map(method_row).collect();
      let conditions = encounters::conditions(&world);
      let conditions = conditions.iter().map(|name| Row::new(name, [name])).collect();
      let shown = self.shown_map().unwrap_or(SHARED);
      let chosen = |name: &Option<String>| name.clone().unwrap_or_default();
      let settings = vec![
         Element::text("battle", &self.known.battle),
         Element::button(
            "battle_file",
            "Battle data...",
            "The battle manifest (capsule.battle/1) whose species encounters name",
         ),
         Element::text("methods_title", "Methods (how creatures are met)"),
         Element::rows("methods", chosen(&self.method), methods),
         buttons(
            "method_buttons",
            [
               (
                  ADD_METHOD,
                  "Add",
                  "A new method: steps on encounter cells, or game code (a lure, a search, ...)",
               ),
               (EDIT_METHOD, "Edit", "Trigger and vehicle classes"),
               (RENAME_METHOD, "Rename", "Renames it everywhere"),
               ("remove_method", "Remove", "Only when no table uses it"),
            ],
         ),
         Element::text("conditions_title", "Conditions (bits game code sets)"),
         Element::rows("conditions", chosen(&self.condition), conditions),
         buttons(
            "condition_buttons",
            [
               (ADD_CONDITION, "Add", ""),
               (RENAME_CONDITION, "Rename", ""),
               ("remove_condition", "Remove", ""),
            ],
         ),
      ];
      Element::group(
         Kind::Column,
         "world_pane",
         vec![
            Element::text("files_title", "Encounter files"),
            Element::rows("files", shown, self.known.files.clone()).growing(),
            self
               .map
               .follow_check()
               .with_tip("Show the encounters of the map the Map tab is editing"),
            Element::section("world_settings", "World", true, settings),
         ],
      )
   }

   fn heading(&self) -> String {
      let file = self.file();
      let name = file.as_ref().map(|file| {
         let name = file.path().file_name().unwrap_or_default();
         name.to_string_lossy().into_owned()
      });
      match (self.shown_map(), name) {
         (None, Some(name)) => format!("Shared tables: {name}"),
         (None, None) => {
            "Shared tables: none yet (Add shared table creates encounters/shared.json)".to_string()
         }
         (Some(map), Some(name)) => format!("Map {map}: {name}"),
         (Some(map), None) => format!("Map {map}: no encounter file yet (Add table creates one)"),
      }
   }

   fn table_list(&self) -> Element {
      let world = &self.desk.world;
      let map = self.shown_map();
      let file = self.file();
      let data = file.as_ref().map(|file| file.data());
      let tables = data.as_deref().map(encounters::tables).unwrap_or_default();
      let cells = map
         .filter(|_| !tables.is_empty())
         .and_then(|map| world.map(map).ok())
         .map(|map| encounters::slot_cells(&map.data()))
         .unwrap_or_default();
      let text = |value: Option<&Json>| plain(value.unwrap_or(&Json::Null));
      let row = |(index, table): (usize, &Json)| {
         let (rate, entries) = encounters::rolled_with(world, table).unwrap_or_default();
         let rate = encounters::format_rate(rate.as_ref());

         if map.is_none() {
            let name = table.get("name").map(plain).unwrap_or_default();
            return Row::new(index.to_string(), [name, rate, entries.len().to_string()]);
         }

         let shared = match table.get("table") {
            Some(shared) => format!(" (shared {})", plain(shared)),
            None => String::new(),
         };
         let slot = table.get("slot");
         let count = slot
            .and_then(Json::as_integer)
            .and_then(|slot| cells.get(&slot))
            .map_or(0, Vec::len);
         Row::new(
            index.to_string(),
            [
               text(slot),
               text(table.get("method")),
               encounters::label(table),
               rate,
               format!("{}{shared}", entries.len()),
               count.to_string(),
            ],
         )
      };
      let rows = tables.iter().enumerate().map(row).collect();
      let columns: &[&str] = if map.is_some() {
         &TABLE_COLUMNS
      } else {
         &SHARED_COLUMNS
      };
      let columns = columns.iter().map(|title| (*title, CellForm::Text));
      Element::table("tables", self.table.to_string(), columns, rows).growing()
   }

   fn tables_pane(&self) -> Element {
      let is_map = self.shown_map().is_some();
      let actions = match is_map {
         true => buttons(
            "table_buttons",
            [
               ("add_table", "Add table", "A table for a slot and method"),
               ("remove_table", "Remove", ""),
               (
                  LINK_SHARED,
                  "Use shared...",
                  "Roll a shared table's entries instead",
               ),
               (
                  "unlink_shared",
                  "Copy shared here",
                  "Copy the shared table's entries into this table to edit them here",
               ),
               ("show_on_map", "Show on map", "Open this map in the Map tab"),
            ],
         ),
         false => buttons(
            "shared_buttons",
            [
               (ADD_SHARED, "Add shared table", ""),
               (RENAME_SHARED, "Rename", "Renames it in every map using it"),
               ("remove_shared", "Remove", "Only when no map uses it"),
            ],
         ),
      };
      let chosen = self.chosen();
      let table = chosen.as_ref().map(|chosen| &chosen.table);
      let rolled = table.and_then(|table| encounters::rolled_with(&self.desk.world, table).ok());
      let odds = rolled.map_or_else(String::new, |(rate, _)| encounters::format_rate(rate.as_ref()));
      let source = match table {
         None => String::new(),
         Some(table) => match (table.get("table"), table.get("name")) {
            (Some(shared), _) => format!("shared table {}", plain(shared)),
            (None, Some(name)) => format!("{} (shared)", plain(name)),
            (None, None) => "this table".to_string(),
         },
      };
      let slot = table.and_then(|table| table.integer("slot")).unwrap_or_default();
      let method = table.and_then(|table| table.text("method")).unwrap_or_default();
      let label = table.map(encounters::label).unwrap_or_default();
      let has_own_place = is_map && table.is_some();
      let methods = encounters::method_names(&self.desk.world.file().data());
      let rate = Element::group(
         Kind::Row,
         "rate_row",
         vec![
            Element::line(
               "rate",
               "Rate",
               rate_text(table.and_then(|table| table.get("rate"))),
            )
            .with_tip(RATE_TIP)
            .when(table.is_some()),
            Element::text("odds", odds),
         ],
      );
      Element::group(
         Kind::Column,
         "tables_pane",
         vec![
            Element::heading("heading", self.heading()),
            self.table_list(),
            actions,
            Element::number("slot", "Slot", slot, 0, MAX_SLOTS - 1)
               .with_tip("Encounter cells of this slot use this table (paint them with the Encounters brush)")
               .when(has_own_place),
            choice_of("method", "Method", method, methods).when(has_own_place),
            Element::line("label", "Label", label)
               .with_hint("label (editor only)")
               .when(has_own_place),
            rate,
            Element::text("source", format!("Entries from: {source}")),
         ],
      )
   }

   fn entry_table(&self) -> Element {
      let chosen = self.chosen();
      let table = chosen.as_ref().map(|chosen| &chosen.table);
      let is_linked = table.is_some_and(|table| table.has("table"));
      let shares = table
         .and_then(|table| encounters::shares(&self.desk.world, table, &self.active).ok())
         .unwrap_or_default();
      let mut species = self.known.species.clone();
      let row = |(index, share): (usize, encounters::Share)| {
         let entry = &share.entry;
         let text = |key: &str| entry.get(key).map(plain).unwrap_or_default();
         let name = text("species");

         // A species the battle data lacks still shows.
         if !species.is_empty() && !species.contains(&name) {
            species.push(name.clone());
         }

         Row::new(
            index.to_string(),
            [
               name,
               levels_text(entry.get("levels")),
               text("weight"),
               joined(entry.entries("requires")),
               joined(entry.entries("excludes")),
               encounters::format_modifiers(entry.entries("modifiers")),
               format!("{:.1}%", share.part * PERCENT),
            ],
         )
      };
      let rows = shares.into_iter().enumerate().map(row).collect();
      let form = |column: usize| match column {
         _ if is_linked || column + 1 == ENTRY_COLUMNS.len() => CellForm::Text,
         0 if !species.is_empty() => CellForm::Choice(choices(species.clone())),
         _ => CellForm::Edit,
      };
      let columns = ENTRY_COLUMNS
         .iter()
         .enumerate()
         .map(|(column, title)| (*title, form(column)));
      let entry = self.entry.map(|entry| entry.to_string()).unwrap_or_default();
      Element::table("entries", entry, columns, rows)
         .with_tip(ENTRIES_TIP)
         .growing()
   }

   fn entries_pane(&self) -> Element {
      let conditions = encounters::conditions(&self.desk.world.file().data());
      let check = |name: &String| {
         Element::check(
            format!("{PREVIEW_PREFIX}{name}"),
            name,
            self.active.contains(name),
         )
      };
      let preview = [Element::text("preview_title", "Preview with:")]
         .into_iter()
         .chain(conditions.iter().map(check))
         .collect();
      Element::group(
         Kind::Column,
         "entries_pane",
         vec![
            Element::text("entries_title", "Entries"),
            self.entry_table(),
            buttons(
               "entry_buttons",
               [
                  ("add_entry", "Add entry", ""),
                  ("remove_entry", "Remove", ""),
                  ("entry_up", "Up", ""),
                  ("entry_down", "Down", ""),
               ],
            ),
            Element::group(Kind::Row, "preview", preview),
            problems_text(&self.known.problems),
         ],
      )
   }
}
