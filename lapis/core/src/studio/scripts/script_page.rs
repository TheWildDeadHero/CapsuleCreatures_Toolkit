//! The sources of a game's scripts: the outline on the left, the sources with the problems below them in the middle,
//! the settings and the placeholders on the right.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::highlight::{marks_of, problem_marks};
use super::history::{EditedScripts, Rename};
use super::{placeholders_panel, settings_panel};
use crate::compilers::manifest_paths::relative_to_folder;
use crate::compilers::script::Language;
use crate::compilers::script::diagnostics::{Diagnostic, Severity};
use crate::compilers::script::language::TYPES;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::scripts::completion::{DeclaredNames, completions};
use crate::scripts::language_words::{STATEMENT_TEMPLATES, keywords};
use crate::scripts::renames::{Declaration, wrap_is_on};
use crate::scripts::{CheckResult, OutlineKind, ScriptProject};
use crate::studio::GameRef;
use crate::studio::form::{CellForm, Element, Input, Kind, Mark, MenuItem, Reveal, Row, Tone};
use crate::studio::page::{Answer, Ask, AskKind, Completion, Page};

mod tools;

/// Starts the id of a source's text, and the key of its row in the outline.
const SOURCE_PREFIX: &str = "source:";

/// Starts the key of a declaration's row in the outline.
const ITEM_PREFIX: &str = "item:";

/// The outline's group of the sources.
const SOURCES: &str = "Sources";

/// Starts the menu entry that inserts a statement.
const INSERT_PREFIX: &str = "insert:";

/// The names of the questions.
const DECLARE: &str = "scripts.declare";
const RENAME: &str = "scripts.rename";
const ADD_SOURCE: &str = "scripts.add_source";
const OPEN: &str = "scripts.open";
const CREATE: &str = "scripts.create";

/// The name of a new manifest's first source.
const FIRST_SOURCE: &str = "main";

/// The files a new source and a new manifest are offered as.
const NEW_SOURCE: &str = "new.cscript";
const NEW_MANIFEST: &str = "scripts.json";

/// Highest value a new variable's range starts with.
const USUAL_HIGHEST: i64 = 255;

/// Highest value a variable's range can name.
const HIGHEST: i64 = i32::MAX as i64;

const OUTLINE_WIDTH: i32 = 260;
const SIDE_WIDTH: i32 = 340;

/// A change of the scripts.
pub type Change = Box<dyn FnOnce(&mut ScriptProject) -> Outcome<()>>;

/// What a panel does with an input.
pub enum Reaction {
   /// A change of the scripts, with its name for Undo.
   Change(String, Change),
   /// A question.
   Ask(Ask),
   /// Only something shown changed.
   Shown,
}

/// The last check of the scripts.
struct Checked {
   result: CheckResult,
   names: DeclaredNames,
}

/// The colors of a source, kept as long as its text stays the same.
type ColoredText = (Rc<str>, Vec<Mark>);

/// The page of a game's script sources.
pub struct ScriptPage {
   game: GameRef,
   scripts: Option<EditedScripts>,
   /// Why the scripts cannot be shown.
   problem: String,
   language: Option<Rc<Language>>,
   keywords: HashSet<String>,
   checked: Option<Checked>,
   /// Why the last check could not run.
   failure: String,
   /// The source in front.
   front: String,
   /// The panel in front, on the right.
   side: String,
   /// The outline's groups that were opened or closed.
   groups: HashMap<String, bool>,
   outline_row: String,
   problem_row: String,
   placeholders: placeholders_panel::Chosen,
   colors: RefCell<HashMap<String, ColoredText>>,
   /// Where the cursor of each source was seen last; it starts at the top.
   cursors: RefCell<HashMap<String, usize>>,
   reveals: HashMap<String, Reveal>,
   /// Requests to show a line so far.
   requests: u64,
   /// The declaration the open question renames.
   renamed: String,
   ask: Option<Ask>,
   status: Option<String>,
   revision: u64,
}

impl ScriptPage {
   /// The page for the scripts the game names.
   pub fn new(game: &GameRef) -> Self {
      let language = Language::current().ok();
      let mut page = Self {
         game: Rc::clone(game),
         scripts: None,
         problem: String::new(),
         keywords: language.as_deref().map(keywords).unwrap_or_default(),
         language,
         checked: None,
         failure: String::new(),
         front: String::new(),
         side: "settings".to_string(),
         groups: HashMap::new(),
         outline_row: String::new(),
         problem_row: String::new(),
         placeholders: placeholders_panel::Chosen::default(),
         colors: RefCell::default(),
         cursors: RefCell::default(),
         reveals: HashMap::new(),
         requests: 0,
         renamed: String::new(),
         ask: None,
         status: None,
         revision: 0,
      };

      match game.named_file("scripts") {
         Some(file) => page.open(&file),
         None => page.problem = "The game names no scripts manifest.".to_string(),
      }

      page
   }

   /// The scripts, once they are open.
   pub fn project(&self) -> Option<&ScriptProject> {
      self.scripts.as_ref().map(|scripts| &scripts.project)
   }

   fn open(&mut self, file: &Path) {
      match EditedScripts::open(file, self.game.workspace()) {
         Ok(scripts) => {
            self.front = scripts.project.sources().into_iter().next().unwrap_or_default();
            self.scripts = Some(scripts);
            self.problem.clear();
            self.check();
         }
         Err(problem) => {
            self.problem = problem.message().to_string();
            self.revision += 1;
         }
      }
   }

   /// Compiles the sources as they are now.
   fn check(&mut self) {
      let Some(project) = self.scripts.as_ref().map(|scripts| &scripts.project) else {
         return;
      };

      match project.check() {
         Ok(result) => {
            let verdict = if result.is_sound() {
               "Compiles"
            } else {
               "Does not compile"
            };
            self.status = Some(format!("{verdict}: {}", result.summary()));
            self.failure.clear();
            self.checked = Some(Checked {
               names: DeclaredNames::of(&result),
               result,
            });
         }
         Err(problem) => self.failure = problem.message().to_string(),
      }

      let sources = project.sources();

      if !sources.contains(&self.front) {
         self.front = sources.into_iter().next().unwrap_or_default();
      }

      self.revision += 1;
   }

   fn refuse(&mut self, title: &str, problem: &str) {
      self.ask = Some(Ask::tell(title, problem));
   }

   fn react(&mut self, reaction: Reaction) {
      match reaction {
         Reaction::Ask(ask) => self.ask = Some(ask),
         Reaction::Shown => self.revision += 1,
         Reaction::Change(label, change) => {
            let Some(scripts) = &mut self.scripts else {
               return;
            };
            let refused = scripts.edit(&label, change).err();
            self.check();

            if let Some(problem) = refused {
               self.status = Some(format!("{label}: {}", problem.message()));
            }
         }
      }
   }

   fn go_to(&mut self, source: &str, line: usize, column: usize) {
      let is_known = self
         .project()
         .is_some_and(|project| project.sources().iter().any(|known| known == source));

      if is_known {
         self.front = source.to_string();
         self.requests += 1;
         let reveal = Reveal {
            line: line.max(1),
            column: column.max(1),
            request: self.requests,
         };
         self.reveals.insert(source.to_string(), reveal);
         self.revision += 1;
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   fn outline(&self, project: &ScriptProject) -> Element {
      let is_open = |heading: &str, missing: bool| self.groups.get(heading).copied().unwrap_or(missing);
      let group = |heading: &str, count: usize, open: bool| {
         Row::new(heading, [heading.to_string(), count.to_string()]).grouping(is_open(heading, open))
      };
      let sources = project.sources();
      let mut rows = vec![group(SOURCES, sources.len(), true)];
      rows.extend(
         sources
            .iter()
            .map(|source| Row::new(format!("{SOURCE_PREFIX}{source}"), [source.as_str(), ""]).below(1)),
      );

      for kind in OutlineKind::ALL {
         let items = self
            .checked
            .as_ref()
            .map_or(&[][..], |checked| checked.result.outline.items(kind));
         let is_usual = matches!(
            kind,
            OutlineKind::Script | OutlineKind::Flag | OutlineKind::Variable
         );
         rows.push(group(kind.heading(), items.len(), is_usual));
         rows.extend(items.iter().map(|item| {
            let key = format!("{ITEM_PREFIX}{}:{}", kind.word(), item.name);
            Row::new(key, [item.name.as_str(), item.detail.as_str()])
               .below(1)
               .with_cell_tip(0, format!("{}:{}", item.file, item.line))
         }));
      }

      let columns = [("Name", CellForm::Text), ("Detail", CellForm::Text)];
      Element::table("outline", &self.outline_row, columns, rows)
         .wide(OUTLINE_WIDTH)
         .growing()
   }

   fn diagnostics(&self) -> &[Diagnostic] {
      self
         .checked
         .as_ref()
         .map_or(&[], |checked| &checked.result.compiled.diagnostics)
   }

   fn marks(&self, source: &str, text: &Rc<str>) -> Vec<Mark> {
      let mut colors = self.colors.borrow_mut();
      let known = colors
         .get(source)
         .filter(|(known, _)| Rc::ptr_eq(known, text) || known == text);
      let mut marks = match known {
         Some((_, marks)) => marks.clone(),
         None => {
            let marks = marks_of(text, &self.keywords);
            colors.insert(source.to_string(), (Rc::clone(text), marks.clone()));
            marks
         }
      };
      let found = self.diagnostics().iter();
      marks.extend(problem_marks(
         text,
         found.filter(|problem| *problem.place.file == *source),
      ));
      marks
   }

   fn source(&self, project: &ScriptProject, source: &str) -> Element {
      let is_readable = !project.unreadable.iter().any(|known| known == source);
      let name = Path::new(source)
         .file_name()
         .unwrap_or_default()
         .to_string_lossy();
      let is_changed = project.dirty_files().iter().any(|known| known == source);
      let label = if is_changed {
         format!("{name} *")
      } else {
         name.into_owned()
      };
      let id = format!("{SOURCE_PREFIX}{source}");

      if !is_readable {
         let note = format!("{source} is not UTF-8 text: convert it to UTF-8 to edit it here");
         let problem = Element::problem(format!("unreadable:{source}"), note);
         return Element {
            label,
            ..Element::group(Kind::Column, id, vec![problem])
         };
      }

      let mut code = Element::new(Kind::Code, id, label).with_tip(source).growing();
      code.value = project.text(source).to_string();
      code.reveal = self.reveals.get(source).copied().unwrap_or_default();

      if source == self.front
         && let Some(text) = project.texts.get(source)
      {
         code.marks = self.marks(source, text);
      }

      code
   }

   fn problems(&self, project: &ScriptProject) -> Element {
      let manifest = project.path.file_name().unwrap_or_default().to_string_lossy();
      let row = |(at, problem): (usize, &Diagnostic)| {
         let file = if problem.place.file.is_empty() {
            &manifest
         } else {
            &*problem.place.file
         };
         let place = match problem.place.line {
            0 => file.to_string(),
            line => format!("{file}:{line}"),
         };
         Row::new(
            at.to_string(),
            [problem.severity.to_string(), place, problem.message.clone()],
         )
         .toned(match problem.severity {
            Severity::Error => Tone::Problem,
            _ => Tone::Warning,
         })
      };
      let rows = self.diagnostics().iter().enumerate().map(row).collect();
      let columns = ["", "Where", "Problem"].map(|title| (title, CellForm::Text));
      Element::table("problems", &self.problem_row, columns, rows)
   }

   fn side(&self, project: &ScriptProject) -> Element {
      let mut settings = settings_panel::elements(project);
      settings.push(Element::heading("tools", "Tools"));
      settings.push(
         Element::button(
            "declare",
            "Declare flag or variable...",
            "Add a declaration to a source",
         )
         .when(!project.sources().is_empty()),
      );
      settings.push(Element::button(
         "rename",
         "Rename...",
         "Rename the selected declaration everywhere",
      ));
      settings.push(Element::button(
         "add_source",
         "Add source...",
         "Add a .cscript file to the manifest",
      ));
      settings.push(match &self.checked {
         _ if !self.failure.is_empty() => Element::problem("summary", &self.failure),
         Some(checked) => Element::text("summary", checked.result.summary()),
         None => Element::text("summary", ""),
      });
      let tab = |id: &str, label: &str, kind: Kind, children: Vec<Element>| Element {
         label: label.to_string(),
         ..Element::group(kind, id, children)
      };
      let placeholders = if self.side == "holders" {
         placeholders_panel::elements(project, &self.placeholders)
      } else {
         Vec::new()
      };
      Element::group(
         Kind::Tabs,
         "side",
         vec![
            tab("settings", "Settings", Kind::Scroll, settings),
            tab("holders", "Placeholders", Kind::Column, placeholders),
         ],
      )
      .with_value(&self.side)
      .wide(SIDE_WIDTH)
   }

   // -- tools --------------------------------------------------------------------------------------------------------

   fn press(&mut self, id: &str) {
      match id {
         "declare" => self.ask_to_declare(),
         "rename" => self.ask_to_rename(),
         "add_source" => {
            let folder = self.project().map(ScriptProject::folder);
            let start = folder.map_or(PathBuf::new(), |folder| folder.join(NEW_SOURCE));
            let ask = Ask::path(ADD_SOURCE, AskKind::SaveFile, "Add a source", &["*.cscript"]);
            self.ask = Some(ask.starting(start.to_string_lossy()));
         }
         "open" => self.ask = Some(Ask::path(OPEN, AskKind::OpenFile, "Open scripts", &["*.json"])),
         "create" => {
            let ask = Ask::path(CREATE, AskKind::SaveFile, "New scripts manifest", &["*.json"]);
            self.ask = Some(ask.starting(NEW_MANIFEST));
         }
         _ => {}
      }
   }

   fn outline_input(&mut self, input: &Input) {
      match input {
         Input::Value(key) => self.outline_row.clone_from(key),
         Input::OpenRow(key, open) => {
            self.groups.insert(key.clone(), *open);
         }
         Input::ActivateRow(key) => {
            if let Some(source) = key.strip_prefix(SOURCE_PREFIX) {
               self.go_to(source, 1, 1);
            }

            let place = self.item(key).map(|item| (item.file.clone(), item.line));

            if let Some((file, line)) = place {
               self.go_to(&file, line, 1);
            }
         }
         _ => return,
      }

      self.revision += 1;
   }

   fn item(&self, key: &str) -> Option<&crate::scripts::OutlineItem> {
      let (kind, name) = key.strip_prefix(ITEM_PREFIX)?.split_once(':')?;
      let kind = OutlineKind::ALL.into_iter().find(|known| known.word() == kind)?;
      let items = self.checked.as_ref()?.result.outline.items(kind);
      items.iter().find(|item| item.name == name)
   }

   fn typed(&mut self, source: &str, text: &str) {
      let is_new = self.project().is_some_and(|project| project.text(source) != text);

      if is_new {
         let (source, text) = (source.to_string(), text.to_string());
         self.react(Reaction::Change(
            "Typing".to_string(),
            Box::new(move |project| project.set_text(&source, &text)),
         ));
      }
   }
}

impl Page for ScriptPage {
   fn id(&self) -> &str {
      "sources"
   }

   fn title(&self) -> &str {
      "Sources"
   }

   fn revision(&self) -> u64 {
      self.revision
   }

   fn form(&self) -> Element {
      let Some(project) = self.project() else {
         return Element::group(
            Kind::Column,
            "start",
            vec![
               Element::text("why", &self.problem),
               Element::text(
                  "what",
                  "Open a game's scripts manifest (scripts.json) or create one to write scripts, flags and variables.",
               ),
               Element::group(
                  Kind::Row,
                  "start_buttons",
                  vec![
                     Element::button(
                        "open",
                        "Open scripts...",
                        "Open a scripts manifest (scripts.json)",
                     ),
                     Element::button("create", "New scripts...", "Create a scripts manifest"),
                  ],
               ),
            ],
         );
      };
      let sources = project.sources();
      let tabs = sources
         .iter()
         .map(|source| self.source(project, source))
         .collect();
      let middle = Element::group(
         Kind::Column,
         "middle",
         vec![
            Element::group(Kind::Tabs, "source_tabs", tabs)
               .with_value(format!("{SOURCE_PREFIX}{}", self.front))
               .growing(),
            self.problems(project),
         ],
      );
      Element::group(
         Kind::Split,
         "scripts",
         vec![self.outline(project), middle.growing(), self.side(project)],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      if let Some(source) = id.strip_prefix(SOURCE_PREFIX) {
         if let Some(text) = input.text() {
            self.typed(source, text);
         }

         return;
      }

      if settings_panel::owns(id) {
         let id = id.to_string();
         self.react(Reaction::Change(
            "Settings".to_string(),
            Box::new(move |project| settings_panel::apply(project, &id, &input)),
         ));
         return;
      }

      if let Some(reaction) = placeholders_panel::input(&mut self.placeholders, id, &input) {
         self.react(reaction);
         return;
      }

      match (id, &input) {
         ("outline", _) => self.outline_input(&input),
         ("source_tabs", Input::Value(tab)) => {
            self.front = tab.strip_prefix(SOURCE_PREFIX).unwrap_or(tab).to_string();
            self.revision += 1;
         }
         ("side", Input::Value(tab)) => {
            self.side.clone_from(tab);
            self.revision += 1;
         }
         ("problems", Input::Value(row)) => {
            self.problem_row.clone_from(row);
            self.revision += 1;
         }
         ("problems", Input::ActivateRow(row)) => {
            let found = row.parse().ok().and_then(|at: usize| self.diagnostics().get(at));
            let place = found.map(|problem| problem.place.clone());

            if let Some(place) = place {
               self.go_to(&place.file, place.line, place.column);
            }
         }
         _ => self.press(id),
      }
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if !matches!(answer, Answer::Accept(_)) {
         return;
      }

      if let Some(reaction) = placeholders_panel::answer(id, answer) {
         self.react(reaction);
         return;
      }

      let path = answer.value("path").map(PathBuf::from).unwrap_or_default();

      match id {
         DECLARE => self.declare(answer),
         RENAME => self.rename(answer),
         ADD_SOURCE => self.add_source(&path.to_string_lossy()),
         OPEN => self.use_manifest(&path),
         CREATE => match ScriptProject::create(&path, FIRST_SOURCE) {
            Ok(_) => self.use_manifest(&path),
            Err(problem) => self.refuse("New scripts", problem.message()),
         },
         _ => {}
      }
   }

   fn take_status(&mut self) -> Option<String> {
      self.status.take()
   }

   fn shown(&mut self) {
      if let Some(scripts) = &mut self.scripts {
         scripts.refresh();
         self.check();
         self.status = None;
      }
   }

   fn menus(&self) -> Vec<MenuItem> {
      let is_open = self.scripts.is_some();
      let statements = STATEMENT_TEMPLATES
         .iter()
         .map(|(word, _)| MenuItem::new(format!("{INSERT_PREFIX}{word}"), *word))
         .collect();
      vec![MenuItem::submenu(
         "Script",
         vec![
            MenuItem::command("check", "Check", "F7", is_open),
            MenuItem::command("declare", "Declare flag or variable...", "", is_open),
            MenuItem::command("rename", "Rename...", "F2", is_open),
            MenuItem::submenu("Insert statement", if is_open { statements } else { Vec::new() }),
            MenuItem::line(),
            MenuItem::command("add_source", "Add source...", "", is_open),
         ],
      )]
   }

   fn command(&mut self, id: &str) {
      match id.strip_prefix(INSERT_PREFIX) {
         Some(word) => self.insert(word),
         None if id == "check" => self.check(),
         None => self.press(id),
      }
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      let (Some(source), Some(language)) = (id.strip_prefix(SOURCE_PREFIX), &self.language) else {
         return Completion::default();
      };
      let nothing = DeclaredNames::default();
      let names = self.checked.as_ref().map_or(&nothing, |checked| &checked.names);
      let before: String = text.chars().take(cursor).collect();
      let is_word_part = |c: &char| c.is_alphanumeric() || *c == '_';
      let replaced = before.chars().rev().take_while(is_word_part).count();
      self.cursors.borrow_mut().insert(source.to_string(), cursor);
      let outline = self.checked.as_ref().map(|checked| &checked.result.outline);
      let what = |word: &str| {
         let found = outline.and_then(|outline| outline.find(word));
         found.map_or(String::new(), |(kind, _)| kind.word().to_string())
      };
      Completion {
         replaced,
         words: completions(&before, names, language)
            .into_iter()
            .map(|word| {
               let what = what(&word);
               (word, what)
            })
            .collect(),
      }
   }

   fn cursor_moved(&mut self, id: &str, cursor: usize) {
      if let Some(source) = id.strip_prefix(SOURCE_PREFIX) {
         self.cursors.borrow_mut().insert(source.to_string(), cursor);
      }
   }

   fn file(&self) -> Option<PathBuf> {
      Some(self.project()?.path.clone())
   }

   fn unsaved_files(&self) -> Vec<PathBuf> {
      let Some(project) = self.project() else {
         return Vec::new();
      };
      let manifest = project.manifest_is_dirty.then(|| project.path.clone());
      let sources = project.dirty_files().into_iter();
      let sources = sources.map(|source| project.folder().join(source));
      manifest.into_iter().chain(sources).collect()
   }

   fn is_dirty(&self) -> bool {
      self.project().is_some_and(ScriptProject::is_dirty)
   }

   fn undo_label(&self) -> Option<String> {
      self.scripts.as_ref()?.undo_label().map(str::to_string)
   }

   fn redo_label(&self) -> Option<String> {
      self.scripts.as_ref()?.redo_label().map(str::to_string)
   }

   fn undo(&mut self) {
      if self.scripts.as_mut().is_some_and(EditedScripts::undo) {
         self.check();
      }
   }

   fn redo(&mut self) {
      if self.scripts.as_mut().is_some_and(EditedScripts::redo) {
         self.check();
      }
   }

   fn save(&mut self) -> Outcome<()> {
      if let Some(scripts) = self.scripts.as_mut().filter(|scripts| scripts.project.is_dirty()) {
         scripts.save()?;
         self.status = Some("Saved".to_string());
         self.revision += 1;
      }

      Ok(())
   }
}
