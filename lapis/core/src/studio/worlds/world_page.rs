//! The World page: the tabs for the game's world, the World menu, and what shows while the game has no world.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::import_form::{ImportDeed, ImportForm};
use crate::error::Outcome;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind, MenuItem};
use crate::studio::native::Part;
use crate::studio::notebook::Notebook;
use crate::studio::page::{Answer, Ask, AskKind, Completion, Page, SoundChange};
use crate::studio::{Game, GameRef, plugins};
use crate::worlds::World;
use crate::worlds::game_world::{self, AddAction, AddPlan, AddedWorld};
use crate::worlds::importer;

/// Worlds of up to this many maps are compiled when they open, and at once by World > Validate.
const FEW_MAPS: usize = 64;

/// What the page's own elements, menu entries and questions start with; the tabs' names never do.
const NEW: &str = "world.new";
const OPEN: &str = "world.open";
const IMPORT: &str = "world.import";
const ADD: &str = "world.add";
const ADD_FILE: &str = "world.add_file";
const REPLACE: &str = "world.replace";
const SETTLE: &str = "world.settle";
const VALIDATE: &str = "world.validate";
const CREATE: &str = "world.create";

const ADD_TITLE: &str = "Add world to game";
const CREATE_TITLE: &str = "Create a new world";

const NO_WORLD_HEADING: &str = "This game has no world yet";
const NO_WORLD_TEXT: &str = "A world holds the game's maps and tilesets. Create a new, empty one in the game \
                             (data/world.json), or add an existing world: the engine's map sandbox or another world \
                             file, imported into the game when it is outside it.";
const NO_WORLD_REASON: &str =
   "this game has no world yet (World page: Create a new world or Add an existing world)";
const NO_GAME: &str = "Open or make a game first (File > Open...)";

/// The names world files have.
const WORLD_PATTERNS: [&str; 2] = ["world.json", "*.json"];

/// Makes the tabs for a world.
type MakeTabs = fn(&GameRef, &Rc<World>) -> Vec<Box<dyn Page>>;

/// What waits until unsaved changes are settled.
#[derive(Clone, Debug)]
enum Next {
   New,
   Open,
   Create,
   Add(PathBuf),
}

/// Why a form to import is open.
enum Purpose {
   /// Maps for the open world.
   Import,
   /// A world for the game.
   Add,
}

/// A compile that runs beside the window.
struct Check {
   result: Receiver<Outcome<()>>,
   /// Whether a problem is also shown in a dialog.
   is_asked: bool,
}

/// The World page.
pub struct WorldPage {
   game: GameRef,
   make_tabs: MakeTabs,
   tabs: Notebook,
   /// The world the tabs are for.
   world: Option<Rc<World>>,
   import: Option<(Purpose, ImportForm)>,
   check: Option<Check>,
   /// The plugins that were loaded, to end the line about the opened world with.
   loaded: String,
   next: Option<Next>,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
}

fn no_tabs() -> Notebook {
   Notebook::new("world", "World", Vec::new())
}

impl WorldPage {
   /// The page for a game.
   pub fn new(game: &GameRef, make_tabs: MakeTabs) -> Self {
      let mut page = Self {
         game: Rc::clone(game),
         make_tabs,
         tabs: no_tabs(),
         world: None,
         import: None,
         check: None,
         loaded: String::new(),
         next: None,
         changes: 0,
         status: None,
         ask: None,
      };
      page.follow_world();
      page
   }

   /// Brings a tab to the front. Tells whether there is one.
   pub fn show_tab(&mut self, id: &str) -> bool {
      self.tabs.show(id)
   }

   /// Shows the tab that another one asked for.
   fn follow_request(&mut self) {
      if let Some(tab) = self.game.take_wanted_tab() {
         self.tabs.show(&tab);
      }
   }

   fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask = Some(Ask::tell(title, problem));
   }

   /// Makes the tabs anew when the game uses another world now.
   fn follow_world(&mut self) {
      let world = self.game.world();
      let is_same = match (&self.world, &world) {
         (Some(old), Some(new)) => Rc::ptr_eq(old, new),
         (None, None) => true,
         _ => false,
      };

      if is_same {
         return;
      }

      // The page's revision must not fall with the old tabs gone.
      self.changes += self.tabs.revision() + 1;
      let front = self.tabs.current().map(str::to_string);
      let tabs = world.as_ref().map(|world| (self.make_tabs)(&self.game, world));
      self.tabs = tabs.map_or_else(no_tabs, |tabs| Notebook::new("world", "World", tabs));

      if let Some(front) = front {
         self.tabs.show(&front);
      }

      self.world = world;
      self.check = None;
      self.greet();
   }

   /// Says how an opened world is; a small one is compiled for it.
   fn greet(&mut self) {
      let Some(world) = self.world.clone() else {
         return;
      };
      let maps = world.map_names().len();

      if maps <= FEW_MAPS {
         self.loaded = plugins::loaded_text();
         self.start_check(&world, false);
      } else {
         self.say(format!(
            "{maps} maps, {} tilesets: World > Validate compiles the whole world in the background{}",
            world.tileset_names().len(),
            plugins::loaded_text()
         ));
      }
   }

   // -- compiling ----------------------------------------------------------------------------------------------------

   fn start_check(&mut self, world: &World, is_asked: bool) {
      let snapshot = world.snapshot();
      let (sender, result) = channel();
      std::thread::spawn(move || {
         // Nobody listens any more once another world is open.
         let _ = sender.send(snapshot.validate());
      });
      self.check = Some(Check { result, is_asked });
   }

   fn finish_check(&mut self) {
      let Some(check) = &self.check else {
         return;
      };
      let (is_asked, result) = match check.result.try_recv() {
         Ok(result) => (check.is_asked, Some(result)),
         Err(TryRecvError::Empty) => return,
         Err(TryRecvError::Disconnected) => (check.is_asked, None),
      };
      self.check = None;
      let loaded = std::mem::take(&mut self.loaded);

      match result {
         Some(Ok(())) => self.say(format!("world compiles{loaded}")),
         Some(Err(problem)) => {
            self.say(format!("compile error: {}{loaded}", problem.message()));

            if is_asked {
               self.ask = Some(Ask::tell("Validate", problem.message()));
            }
         }
         None => self.say("compile error: the compile stopped"),
      }
   }

   fn validate(&mut self) {
      let Some(world) = self.world.clone() else {
         self.say(format!("Validate: {NO_WORLD_REASON}"));
         return;
      };

      if world.map_names().len() > FEW_MAPS {
         self.say("Compiling the whole world in the background...");
         self.start_check(&world, true);
         return;
      }

      match world.validate() {
         Ok(()) => self.say("The world compiles."),
         Err(problem) => self.warn("Validate", problem.message()),
      }
   }

   // -- worlds -------------------------------------------------------------------------------------------------------

   /// Goes on at once, or asks about unsaved changes first.
   fn settle(&mut self, next: Next) {
      if self.game.workspace().dirty().is_empty() {
         self.go_on(next);
         return;
      }

      let question = Element::text("text", "Save all changes first?");
      let ask = Ask::form(SETTLE, "Unsaved changes", "Save", vec![question]);
      self.ask = Some(ask.or("Don't save"));
      self.next = Some(next);
   }

   /// Gives up every unsaved change: what follows writes the game's files, so these are read again first. A new file
   /// that was never written has nothing to go back to and stays unsaved.
   fn drop_changes(&mut self) -> Outcome<()> {
      let dirty = self.game.workspace().dirty();
      let mut written = dirty.iter().filter(|document| document.path().is_file());
      written.try_for_each(|document| document.load_again())?;
      self.follow_world();
      Ok(())
   }

   fn go_on(&mut self, next: Next) {
      match next {
         Next::New => {
            self.ask = Some(Ask::path(NEW, AskKind::Folder, "Folder for the new world", &[]));
         }
         Next::Open => self.ask_file(OPEN, "Open world"),
         Next::Create => self.create_world(),
         Next::Add(source) => self.plan_add(&source),
      }
   }

   /// Shows another world. What only the old one held is closed; its changes were saved or given up before.
   fn use_world(&mut self, world: World) {
      let old = self.world.clone();
      self.game.set_world(Rc::new(world));
      self.follow_world();

      if let Some(old) = old {
         self.game.workspace().release(old.owner());
      }
   }

   fn open_world(&mut self, path: &Path) {
      match World::open_in(path, self.game.workspace()) {
         Ok(world) => self.use_world(world),
         Err(problem) => self.warn("Open world", &format!("{}: {problem}", path.display())),
      }
   }

   fn make_world(&mut self, folder: &Path) {
      let id = folder.file_name().unwrap_or_default().to_string_lossy();
      let file = folder.join("world.json");
      let made = World::create(&file, &id).and_then(|_| World::open_in(&file, self.game.workspace()));

      match made {
         Ok(world) => self.use_world(world),
         Err(problem) => self.warn("New world", problem.message()),
      }
   }

   /// The game's manifest; says that there is no game otherwise.
   fn has_game(&mut self, action: &str) -> bool {
      let has_game = self.game.project().is_some();

      if !has_game {
         self.warn(action, NO_GAME);
      }

      has_game
   }

   fn take_added(&mut self, added: AddedWorld) -> Vec<String> {
      self.game.set_world(added.world);
      self.follow_world();
      added.lines
   }

   fn create_world(&mut self) {
      let game = Rc::clone(&self.game);
      let Some(project) = game.project() else {
         return;
      };

      match game_world::create(project, game.workspace(), false) {
         Ok(added) => {
            let lines = self.take_added(added);
            let first = lines.first().cloned().unwrap_or_default();
            self.check = None;
            self.say(format!(
               "{CREATE_TITLE}: {first}; next: Tileset tab > New tileset..., then Map tab > New map... (the game \
                builds once its world has a map)"
            ));
         }
         Err(problem) => self.warn(CREATE_TITLE, problem.message()),
      }
   }

   fn ask_source(&mut self) {
      if !self.has_game(ADD_TITLE) {
         return;
      }

      if game_world::sandbox_world().is_none() {
         self.ask_file(ADD_FILE, ADD_TITLE);
         return;
      }

      let texts = vec![
         Element::text("text", "Which world should the game use?"),
         Element::text(
            "more",
            "The map sandbox is the engine's sample world (it comes with the Studio). A world from outside the \
             game folder is imported into the game first.",
         ),
      ];
      self.ask = Some(Ask::form(ADD, ADD_TITLE, "Map sandbox", texts).or("World file..."));
   }

   fn ask_file(&mut self, id: &str, title: &str) {
      let ask = Ask::path(id, AskKind::OpenFile, title, &WORLD_PATTERNS);
      let game = self.game.folder().filter(|_| id == ADD_FILE);
      self.ask = Some(match game {
         Some(folder) => ask.starting(folder.to_string_lossy()),
         None => ask,
      });
   }

   fn plan_add(&mut self, source: &Path) {
      let game = Rc::clone(&self.game);
      let Some(project) = game.project() else {
         return;
      };

      match game_world::plan(project, source) {
         Ok(plan) => match (plan.action, &plan.replaces) {
            (AddAction::Linked, _) => {
               self.say(format!("The game names this world already ({})", plan.relative))
            }
            (AddAction::Link, Some(replaced)) => {
               let question = format!("The game names {replaced} now. Use {} instead?", plan.relative);
               let elements = vec![Element::text("text", question)];
               self.ask = Some(Ask::form(REPLACE, ADD_TITLE, "Yes", elements));
               self.next = Some(Next::Add(plan.source));
            }
            (AddAction::Link, None) => self.add_world(&plan.source, &[], &[]),
            (AddAction::Import, _) => self.offer_import(&plan),
         },
         Err(problem) => self.warn(ADD_TITLE, problem.message()),
      }
   }

   /// Shows the maps of a world outside the game, all ticked.
   fn offer_import(&mut self, plan: &AddPlan) {
      let game = Rc::clone(&self.game);
      let Some(project) = game.project() else {
         return;
      };

      // Planning needs the world the maps go into; the real one is only made or changed on agreement.
      let target = game_world::target_world(project, plan, &Rc::default());
      let form =
         target.and_then(|target| Ok(ImportForm::new(&plan.source, World::open(&plan.source)?, target)));

      match form {
         Ok(form) => {
            let into = if plan.creates {
               "a new world"
            } else {
               "the game's world"
            };
            let title = format!("{ADD_TITLE}: import into {}", plan.relative);
            let intro = format!(
               "This world is not in the game yet. Its maps are imported into {into} ({}) first, then the game \
                names it.",
               plan.relative
            );
            self.import = Some((Purpose::Add, form.with_all_maps(title, intro)));
         }
         Err(problem) => self.warn(ADD_TITLE, problem.message()),
      }
   }

   fn add_world(&mut self, source: &Path, maps: &[String], tilesets: &[String]) {
      let game = Rc::clone(&self.game);
      let Some(project) = game.project() else {
         return;
      };

      match game_world::add(project, game.workspace(), source, Some(maps), tilesets) {
         Ok(added) => {
            let lines = self.take_added(added);
            self.check = None;
            self.say(format!(
               "{ADD_TITLE}: {}",
               lines.last().cloned().unwrap_or_default()
            ));
            self.ask = Some(Ask::tell(ADD_TITLE, &lines.join("\n")));
         }
         Err(problem) => self.warn(ADD_TITLE, problem.message()),
      }
   }

   // -- importing ----------------------------------------------------------------------------------------------------

   fn open_import(&mut self, path: &Path) {
      let Some(world) = self.world.clone() else {
         return;
      };

      // The form plans with a view of its own on the open documents.
      let target = World::open_in(world.file().path(), self.game.workspace());
      let form = World::open(path)
         .map_err(|problem| crate::StudioError::new(format!("{}: {problem}", path.display())))
         .and_then(|source| Ok(ImportForm::new(path, source, target?)));

      match form {
         Ok(form) => self.import = Some((Purpose::Import, form)),
         Err(problem) => self.warn("Import", problem.message()),
      }
   }

   fn run_import(&mut self, form: &ImportForm) {
      let Some(world) = self.world.clone() else {
         return;
      };
      let result = World::open(&form.path)
         .and_then(|source| importer::run(&world, &source, &form.maps, &form.tilesets));

      match result {
         Ok(report) => {
            // The imported maps are listed last.
            let names = world.map_names();
            let first = names.len().saturating_sub(form.maps.len());

            if let Some(map) = names.get(first).filter(|_| !form.maps.is_empty()) {
               self.game.choose_map(Some(map));
            }

            self.tabs.shown();
            self.say(format!(
               "{} (unsaved: Save all writes it)",
               report.first().cloned().unwrap_or_default()
            ));

            if report.len() > 1 {
               self.ask = Some(Ask::tell("Import", &report.join("\n")));
            }
         }
         Err(problem) => self.warn("Import", problem.message()),
      }
   }

   fn import_input(&mut self, id: &str, input: &Input) {
      let Some((purpose, mut form)) = self.import.take() else {
         return;
      };

      match form.input(id, input) {
         ImportDeed::Changed => self.import = Some((purpose, form)),
         ImportDeed::Cancel => {}
         ImportDeed::Import => match purpose {
            Purpose::Import => self.run_import(&form),
            Purpose::Add => self.add_world(&form.path, &form.maps, &form.tilesets),
         },
      }
   }

   /// Runs an entry of the World menu, or a button of the page without a world. Tells whether it is one.
   fn own_command(&mut self, id: &str) -> bool {
      match id {
         NEW => self.settle(Next::New),
         OPEN => self.settle(Next::Open),
         IMPORT if self.world.is_none() => {
            self.say(format!(
               "Import: {NO_WORLD_REASON}; imports go into the open world"
            ));
         }
         IMPORT => self.ask_file(IMPORT, "Import from world"),
         ADD => self.ask_source(),
         CREATE => {
            if self.has_game(CREATE_TITLE) {
               self.settle(Next::Create);
            }
         }
         VALIDATE => self.validate(),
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
         (NEW, Some(folder)) => self.make_world(&folder),
         (OPEN, Some(path)) => self.open_world(&path),
         (IMPORT, Some(path)) => self.open_import(&path),
         (ADD_FILE, Some(path)) => self.settle(Next::Add(path)),
         (ADD, _) => match answer {
            Answer::Accept(_) => {
               if let Some(sandbox) = game_world::sandbox_world() {
                  self.settle(Next::Add(sandbox));
               }
            }
            Answer::Other => self.ask_file(ADD_FILE, ADD_TITLE),
            Answer::Cancel => {}
         },
         (REPLACE, _) => {
            if let (Some(Next::Add(source)), Answer::Accept(_)) = (self.next.take(), answer) {
               self.add_world(&source, &[], &[]);
            }
         }
         (SETTLE, _) => self.settled(answer),
         (NEW | OPEN | IMPORT | ADD_FILE, None) => {}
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
         Answer::Accept(_) => match self.save_all() {
            Ok(()) => self.go_on(next),
            Err(problem) => self.warn("Save", problem.message()),
         },
         // Another world drops the old one's changes with it.
         Answer::Other if matches!(next, Next::New | Next::Open) => self.go_on(next),
         Answer::Other => match self.drop_changes() {
            Ok(()) => self.go_on(next),
            Err(problem) => self.warn("Unsaved changes", problem.message()),
         },
         Answer::Cancel => {}
      }
   }

   fn save_all(&mut self) -> Outcome<()> {
      self.game.workspace().check_unchanged()?;
      self.tabs.save()?;
      self.game.workspace().save_dirty().map(drop)
   }

   fn empty_page(game: &Game) -> Element {
      let buttons = vec![
         Element::button(CREATE, CREATE_TITLE, ""),
         Element::button(ADD, "Add an existing world...", ""),
      ];
      Element::group(
         Kind::Column,
         "no_world",
         vec![
            Element::heading("no_world_heading", NO_WORLD_HEADING),
            Element::text("no_world_text", NO_WORLD_TEXT),
            Element::group(Kind::Row, "no_world_buttons", buttons).when(game.project().is_some()),
         ],
      )
   }
}

impl Page for WorldPage {
   fn id(&self) -> &str {
      "world"
   }

   fn title(&self) -> &str {
      "World"
   }

   fn revision(&self) -> u64 {
      self.changes + self.tabs.revision()
   }

   fn form(&self) -> Element {
      match (&self.import, &self.world) {
         (Some((_, form)), _) => form.form(),
         (None, Some(_)) => self.tabs.form(),
         (None, None) => Self::empty_page(&self.game),
      }
   }

   fn parts(&self) -> Vec<Part> {
      if self.import.is_none() && self.world.is_some() {
         self.tabs.parts()
      } else {
         Vec::new()
      }
   }

   fn front_part(&self) -> Option<String> {
      self
         .tabs
         .front_part()
         .filter(|_| self.import.is_none() && self.world.is_some())
   }

   fn front_form(&self) -> Element {
      if self.import.is_none() && self.world.is_some() {
         self.tabs.front_form()
      } else {
         self.form()
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      if self.import.is_some() {
         return Vec::new();
      }

      self.tabs.hover_elements()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.import.is_some() {
         self.changes += 1;
         self.import_input(id, &input);
      } else if !self.own_command(id) {
         self.tabs.input(id, input);
         self.follow_request();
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
      let of_tabs = self.tabs.take_status();
      self.status.take().or(of_tabs)
   }

   fn show_part(&mut self, id: &str) -> bool {
      self.tabs.show(id)
   }

   fn shown(&mut self) {
      self.follow_world();
      self.tabs.shown();
   }

   fn hidden(&mut self) {
      self.tabs.hidden();
   }

   fn menus(&self) -> Vec<MenuItem> {
      let has_world = self.world.is_some();
      let entry = |id: &str, label: &str, enabled: bool| MenuItem::command(id, label, "", enabled);
      let world = MenuItem::submenu(
         "World",
         vec![
            entry(NEW, "New world...", true),
            entry(OPEN, "Open world...", true),
            entry(IMPORT, "Import from another world...", has_world),
            entry(ADD, "Add world to game...", self.game.project().is_some()),
            MenuItem::line(),
            entry(VALIDATE, "Validate", has_world),
         ],
      );
      let mut menus = vec![world];

      if self.import.is_none() {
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
      self.check.is_some() || self.tabs.is_moving()
   }

   fn tick(&mut self, now: u64) {
      self.finish_check();
      self.tabs.tick(now);
   }

   fn take_sound(&mut self) -> Option<SoundChange> {
      self.tabs.take_sound()
   }

   fn take_copied(&mut self) -> Option<String> {
      self.tabs.take_copied()
   }

   fn file(&self) -> Option<PathBuf> {
      Some(self.game.world()?.file().path().to_path_buf())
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
