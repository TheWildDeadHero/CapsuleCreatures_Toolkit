//! The Assets page: the tabs for the game's asset manifest, the Assets menu, and what shows without a manifest.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::session::AssetSession;
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::documents::{ASSETS_SCHEMA, DataFile, Document, DocumentRef, Owner, image_paths};
use crate::error::Outcome;
use crate::studio::canvas::Canvas;
use crate::studio::data_view::{DataDeed, DataView};
use crate::studio::form::{Element, Input, Kind, MenuItem};
use crate::studio::native::Part;
use crate::studio::notebook::Notebook;
use crate::studio::page::{Answer, Ask, AskKind, Completion, Page, SoundChange};
use crate::studio::{Game, GameRef};

/// The project manifest's key of the asset manifest.
const ASSETS_KEY: &str = "assets";

/// Where a new game's asset manifest goes, relative to the game's folder.
const NEW_MANIFEST: &str = "data/assets.json";

/// The name offered for a manifest.
const NEW_NAME: &str = "assets.json";

/// What the page's own menu entries and questions start with; the tabs' names never do.
const NEW: &str = "assets.new";
const OPEN: &str = "assets.open";
const SAVE_AS: &str = "assets.save_as";
const VALIDATE: &str = "assets.validate";
const CREATE: &str = "assets.create";
const SETTLE: &str = "assets.settle";

const CREATE_TITLE: &str = "Create an asset manifest";

const NO_MANIFEST_HEADING: &str = "This game has no asset manifest yet";
const NO_MANIFEST_TEXT: &str = "An asset manifest holds the game's sprites, texts, fonts and screens. Create a new, \
                                empty one in the game (data/assets.json), or open one of any place.";

/// The names manifests have.
const PATTERNS: [&str; 1] = ["*.json"];

/// Makes the tabs for a manifest.
type MakeTabs = fn(&Rc<AssetSession>) -> Vec<Box<dyn Page>>;

/// What waits until unsaved changes are settled.
#[derive(Clone, Debug)]
enum Next {
   New(PathBuf),
   Open(PathBuf),
}

/// An open manifest.
struct OpenManifest {
   session: Rc<AssetSession>,
   owner: Rc<Owner>,
}

/// The Assets page.
pub struct AssetsPage {
   game: GameRef,
   make_tabs: MakeTabs,
   tabs: Notebook,
   manifest: Option<OpenManifest>,
   /// Why the manifest the game names cannot be shown.
   problem: Option<String>,
   /// A file with other data, shown read-only.
   data: Option<DataView>,
   next: Option<Next>,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
}

fn no_tabs() -> Notebook {
   Notebook::new("assets", "Assets", Vec::new())
}

impl AssetsPage {
   /// The page for a game: with the manifest its project names.
   pub fn new(game: &GameRef, make_tabs: MakeTabs) -> Self {
      let mut page = Self {
         game: Rc::clone(game),
         make_tabs,
         tabs: no_tabs(),
         manifest: None,
         problem: None,
         data: None,
         next: None,
         changes: 0,
         status: None,
         ask: None,
      };
      page.open_named();
      page
   }

   /// Opens the manifest the game names, if it names one.
   fn open_named(&mut self) {
      let Some(path) = self.game.named_file(ASSETS_KEY) else {
         return;
      };

      if let Err(problem) = self.open(&path) {
         self.problem = Some(format!("{}: {problem}", path.display()));
      }
   }

   fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask = Some(Ask::tell(title, problem));
   }

   // -- manifests ----------------------------------------------------------------------------------------------------

   fn open(&mut self, path: &Path) -> Outcome<()> {
      let owner: Rc<Owner> = Rc::default();
      let document = self
         .game
         .workspace()
         .open_with(path, ASSETS_SCHEMA, &owner, |path| {
            Document::open_named(path, ASSETS_SCHEMA)
         })?;
      self.attach(document, owner);
      Ok(())
   }

   /// Shows a manifest. What only the old one held is closed; its changes were saved or given up before.
   fn attach(&mut self, document: DocumentRef, owner: Rc<Owner>) {
      let session = AssetSession::new(&self.game, document, Rc::clone(&owner));
      let front = self.tabs.current().map(str::to_string);
      self.tabs.hidden();
      // The page's revision must not fall with the old tabs gone.
      self.changes += self.tabs.revision() + 1;
      self.tabs = Notebook::new("assets", "Assets", (self.make_tabs)(&session));

      if let Some(front) = front {
         self.tabs.show(&front);
      }

      self.problem = None;
      self.data = None;

      if let Some(old) = self.manifest.replace(OpenManifest { session, owner }) {
         self.game.workspace().release(&old.owner);
      }

      self.tabs.shown();
   }

   fn make(&mut self, path: &Path) -> Outcome<()> {
      let path = resolved(path);
      let owner: Rc<Owner> = Rc::default();
      let document = Document::empty(&path, ASSETS_SCHEMA)?;
      document.mark_unsaved();

      // A manifest already open under this name gives way.
      if let Some(old) = &self.manifest
         && old.session.document.path() == path
      {
         self.game.workspace().release(&old.owner);
      }

      let document = self.game.workspace().adopt(document, &owner);
      self.attach(document, owner);
      Ok(())
   }

   /// Makes an empty manifest and names it in the project.
   fn create(&mut self) -> Outcome<()> {
      let game = Rc::clone(&self.game);
      let (Some(project), Some(folder)) = (game.project(), game.folder()) else {
         return Ok(());
      };
      let path = game
         .named_file(ASSETS_KEY)
         .unwrap_or_else(|| folder.join(NEW_MANIFEST));

      if !path.exists() {
         Document::empty(&path, ASSETS_SCHEMA)?.save()?;
      }

      let relative = relative_to_folder(&path, folder);
      project.edit(CREATE_TITLE, |data| {
         data.set(ASSETS_KEY, relative.as_str());
         Ok(())
      })?;
      project.save()?;
      self.open(&path)?;
      self.say(format!("{ASSETS_KEY}: {relative}"));
      Ok(())
   }

   /// Goes on at once, or asks about unsaved changes first.
   fn settle(&mut self, next: Next) {
      if !self.is_dirty() {
         self.go_on(next);
         return;
      }

      let question = Element::text("text", "Save changes first?");
      let ask = Ask::form(SETTLE, "Unsaved changes", "Save", vec![question]);
      self.ask = Some(ask.or("Don't save"));
      self.next = Some(next);
   }

   fn go_on(&mut self, next: Next) {
      match next {
         Next::New(path) => {
            if let Err(problem) = self.make(&path) {
               self.warn("New", problem.message());
            }
         }
         Next::Open(path) => {
            if let Err(problem) = self.open(&path) {
               self.open_as_data(&path, problem.message());
            }
         }
      }
   }

   /// Shows a file that is no asset manifest as what it is.
   fn open_as_data(&mut self, path: &Path, problem: &str) {
      let is_other =
         DataFile::open(path).is_ok_and(|file| file.schema().is_some_and(|schema| schema != ASSETS_SCHEMA));
      let view = DataView::open(path).ok().filter(|_| is_other);

      match view {
         Some(view) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            self.say(format!(
               "{name} is no asset manifest: shown read-only in the data view"
            ));
            self.data = Some(view);
         }
         None => self.warn("Open", &format!("{}: {problem}", path.display())),
      }
   }

   /// Writes the manifest under another name; its images go along when the folder differs.
   fn save_as(&mut self, path: &Path) -> Outcome<()> {
      let Some(open) = &self.manifest else {
         return Ok(());
      };
      let path = resolved(path);
      let old = Rc::clone(&open.session.document);

      if old.path() == path {
         return self.save();
      }

      let document = Document::new(old.data().clone(), &path, ASSETS_SCHEMA)?;
      let pending = old.images().pending();

      for name in image_paths(&old.data()) {
         let is_new_folder = document.folder() != old.folder();

         if (is_new_folder || pending.contains_key(&name))
            && let Some(image) = old.images().get(old.folder(), &name)
         {
            document.images().add(&name, (*image).clone());
         }
      }

      document.save()?;
      // Tables and fonts keep their files: their changes are written there.
      open.session.save_others()?;
      let owner: Rc<Owner> = Rc::default();
      self.game.workspace().forget(&path, &open.owner);
      let document = self.game.workspace().adopt(document, &owner);
      self.attach(document, owner);
      self.say(format!("Saved {}", path.display()));
      Ok(())
   }

   fn validate(&mut self) {
      if let Some(open) = &self.manifest {
         let verdict = open.session.validate();
         let mut lines = verdict.problems.clone();
         let failed = verdict
            .assets
            .iter()
            .filter_map(|(key, problem)| Some(format!("{key}: {}", problem.as_deref()?)));
         lines.extend(failed);

         if lines.is_empty() {
            self.say(verdict.summary());
         } else {
            self.warn(
               "Validate",
               &format!("{}\n{}", verdict.summary(), lines.join("\n")),
            );
         }
      }
   }

   /// Runs an entry of the Assets menu, or a button of the page without a manifest. Tells whether it is one.
   fn own_command(&mut self, id: &str) -> bool {
      match id {
         NEW => {
            self.ask = Some(
               Ask::path(NEW, AskKind::SaveFile, "Save the new manifest as", &PATTERNS).starting(NEW_NAME),
            );
         }
         OPEN => self.ask = Some(Ask::path(OPEN, AskKind::OpenFile, "Open manifest", &PATTERNS)),
         SAVE_AS => {
            self.ask =
               Some(Ask::path(SAVE_AS, AskKind::SaveFile, "Save manifest", &PATTERNS).starting(NEW_NAME));
         }
         VALIDATE => self.validate(),
         CREATE => {
            if let Err(problem) = self.create() {
               self.warn(CREATE_TITLE, problem.message());
            }
         }
         _ => return false,
      }

      self.changes += 1;
      true
   }

   /// Takes the answer to a question of the page itself. Tells whether it was one.
   fn own_answer(&mut self, id: &str, answer: &Answer) -> bool {
      let path = answer
         .value("path")
         .filter(|path| !path.is_empty())
         .map(PathBuf::from);

      match (id, path) {
         (NEW, Some(path)) => self.settle(Next::New(path)),
         (OPEN, Some(path)) => self.settle(Next::Open(path)),
         (SAVE_AS, Some(path)) => {
            if let Err(problem) = self.save_as(&path) {
               self.warn("Save", problem.message());
            }
         }
         (SETTLE, _) => self.settled(answer),
         (NEW | OPEN | SAVE_AS, None) => {}
         _ => return false,
      }

      self.changes += 1;
      true
   }

   fn settled(&mut self, answer: &Answer) {
      let Some(next) = self.next.take() else {
         return;
      };

      match answer {
         Answer::Accept(_) => match self.save() {
            Ok(()) => self.go_on(next),
            Err(problem) => self.warn("Save", problem.message()),
         },
         Answer::Other => self.go_on(next),
         Answer::Cancel => {}
      }
   }

   fn empty_page(&self, game: &Game) -> Element {
      let mut elements = match &self.problem {
         Some(problem) => vec![Element::problem("no_manifest_problem", problem)],
         None => vec![
            Element::heading("no_manifest_heading", NO_MANIFEST_HEADING),
            Element::text("no_manifest_text", NO_MANIFEST_TEXT),
         ],
      };
      let is_missing = game.named_file(ASSETS_KEY).is_none_or(|file| !file.exists());
      elements.push(Element::group(
         Kind::Row,
         "no_manifest_buttons",
         vec![
            Element::button(CREATE, CREATE_TITLE, "").when(game.project().is_some() && is_missing),
            Element::button(OPEN, "Open...", ""),
         ],
      ));
      Element::group(Kind::Column, "no_manifest", elements)
   }
}

impl Page for AssetsPage {
   fn id(&self) -> &str {
      "assets"
   }

   fn title(&self) -> &str {
      "Assets"
   }

   fn revision(&self) -> u64 {
      self.changes + self.tabs.revision()
   }

   fn form(&self) -> Element {
      match (&self.data, &self.manifest) {
         (Some(data), _) => data.form(),
         (None, Some(_)) => self.tabs.form(),
         (None, None) => self.empty_page(&self.game),
      }
   }

   fn parts(&self) -> Vec<Part> {
      if self.data.is_none() && self.manifest.is_some() {
         self.tabs.parts()
      } else {
         Vec::new()
      }
   }

   fn front_part(&self) -> Option<String> {
      self
         .tabs
         .front_part()
         .filter(|_| self.data.is_none() && self.manifest.is_some())
   }

   fn front_form(&self) -> Element {
      if self.data.is_none() && self.manifest.is_some() {
         self.tabs.front_form()
      } else {
         self.form()
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      if self.data.is_some() {
         return Vec::new();
      }

      self.tabs.hover_elements()
   }

   fn input(&mut self, id: &str, input: Input) {
      if let Some(data) = &mut self.data {
         match data.input(id, &input) {
            DataDeed::None => return,
            DataDeed::Changed => {}
            DataDeed::Close => self.data = None,
         }

         self.changes += 1;
      } else if !self.own_command(id) {
         self.tabs.input(id, input);
      }
   }

   fn row_menu(&self, id: &str, row: Option<&str>) -> Vec<MenuItem> {
      self.tabs.row_menu(id, row)
   }

   fn menu_chosen(&mut self, id: &str, row: Option<&str>, item: &str) {
      self.tabs.menu_chosen(id, row, item);
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      self.tabs.canvas(id)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take().or_else(|| self.tabs.take_ask())
   }

   fn ask_follows(&self, id: &str, filled: &Answer) -> Vec<Element> {
      self.tabs.ask_follows(id, filled)
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if !self.own_answer(id, answer) {
         self.tabs.answer(id, answer);
      }
   }

   fn take_status(&mut self) -> Option<String> {
      // What a tab tells about an action comes before what the check beside the window found.
      let own = self.status.take();
      self.tabs.take_status().or(own)
   }

   fn show_part(&mut self, id: &str) -> bool {
      self.tabs.show(id)
   }

   fn shown(&mut self) {
      if let Some(open) = &self.manifest {
         open.session.follow_files();
      } else {
         self.open_named();
      }

      self.changes += 1;
      self.tabs.shown();
   }

   fn hidden(&mut self) {
      self.tabs.hidden();
   }

   fn menus(&self) -> Vec<MenuItem> {
      let is_open = self.manifest.is_some();
      let entry = |id: &str, label: &str, enabled: bool| MenuItem::command(id, label, "", enabled);
      let own = MenuItem::submenu(
         "Assets",
         vec![
            entry(NEW, "New...", true),
            entry(OPEN, "Open...", true),
            entry(SAVE_AS, "Save As...", is_open),
            MenuItem::line(),
            entry(VALIDATE, "Validate", is_open),
         ],
      );
      let mut menus = vec![own];

      if self.data.is_none() {
         menus.extend(self.tabs.menus());
      }

      menus
   }

   fn command(&mut self, id: &str) {
      if !self.own_command(id) {
         self.tabs.command(id);
      }
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      self.tabs.complete(id, text, cursor)
   }

   fn cursor_moved(&mut self, id: &str, cursor: usize) {
      self.tabs.cursor_moved(id, cursor);
   }

   fn is_moving(&self) -> bool {
      let is_checking = self
         .manifest
         .as_ref()
         .is_some_and(|open| open.session.is_checking());
      is_checking || self.tabs.is_moving()
   }

   fn tick(&mut self, now: u64) {
      if let Some(open) = &self.manifest
         && open.session.tick(now)
      {
         let summary = open.session.verdict().summary();
         self.say(summary);
      }

      self.tabs.tick(now);
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      self.tabs.take_sound()
   }

   fn take_copied(&mut self) -> Option<String> {
      self.tabs.take_copied()
   }

   fn file(&self) -> Option<PathBuf> {
      Some(self.manifest.as_ref()?.session.document.path().to_path_buf())
   }

   fn is_dirty(&self) -> bool {
      self.tabs.is_dirty()
   }

   fn undo_label(&self) -> Option<String> {
      self.tabs.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.tabs.redo_label()
   }

   fn undo(&mut self) {
      self.tabs.undo();
   }

   fn redo(&mut self) {
      self.tabs.redo();
   }

   fn save(&mut self) -> Outcome<()> {
      self.tabs.save()
   }
}
