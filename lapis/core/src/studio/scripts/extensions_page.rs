//! A game's own commands for the engine's virtual machines: the manifests with their checks, their progress and what
//! they use. Nothing here changes a manifest: they are the game's source files.

use std::path::{Path, PathBuf};

use crate::error::Outcome;
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind, Page};
use crate::vm_extensions::{
   CommandKind, CommandRow, Extensions, GAME_NATIVES_FILE, game_files, native_class, sandbox_manifest,
   script_sample,
};

/// The table filter's entry for every table.
const ALL_TABLES: &str = "(every table)";

/// Stands where a value is not known.
const UNKNOWN: &str = "-";

/// The kinds of commands that can be shown.
const KIND_FILTERS: [(&str, &[CommandKind]); 4] = [
   ("All ops", &CommandKind::ALL),
   ("Natives", &[CommandKind::Native]),
   ("Aliases", &[CommandKind::Alias]),
   ("Generic ops", &[CommandKind::Generic]),
];

/// The names of the questions.
const MANIFESTS: &str = "extensions.manifests";
const CONTENT: &str = "extensions.content";
const BUILD: &str = "extensions.build";
const USAGE: &str = "extensions.usage";
const SIZES: &str = "extensions.sizes";

/// Titles of the command list.
const COLUMNS: [&str; 11] = [
   "Table",
   "Id",
   "Name",
   "Kind",
   "Owner",
   "Waits",
   "Bytes",
   "GBA bytes",
   "Uses",
   "Implemented",
   "Milestone",
];

const LIST_WIDTH: i32 = 280;
const DETAIL_WIDTH: i32 = 320;

/// The page of a game's virtual machine extensions.
#[derive(Default)]
pub struct ExtensionsPage {
   extensions: Option<Extensions>,
   manifests: Vec<PathBuf>,
   usage: Vec<PathBuf>,
   sizes: Option<PathBuf>,
   /// A game's content folder, while its build folder is asked for.
   content: PathBuf,
   /// The table shown; empty for every one.
   table: String,
   /// The place in [`KIND_FILTERS`] of the kinds shown.
   kinds: usize,
   search: String,
   chosen: String,
   ask: Option<Ask>,
   status: Option<String>,
   copied: Option<String>,
   revision: u64,
}

fn or_unknown<T: ToString>(value: Option<T>) -> String {
   value.map_or(UNKNOWN.to_string(), |value| value.to_string())
}

fn yes_or_no(value: bool) -> &'static str {
   if value { "yes" } else { "no" }
}

/// A command's bytes in the build: a script native's are its owner's.
fn built_bytes(row: &CommandRow) -> String {
   match (row.built_bytes, row.owner_bytes) {
      (Some(bytes), _) => bytes.to_string(),
      (None, Some(bytes)) => format!("{bytes} (owner)"),
      (None, None) => UNKNOWN.to_string(),
   }
}

fn row_key(row: &CommandRow) -> String {
   format!("{}/{}/{}", row.table, row.manifest, row.id)
}

/// Everything about a command, line by line.
fn details(row: &CommandRow) -> String {
   let listed = |parts: &[String]| {
      if parts.is_empty() {
         "none".to_string()
      } else {
         parts.join(", ")
      }
   };
   let owner = Some(row.owner.as_str()).filter(|owner| !owner.is_empty());
   let steps = || row.steps.iter().map(|step| format!("   {step}"));
   let mut lines = vec![
      format!(
         "{} ({:#04x}) in {} — {}, {}",
         row.name,
         row.id,
         row.table,
         row.kind.word(),
         row.manifest
      ),
      format!(
         "Owner {}, tier {}{}",
         or_unknown(owner),
         row.tier,
         if row.waits { ", may wait" } else { "" }
      ),
      format!("Operands: {}", listed(&row.operands)),
   ];

   if row.kind == CommandKind::Native {
      lines.push(format!("Native: {}", row.symbol));
      lines.push(format!("Reason: {}", row.reason));

      if let Some(is_implemented) = row.is_implemented {
         let runs = if is_implemented {
            "yes"
         } else {
            "no (its generic stand-in)"
         };
         let milestone = Some(row.milestone.as_str()).filter(|milestone| !milestone.is_empty());
         lines.push(format!("Implemented by the game: {runs}"));
         lines.push(format!(
            "Milestone: {}, class: {}",
            or_unknown(milestone),
            native_class(&row.reason)
         ));
         lines.push(format!("Owner's GBA bytes: {}", or_unknown(row.owner_bytes)));
      }

      if !row.steps.is_empty() {
         lines.push(format!("Alias candidate ({}):", row.parity));
         lines.extend(steps());
      }
   } else {
      lines.push("Steps:".to_string());
      lines.extend(steps());
   }

   if !row.glitches.is_empty() {
      lines.push(format!("Glitch hooks: {}", row.glitches.join(", ")));
   }

   lines.join("\n")
}

fn file_name(path: &Path) -> String {
   path
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned()
}

impl ExtensionsPage {
   /// Reads manifests with usage records and sizes. Tells whether they could be read.
   pub fn load(&mut self, manifests: Vec<PathBuf>, usage: Vec<PathBuf>, sizes: Option<PathBuf>) -> bool {
      match Extensions::load(&manifests, &usage, sizes.as_deref()) {
         Ok(extensions) => {
            self.status = Some(format!(
               "Extensions: {} ops in {} manifests",
               extensions.rows.len(),
               manifests.len()
            ));
            self.table.clear();
            self.chosen = extensions.rows.first().map(row_key).unwrap_or_default();
            self.extensions = Some(extensions);
            (self.manifests, self.usage, self.sizes) = (manifests, usage, sizes);
            self.revision += 1;
            true
         }
         Err(problem) => {
            self.status = Some(format!("Extensions: {}", problem.message()));
            false
         }
      }
   }

   /// Reads the script machine's files found in a game's folders.
   pub fn open_game(&mut self, folders: &[PathBuf]) -> bool {
      match game_files(folders) {
         Ok((manifests, usage)) if manifests.len() > 1 => self.load(manifests, usage, None),
         Ok(_) => {
            let folders: Vec<String> = folders
               .iter()
               .map(|folder| folder.display().to_string())
               .collect();
            self.status = Some(format!(
               "Open game: no {GAME_NATIVES_FILE} under {}",
               folders.join(", ")
            ));
            false
         }
         Err(problem) => {
            self.status = Some(format!("Open game: {}", problem.message()));
            false
         }
      }
   }

   fn load_sample(&mut self, title: &str, sample: Outcome<(Vec<PathBuf>, Vec<PathBuf>)>) {
      match sample {
         Ok((manifests, usage)) => {
            self.load(manifests, usage, None);
         }
         Err(problem) => self.status = Some(format!("{title}: {}", problem.message())),
      }
   }

   fn shown_rows(&self) -> Vec<&CommandRow> {
      let table = Some(self.table.as_str()).filter(|table| !table.is_empty());
      let kinds = KIND_FILTERS
         .get(self.kinds)
         .map_or(&CommandKind::ALL[..], |(_, kinds)| *kinds);
      let filtered = |extensions| Extensions::filtered(extensions, table, kinds, &self.search);
      self.extensions.as_ref().map(filtered).unwrap_or_default()
   }

   fn files(&self) -> Element {
      let has_manifests = !self.manifests.is_empty();
      let named = |what: &str, paths: &[PathBuf]| -> Vec<String> {
         paths
            .iter()
            .map(|path| format!("{what}: {}", file_name(path)))
            .collect()
      };
      let mut files = named("manifest", &self.manifests);
      files.extend(named("usage", &self.usage));
      files.extend(
         self
            .sizes
            .iter()
            .map(|path| format!("sizes: {}", file_name(path))),
      );
      let files = files.iter().enumerate();
      let files = files.map(|(at, file)| Row::new(at.to_string(), [file.as_str()]));
      let summary = self
         .extensions
         .as_ref()
         .map(Extensions::summary)
         .unwrap_or_default();
      let progress = summary.iter().map(|table| {
         Row::new(
            &*table.table,
            [
               table.table.clone(),
               table.commands.to_string(),
               table.generic.to_string(),
               format!("{} ({}%)", table.aliases, table.alias_percent()),
               table.natives.to_string(),
               table.proven.to_string(),
               or_unknown(table.unused),
            ],
         )
      });
      let classes = self
         .extensions
         .as_ref()
         .map(Extensions::native_classes)
         .unwrap_or_default();
      let classes = classes.iter().map(|(class, natives, uses)| {
         Row::new(&**class, [class.clone(), natives.to_string(), uses.to_string()])
      });
      let text = |title: &'static str| (title, CellForm::Text);
      Element::group(
         Kind::Column,
         "files_pane",
         vec![
            Element::button(
               "open",
               "Open manifests...",
               "Read capsule.vm-ext/1 manifests (one game's)",
            ),
            Element::button(
               "sample",
               "Sample",
               "The engine sandbox's manifest (simple shapes)",
            ),
            Element::button(
               "script_sample",
               "Script sample",
               "The engine's field script VM with its natives sample (simple shapes)",
            ),
            Element::button(
               "open_game",
               "Open game...",
               "A game's script natives: its import's content folder, then its build folder",
            ),
            Element::button(
               "add_usage",
               "Add usage...",
               "The banks' usage records (capsule.vm-usage/1)",
            )
            .when(has_manifests),
            Element::button(
               "add_sizes",
               "Add GBA sizes...",
               "An nm -S -C listing of a GBA build",
            )
            .when(has_manifests),
            Element::rows("files", "", files.collect()).growing(),
            Element::table(
               "progress",
               "",
               [
                  "Table", "Ops", "Generic", "Aliases", "Natives", "Proven", "Unused",
               ]
               .map(text),
               progress.collect(),
            )
            .growing(),
            Element::table(
               "classes",
               "",
               ["Natives by class", "Natives", "Uses"].map(text),
               classes.collect(),
            )
            .growing(),
         ],
      )
      .wide(LIST_WIDTH)
   }

   fn commands(&self) -> Element {
      let tables = self
         .extensions
         .as_ref()
         .map(Extensions::tables)
         .unwrap_or_default();
      let tables = std::iter::once(("", ALL_TABLES)).chain(tables.into_iter().map(|table| (table, table)));
      let kinds = KIND_FILTERS
         .iter()
         .enumerate()
         .map(|(at, (label, _))| (at.to_string(), *label));
      let rows = self.shown_rows().into_iter().map(|row| {
         let cells = [
            row.table.clone(),
            format!("{:#04x}", row.id),
            row.name.clone(),
            row.kind.word().to_string(),
            row.owner.clone(),
            if row.waits {
               "yes".to_string()
            } else {
               String::new()
            },
            or_unknown(row.size),
            built_bytes(row),
            or_unknown(row.uses),
            or_unknown(row.is_implemented.map(yes_or_no)),
            row.milestone.clone(),
         ];
         Row::new(row_key(row), cells)
      });
      Element::group(
         Kind::Column,
         "commands_pane",
         vec![
            Element::group(
               Kind::Row,
               "filters",
               vec![
                  Element::choice("table", "", &self.table, tables),
                  Element::choice("kinds", "", self.kinds.to_string(), kinds),
                  Element::new(Kind::Search, "search", "Name or reason").with_value(&self.search),
               ],
            ),
            Element::table(
               "commands",
               &self.chosen,
               COLUMNS.map(|title| (title, CellForm::Text)),
               rows.collect(),
            )
            .growing(),
         ],
      )
      .growing()
   }

   fn findings(&self) -> Element {
      let shown = self.shown_rows();
      let chosen = shown
         .iter()
         .find(|row| row_key(row) == self.chosen)
         .or(shown.first());
      let checks = self.extensions.as_ref().map(|extensions| {
         let errors = extensions.errors.iter().map(|error| format!("error: {error}"));
         let warnings = extensions
            .warnings
            .iter()
            .map(|warning| format!("warning: {warning}"));
         let lines: Vec<String> = errors.chain(warnings).collect();

         if lines.is_empty() {
            Element::text("checks", "Checks: no errors, no warnings.")
         } else {
            Element::problem("checks", lines.join("\n"))
         }
      });
      let mut children = vec![Element::text(
         "details",
         chosen.map(|row| details(row)).unwrap_or_default(),
      )];
      children.extend(checks);
      children.push(
         Element::button(
            "report",
            "Copy report",
            "The natives with their reasons, owners and sizes",
         )
         .when(self.extensions.is_some()),
      );
      Element::group(Kind::Scroll, "details_pane", children).wide(DETAIL_WIDTH)
   }
}

impl Page for ExtensionsPage {
   fn id(&self) -> &str {
      "vm_ext"
   }

   fn title(&self) -> &str {
      "VM extensions"
   }

   fn revision(&self) -> u64 {
      self.revision
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "extensions",
         vec![self.files(), self.commands(), self.findings()],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      let value = input.text().unwrap_or_default().to_string();

      match id {
         "open" => {
            self.ask = Some(
               Ask::path(
                  MANIFESTS,
                  AskKind::OpenFile,
                  "Open VM extension manifests",
                  &["*.json"],
               )
               .several(),
            );
         }
         "sample" => self.load_sample("Sample", sandbox_manifest().map(|file| (vec![file], Vec::new()))),
         "script_sample" => self.load_sample("Script sample", script_sample()),
         "open_game" => {
            self.ask = Some(Ask::path(
               CONTENT,
               AskKind::Folder,
               "The game's imported content",
               &[],
            ));
         }
         "add_usage" => {
            self.ask = Some(Ask::path(USAGE, AskKind::OpenFile, "Add usage records", &["*.json"]).several());
         }
         "add_sizes" => {
            self.ask = Some(Ask::path(
               SIZES,
               AskKind::OpenFile,
               "Add GBA sizes",
               &["*.txt", "*.nm"],
            ));
         }
         "report" => {
            if let Some(extensions) = &self.extensions {
               self.copied = Some(extensions.report());
               self.status = Some("Extensions: the natives' report is on the clipboard".to_string());
            }
         }
         "table" => self.table = value,
         "kinds" => self.kinds = value.parse().unwrap_or(0),
         "search" => self.search = value,
         "commands" if input.text().is_some() => self.chosen = value,
         _ => return,
      }

      // Another list starts at its first command.
      if ["table", "kinds", "search"].contains(&id) {
         self.chosen = self
            .shown_rows()
            .first()
            .map(|row| row_key(row))
            .unwrap_or_default();
      }

      self.revision += 1;
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let path = answer.value("path").map(PathBuf::from);

      match (id, path) {
         (MANIFESTS, Some(_)) => {
            self.load(answer.paths(), Vec::new(), None);
         }
         (CONTENT, Some(folder)) => {
            self.content = folder;
            self.ask = Some(Ask::path(
               BUILD,
               AskKind::Folder,
               "The game's build folder (Cancel: none)",
               &[],
            ));
         }
         (BUILD, build) => {
            let folders: Vec<PathBuf> = std::iter::once(self.content.clone()).chain(build).collect();
            self.open_game(&folders);
         }
         (USAGE, Some(_)) => {
            let usage = self.usage.iter().cloned().chain(answer.paths()).collect();
            self.load(self.manifests.clone(), usage, self.sizes.clone());
         }
         (SIZES, Some(file)) => {
            self.load(self.manifests.clone(), self.usage.clone(), Some(file));
         }
         _ => {}
      }
   }

   fn take_status(&mut self) -> Option<String> {
      self.status.take()
   }

   fn take_copied(&mut self) -> Option<String> {
      self.copied.take()
   }

   fn is_dirty(&self) -> bool {
      false
   }

   fn undo_label(&self) -> Option<String> {
      None
   }

   fn redo_label(&self) -> Option<String> {
      None
   }

   fn undo(&mut self) {}

   fn redo(&mut self) {}

   fn save(&mut self) -> Outcome<()> {
      Ok(())
   }
}
