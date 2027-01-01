//! A new game, made with the form and built for this computer with the Build menu. It takes minutes and may load the
//! desktop library, so it only runs when it is asked for:
//! `cargo test -p studio-core --test real_build -- --ignored`, with CAPSULE_ENGINE naming an engine whose tools may
//! write their caches.
#![cfg(unix)]

mod common;

use std::process::Command;
use std::time::{Duration, Instant};

use common::{Place, has_engine};
use studio_core::studio::{Input, StudioWindow};

/// How long the whole build may take.
const PATIENCE: Duration = Duration::from_secs(1800);

/// How long the built game runs here.
const PLAY_TIME: Duration = Duration::from_secs(3);

fn log(window: &StudioWindow) -> String {
   let page = window.pages().iter().find(|page| page.id() == "build");
   let form = page.expect("a Build page").form();
   let rows = &form.find("log").expect("the log").rows;
   let lines: Vec<&str> = rows.iter().map(|row| row.cells[0].as_str()).collect();
   lines.join("\n")
}

#[test]
#[ignore = "takes minutes"]
fn a_new_game_is_built_for_this_computer() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut window = StudioWindow::new();
   window.command("file.new");
   let form = window.page_mut().expect("the form");
   let folder = place.file("mine").display().to_string();
   form.input("folder", Input::Value(folder));
   form.input("create", Input::Press);
   window.follow_wishes();
   assert!(window.game().is_some(), "{}", window.status());
   window.command("build.start");
   let start = Instant::now();

   // The map of the World page may move on by itself.
   while !log(&window).contains("\n==== ") {
      assert!(start.elapsed() < PATIENCE, "{}", log(&window));
      std::thread::sleep(Duration::from_millis(20));
      window.tick(0);
      window.follow_wishes();
   }

   let log = log(&window);
   println!("{log}");
   assert!(log.ends_with("==== Done"), "{log}");
   let built = place.file("mine/build/desktop-release/capsule_mine");
   assert!(built.is_file(), "{log}");

   // The game runs: it is still there after a while, on a screen nobody sees.
   let mut game = Command::new(built)
      .env("SDL_VIDEODRIVER", "dummy")
      .env("CAPSULE_AUDIO", "0")
      .current_dir(&place.0)
      .spawn()
      .expect("the game starts");
   std::thread::sleep(PLAY_TIME);
   let ended = game.try_wait().expect("its state");
   let _ = game.kill();
   let _ = game.wait();
   assert!(ended.is_none(), "{ended:?}");
}
