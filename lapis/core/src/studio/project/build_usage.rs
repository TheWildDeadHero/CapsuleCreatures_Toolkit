//! The Build usage tab: the engine modules, script commands and effect items the game's last build used, and which of
//! them the next build leaves out.

use std::cmp::Reverse;
use std::collections::HashSet;

use super::build_folder::BuildFolder;
use super::desk::{Desk, Panel, buttons};
use crate::error::Outcome;
use crate::json::Json;
use crate::project::exclusion::{
   self, BuildUsage, Chosen, DEFAULT_MANIFEST, EFFECT_LISTS, EffectFilter, EffectState, ItemRow, MODULES,
   ModuleRow, SCRIPT_OPS,
};
use crate::refuse;
use crate::studio::GameRef;
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::Answer;

/// Between the list and the name in the key of an effect item.
const LIST_MARK: char = ':';

/// The title of the boxes' column, and its place in the modules' table.
const EXCLUDED: &str = "Excluded";
const MODULE_BOX: usize = 4;

/// The choice of the filters that shows everything of a kind or a state.
const ANY: &str = "";

/// The effect items' columns the table can be put in order by, with what the choice says; before them, the order of
/// the engine.
const ORDERS: [(EffectOrder, &str); 6] = [
   (EffectOrder::Engine, "In the engine's order"),
   (EffectOrder::Name, "By effect item"),
   (EffectOrder::Kind, "By kind"),
   (EffectOrder::Uses, "By uses"),
   (EffectOrder::Core, "Core first"),
   (EffectOrder::Excluded, "Excluded first"),
];

/// The effect items' columns, and the places of the ones with a tip or a form of their own.
const EFFECT_COLUMNS: [&str; 5] = ["Effect item", "Kind", "Uses", "Core", EXCLUDED];
const CORE_COLUMN: usize = 3;

/// Width the tables start with, in pixels.
const TABLE_WIDTH: i32 = 320;

/// An item to leave out: the manifest's list and the name.
type Item = (&'static str, String);

/// What the effect items are put in order by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum EffectOrder {
   #[default]
   Engine,
   Name,
   Kind,
   Uses,
   Core,
   Excluded,
}

/// What the filter says of a state.
fn state_title(state: EffectState) -> &'static str {
   match state {
      EffectState::Used => "Used",
      EffectState::Unused => "Not used",
      EffectState::Excluded => "Excluded",
      EffectState::Suggested => "Can be excluded",
   }
}

/// The Build usage tab.
pub struct BuildUsagePanel {
   desk: Desk,
   folder: BuildFolder,
   usage: Option<BuildUsage>,
   manifest: Option<Json>,
   /// Why something cannot be shown.
   problem: Option<String>,
   modules: Vec<ModuleRow>,
   ops: Vec<ItemRow>,
   effects: Vec<ItemRow>,
   /// Which effect items are shown, and in which order.
   filter: EffectFilter,
   order: EffectOrder,
   ticked: HashSet<Item>,
   /// Whether a tick was changed since the files were read.
   is_changed: bool,
}

/// Whether a box was ticked.
fn is_yes(text: &str) -> bool {
   text == "true"
}

/// The key of an effect item's row.
fn effect_key(row: &ItemRow) -> String {
   format!("{}{LIST_MARK}{}", row.list, row.name)
}

impl BuildUsagePanel {
   /// The tab for a game.
   pub fn new(game: &GameRef) -> Self {
      let mut panel = Self {
         desk: Desk::new(game),
         folder: BuildFolder::default(),
         usage: None,
         manifest: None,
         problem: None,
         modules: Vec::new(),
         ops: Vec::new(),
         effects: Vec::new(),
         filter: EffectFilter::default(),
         order: EffectOrder::default(),
         ticked: HashSet::new(),
         is_changed: false,
      };
      panel.folder.look(&panel.desk);
      panel.read();
      panel
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Reads the folder's files and the game's manifest again.
   fn read(&mut self) {
      self.usage = None;
      self.manifest = None;
      self.problem = self
         .read_files()
         .err()
         .map(|problem| problem.message().to_string());
      self.fill();
   }

   fn read_files(&mut self) -> Outcome<()> {
      let Some(project) = self.desk.project() else {
         refuse!("open a project to see its build usage");
      };
      self.manifest = exclusion::read_manifest(&project)?;
      let Some(folder) = self.folder.path(&self.desk) else {
         refuse!("choose the build folder that built the game");
      };
      self.usage = Some(exclusion::read_build(&folder, &exclusion::game_name(&project)?)?);
      Ok(())
   }

   fn fill(&mut self) {
      self.modules.clear();
      self.ops.clear();
      self.effects.clear();
      self.ticked.clear();
      self.is_changed = false;
      let Some(usage) = &self.usage else {
         return;
      };
      let manifest = self.manifest.as_ref();

      match exclusion::op_rows(usage, manifest) {
         Ok(ops) => self.ops = ops,
         Err(problem) => {
            self.problem = Some(problem.message().to_string());
            return;
         }
      }

      self.modules = exclusion::module_rows(usage, manifest);
      self.effects = exclusion::effect_rows(usage, manifest);
      let modules = self.modules.iter().filter(|row| row.is_excluded);
      let items = self.ops.iter().chain(&self.effects).filter(|row| row.is_excluded);
      self.ticked = modules
         .map(|row| (MODULES, row.name.clone()))
         .chain(items.map(|row| (row.list, row.name.clone())))
         .collect();
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn is_ticked(&self, list: &'static str, name: &str) -> bool {
      self.ticked.contains(&(list, name.to_string()))
   }

   fn module_line(&self, row: &ModuleRow) -> Row {
      let yes = if row.is_called { "yes" } else { "" };
      let bytes = row.gba_bytes.map(|bytes| bytes.to_string()).unwrap_or_default();
      let line = Row::new(
         &row.name,
         [
            row.name.as_str(),
            &row.used_by.join(", "),
            yes,
            &bytes,
            self.box_text(MODULES, row.is_excludable, &row.name),
         ],
      );

      if !row.is_excludable {
         return line.with_cell_form(MODULE_BOX, CellForm::Text);
      }

      let tip = if row.is_suggested {
         "the build says the game can leave it out".to_string()
      } else if row.is_called {
         "the game's own code calls it".to_string()
      } else if row.used_by.is_empty() {
         "the build does not offer it".to_string()
      } else {
         format!("used: {}", row.used_by.join(", "))
      };
      let line = line.with_cell_tip(MODULE_BOX, tip);

      if row.is_suggested || row.is_excluded {
         line
      } else {
         line.with_cell_form(MODULE_BOX, CellForm::Text)
      }
   }

   /// What the Excluded box of an item holds; nothing where the box cannot be used.
   fn box_text(&self, list: &'static str, can_be_used: bool, name: &str) -> &'static str {
      match (can_be_used, self.is_ticked(list, name)) {
         (false, _) => "",
         (true, true) => "true",
         (true, false) => "false",
      }
   }

   /// The line of a script command or an effect item; only one that nothing uses can be left out.
   fn item_line(&self, row: &ItemRow, key: &str, cells: &[&str], used: &str, unused: &str) -> Row {
      let is_used = row.uses != 0;
      let can_change = !is_used || row.is_excluded;
      let own_box = self.box_text(row.list, can_change, &row.name);
      let line = Row::new(key, cells.iter().copied().chain([own_box]))
         .with_cell_tip(cells.len(), if is_used { used } else { unused });

      if can_change {
         line
      } else {
         line.with_cell_form(cells.len(), CellForm::Text)
      }
   }

   /// The effect items the filter keeps, in the chosen order.
   fn shown_effects(&self) -> Vec<&ItemRow> {
      let mut rows: Vec<&ItemRow> = self.effects.iter().filter(|row| self.filter.keeps(row)).collect();

      match self.order {
         EffectOrder::Engine => {}
         EffectOrder::Name => rows.sort_by_key(|row| row.name.to_lowercase()),
         EffectOrder::Kind => rows.sort_by_key(|row| row.word()),
         EffectOrder::Uses => rows.sort_by_key(|row| Reverse(row.uses)),
         EffectOrder::Core => rows.sort_by_key(|row| !row.is_core),
         EffectOrder::Excluded => rows.sort_by_key(|row| !self.is_ticked(row.list, &row.name)),
      }

      rows
   }

   /// The effect items: the filter above the table.
   fn effect_items(&self) -> Element {
      let rows = self.shown_effects();
      let count = format!("{} of {}", rows.len(), self.effects.len());
      let lines = rows.into_iter().map(|row| {
         let core = if row.is_core { "core" } else { "" };
         let cells = [row.name.as_str(), row.word(), &row.uses.to_string(), core];
         let used = "the game's battle logic uses it";
         let line = self.item_line(row, &effect_key(row), &cells, used, "no effect program uses it");

         if row.is_core {
            let tip = "nearly every effect program needs it: only a game without effect logic leaves it out";
            line.with_cell_tip(CORE_COLUMN, tip)
         } else {
            line
         }
      });
      let kinds = EFFECT_LISTS.map(|list| (list.word, list.word));
      let states = EffectState::ALL.map(|state| (state.word(), state_title(state)));
      let orders = ORDERS.map(|(order, title)| (format!("{order:?}"), title));
      let filter = vec![
         Element::choice(
            "effect_kind",
            "",
            self.filter.kind.unwrap_or(ANY),
            [(ANY, "All kinds")].into_iter().chain(kinds),
         )
         .with_tip("Show one kind of effect item: ops, reads or hooks"),
         Element::choice(
            "effect_state",
            "",
            self.filter.state.map_or(ANY, EffectState::word),
            [(ANY, "Any state")].into_iter().chain(states),
         )
         .with_tip(
            "Show the items the logic uses, does not use, the manifest excludes, or the build offers to exclude",
         ),
         Element::choice("effect_order", "", format!("{:?}", self.order), orders)
            .with_tip("The order of the effect items"),
         Element::note("effect_count", count),
      ];
      let columns = EFFECT_COLUMNS.map(|title| {
         let form = if title == EXCLUDED {
            CellForm::Check
         } else {
            CellForm::Text
         };
         (title, form)
      });
      Element::group(
         Kind::Column,
         "effect_items",
         vec![
            Element::new(Kind::Search, "effect_find", "Filter by name")
               .with_value(&self.filter.text)
               .with_tip("Show the effect items whose name contains this"),
            Element::group(Kind::Row, "effect_filter", filter),
            Element::table("effects", "", columns, lines.collect()).growing(),
         ],
      )
   }

   fn tables(&self) -> Element {
      let count = |row: &ItemRow| {
         if row.uses == 0 {
            String::new()
         } else {
            row.uses.to_string()
         }
      };
      let modules = self.modules.iter().map(|row| self.module_line(row)).collect();
      let ops = self.ops.iter().map(|row| {
         let cells = [row.name.as_str(), &count(row)];
         let used = "the game's scripts emit it";
         self.item_line(row, &row.name, &cells, used, "no script emits it")
      });
      let text = |title: &'static str| {
         let form = if title == EXCLUDED {
            CellForm::Check
         } else {
            CellForm::Text
         };
         (title, form)
      };
      let pane = |id: &str, title: &str, table: Element| {
         let heading = Element::heading(format!("{id}_title"), title);
         Element::group(Kind::Column, format!("{id}_pane"), vec![heading, table.growing()])
      };
      Element::group(
         Kind::Split,
         "tables",
         vec![
            pane(
               "modules",
               "Engine modules",
               Element::table(
                  "modules",
                  "",
                  ["Module", "Used by", "Game code", "GBA bytes", EXCLUDED].map(text),
                  modules,
               ),
            )
            .growing(),
            pane(
               "ops",
               "Script ops",
               Element::table(
                  "ops",
                  "",
                  ["Script op", "Emitted", EXCLUDED].map(text),
                  ops.collect(),
               ),
            )
            .wide(TABLE_WIDTH),
            pane("effects", "Effect items", self.effect_items()).wide(TABLE_WIDTH),
         ],
      )
      .growing()
   }

   /// What was read, and what the last build's check found.
   fn note_lines(&self) -> Vec<Element> {
      let mut lines = Vec::new();

      if let Some(problem) = &self.problem {
         lines.push(Element::problem("problem", problem));
      }

      let Some((usage, project)) = self.usage.as_ref().zip(self.desk.project()) else {
         return lines;
      };
      let mut texts = match exclusion::manifest_path(&project) {
         Ok(Some(path)) => vec![format!("Manifest: {}", path.display())],
         Ok(None) => vec![format!(
            "The project names no manifest: Save creates {DEFAULT_MANIFEST}."
         )],
         Err(problem) => vec![problem.message().to_string()],
      };

      if usage.suggestion.is_none() {
         texts.push(
            "The build wrote no suggestion: build the game with an engine that has the exclusion manifest."
               .to_string(),
         );
      }

      let listing = usage.listing.as_ref().and_then(|path| path.file_name());
      texts.push(match listing {
         Some(name) => format!("GBA bytes from {}.", name.display()),
         None => "No GBA symbol listing in the folder: no bytes.".to_string(),
      });
      lines.push(Element::text("notes", texts.join("\n")));

      if !usage.findings.is_empty() {
         let rows = usage.findings.iter().enumerate().map(|(place, (level, text))| {
            let tone = match level {
               exclusion::Level::Error => Tone::Problem,
               exclusion::Level::Warning => Tone::Warning,
               exclusion::Level::Note => Tone::Faint,
            };
            Row::new(place.to_string(), [format!("{}: {text}", level.word())]).toned(tone)
         });
         lines.push(Element::heading("findings_title", "The last build's check:"));
         lines.push(Element::rows("findings", "", rows.collect()));
      }

      lines
   }

   // -- what the user does -------------------------------------------------------------------------------------------

   fn tick(&mut self, item: Item, is_on: bool) {
      self.is_changed = true;

      if is_on {
         self.ticked.insert(item);
      } else {
         self.ticked.remove(&item);
      }
   }

   fn take_suggestion(&mut self) {
      let usage = self.usage.as_ref().filter(|usage| usage.suggestion.is_some());
      let Some(usage) = usage else {
         self
            .desk
            .say("Exclude all suggested: the build folder has no suggestion for this game");
         return;
      };
      let suggested = exclusion::suggested(usage);
      let is_there = |list: &str, name: &String| {
         let mut items = self.ops.iter().chain(&self.effects);
         self
            .modules
            .iter()
            .any(|row| list == MODULES && row.is_excludable && row.name == *name)
            || items.any(|row| row.list == list && row.name == *name)
      };
      self.ticked = suggested
         .into_iter()
         .flat_map(|(list, names)| names.into_iter().map(move |name| (list, name)))
         .filter(|(list, name)| is_there(list, name))
         .collect();
      self.is_changed = true;
   }

   /// The ticked items by the manifest's lists, in the tables' order.
   fn chosen(&self) -> Chosen {
      let mut chosen = Chosen::new();
      chosen.insert(MODULES, Vec::new());
      chosen.insert(SCRIPT_OPS, Vec::new());
      EFFECT_LISTS.iter().for_each(|list| {
         chosen.insert(list.key, Vec::new());
      });
      let modules = self.modules.iter().map(|row| (MODULES, &row.name));
      let items = self
         .ops
         .iter()
         .chain(&self.effects)
         .map(|row| (row.list, &row.name));

      for (list, name) in modules.chain(items) {
         if self.is_ticked(list, name) {
            chosen.entry(list).or_default().push(name.clone());
         }
      }

      chosen
   }

   fn save(&mut self) {
      let Some((usage, project)) = self.usage.as_ref().zip(self.desk.project()) else {
         self
            .desk
            .say("Save: read a build folder that built the game first");
         return;
      };
      let chosen = self.chosen();
      let manifest = exclusion::manifest_of(usage, &chosen, self.manifest.as_ref());

      match exclusion::save(&project, &manifest) {
         Ok((path, is_named_now)) => {
            let count = |list: &str| chosen.get(list).map_or(0, Vec::len);
            let effects: usize = EFFECT_LISTS.iter().map(|list| count(list.key)).sum();
            self.desk.say(format!(
               "Wrote {}: {} modules, {} script ops, {effects} effect items excluded{} - the next build checks it",
               path.file_name().unwrap_or_default().display(),
               count(MODULES),
               count(SCRIPT_OPS),
               if is_named_now {
                  "; the project now names it (save the project)"
               } else {
                  ""
               }
            ));
            self.manifest = Some(manifest);
            self.problem = None;
            self.fill();
         }
         Err(problem) => self.desk.say(format!("Save: {problem}")),
      }
   }
}

impl Panel for BuildUsagePanel {
   fn id(&self) -> &'static str {
      "build_usage"
   }

   fn title(&self) -> &'static str {
      "Build usage"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let read = Element::button(
         "read",
         "Read",
         "Read the folder's usage files again (after a build)",
      );
      let tip = "The build folder that built the game (the GBA memory tab's choice too)";
      let mut elements = vec![self.folder.form(&self.desk, tip, vec![read])];
      elements.extend(self.note_lines());
      elements.push(self.tables());
      elements.push(buttons(
         "actions",
         [
            (
               "suggested",
               "Exclude all suggested",
               "Tick every module, op and effect item the last build says the game can leave out",
            ),
            ("clear", "Clear", "Exclude nothing"),
            (
               "save",
               "Save",
               "Write the game's exclusion manifest; the next build checks it and leaves out its modules",
            ),
         ],
      ));
      Element::group(Kind::Column, "build_usage", elements)
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         ("modules", Input::EditCell(name, MODULE_BOX, on)) => self.tick((MODULES, name.clone()), is_yes(on)),
         ("ops", Input::EditCell(name, _, on)) => self.tick((SCRIPT_OPS, name.clone()), is_yes(on)),
         ("effects", Input::EditCell(key, _, on)) => {
            let found = self.effects.iter().find(|row| effect_key(row) == *key);

            if let Some((list, name)) = found.map(|row| (row.list, row.name.clone())) {
               self.tick((list, name), is_yes(on));
            }
         }
         ("effect_find", Input::Value(text)) => self.filter.text = text.clone(),
         ("effect_kind", Input::Value(word)) => {
            self.filter.kind = EFFECT_LISTS
               .iter()
               .map(|list| list.word)
               .find(|known| known == word);
         }
         ("effect_state", Input::Value(word)) => self.filter.state = EffectState::named(word),
         ("effect_order", Input::Value(name)) => {
            let chosen = ORDERS.iter().find(|(order, _)| format!("{order:?}") == *name);
            self.order = chosen.map_or(EffectOrder::Engine, |(order, _)| *order);
         }
         ("read", _) => self.read(),
         ("suggested", _) => self.take_suggestion(),
         ("clear", _) => {
            self.ticked.clear();
            self.is_changed = true;
         }
         ("save", _) => self.save(),
         _ => {
            if self.folder.input(&mut self.desk, id, &input) {
               self.read();
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if BuildFolder::answer(&mut self.desk, id, answer) {
         self.read();
      }
   }

   fn shown(&mut self) {
      self.folder.look(&self.desk);

      // Ticks that are not written yet stay.
      if !self.is_changed {
         self.read();
      }
   }
}
