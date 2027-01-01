//! Opening games, old and new ones, and what is asked and told around it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::{Next, PAGE_SETTING, StudioWindow};
use crate::project::upgrades;
use crate::studio::build::BuildPage;
use crate::studio::form::{Element, Kind};
use crate::studio::game::{Game, GameRef};
use crate::studio::page::{Answer, Ask, AskKind, Page};
use crate::studio::pages::pages_of;
use crate::studio::plugins;
use crate::studio::start::{DataPage, GameForm, GameFormDeed, MadeFrom, StartDeed, StartPage};
use crate::texts::context::TextContext;

/// The question whether a game is upgraded.
const UPGRADE: &str = "window.upgrade";
const UPGRADE_TITLE: &str = "Upgrade game";

/// The question for a data file to show.
const DATA_FILE: &str = "window.data";
const DATA_TITLE: &str = "Open data file";

const OPEN_TITLE: &str = "Open project";
const SAMPLE_TITLE: &str = "Open a sample";

/// The World page, and its command that adds a world to the game.
const WORLD_PAGE: &str = "world";
const ADD_WORLD: &str = "world.add";

/// The pages and the project manifest's key of the file each opens. The first with a file shows when a game opens for
/// the first time.
const FILES_OF_PAGES: [(&str, &str); 4] = [
   (WORLD_PAGE, "maps"),
   ("assets", "assets"),
   ("scripts", "scripts"),
   ("battle", "battle"),
];

/// The Audio page, which has the name of its file's key.
const AUDIO_PAGE: &str = "audio";

/// The page that shows when a game names no file.
const LAST_PAGE: &str = "project";

/// The page a game without a remembered one opens on.
fn first_page(game: &GameRef) -> &'static str {
   if game.project().is_none() {
      let of_key = |(_, own): &&(&str, &str)| game.only_file() == Some(*own);
      return match game.only_file() {
         Some(AUDIO_PAGE) => AUDIO_PAGE,
         _ => FILES_OF_PAGES
            .iter()
            .find(of_key)
            .map_or(WORLD_PAGE, |(page, _)| page),
      };
   }

   let has_file = |key: &str| match key {
      "maps" => game.world().is_some(),
      _ => game.named_file(key).is_some_and(|file| file.is_file()),
   };
   FILES_OF_PAGES
      .iter()
      .find(|(_, key)| has_file(key))
      .map_or(LAST_PAGE, |(page, _)| page)
}

impl StudioWindow {
   /// Tells about something that failed.
   pub(super) fn warn(&mut self, title: &str, problem: &str) {
      self.status = format!("{title}: {problem}");
      self.ask = Some(Ask::tell(title, problem));
      self.changes += 1;
   }

   /// Opens a game (reference/project.json) or a world (world.json) at once. A game of an older release is upgraded
   /// first, if the user agrees.
   pub fn open(&mut self, path: &Path) {
      let plan = upgrades::plan(path);

      if !plan.refused.is_empty() {
         let files = upgrades::shown(&plan.refused);
         self.warn(
            UPGRADE_TITLE,
            &format!(
               "This game has files that cannot be upgraded to this release; nothing was changed:\n\n{files}"
            ),
         );
      } else if plan.count() > 0 {
         let question = Element::new(Kind::Text, "text", plan.describe());
         self.ask = Some(Ask::form(UPGRADE, UPGRADE_TITLE, "Yes", vec![question]));
         self.upgrade = Some(path.to_path_buf());
      } else {
         self.open_current(path);
      }
   }

   fn upgrade(&mut self, path: &Path) {
      // The files may be others than when it was asked.
      let plan = upgrades::plan(path);

      match plan.apply() {
         Ok(folder) => {
            self.open_current(path);
            self.status = format!(
               "{UPGRADE_TITLE}: {} file(s) upgraded; originals in {}",
               plan.count(),
               folder.display()
            );
         }
         Err(problem) => self.warn(UPGRADE_TITLE, &format!("The upgrade failed: {problem}")),
      }
   }

   /// Opens a game or a world whose files are of this release. Tells whether it is open.
   fn open_current(&mut self, path: &Path) -> bool {
      // The pages need the code page that comes with the engine.
      if let Err(problem) = TextContext::plain() {
         self.warn(
            OPEN_TITLE,
            &format!("The engine is needed to open a game: {problem}"),
         );
         return false;
      }

      let game = match Game::open_with(path, Rc::clone(&self.settings)) {
         Ok(game) => game,
         Err(problem) => {
            self.status = format!("Cannot open {}: {problem}", path.display());
            self.changes += 1;
            return false;
         }
      };
      self.settings.remember_file(game.file());
      self.take_game(game);
      true
   }

   /// Shows the pages without a game: each makes or opens its own file.
   pub fn open_nothing(&mut self) {
      self.take_game(Game::without_files(Rc::clone(&self.settings)));
   }

   /// Shows a page, or the page that has a panel, and the panel.
   pub(in crate::studio) fn show_first(&mut self, page: Option<&str>, panel: Option<&str>) {
      if let Some(page) = page
         && !self.show_named(page)
      {
         self.status = format!("No {page} page here");
      }

      let Some(panel) = panel else {
         return;
      };
      let current = self.current;
      let pages = std::iter::once(current).chain(0..self.pages.len());
      let has_it = |at: &usize| self.pages[*at].show_part(panel);
      let found = match page {
         Some(_) => pages.take(1).find(has_it),
         None => pages.into_iter().find(has_it),
      };

      match found {
         Some(at) => self.show_page(at),
         None => self.status = format!("No {panel} panel here"),
      }
   }

   fn take_game(&mut self, game: GameRef) {
      // The pages show what the plugins add.
      let plugin_problems = plugins::use_game(&game);
      let shown = self.settings.text(&game.own_setting(PAGE_SETTING));

      // Data files stay open: they belong to no game.
      let old = std::mem::take(&mut self.pages);
      let data_files = old.into_iter().filter(|page| DataPage::is_one(page.id()));
      let mut pages = pages_of(&game);
      self.build.borrow_mut().set_game(&game);

      if game.project().is_some() {
         pages.push(Box::new(BuildPage::new(&self.build)));
      }

      pages.extend(data_files);
      self.pages = pages;
      self.current = 0;
      self.form = None;
      self.status.clear();
      self.left_files.clear();
      self.opened += 1;
      let first = first_page(&game);
      let problems = game.problems().join("\n");
      self.game = Some(game);

      if !shown.is_some_and(|shown| self.show_named(&shown)) {
         self.show_named(first);
      }

      self.restore_parts();
      let files = format!("Some of the game's files are not open:\n\n{problems}");

      match (problems.is_empty(), plugin_problems) {
         (true, None) => {}
         (true, Some(text)) => self.ask = Some(Ask::tell("Plugins", &text)),
         (false, None) => self.ask = Some(Ask::tell(OPEN_TITLE, &files)),
         (false, Some(text)) => self.ask = Some(Ask::tell(OPEN_TITLE, &format!("{files}\n\n{text}"))),
      }
   }

   // -- new games ----------------------------------------------------------------------------------------------------

   /// Shows a form for a new game in place of the page in front.
   pub(super) fn show_form(&mut self, form: GameForm) {
      self.need_pages();
      self.page_mut().into_iter().for_each(|page| page.hidden());
      self.form = Some(form);
      self.changes += 1;
   }

   /// The start page behind what shows without a game.
   fn need_pages(&mut self) {
      if self.pages.is_empty() {
         self
            .pages
            .push(Box::new(StartPage::new(&self.settings, &self.start_wishes)));
         self.opened += 1;
      }
   }

   /// Opens a game that was just made, on the map its world starts on, and says what to do with it.
   pub(super) fn open_made(&mut self, path: &Path, from: &MadeFrom) {
      if !self.open_current(path) {
         return;
      }

      let map = self.show_start_map();

      match from {
         MadeFrom::Template => {
            if let Some(map) = map {
               self.status = format!(
                  "New game: the world starts on the map {map}; paint it on the Map tab, add tiles on the Tileset tab"
               );
            }
         }
         MadeFrom::Sample(name) => {
            let has_world = self.game.as_ref().is_some_and(|game| game.world().is_some());
            let game = path
               .ancestors()
               .nth(2)
               .unwrap_or(path)
               .to_string_lossy()
               .into_owned();
            let data = if has_world {
               ""
            } else {
               self.show_named("battle");
               " (battle data in data/starter)"
            };
            self.status = format!(
               "{SAMPLE_TITLE}: copied {name} into {game}{data}; build it with the Build button (or ./build \
                gba-release --game {game})"
            );
         }
      }
   }

   /// Shows the map the game's world starts on, and gives its name.
   fn show_start_map(&mut self) -> Option<String> {
      let game = self.game.clone()?;
      let world = game.world()?;
      let names = world.map_names();
      let start = world
         .file()
         .data()
         .get("start")
         .and_then(|start| start.text("map"))
         .map(str::to_string);
      let map = start
         .filter(|map| names.contains(map))
         .or_else(|| names.first().cloned());
      game.choose_map(map.as_deref());
      self.show_named(WORLD_PAGE);
      self.page_mut().into_iter().for_each(|page| page.shown());
      map
   }

   /// Does what the start page and the form for a new game ask for.
   pub(super) fn follow_start(&mut self) {
      let wishes = self.start_wishes.take();

      for wish in wishes {
         match wish {
            StartDeed::Command(id) => self.command(&id),
            StartDeed::Open(path) => self.request_open(&path),
         }
      }

      match self.form.as_mut().and_then(GameForm::take_deed) {
         Some(GameFormDeed::Cancel) => {
            self.form = None;
            self.changes += 1;
            self.page_mut().into_iter().for_each(|page| page.shown());
         }
         Some(GameFormDeed::Open(path, from)) => {
            self.form = None;
            self.changes += 1;
            self.settle(Next::OpenMade(path, from));
         }
         None => {}
      }
   }

   /// Asks for a world to add to the game, on the World page.
   pub(super) fn add_world(&mut self) {
      self.show_named(WORLD_PAGE);
      self
         .page_mut()
         .into_iter()
         .for_each(|page| page.command(ADD_WORLD));
   }

   // -- data files ---------------------------------------------------------------------------------------------------

   pub(super) fn ask_data_file(&mut self) {
      self.ask = Some(Ask::path(
         DATA_FILE,
         AskKind::OpenFile,
         "Open data file (read-only)",
         &["*.json"],
      ));
      self.changes += 1;
   }

   /// Shows a JSON file on a page of its own, read-only.
   pub fn show_data_file(&mut self, path: &Path) {
      let page = match DataPage::open(path) {
         Ok(page) => page,
         Err(problem) => {
            self.warn(DATA_TITLE, problem.message());
            return;
         }
      };
      self.need_pages();
      let id = page.id().to_string();

      match self.pages.iter().position(|page| page.id() == id) {
         Some(at) => self.pages[at] = Box::new(page),
         None => {
            self.pages.push(Box::new(page));
            self.opened += 1;
         }
      }

      self.show_named(&id);
   }

   /// Takes away the pages the user closed.
   pub(super) fn close_finished(&mut self) {
      while let Some(at) = self.pages.iter().position(|page| page.is_finished()) {
         let front = self.current;
         self.pages.remove(at);

         if front >= at {
            self.current = front.saturating_sub(1);
         }

         self.opened += 1;
         self.page_mut().into_iter().for_each(|page| page.shown());
      }
   }

   /// Takes an answer about opening. Tells whether it was one.
   pub(super) fn answer_opening(&mut self, id: &str, answer: &Answer) -> bool {
      match id {
         UPGRADE => {
            let path: Option<PathBuf> = self.upgrade.take();

            if let (Some(path), Answer::Accept(_)) = (path, answer) {
               self.upgrade(&path);
            }
         }
         DATA_FILE => {
            if let Some(path) = answer.name("path") {
               self.show_data_file(Path::new(path));
            }
         }
         _ => return false,
      }

      self.changes += 1;
      true
   }
}
