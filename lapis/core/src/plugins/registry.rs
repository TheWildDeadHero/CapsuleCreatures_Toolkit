//! What the open game's plugins add to the editor. It is Python code, so it runs in the Python editor; without one,
//! a plugin's connector still works and the rest says what it needs.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::connectors::loading::{load_natively, sources_of};
use super::manifest::{CONNECTOR_API, PluginInfo};
use super::python::Failure;
use super::{project, purity, python, versions};
use crate::battle::RenameChange;
use crate::compilers::manifest_paths::resolved;
use crate::documents::DocumentRef;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::{Cell, Diagnostic, Severity};

/// The numbers of the plugin interface that plugins may be written for.
const INTERFACES: std::ops::RangeInclusive<i64> = 1..=4;

/// The version plugins compare their requirements with.
const STUDIO_VERSION: &str = "2026.12.28.1297";

/// What parts a plugin's id from the name of something it adds.
const ID_MARK: char = '/';

/// A plugin that loaded.
#[derive(Clone, Debug)]
pub struct Plugin {
   /// Its id.
   pub id: String,
   /// Its title.
   pub title: String,
   /// Whether it has a connector.
   pub has_connector: bool,
}

/// What a native panel is part of, by the names the Python side has for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPart {
   /// A page or tab of its own.
   Page,
   /// A tab of the Bestiary.
   BestiaryTab,
   /// The settings of a map tool.
   MapTool,
}

impl PanelPart {
   /// Its name on the Python side.
   pub const fn name(self) -> &'static str {
      match self {
         Self::Page => "panel",
         Self::BestiaryTab => "bestiary_tab",
         Self::MapTool => "tool",
      }
   }
}

/// A native panel of a plugin: described as data, and drawn here.
#[derive(Clone, Debug)]
pub struct Panel {
   /// The plugin.
   pub plugin: String,
   /// The panel's id.
   pub id: String,
   /// Its title.
   pub title: String,
   /// The pages that show it.
   pub hosts: Vec<String>,
   /// What it is part of.
   pub part: PanelPart,
}

/// A tool for the map.
#[derive(Clone, Debug)]
pub struct MapTool {
   /// Its id.
   pub id: String,
   /// What its button says.
   pub label: String,
   /// What it does.
   pub tooltip: String,
   /// How cells are chosen: "line", "rect" or "click".
   pub stroke: String,
   /// Its settings; nothing when it has none.
   pub settings: Option<Panel>,
}

/// Something drawn over a map.
#[derive(Clone, Debug)]
pub struct MapOverlay {
   /// Its id.
   pub id: String,
   /// Its title.
   pub title: String,
}

/// A command of a plugin.
#[derive(Clone, Debug)]
pub struct Command {
   /// The plugin.
   pub plugin: String,
   /// The group it is in.
   pub group: String,
   /// Its name.
   pub name: String,
   /// What it does.
   pub help: String,
}

/// A file format for a plugin's blocks.
#[derive(Clone, Debug)]
pub struct Format {
   /// Its id.
   pub id: String,
   /// Its title.
   pub title: String,
   /// The end of its files' names, with the dot.
   pub suffix: String,
   /// The plugin whose blocks it holds.
   pub plugin: String,
   /// Whether it can write files.
   pub exports: bool,
   /// Whether it can read files.
   pub imports: bool,
}

/// A text that shows a record's block.
#[derive(Clone, Debug)]
pub struct Preview {
   /// Its id.
   pub id: String,
   /// Its title.
   pub title: String,
   /// The plugin whose blocks it shows.
   pub plugin: String,
   /// The attach points it is for; none: all of the plugin's.
   pub points: Vec<String>,
}

/// An importer for the bestiary.
#[derive(Clone, Debug)]
pub struct Importer {
   /// Its id.
   pub id: String,
   /// Its title.
   pub title: String,
   /// What it reads.
   pub description: String,
   /// The files it reads, as file dialogs of the Python editor name them.
   pub filter: String,
}

/// What a bestiary importer did.
pub struct Imported {
   /// Its report.
   pub report: Vec<String>,
   /// The bestiary's new data.
   pub data: Json,
}

/// What a game's plugins add.
#[derive(Default)]
pub struct Registry {
   /// The game's project manifest.
   pub project: PathBuf,
   /// The plugins that loaded.
   pub plugins: Vec<Plugin>,
   /// What did not load: the folder, and why.
   pub errors: Vec<(String, String)>,
   /// Panels for the pages.
   pub panels: Vec<Panel>,
   /// Tools for the map.
   pub tools: Vec<MapTool>,
   /// Overlays for the map.
   pub overlays: Vec<MapOverlay>,
   /// Commands.
   pub commands: Vec<Command>,
   /// Folders of battle templates, with the plugin.
   pub templates: Vec<(String, PathBuf)>,
   /// File formats.
   pub formats: Vec<Format>,
   /// Previews.
   pub previews: Vec<Preview>,
   /// Tabs of the bestiary.
   pub bestiary_tabs: Vec<Panel>,
   /// Importers for the bestiary.
   pub importers: Vec<Importer>,
   pub(super) has_hover_texts: bool,
   pub(super) has_validators: bool,
   has_bestiary_validators: bool,
   has_rename_hooks: bool,
}

thread_local! {
   static ACTIVE: RefCell<Option<Rc<Registry>>> = const { RefCell::new(None) };
}

fn text(own: &Json, key: &str) -> String {
   own.text(key).unwrap_or_default().to_string()
}

pub(super) fn texts(own: &Json, key: &str) -> Vec<String> {
   own.entries(key)
      .iter()
      .filter_map(Json::as_text)
      .map(str::to_string)
      .collect()
}

fn severity(level: Option<&str>) -> Severity {
   match level {
      Some("error") => Severity::Error,
      Some("warning") => Severity::Warning,
      _ => Severity::Info,
   }
}

/// The two whole numbers of a cell.
pub(super) fn cell_of(value: Option<&Json>) -> Option<Cell> {
   let [x, y] = value?.as_array()?.as_slice() else {
      return None;
   };
   let number = |value: &Json| i32::try_from(value.as_integer()?).ok();
   Some(Cell::new(number(x)?, number(y)?))
}

fn findings(value: &Json) -> Vec<Diagnostic> {
   let entries = value.as_array().into_iter().flatten();
   entries
      .map(|own| Diagnostic {
         severity: severity(own.text("level")),
         message: text(own, "message"),
         map: own.text("map").map(str::to_string),
         at: cell_of(own.get("at")),
         source: text(own, "plugin"),
      })
      .collect()
}

/// Finds the only thing with an id: the whole one, or the part after the plugin's.
fn found_by_id<'a, T>(items: &'a [T], id_of: impl Fn(&T) -> &str, id: &str) -> Option<&'a T> {
   let short = |own: &str| own.split_once(ID_MARK).is_some_and(|(_, name)| name == id) || own == id;
   let whole: Vec<&T> = items.iter().filter(|own| id_of(own) == id).collect();
   let found = if whole.is_empty() {
      items.iter().filter(|own| short(id_of(own))).collect()
   } else {
      whole
   };
   (found.len() == 1).then(|| found[0])
}

/// Checks a plugin and reads its connector without Python.
fn load_one(folder: &Path, loaded: &[Plugin]) -> Outcome<(Plugin, Option<String>)> {
   let plugin = PluginInfo::read(folder)?;
   let id = &plugin.id;

   if loaded.iter().any(|own| own.id == *id) {
      refuse!("plugin {id}: loaded twice ({})", plugin.folder.display());
   }

   if !INTERFACES.contains(&plugin.api) {
      let (first, last) = (INTERFACES.start(), INTERFACES.end());
      refuse!(
         "plugin {id}: written for plugin API {}; this studio has API {last} (it loads plugins written for API {first} \
          to {last})",
         plugin.api
      );
   }

   if let Some(needed) = &plugin.studio
      && !versions::satisfies(STUDIO_VERSION, needed)?
   {
      refuse!("plugin {id}: needs capsule-studio {needed}; this is {STUDIO_VERSION}");
   }

   let is_missing = |own: &&String| !loaded.iter().any(|other| other.id == **own);
   let missing: Vec<&str> = plugin
      .plugins
      .iter()
      .filter(is_missing)
      .map(String::as_str)
      .collect();

   if !missing.is_empty() {
      refuse!(
         "plugin {id}: needs plugin(s) {} (list them first)",
         missing.join(", ")
      );
   }

   if plugin.connector.is_some() && plugin.api < CONNECTOR_API {
      refuse!(
         "plugin {id}: has a connector, which needs plugin API {CONNECTOR_API} (plugin.json \"api\" is {})",
         plugin.api
      );
   }

   purity::check(&plugin)?;
   load_natively(std::slice::from_ref(&plugin.folder))
      .map_err(|e| StudioError::new(format!("plugin {id}: {e}")))?;
   let lacks = python::check().err().filter(|_| plugin.has_extension);
   let note = lacks.map(|problem| format!("plugin {id}: what it adds to the editor is left out: {problem}"));
   Ok((
      Plugin {
         id: id.clone(),
         title: plugin.title.clone(),
         has_connector: plugin.connector.is_some(),
      },
      note,
   ))
}

impl Registry {
   /// Loads the plugins a game lists. What does not load is in [`Registry::errors`]; only a project manifest that
   /// cannot be read is an error here.
   pub fn load(project: &Path) -> Outcome<Self> {
      let project = resolved(project);
      let folders = project::plugin_folders(&project, &project::read(&project)?)?;
      let mut registry = Self {
         project,
         ..Self::default()
      };

      if folders.is_empty() {
         return Ok(registry);
      }

      let shown = folders.iter().map(|folder| folder.display().to_string());
      let question = registry.question(&[("folders", Json::array(shown))]);

      match python::ask("load", question) {
         Ok(answer) => registry.take(&answer),
         Err(Failure::Missing(_)) => registry.load_natively(&folders),
         Err(failure) => {
            let shown = registry.project.display().to_string();
            registry.errors.push((shown, failure.problem().to_string()));
         }
      }

      Ok(registry)
   }

   fn load_natively(&mut self, folders: &[PathBuf]) {
      for folder in folders {
         let shown = folder.display().to_string();

         match load_one(folder, &self.plugins) {
            Ok((plugin, note)) => {
               self.plugins.push(plugin);
               self.errors.extend(note.map(|note| (shown, note)));
            }
            Err(problem) => self.errors.push((shown, problem.to_string())),
         }
      }
   }

   /// Takes what the Python side found.
   fn take(&mut self, found: &Json) {
      // Every entry is the plugin and what it added.
      let added = |kind: &str| -> Vec<(String, Json)> {
         let entries = found.entries(kind).iter();
         entries
            .filter_map(|own| match own.as_array()?.as_slice() {
               [plugin, own] => Some((plugin.as_text()?.to_string(), own.clone())),
               _ => None,
            })
            .collect()
      };
      let contributions = |kind: &str| added(kind).into_iter().map(|(_, own)| own);
      let panels = |part: PanelPart| -> Vec<Panel> {
         contributions(part.name())
            .filter(|own| own.get("shown").is_none_or(Json::is_true))
            .map(|own| Panel {
               plugin: text(&own, "plugin"),
               id: text(&own, "id"),
               title: text(&own, "title"),
               hosts: texts(&own, "hosts"),
               part,
            })
            .collect()
      };
      let plugins = found.entries("plugins").iter();
      self.plugins = plugins
         .map(|own| Plugin {
            id: text(own, "id"),
            title: text(own, "title"),
            has_connector: own.get("connector").is_some_and(Json::is_true),
         })
         .collect();
      let errors = found.entries("errors").iter();
      self.errors = errors
         .filter_map(|own| match own.as_array()?.as_slice() {
            [folder, problem] => Some((folder.as_text()?.to_string(), problem.as_text()?.to_string())),
            _ => None,
         })
         .collect();
      self.panels = panels(PanelPart::Page);
      self.bestiary_tabs = panels(PanelPart::BestiaryTab);
      let settings = |plugin: &str, own: &Json| Panel {
         plugin: plugin.to_string(),
         id: text(own, "id"),
         title: text(own, "label"),
         hosts: Vec::new(),
         part: PanelPart::MapTool,
      };
      self.tools = added(PanelPart::MapTool.name())
         .into_iter()
         .map(|(plugin, own)| MapTool {
            id: text(&own, "id"),
            label: text(&own, "label"),
            tooltip: text(&own, "tooltip"),
            stroke: text(&own, "stroke"),
            settings: own
               .get("options")
               .is_some_and(Json::is_true)
               .then(|| settings(&plugin, &own)),
         })
         .collect();
      self.overlays = contributions("overlay")
         .map(|own| MapOverlay {
            id: text(&own, "id"),
            title: text(&own, "title"),
         })
         .collect();
      self.commands = contributions("command")
         .map(|own| Command {
            plugin: text(&own, "plugin"),
            group: text(&own, "group"),
            name: text(&own, "name"),
            help: text(&own, "help"),
         })
         .collect();
      self.templates = added("template")
         .into_iter()
         .filter_map(|(plugin, folder)| Some((plugin, PathBuf::from(folder.as_text()?))))
         .collect();
      self.formats = contributions("format")
         .map(|own| Format {
            id: text(&own, "id"),
            title: text(&own, "title"),
            suffix: text(&own, "suffix"),
            plugin: text(&own, "plugin"),
            exports: own.get("exports").is_some_and(Json::is_true),
            imports: own.get("imports").is_some_and(Json::is_true),
         })
         .collect();
      self.previews = contributions("preview")
         .map(|own| Preview {
            id: text(&own, "id"),
            title: text(&own, "title"),
            plugin: text(&own, "plugin"),
            points: texts(&own, "points"),
         })
         .collect();
      self.importers = contributions("bestiary_importer")
         .map(|own| Importer {
            id: text(&own, "id"),
            title: text(&own, "title"),
            description: text(&own, "description"),
            filter: text(&own, "filter"),
         })
         .collect();
      let has = |kind: &str| !found.entries(kind).is_empty();
      self.has_hover_texts = has("hover");
      self.has_validators = has("validator");
      self.has_bestiary_validators = has("bestiary_validator");
      self.has_rename_hooks = has("rename_hook");
   }

   /// A question about this game.
   pub(super) fn question(&self, given: &[(&str, Json)]) -> Json {
      let project = self.project.display().to_string();
      Json::object([("project", project.into())]).with(given)
   }

   // -- what is there ------------------------------------------------------------------------------------------------

   /// The formats of a plugin's blocks.
   pub fn formats_of(&self, plugin: &str) -> impl Iterator<Item = &Format> {
      self.formats.iter().filter(move |own| own.plugin == plugin)
   }

   /// The previews of a plugin's blocks.
   pub fn previews_of(&self, plugin: &str) -> impl Iterator<Item = &Preview> {
      self.previews.iter().filter(move |own| own.plugin == plugin)
   }

   /// A format by its id.
   pub fn format(&self, id: &str) -> Option<&Format> {
      found_by_id(&self.formats, |own| &own.id, id)
   }

   /// A preview by its id.
   pub fn preview(&self, id: &str) -> Option<&Preview> {
      found_by_id(&self.previews, |own| &own.id, id)
   }

   /// A bestiary importer by its id.
   pub fn importer(&self, id: &str) -> Outcome<&Importer> {
      let found = found_by_id(&self.importers, |own| &own.id, id);
      found.ok_or_else(|| {
         let known: Vec<&str> = self.importers.iter().map(|own| own.id.as_str()).collect();
         let known = if known.is_empty() {
            "none is registered".to_string()
         } else {
            known.join(", ")
         };
         StudioError::new(format!("no bestiary importer {} ({known})", repr_text(id)))
      })
   }

   /// The panels a page shows.
   pub fn panels_for<'a>(&'a self, hosts: &'a [&str]) -> impl Iterator<Item = &'a Panel> {
      let is_shown = |own: &&Panel| own.hosts.iter().any(|host| hosts.contains(&host.as_str()));
      self.panels.iter().filter(is_shown)
   }

   // -- what runs ----------------------------------------------------------------------------------------------------

   /// The findings an answer holds; a failure is one.
   pub(super) fn findings_of(answer: Result<Json, Failure>) -> Vec<Diagnostic> {
      match answer {
         Ok(answer) => findings(&answer),
         Err(failure) => {
            let message = format!("validator failed: {}", failure.problem());
            let mut failed = Diagnostic::new(Severity::Error, message);
            failed.source = "plugins".to_string();
            vec![failed]
         }
      }
   }

   /// The plugins' findings in the bestiary.
   pub fn check_bestiary(
      &self,
      project: &Path,
      world: Option<&Path>,
      documents: &[DocumentRef],
   ) -> Vec<Diagnostic> {
      if !self.has_bestiary_validators {
         return Vec::new();
      }

      let question = self.bestiary_question(project, world, documents, &[]);
      Self::findings_of(python::ask("check_bestiary", question))
   }

   fn bestiary_question(
      &self,
      project: &Path,
      world: Option<&Path>,
      documents: &[DocumentRef],
      given: &[(&str, Json)],
   ) -> Json {
      let world = world.map_or(Json::Null, |path| path.display().to_string().into());
      self
         .question(&[
            ("project", project.display().to_string().into()),
            ("world", world),
            ("sources", sources_of(documents)),
         ])
         .with(given)
   }

   /// Runs a bestiary importer: nothing changes here, its new data is given.
   pub fn import_bestiary(
      &self,
      project: &Path,
      importer: &str,
      (source, options): (&Path, &[String]),
      world: Option<&Path>,
      documents: &[DocumentRef],
   ) -> Outcome<Imported> {
      let given = [
         ("importer", importer.into()),
         ("source", source.display().to_string().into()),
         ("options", Json::array(options.iter().map(String::as_str))),
      ];
      let answer = python::ask(
         "import_bestiary",
         self.bestiary_question(project, world, documents, &given),
      )
      .map_err(Failure::problem)?;
      Ok(Imported {
         report: texts(&answer, "report"),
         data: answer.get("data").cloned().unwrap_or(Json::Null),
      })
   }

   /// Lets the plugins follow a rename of the battle. Gives the places that name the entry.
   pub fn follow_rename(&self, change: &RenameChange<'_>) -> Outcome<Vec<String>> {
      if !self.has_rename_hooks {
         return Ok(Vec::new());
      }

      let question = self.question(&[
         ("kind", change.list.into()),
         ("old", change.old.into()),
         ("new", change.new.map_or(Json::Null, Json::from)),
         ("label", change.label.into()),
         ("sources", sources_of(&change.project.edited_documents())),
      ]);
      let answer = python::ask("rename", question).map_err(Failure::problem)?;

      if change.new.is_some() {
         for own in answer.entries("changed") {
            let [Json::Text(path), Json::Text(schema), data] = own.as_array().map_or(&[][..], Vec::as_slice)
            else {
               continue;
            };
            let document = change.project.game_document(Path::new(path), schema)?;
            document.edit(change.label, |own| {
               *own = data.clone();
               Ok(())
            })?;
         }
      }

      Ok(texts(&answer, "places"))
   }
}

/// Loads the plugins of a game and keeps them for everything that asks for them.
pub fn use_game(project: &Path) -> Outcome<Rc<Registry>> {
   ACTIVE.set(None);
   let registry = Rc::new(Registry::load(project)?);
   ACTIVE.set(Some(Rc::clone(&registry)));
   Ok(registry)
}

/// Forgets the plugins: no game is open.
pub fn forget_game() {
   ACTIVE.set(None);
}

/// The plugins of the open game.
pub fn active() -> Option<Rc<Registry>> {
   ACTIVE.with_borrow(Clone::clone)
}

/// The folders of battle templates of the open game's plugins, with the plugins.
pub fn battle_templates() -> Vec<(String, PathBuf)> {
   active().map_or(Vec::new(), |own| own.templates.clone())
}
