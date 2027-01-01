//! What the window remembers between two runs, and what it takes from its pages.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::asset_game;
use common::{Place, has_engine};
use studio_core::studio::{Answer, AskKind, MenuItem, Settings, StudioWindow};

fn recent(window: &StudioWindow) -> Vec<MenuItem> {
   let file = &window.menus()[0];
   let menu = file.items.iter().find(|item| item.id == "file.recent");
   menu.expect("the menu is there").items.clone()
}

#[test]
fn files_pages_and_folders_are_remembered() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, r#"{"schema": "capsule.assets/1", "assets": []}"#);
   let settings = place.file("config/settings.json");
   let mut window = StudioWindow::with_settings(Settings::from_file(settings.clone()));
   assert!(recent(&window).is_empty());
   window.open(&game);
   assert!(recent(&window).is_empty(), "the open file is not listed");
   let last = window.pages().len() - 1;
   window.show_page(last);

   let mut again = StudioWindow::with_settings(Settings::from_file(settings));
   assert_eq!(recent(&again).len(), 1);

   // The question starts at the game's folder once one was chosen there.
   again.command("file.open");
   let ask = again.take_ask().expect("which file");
   assert_eq!((ask.kind, ask.start.as_str()), (AskKind::OpenFile, ""));
   again.answer(&ask.id, &StudioWindow::path_answer(&game));
   assert_eq!(again.current(), last);
   again.command("file.open");
   let ask = again.take_ask().expect("which file");
   assert_eq!(ask.start, game.parent().expect("a folder").to_string_lossy());
}

#[test]
fn files_changed_by_another_program_are_asked_about() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, r#"{"schema": "capsule.assets/1", "assets": []}"#);
   let mut window = StudioWindow::new();
   window.open(&game);
   let text = std::fs::read_to_string(&game).expect("the game's file");
   let project = window
      .game()
      .and_then(|game| game.project())
      .expect("a game")
      .clone();
   let theirs = text.replacen('{', r#"{"theirs": 1,"#, 1);
   let mine = |name: &str| {
      project.edit("Mine", |data| {
         data.set(name, true);
         Ok(())
      })
   };

   // Saving asks first; keeping mine writes over the file at the next save.
   mine("first").expect("a change");
   std::fs::write(&game, &theirs).expect("the file is written");
   assert!(!window.save());
   let ask = window.take_ask().expect("what to do");
   assert_eq!(
      (ask.accept.as_str(), ask.other.as_str()),
      ("Load again", "Keep mine")
   );
   window.answer(&ask.id, &Answer::Other);
   assert!(window.save());

   // Loading again is a step that Undo takes back.
   std::fs::write(&game, &theirs).expect("the file is written");
   window.look_at_files();
   let ask = window.take_ask().expect("what to do");
   window.answer(&ask.id, &Answer::Accept(std::collections::BTreeMap::new()));
   assert!(project.data().has("theirs") && !window.is_dirty());
   project.undo();
   assert!(project.data().has("first"));

   // A question left open does not come again for the same change.
   std::fs::write(&game, &text).expect("the file is written");
   window.look_at_files();
   let ask = window.take_ask().expect("what to do");
   window.answer(&ask.id, &Answer::Cancel);
   window.look_at_files();
   assert!(window.take_ask().is_none());
}
