//! The Studio window without a toolkit: the open game, its pages, the menus and what is asked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::build::{self, BuildRef, build_menu, build_tools};
use super::form::{Element, KEY_MARK, MenuItem};
use super::game::GameRef;
use super::native::View;
use super::page::{Answer, Ask, AskKind, Page, SoundChange};
use super::recorder::{RECORD, Recorder};
use super::settings::Settings;
use super::start::{GameForm, MadeFrom, StartWishes};
use crate::compilers::manifest_paths::shown_path;
use crate::documents::Stamp;

mod building;
mod files;
mod native;
mod opening;
mod recording;

/// The application's name in window titles.
const APP_NAME: &str = "CapsuleCreatures Studio";

/// Behind the name of something with changes that are not saved.
const UNSAVED: &str = " *";

/// The question for unsaved changes.
const SETTLE: &str = "window.settle";

/// The question for the file to open.
const OPEN: &str = "window.open";

/// Before the place of a file in the menu of files opened last.
const RECENT: &str = "file.recent.";

/// The settings of the page in front (one per game) and of the folder a question for a file ended in (one per
/// question).
const PAGE_SETTING: &str = "page";
const FOLDER_SETTING: &str = "folder:";

/// Ends the name of each tab in front of a question's own name.
const NAME_MARK: char = '\u{1D}';

/// The question for files another program changed.
const CHANGED: &str = "window.changed";

/// The least time between two looks at the files, so that quick typing does not wait for the disk.
const LOOK_INTERVAL: Duration = Duration::from_secs(1);

/// Before the place of a page in the menu that goes to one, and how many pages have keys.
const GO: &str = "go.";
const PAGES_WITH_KEYS: usize = 9;

/// How a page is named in the list of pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageLabel {
   /// Its title, with a star behind it while something is not saved.
   pub title: String,
   /// The file it has open: its place in the game, or its whole path outside of it.
   pub tip: String,
}

/// What waits until unsaved changes are settled.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Next {
   ChooseFile,
   Open(PathBuf),
   /// A game that was just made.
   OpenMade(PathBuf, MadeFrom),
   Close,
}

/// The Studio window's state.
#[derive(Default)]
pub struct StudioWindow {
   game: Option<GameRef>,
   pages: Vec<Box<dyn Page>>,
   current: usize,
   status: String,
   ask: Option<Ask>,
   /// The question for a file or a folder that is shown now.
   asked_path: Option<String>,
   settings: Rc<Settings>,
   /// When the files were looked at last.
   looked: Option<Instant>,
   /// The changed files the user was asked about and left as they are.
   left_files: Vec<(PathBuf, Stamp)>,
   next: Option<Next>,
   /// The form for a new game, shown in place of the page in front.
   form: Option<GameForm>,
   /// The game that waits for the answer whether it is upgraded.
   upgrade: Option<PathBuf>,
   /// Notes what makes the window wait, while the user wants it.
   recorder: Recorder,
   /// The build that runs beside the window.
   build: BuildRef,
   /// A text for the clipboard.
   copied: Option<String>,
   /// What the start page asks for.
   start_wishes: StartWishes,
   /// Changes of what the window itself shows.
   changes: u64,
   closed: bool,
   /// Grows when other pages are shown or the open file changes.
   opened: u64,
   /// The view it is shown in, once the application told.
   view: Option<View>,
   /// Where the user was.
   trail: native::Trail,
}

impl StudioWindow {
   /// A window without a game.
   pub fn new() -> Self {
      Self::default()
   }

   /// A window without a game that remembers what the user chose.
   pub fn with_settings(settings: Settings) -> Self {
      Self {
         settings: Rc::new(settings),
         ..Self::default()
      }
   }

   /// What the Studio remembers between two runs.
   pub fn settings(&self) -> &Settings {
      &self.settings
   }

   /// The open game.
   pub fn game(&self) -> Option<&GameRef> {
      self.game.as_ref()
   }

   /// The pages, in order.
   pub fn pages(&self) -> &[Box<dyn Page>] {
      &self.pages
   }

   /// How a page is named in the list of pages.
   pub fn page_label(&self, index: usize) -> Option<PageLabel> {
      const NOTHING: &str = "nothing open";
      let page = self.pages.get(index)?;
      let star = if page.is_dirty() { UNSAVED } else { "" };
      let folder = self.game.as_ref().and_then(|game| game.folder());
      let tip = page.file().map(|file| match folder {
         Some(folder) => shown_path(&file, folder),
         None => file.to_string_lossy().into_owned(),
      });
      Some(PageLabel {
         title: format!("{}{star}", page.title()),
         tip: tip.unwrap_or_else(|| NOTHING.to_string()),
      })
   }

   /// The page in front. A form for a new game shows in its place while it is open.
   pub fn page(&self) -> Option<&dyn Page> {
      match &self.form {
         Some(form) => Some(form),
         None => self.pages.get(self.current).map(Box::as_ref),
      }
   }

   /// The page in front, to act on.
   pub fn page_mut(&mut self) -> Option<&mut (dyn Page + 'static)> {
      match &mut self.form {
         Some(form) => Some(form),
         None => self.pages.get_mut(self.current).map(Box::as_mut),
      }
   }

   /// Grows with every change of what the window shows besides its page: the status line, the menus, a question.
   pub fn revision(&self) -> u64 {
      self.changes + self.build.borrow().revision()
   }

   /// The index of the page in front.
   pub fn current(&self) -> usize {
      self.current
   }

   /// Brings a page to the front. A form for a new game goes away.
   pub fn show_page(&mut self, index: usize) {
      let started = self.recorder.starting();
      self.bring_to_front(index);
      self.noted("shown", started);
   }

   fn bring_to_front(&mut self, index: usize) {
      if index < self.pages.len() && self.form.take().is_some() {
         self.changes += 1;
      }

      if index < self.pages.len() && index != self.current {
         self.page_mut().into_iter().for_each(|page| page.hidden());
         self.current = index;
         self.pages[index].shown();
         let shown = self.pages[index].id();

         if let Some(game) = &self.game {
            self.settings.set_text(&game.own_setting(PAGE_SETTING), shown);
         }
      }
   }

   fn show_named(&mut self, id: &str) -> bool {
      let index = self.pages.iter().position(|page| page.id() == id);
      index.into_iter().for_each(|index| self.show_page(index));
      index.is_some()
   }

   /// Does what the pages and the build asked for, such as showing another page. Call it after everything the user
   /// did and after [`StudioWindow::tick`], before showing the window again.
   pub fn follow_wishes(&mut self) {
      self.follow_start();
      self.follow_build();
      self.close_finished();
      let wanted = self.game.as_ref().and_then(|game| game.take_wanted_page());
      let Some((id, tab)) = wanted else {
         self.note_place();
         return;
      };

      match self.pages.iter().position(|page| page.id() == id) {
         Some(index) => {
            self.show_page(index);
            self.pages[index].show_part(&tab);
         }
         None => self.status = format!("No {id} page here"),
      }

      self.note_place();
   }

   /// Grows when another file was opened: every control is made anew.
   pub fn opened(&self) -> u64 {
      self.opened
   }

   /// Whether something is not saved.
   pub fn is_dirty(&self) -> bool {
      let has_changes = |game: &GameRef| !game.workspace().dirty().is_empty();
      self.pages.iter().any(|page| page.is_dirty()) || self.game.as_ref().is_some_and(has_changes)
   }

   /// Whether the window should close now.
   pub fn is_closed(&self) -> bool {
      self.closed
   }

   /// The window's title: the game's name, or the file that is open without a game, and the page in front.
   pub fn title(&self) -> String {
      let Some(page) = self.page() else {
         return APP_NAME.to_string();
      };
      let file_name = |game: &GameRef| {
         let name = game.file().file_name().unwrap_or_default();
         Some(name.to_string_lossy().into_owned()).filter(|name| !name.is_empty())
      };
      let game = self.game.as_ref();
      let game = game.and_then(|game| game.name().or_else(|| file_name(game)));
      let game = game.map(|name| format!("{name} - ")).unwrap_or_default();
      let star = if self.is_dirty() { UNSAVED } else { "" };
      format!("{game}{}{star} - {APP_NAME}", page.title())
   }

   /// What is asked about changes that are not saved: it names the files.
   fn unsaved_text(&self) -> String {
      let documents = self.game.as_ref().map(|game| game.workspace().dirty());
      let mut files: Vec<PathBuf> = documents
         .unwrap_or_default()
         .iter()
         .map(|document| document.path().to_path_buf())
         .collect();

      for file in self.pages.iter().flat_map(|page| page.unsaved_files()) {
         if !files.contains(&file) {
            files.push(file);
         }
      }

      let names: Vec<_> = files.iter().map(|file| file.to_string_lossy()).collect();
      format!("These files have unsaved changes:\n\n{}", names.join("\n"))
   }

   /// The status line.
   pub fn status(&mut self) -> &str {
      self.follow_wishes();

      if let Some(line) = self.page_mut().and_then(|page| page.take_status()) {
         self.status = line;
      }

      &self.status
   }

   // -- files --------------------------------------------------------------------------------------------------------

   /// Opens a file once unsaved changes are settled.
   pub fn request_open(&mut self, path: &Path) {
      self.settle(Next::Open(path.to_path_buf()));
   }

   /// Closes the window once unsaved changes are settled.
   pub fn request_close(&mut self) {
      self.settle(Next::Close);
   }

   /// Saves every page. Tells whether everything was written. Files another program changed are asked about instead:
   /// nothing is written over them unseen.
   pub fn save(&mut self) -> bool {
      let started = self.recorder.starting();
      let is_saved = self.write_pages();
      self.noted("save", started);
      is_saved
   }

   fn write_pages(&mut self) -> bool {
      self.left_files.clear();
      let mut changed = self.changed_files();
      changed.retain(|(document, _)| document.is_dirty());

      if !changed.is_empty() {
         self.status = "Not saved: another program changed a file".to_string();
         self.ask_about(&changed);
         return false;
      }

      let failed = self
         .pages
         .iter_mut()
         .enumerate()
         .find_map(|(at, page)| page.save().err().map(|problem| (at, problem)));
      let result = match failed {
         Some((at, problem)) => {
            self.show_page(at);
            Err(problem)
         }
         // What a page changed in a file of another one, or before it opened another file.
         None => self
            .game
            .iter()
            .try_for_each(|game| game.workspace().save_dirty().map(drop)),
      };

      match result {
         Ok(()) => self.status = "Saved".to_string(),
         Err(problem) => self.status = format!("Not saved: {problem}"),
      }

      !self.is_dirty()
   }

   /// Goes on at once, or asks about unsaved changes first.
   fn settle(&mut self, next: Next) {
      if self.is_dirty() {
         let question = super::Element::new(super::Kind::Text, "text", self.unsaved_text());
         self.next = Some(next);
         self.ask = Some(Ask::form(SETTLE, "Unsaved changes", "Save", vec![question]).or("Don't save"));
      } else {
         self.go_on(next);
      }
   }

   fn go_on(&mut self, next: Next) {
      match next {
         Next::ChooseFile => {
            self.ask = Some(Ask::path(
               OPEN,
               AskKind::OpenFile,
               "Open a game or a world",
               &["*.json"],
            ));
         }
         Next::Open(path) => self.open(&path),
         Next::OpenMade(path, from) => self.open_made(&path, &from),
         Next::Close => {
            self.build.borrow_mut().stop();
            self.closed = true;
         }
      }
   }

   // -- time and sound -----------------------------------------------------------------------------------------------

   /// Whether something moves by itself: then [`StudioWindow::tick`] is called many times a second.
   pub fn is_moving(&self) -> bool {
      self.build.borrow().is_running() || self.pages.iter().any(|page| page.is_moving())
   }

   /// Time passed: milliseconds since a fixed moment.
   pub fn tick(&mut self, now: u64) {
      self.build.borrow_mut().look();

      for page in self.pages.iter_mut().filter(|page| page.is_moving()) {
         let started = self.recorder.starting();
         page.tick(now);
         self
            .recorder
            .ended(|| format!("{}: time passed", page.id()), started);
      }
   }

   /// What happens to the sound since the last call.
   pub fn take_sound(&mut self) -> Option<SoundChange> {
      self.pages.iter_mut().find_map(|page| page.take_sound())
   }

   /// The desktop could not play the sound that plays now.
   pub fn sound_failed(&mut self, problem: &str) {
      self.pages.iter_mut().for_each(|page| page.sound_failed(problem));
   }

   /// A text for the clipboard since the last call.
   pub fn take_copied(&mut self) -> Option<String> {
      let copied = self.copied.take();
      copied.or_else(|| self.pages.iter_mut().find_map(|page| page.take_copied()))
   }

   /// A file or folder to open with the desktop's own program for it since the last call.
   pub fn take_opened(&mut self) -> Option<PathBuf> {
      self.pages.iter_mut().find_map(|page| page.take_opened())
   }

   // -- questions ----------------------------------------------------------------------------------------------------

   /// The question to show now; taken once.
   pub fn take_ask(&mut self) -> Option<Ask> {
      if self.looked.is_none_or(|looked| looked.elapsed() >= LOOK_INTERVAL) {
         self.look_at_files();
      }

      let mut ask = self.ask.take().or_else(|| self.page_mut()?.take_ask())?;

      if ask.kind != AskKind::Form {
         // A file without a folder, such as the name a new one gets, goes where the last answer was.
         if Path::new(&ask.start).is_relative() {
            let folder = self.last_folder(&ask.id);
            let start = if ask.start.is_empty() {
               folder
            } else {
               folder.join(&ask.start)
            };
            ask.start = start.to_string_lossy().into_owned();
         }

         self.asked_path = Some(ask.id.clone());
      }

      Some(ask)
   }

   /// The folder of the last answer to a question; the game's at first.
   fn last_folder(&self, id: &str) -> PathBuf {
      let known = self.settings.text(&Self::folder_setting(id)).map(PathBuf::from);
      let of_game = || Some(self.game.as_ref()?.file().parent()?.to_path_buf());
      known.or_else(of_game).unwrap_or_default()
   }

   fn folder_setting(id: &str) -> String {
      let own = id.rsplit(NAME_MARK).next().unwrap_or(id);
      format!("{FOLDER_SETTING}{own}")
   }

   /// The elements of a question that follow what is filled in ([`Page::ask_follows`]): an application asks after
   /// every change of a value and shows them instead of those with the same ids, which keep their values.
   pub fn ask_follows(&self, id: &str, filled: &Answer) -> Vec<Element> {
      self
         .page()
         .map(|page| page.ask_follows(id, filled))
         .unwrap_or_default()
   }

   /// Takes the answer to a question.
   pub fn answer(&mut self, id: &str, answer: &Answer) {
      let started = self.recorder.starting();
      self.take_answer(id, answer);
      self.noted(&format!("answer {id}"), started);
   }

   fn take_answer(&mut self, id: &str, answer: &Answer) {
      if self.asked_path.take().is_some_and(|asked| asked == id)
         && let Some(path) = answer.paths().first()
      {
         let folder = if path.is_dir() {
            Some(path.as_path())
         } else {
            path.parent()
         };
         let folder = folder.unwrap_or(Path::new("")).to_string_lossy();
         self.settings.set_text(&Self::folder_setting(id), &folder);
      }

      match id {
         CHANGED => self.settle_changed(answer),
         SETTLE => {
            let goes_on = match answer {
               Answer::Accept(_) => self.save(),
               Answer::Other => true,
               Answer::Cancel => false,
            };

            if let Some(next) = self.next.take().filter(|_| goes_on) {
               self.go_on(next);
            }
         }
         OPEN => {
            if let Some(path) = answer.value("path") {
               self.open(&PathBuf::from(path));
            }
         }
         _ => {
            if !self.answer_opening(id, answer)
               && !self.answer_build(id, answer)
               && let Some(page) = self.page_mut()
            {
               page.answer(id, answer);
            }
         }
      }
   }

   /// An agreeing answer that names a file.
   pub fn path_answer(path: &Path) -> Answer {
      Self::paths_answer(&[path.to_path_buf()])
   }

   /// An agreeing answer that names several files.
   pub fn paths_answer(paths: &[PathBuf]) -> Answer {
      let paths: Vec<_> = paths.iter().map(|path| path.to_string_lossy()).collect();
      Answer::Accept(BTreeMap::from([(
         "path".to_string(),
         paths.join(&KEY_MARK.to_string()),
      )]))
   }

   // -- menus --------------------------------------------------------------------------------------------------------

   /// The menu bar: one entry with a submenu per menu.
   pub fn menus(&self) -> Vec<MenuItem> {
      let started = self.recorder.starting();
      let menus = self.all_menus();
      self.noted("menus", started);
      menus
   }

   fn all_menus(&self) -> Vec<MenuItem> {
      let undo = self.page().and_then(Page::undo_label);
      let redo = self.page().and_then(Page::redo_label);
      let named = |verb: &str, what: &Option<String>| match what {
         Some(what) => format!("{verb} {what}"),
         None => verb.to_string(),
      };

      let mut menus = vec![
         MenuItem::submenu(
            "File",
            vec![
               MenuItem::command("file.new", "New game...", "", true),
               MenuItem::command("file.open", "Open...", "Ctrl+O", true),
               self.recent_menu(),
               MenuItem::command("file.sample", "Open a sample...", "", true),
               MenuItem::command("file.add_world", "Add world to game...", "", self.has_game()),
               MenuItem::command(
                  "file.nothing",
                  "Continue without a project",
                  "",
                  self.game.is_none(),
               ),
               MenuItem::command("file.data", "Open data file (read-only)...", "", true),
               MenuItem::line(),
               MenuItem::command("file.save", "Save all", "Ctrl+S", self.has_game()),
               MenuItem::line(),
               MenuItem::command("file.quit", "Quit", "Ctrl+Q", true),
            ],
         ),
         MenuItem::submenu(
            "Edit",
            vec![
               MenuItem::command("edit.undo", named("Undo", &undo), "Ctrl+Z", undo.is_some()),
               MenuItem::command("edit.redo", named("Redo", &redo), "Ctrl+Shift+Z", redo.is_some()),
            ],
         ),
      ];
      menus.extend(self.page().map(Page::menus).unwrap_or_default());

      if self.pages.len() > 1 {
         menus.push(self.go_menu());
      }

      if self.has_game() {
         menus.push(build_menu(&self.build));
      }

      menus
   }

   /// What stands on the tool bar beside the commands of files and editing. An entry with others inside is a button
   /// with a menu beside it.
   pub fn tools(&self) -> Vec<MenuItem> {
      if self.has_game() {
         build_tools(&self.build)
      } else {
         Vec::new()
      }
   }

   fn has_game(&self) -> bool {
      self.game.as_ref().is_some_and(|game| game.project().is_some())
   }

   /// The pages to go to.
   fn go_menu(&self) -> MenuItem {
      let entry = |(at, page): (usize, &dyn Page)| {
         let keys = if at < PAGES_WITH_KEYS {
            format!("Ctrl+{}", at + 1)
         } else {
            String::new()
         };
         MenuItem::command(format!("{GO}{at}"), page.title(), &keys, true)
      };
      let mut entries = self.trail_entries();
      entries.extend(self.pages.iter().map(Box::as_ref).enumerate().map(entry));
      MenuItem::submenu("Go", entries)
   }

   /// The files opened last, but for the open one.
   fn recent_menu(&self) -> MenuItem {
      let files = self.settings.recent_files();
      let open = self.game.as_ref().map(|game| game.file());
      let others = files
         .iter()
         .enumerate()
         .filter(|(_, file)| Some(file.as_path()) != open);
      let entry =
         |(at, file): (usize, &PathBuf)| MenuItem::new(format!("{RECENT}{at}"), file.to_string_lossy());
      let mut menu = MenuItem::submenu("Open recent", others.map(entry).collect());
      menu.id = "file.recent".to_string();
      menu
   }

   /// Runs an entry of the menu bar.
   pub fn command(&mut self, id: &str) {
      let started = self.recorder.starting();
      self.run_command(id);
      self.noted(&format!("command {id}"), started);
   }

   fn run_command(&mut self, id: &str) {
      if let Some(at) = id.strip_prefix(RECENT).and_then(|at| at.parse::<usize>().ok()) {
         if let Some(file) = self.settings.recent_files().get(at) {
            self.request_open(file);
         }

         return;
      }

      if self.follow_trail(id) {
         return;
      }

      if let Some(at) = id.strip_prefix(GO).and_then(|at| at.parse::<usize>().ok()) {
         self.show_page(at);
         return;
      }

      match id {
         "file.new" => self.show_form(GameForm::new_game()),
         "file.sample" => self.show_form(GameForm::sample()),
         "file.add_world" => self.add_world(),
         "file.nothing" => self.open_nothing(),
         "file.data" => self.ask_data_file(),
         _ if id.starts_with(build::COMMANDS) => self.build_command(id),
         "file.open" => self.settle(Next::ChooseFile),
         "file.save" => {
            self.save();
         }
         "file.quit" => self.request_close(),
         RECORD => self.record(),
         "edit.undo" => self.page_mut().into_iter().for_each(|page| page.undo()),
         "edit.redo" => self.page_mut().into_iter().for_each(|page| page.redo()),
         _ => self.page_mut().into_iter().for_each(|page| page.command(id)),
      }
   }
}
