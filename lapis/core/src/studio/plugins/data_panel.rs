//! The Plugin data tab: the blocks of the game's connectors, edited with a form made of each connector's fields, with
//! the plugins' previews and files.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::data_fields::{APPLY, FIELD, control, is_json, value_of};
use crate::documents::DocumentRef;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::Json;
use crate::plugins::connectors::attach::CELL;
use crate::plugins::connectors::{Field, FieldKind};
use crate::plugins::data::{PluginData, WorldStore, cell_name, of_world};
use crate::plugins::registry::{Format, Registry};
use crate::plugins::{self, python::Failure};
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind};
use crate::studio::worlds::{Desk, LIST_WIDTH, Panel, choice_of};
use crate::worlds::{Cell, World};

/// In front of a record that has the plugin's block, and of one without.
const HAS_BLOCK: &str = "● ";
const NO_BLOCK: &str = "   ";

/// The farthest a cell can be chosen from the map's origin.
const CELL_RANGE: i64 = 4096;

/// Width the previews and files start with, in pixels.
const FILES_WIDTH: i32 = 300;

const IMPORT: &str = "import";
const EXPORT: &str = "export";

/// What is chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Chosen {
   plugin: String,
   point: String,
   /// The map whose cells are listed.
   map: String,
   record: String,
   preview: String,
   format: String,
}

/// What the tab shows, read when something changed.
#[derive(Default)]
struct Shown {
   /// The plugins' ids and titles.
   plugins: Vec<(String, String)>,
   points: Vec<String>,
   /// The maps, while cells are listed.
   maps: Vec<String>,
   /// The records, and whether each has the block.
   records: Vec<(String, bool)>,
   fields: Vec<(String, Field)>,
   /// The names a reference can have, by kind.
   names: HashMap<String, Vec<String>>,
   block: Option<Json>,
   /// The block with every field.
   complete: Json,
   problems: Vec<String>,
   preview: String,
   document: Option<DocumentRef>,
}

/// The tab.
pub struct DataPanel {
   desk: Desk,
   chosen: Chosen,
   at: Cell,
   shown: Shown,
   /// JSON that was typed and not taken yet, by field.
   typed: HashMap<String, String>,
   /// The state everything was read in.
   key: String,
}

type Data<'a> = PluginData<WorldStore<'a>>;

fn no_data() -> StudioError {
   StudioError::new("No plugin with a connector is loaded")
}

/// Keeps a choice that is offered, or takes the first.
fn keep(chosen: &mut String, offered: &[String]) {
   if !offered.contains(chosen) {
      *chosen = offered.first().cloned().unwrap_or_default();
   }
}

impl DataPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      let mut panel = Self {
         desk: Desk::new(game, world),
         chosen: Chosen::default(),
         at: Cell::new(0, 0),
         shown: Shown::default(),
         typed: HashMap::new(),
         key: String::new(),
      };
      panel.refresh();
      panel
   }

   /// Runs something on the plugins' data.
   fn with_data<T>(&self, work: impl FnOnce(&Data<'_>) -> Outcome<T>) -> Outcome<T> {
      work(&of_world(&self.desk.world).ok_or_else(no_data)?)
   }

   fn registry() -> Rc<Registry> {
      plugins::active().unwrap_or_default()
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn read_choices(&mut self, data: &Data<'_>, shown: &mut Shown) -> Outcome<()> {
      let plugins = data.plugins()?;
      shown.plugins = plugins
         .iter()
         .map(|own| (own.id.clone(), own.title.clone()))
         .collect();
      let ids: Vec<String> = plugins.iter().map(|own| own.id.clone()).collect();
      keep(&mut self.chosen.plugin, &ids);

      if self.chosen.plugin.is_empty() {
         return Ok(());
      }

      shown.points = data.points(&self.chosen.plugin)?;
      keep(&mut self.chosen.point, &shown.points);

      if self.chosen.point == CELL {
         shown.maps = data.targets(CELL)?.into_iter().map(|own| own.name).collect();
         let followed = self.desk.game.chosen_map().filter(|_| self.chosen.map.is_empty());
         self.chosen.map = followed.unwrap_or(std::mem::take(&mut self.chosen.map));
         keep(&mut self.chosen.map, &shown.maps);
      } else {
         self.chosen.map.clear();
      }

      let registry = Self::registry();
      let previews: Vec<String> = registry
         .previews_of(&self.chosen.plugin)
         .map(|own| own.id.clone())
         .collect();
      keep(&mut self.chosen.preview, &previews);
      let formats: Vec<String> = registry
         .formats_of(&self.chosen.plugin)
         .map(|own| own.id.clone())
         .collect();
      keep(&mut self.chosen.format, &formats);
      Ok(())
   }

   fn read_records(&mut self, data: &Data<'_>, shown: &mut Shown) -> Outcome<()> {
      let Chosen {
         plugin, point, map, ..
      } = &self.chosen;
      let with_block: HashSet<String> = data.records(plugin, point)?.into_iter().collect();
      let names: Vec<String> = if point == CELL {
         let start = format!("{map}@");
         let mut names: Vec<String> = with_block
            .iter()
            .filter(|name| name.starts_with(&start))
            .cloned()
            .collect();
         names.sort();

         // A cell chosen with Go, without a block yet.
         if self.chosen.record.starts_with(&start) && !names.contains(&self.chosen.record) {
            names.push(self.chosen.record.clone());
         }

         names
      } else {
         data.targets(point)?.into_iter().map(|own| own.name).collect()
      };
      keep(&mut self.chosen.record, &names);
      shown.records = names
         .into_iter()
         .map(|name| {
            let has_block = with_block.contains(&name);
            (name, has_block)
         })
         .collect();
      Ok(())
   }

   fn read_record(&self, data: &Data<'_>, shown: &mut Shown) -> Outcome<()> {
      let Chosen {
         plugin,
         point,
         record,
         ..
      } = &self.chosen;
      let schema = data.schema(plugin, point)?;
      shown.fields = schema
         .fields()
         .map(|(key, field)| (key.clone(), field.clone()))
         .collect();

      for (_, field) in &shown.fields {
         if let FieldKind::Reference(kind) = &field.kind
            && !shown.names.contains_key(kind)
         {
            shown.names.insert(kind.clone(), data.names(kind)?);
         }
      }

      if !record.is_empty() {
         shown.block = data.get(plugin, point, record)?;
         shown.document = Some(data.document_of(point, record)?);
      }

      let block = match &shown.block {
         Some(block) => block.clone(),
         None => data.new_block(plugin, point)?,
      };
      shown.complete = data.complete(plugin, point, &block)?;

      if let Some(block) = &shown.block {
         shown.problems = self
            .problems_of(data, block)
            .unwrap_or_else(|problem| vec![format!("error: {problem}")]);
      }

      Ok(())
   }

   /// What is wrong with the block: with its fields, then what the connector's checks say of the record.
   fn problems_of(&self, data: &Data<'_>, block: &Json) -> Outcome<Vec<String>> {
      let Chosen {
         plugin,
         point,
         record,
         ..
      } = &self.chosen;
      let of_fields = data.problems(plugin, point, block)?;

      if !of_fields.is_empty() {
         return Ok(of_fields
            .iter()
            .map(|problem| format!("error: {problem}"))
            .collect());
      }

      let checked = data.check()?;
      let is_here =
         |at: &Option<(String, String)>| at.as_ref().is_some_and(|(p, n)| p == point && n == record);
      let own = checked
         .problems
         .iter()
         .filter(|own| own.plugin == *plugin && is_here(&own.record));
      Ok(own
         .map(|own| format!("{}: {}", own.severity.text(), own.message))
         .collect())
   }

   fn preview_text(&self, data: &Data<'_>, shown: &Shown) -> String {
      let Chosen {
         plugin,
         point,
         record,
         preview,
         ..
      } = &self.chosen;
      let registry = Self::registry();
      let Some(preview) = registry.preview(preview) else {
         let has_some = registry.previews_of(plugin).next().is_some();
         return if has_some {
            String::new()
         } else {
            "The plugin has no preview".to_string()
         };
      };

      if record.is_empty() {
         return String::new();
      }

      if !preview.points.is_empty() && !preview.points.contains(point) {
         return format!("{} does not show {point} records", preview.title);
      }

      let text = data.preview(&registry, preview, (point, record), &shown.complete);
      text.unwrap_or_else(|failure| format!("the preview failed: {}", Failure::problem(failure)))
   }

   fn read(&mut self, shown: &mut Shown) -> Outcome<()> {
      let world = Rc::clone(&self.desk.world);
      let data = of_world(&world).ok_or_else(no_data)?;
      self.read_choices(&data, shown)?;

      if self.chosen.plugin.is_empty() || self.chosen.point.is_empty() {
         return Ok(());
      }

      self.read_records(&data, shown)?;
      self.read_record(&data, shown)?;
      shown.preview = self.preview_text(&data, shown);
      Ok(())
   }

   fn state(&self) -> String {
      let documents = self.desk.world.workspace().documents();
      let revisions: Vec<String> = documents
         .iter()
         .map(|own| format!("{}:{}", own.path().display(), own.revision()))
         .collect();
      format!("{:?} {}", self.chosen, revisions.join("|"))
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   fn set_block(&mut self, block: Option<Json>) {
      let world = Rc::clone(&self.desk.world);
      let Chosen {
         plugin,
         point,
         record,
         ..
      } = self.chosen.clone();
      self.desk.attempt("Plugin data", || {
         of_world(&world)
            .ok_or_else(no_data)?
            .set(&plugin, &point, &record, block)
      });
   }

   fn change_field(&mut self, key: &str, input: &Input) {
      if self.chosen.record.is_empty() {
         self.desk.explain("Set field", "record");
         return;
      }

      let Some(mut block) = self.shown.block.clone() else {
         self
            .desk
            .explain("Set field", "record with a block (Add block first)");
         return;
      };
      let Some((_, field)) = self.shown.fields.iter().find(|(own, _)| own == key) else {
         return;
      };

      match value_of(field, input) {
         Ok(value) => {
            self.typed.remove(key);

            if block.get(key) != Some(&value) {
               block.set(key, value);
               self.set_block(Some(block));
            }
         }
         Err(problem) => self.desk.say(format!("{key}: {problem}")),
      }
   }

   /// Takes the JSON as typed.
   fn apply_typed(&mut self, key: &str) {
      if let Some(typed) = self.typed.get(key).cloned() {
         self.change_field(key, &Input::Value(typed));
      }
   }

   fn change_block(&mut self, action: &str, is_added: bool) {
      if self.chosen.record.is_empty() {
         self.desk.explain(action, "record");
         return;
      }

      let Chosen { plugin, point, .. } = &self.chosen;
      let block = is_added.then(|| self.with_data(|data| data.new_block(plugin, point)));

      match block.transpose() {
         Ok(block) => self.set_block(block),
         Err(problem) => self.desk.warn("Plugin data", problem.message()),
      }
   }

   fn ask_file(&mut self, id: &str, kind: AskKind, title: &str) {
      let registry = Self::registry();

      match registry.format(&self.chosen.format) {
         Some(format) => {
            let pattern = format!("*{}", format.suffix);
            self.desk.ask(Ask::path(id, kind, title, &[&pattern]));
         }
         None => self.desk.explain(title, "file format"),
      }
   }

   fn export(&self, format: &Format, path: &Path) -> Outcome<()> {
      let text = self.with_data(|data| data.export(&Self::registry(), format))?;
      std::fs::write(path, text).map_err(|e| StudioError::new(system_message(&e, path)))
   }

   fn import(&self, format: &Format, path: &Path, name: &str) -> Outcome<usize> {
      let text = std::fs::read_to_string(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
      self.with_data(|data| {
         let changes = data.import_changes(&Self::registry(), format, &text)?;
         data.apply(&format.plugin, &changes, &format!("Import {name}"))
      })
   }

   fn exchange(&mut self, id: &str, path: &Path) {
      let registry = Self::registry();
      let Some(format) = registry.format(&self.chosen.format) else {
         return;
      };
      let name = path.file_name().unwrap_or_default().to_string_lossy();

      if id == EXPORT {
         match self.export(format, path) {
            Ok(()) => self.desk.say(format!("Exported {name}")),
            Err(problem) => self.desk.warn("Export", problem.message()),
         }

         return;
      }

      match self.import(format, path, &name) {
         Ok(changed) => self
            .desk
            .say(format!("Imported {name}: {changed} record(s) changed")),
         Err(problem) => self.desk.warn("Import", problem.message()),
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn records_side(&self) -> Element {
      let Chosen {
         plugin,
         point,
         map,
         record,
         ..
      } = &self.chosen;
      let plugins = self.shown.plugins.iter().cloned();
      let mut side = vec![
         Element::choice("plugin", "Plugin", plugin, plugins).with_tip(plugin),
         choice_of("point", "Attach point", point, &self.shown.points)
            .with_tip("Where the plugin's blocks go (capsule-studio ext points)"),
      ];

      if point == CELL {
         let number = |id: &str, label: &str, value: i32| {
            Element::number(id, label, i64::from(value), -CELL_RANGE, CELL_RANGE)
         };
         side.push(Element::group(
            Kind::Row,
            "cell_row",
            vec![
               choice_of("map", "Map", map, &self.shown.maps),
               number("x", "x", self.at.x),
               number("y", "y", self.at.y),
               Element::button(
                  "go",
                  "Go",
                  "Show this cell's block (the list shows the cells that have one)",
               ),
            ],
         ));
      }

      let row = |(name, has_block): &(String, bool)| {
         let mark = if *has_block { HAS_BLOCK } else { NO_BLOCK };
         Row::new(name, [format!("{mark}{name}")])
      };
      let rows = self.shown.records.iter().map(row).collect();
      let list = Element::rows("records", record, rows).growing();
      side.push(list.with_tip("●: the record has the plugin's block"));
      let has_block = self.shown.block.is_some();
      side.push(Element::group(
         Kind::Row,
         "block_row",
         vec![
            Element::button("add", "Add block", "Give the record the plugin's block")
               .when(!record.is_empty() && !has_block),
            Element::button("remove", "Remove block", "").when(has_block),
         ],
      ));
      Element::group(Kind::Column, "records_side", side).wide(LIST_WIDTH)
   }

   fn inspector(&self) -> Element {
      let Chosen { point, record, .. } = &self.chosen;
      let has_block = self.shown.block.is_some();
      let heading = match (self.shown.plugins.is_empty(), record.is_empty(), has_block) {
         (true, ..) => "No plugin with a connector is loaded".to_string(),
         (_, true, _) => "Choose a record".to_string(),
         (_, _, false) => format!("{point} {record} has no block yet"),
         _ => format!("{point} {record}"),
      };
      let fields = self.shown.fields.iter().map(|(key, field)| {
         let value = self.shown.complete.get(key).unwrap_or(&Json::Null);
         let names = match &field.kind {
            FieldKind::Reference(kind) => self.shown.names.get(kind),
            _ => None,
         };
         let typed = self.typed.get(key).map(String::as_str);
         control(key, field, value, names.map_or(&[][..], Vec::as_slice), typed)
      });
      let form = Element::section("fields", "Fields", true, fields.collect()).when(has_block);
      let problems = &self.shown.problems;
      let verdict = match (has_block, problems.is_empty()) {
         (false, _) => Element::note("problems", ""),
         (true, true) => Element::note("problems", "No problems"),
         (true, false) => Element::problem("problems", problems.join("\n")),
      };
      let inside = vec![Element::heading("heading", heading), form, verdict];
      Element::group(Kind::Scroll, "inspector", inside).growing()
   }

   fn files_side(&self) -> Element {
      let registry = Self::registry();
      let plugin = &self.chosen.plugin;
      let previews = registry
         .previews_of(plugin)
         .map(|own| (own.id.clone(), own.title.clone()));
      let formats = registry
         .formats_of(plugin)
         .map(|own| (own.id.clone(), format!("{} (*{})", own.title, own.suffix)));
      let preview = vec![
         Element::choice("preview", "", &self.chosen.preview, previews),
         Element::text("preview_text", &self.shown.preview),
      ];
      let files = vec![
         Element::choice("format", "", &self.chosen.format, formats),
         Element::group(
            Kind::Row,
            "file_row",
            vec![
               Element::button(
                  IMPORT,
                  "Import...",
                  "Read a file into the plugin's blocks (one undo step)",
               ),
               Element::button(EXPORT, "Export...", "Write the plugin's blocks to a file"),
            ],
         ),
      ];
      Element::group(
         Kind::Scroll,
         "files_side",
         vec![
            Element::section("preview_box", "Preview", true, preview),
            Element::section("files", "Files", true, files),
         ],
      )
      .wide(FILES_WIDTH)
   }
}

impl Panel for DataPanel {
   fn id(&self) -> &'static str {
      "plugin-data"
   }

   fn title(&self) -> &'static str {
      "Plugin data"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let panes = vec![self.records_side(), self.inspector(), self.files_side()];
      Element::group(Kind::Split, "plugin_data", panes)
         .growing()
         .when(!self.shown.plugins.is_empty())
   }

   fn input(&mut self, id: &str, input: Input) {
      if let Some(key) = id.strip_prefix(FIELD) {
         let field = self.shown.fields.iter().find(|(own, _)| own == key);

         if field.is_some_and(|(_, field)| is_json(field)) {
            if input == Input::Enter {
               self.apply_typed(key);
               return;
            }

            self
               .typed
               .insert(key.to_string(), input.text().unwrap_or_default().to_string());
         } else {
            self.change_field(key, &input);
         }

         return;
      }

      if let Some(key) = id.strip_prefix(APPLY) {
         self.apply_typed(key);
         return;
      }

      let before = self.chosen.clone();
      let text = input.text().unwrap_or_default();

      match id {
         "plugin" => {
            self.chosen = Chosen {
               plugin: text.to_string(),
               ..Chosen::default()
            }
         }
         "point" => {
            self.chosen.point = text.to_string();
            self.chosen.map.clear();
         }
         "map" => self.chosen.map = text.to_string(),
         "records" => self.chosen.record = text.to_string(),
         "preview" => self.chosen.preview = text.to_string(),
         "format" => self.chosen.format = text.to_string(),
         "x" | "y" => {
            let number = input.number().and_then(|number| i32::try_from(number).ok());
            let part = if id == "x" { &mut self.at.x } else { &mut self.at.y };
            *part = number.unwrap_or(*part);
         }
         "go" if self.chosen.map.is_empty() => self.desk.explain("Go", "map"),
         "go" => self.chosen.record = cell_name(&self.chosen.map, self.at),
         "add" => self.change_block("Add block", true),
         "remove" => self.change_block("Remove block", false),
         IMPORT => self.ask_file(IMPORT, AskKind::OpenFile, "Import"),
         EXPORT => self.ask_file(EXPORT, AskKind::SaveFile, "Export"),
         _ => {}
      }

      let place = |own: &Chosen| (own.plugin.clone(), own.point.clone(), own.record.clone());

      if place(&before) != place(&self.chosen) {
         self.typed.clear();
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let path = answer.value("path").filter(|path| !path.is_empty());

      if let Some(path) = path.map(PathBuf::from) {
         self.exchange(id, &path);
      }
   }

   fn refresh(&mut self) {
      if self.state() == self.key {
         return;
      }

      let mut shown = Shown::default();

      if let Err(problem) = self.read(&mut shown) {
         self.desk.say(format!("Plugin data: {problem}"));
      }

      self.shown = shown;
      self.key = self.state();
   }

   fn shown(&mut self) {
      // The connectors themselves may have changed.
      self.key.clear();
      self.refresh();
   }

   fn document(&self) -> Option<DocumentRef> {
      self.shown.document.clone()
   }
}
