//! The Build menu and page: choices, what runs beside the window, stopping it, starting the result.
#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::{Place, has_engine};
use studio_core::project::game_build::own_target;
use studio_core::studio::{Answer, AskKind, Input, Page, StudioWindow, accepted};

/// The tests change the program's variables.
static ALONE: Mutex<()> = Mutex::new(());

/// How long a step of a test may take.
const PATIENCE: Duration = Duration::from_secs(20);

fn script(place: &Place, name: &str, text: &str) {
   place.write(name, text);
   let file = place.file(name);
   std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).expect("a program");
}

/// A game, and a CMake that only makes the result (or waits, or fails).
fn open(place: &Place, build: &str) -> StudioWindow {
   place.write(
      "game/reference/project.json",
      r#"{"schema": "capsule.project/1", "name": "demo"}"#,
   );
   let cmake = format!(
      "#!/bin/sh\nif [ \"$1\" = --version ]; then echo cmake version 3.31.0; exit 0; fi\nif [ \"$1\" = --preset ]; \
       then echo \"configuring $2\"; exit 0; fi\n{build}\n"
   );
   script(place, "bin/cmake", &cmake);
   script(place, "bin/ninja", "#!/bin/sh\necho 1.12.0\n");
   script(place, "bin/g++", "#!/bin/sh\necho 14\n");
   let path = std::env::var("PATH").unwrap_or_default();
   let bin = place.file("bin").display().to_string();
   // SAFETY: the tests of this file run one at a time.
   unsafe { std::env::set_var("PATH", format!("{bin}:{path}")) };
   let mut window = StudioWindow::new();
   window.open(&place.file("game/reference/project.json"));
   window
}

fn wait(window: &mut StudioWindow, mut is_so: impl FnMut(&mut StudioWindow) -> bool) {
   let start = Instant::now();

   while !is_so(window) {
      assert!(start.elapsed() < PATIENCE, "{}", log(window));
      std::thread::sleep(Duration::from_millis(5));
      window.tick(0);
      window.follow_wishes();
   }
}

fn log(window: &StudioWindow) -> String {
   let page = window.pages().iter().find(|page| page.id() == "build");
   let form = page.expect("a Build page").form();
   let rows = &form.find("log").expect("the log").rows;
   let lines: Vec<&str> = rows.iter().map(|row| row.cells[0].as_str()).collect();
   lines.join("\n")
}

fn says(window: &StudioWindow) -> String {
   let page = window.pages().iter().find(|page| page.id() == "build");
   let form = page.expect("a Build page").form();
   form.find("state").expect("the state").label.clone()
}

/// What the build's folder is, as the script's last argument.
const MAKE: &str = "echo compiling; printf '#!/bin/sh\\necho playing; exit 4\\n' > \"$2/capsule_demo\"; chmod +x \
                    \"$2/capsule_demo\"";

#[test]
fn a_build_runs_beside_the_window_and_starts_the_game() {
   if !has_engine() {
      return;
   }

   let _alone = ALONE.lock().unwrap_or_else(|held| held.into_inner());
   let place = Place::new();
   let mut window = open(&place, &format!("mkdir -p \"$2\"; {MAKE}"));
   let front = window.current();
   window.command("build.test");
   assert!(window.is_moving());
   assert_eq!(window.current(), front, "the page in front stays");
   wait(&mut window, |window| !window.is_moving());
   let log = log(&window);
   let said = |line: &str| assert!(log.lines().any(|own| own.contains(line)), "{line} in:\n{log}");
   said("==== Build and test: demo for");
   said(&format!("configuring {}", own_target().debug_preset));
   said("compiling");
   said("built demo for");
   said("playing");
   said("the game ended (exit status 4)");
   said("==== Done");
   assert_eq!(window.status(), "Build: done");
   assert_eq!(says(&window), "Done");
}

#[test]
fn a_failed_build_shows_its_log() {
   if !has_engine() {
      return;
   }

   let _alone = ALONE.lock().unwrap_or_else(|held| held.into_inner());
   let place = Place::new();
   let mut window = open(&place, "echo 'a.cpp:1: error: no'; exit 2");
   window.command("build.start");
   wait(&mut window, |window| !window.is_moving());
   assert_eq!(window.page().map(Page::id), Some("build"));
   assert!(log(&window).contains("failed (exit status 2)"));
   assert!(says(&window).starts_with("Failed: "));
}

#[test]
fn a_build_is_stopped_and_closing_stops_one() {
   if !has_engine() {
      return;
   }

   let _alone = ALONE.lock().unwrap_or_else(|held| held.into_inner());
   let place = Place::new();
   let mut window = open(&place, "echo waiting; sleep 600");
   window.command("build.start");
   wait(&mut window, |window| log(window).contains("waiting"));

   // A second build does not start meanwhile.
   window.command("build.start");
   assert_eq!(log(&window).matches("====").count(), 1);
   window.command("build.stop");
   assert!(!window.is_moving() && log(&window).contains("stopped the build"));

   // Saved first: an unsaved change would be missing in the build.
   let project = window
      .game()
      .and_then(|game| game.project())
      .expect("a game")
      .clone();
   project
      .edit("Name", |data| {
         data.set("name", "other");
         Ok(())
      })
      .expect("a change");
   window.command("build.start");
   assert!(!window.is_dirty() && log(&window).contains("==== Build: other for"));
   window.request_close();
   assert!(window.is_closed() && !window.is_moving());
}

#[test]
fn choices_are_remembered_for_the_game() {
   if !has_engine() {
      return;
   }

   let _alone = ALONE.lock().unwrap_or_else(|held| held.into_inner());
   let place = Place::new();
   let mut window = open(&place, "exit 0");
   let chosen = |window: &StudioWindow| {
      let menus = window.menus();
      let build = menus.iter().find(|menu| menu.label == "Build").expect("the menu");
      let items = build.items.iter().flat_map(|item| item.items.clone());
      let ticked = items.filter(|item| item.checked == Some(true));
      ticked.map(|item| item.label).collect::<Vec<_>>()
   };
   assert_eq!(chosen(&window)[0], "Build");
   window.command("build.target.all");
   assert_eq!(
      chosen(&window)[1],
      own_target().title,
      "only a release build takes all"
   );
   window.command("build.type.release");
   window.command("build.target.all");
   assert_eq!(chosen(&window), ["Release build", "All targets"]);
   window.command("build.type.test");
   assert_eq!(chosen(&window), ["Build and test", own_target().title.as_str()]);
   window.command("build.type.release");
   assert_eq!(chosen(&window), ["Release build", "All targets"]);
   let game = place.file("game/reference/project.json");
   window.open(&game);
   assert_eq!(chosen(&window), ["Release build", "All targets"]);

   // The emulator: a program of the user's, or the first one found.
   window.command("build.emulator.gba");
   let ask = window.take_ask().expect("which emulator");
   window.answer(&ask.id, &accepted([]));
   let ask = window.take_ask().expect("which program");
   assert_eq!(ask.kind, AskKind::OpenFile);
   window.answer(&ask.id, &StudioWindow::path_answer(&place.file("bin/cmake")));
   window.command("build.emulator.gba");
   let ask = window.take_ask().expect("which emulator");
   assert!(ask.elements[0].label.ends_with("bin/cmake"));
   window.answer(&ask.id, &Answer::Other);
   window.command("build.emulator.gba");
   let ask = window.take_ask().expect("which emulator");
   assert!(ask.elements[0].label.ends_with("found on this computer"));

   // The page does the same.
   window.command("build.log");
   let page = window.page_mut().expect("the page");
   page.input("target_choice", Input::Value("gba".to_string()));
   page.input("type_choice", Input::Value("build".to_string()));
   page.input("copy", Input::Press);
   window.follow_wishes();
   assert_eq!(chosen(&window), ["Build", "Game Boy Advance"]);
   assert!(window.take_copied().is_some());
}
