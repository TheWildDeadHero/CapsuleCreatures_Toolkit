//! The build that runs: its choices, its programs one after another, its log, and what the window should tell.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::kind::{BUILD_AND_TEST, BUILD_TYPES, BuildType, build_type};
use super::log::BuildLog;
use crate::error::Outcome;
use crate::project::game_build::{
   self, BuildPlan, Ended, Job, Start, Step, Target, Wish, command_of, own_target, targets,
};
use crate::studio::GameRef;

/// The target choice that builds every target, for a build type that can.
pub const ALL_TARGETS: &str = "all";

/// What the menu, the page and the end of a build are called.
pub const BUILD: &str = "Build";

/// The settings of the game's choices: the build type and the target.
const TYPE_SETTING: &str = "build_type";
const TARGET_SETTING: &str = "build";

/// Before a target's id in the setting of its emulator.
const EMULATOR_SETTING: &str = "emulator:";

/// The time between two looks of the log while a program prints.
const SHOW_TIME: Duration = Duration::from_millis(200);

/// What the window should tell the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
   /// A line for the status bar.
   Status(String),
   /// Something that failed: a title and why.
   Problem(String, String),
   /// The page with the log should come to the front.
   ShowLog,
   /// A command of the Build menu.
   Command(String),
   /// A text for the clipboard.
   Copy(String),
}

/// The build as the window and its page share it.
pub type BuildRef = Rc<RefCell<BuildDesk>>;

/// A program that runs now.
struct Running {
   job: Job,
   title: String,
   /// Whether it is the game.
   is_game: bool,
}

/// The build's state.
pub struct BuildDesk {
   game: Option<GameRef>,
   build_type: &'static BuildType,
   /// The target chosen last: its id, or [`ALL_TARGETS`]; see [`BuildDesk::target_choice`].
   picked_target: String,
   plans: VecDeque<BuildPlan>,
   plan: Option<BuildPlan>,
   steps: VecDeque<Step>,
   running: Option<Running>,
   /// The targets that failed.
   failed: Vec<&'static str>,
   state: String,
   log: BuildLog,
   news: Vec<News>,
   changes: u64,
   /// When the page was last told of new lines, and whether there are others since.
   shown: Option<Instant>,
   has_more: bool,
}

impl Default for BuildDesk {
   fn default() -> Self {
      Self {
         game: None,
         build_type: &BUILD_TYPES[0],
         picked_target: own_target().id.to_string(),
         plans: VecDeque::new(),
         plan: None,
         steps: VecDeque::new(),
         running: None,
         failed: Vec::new(),
         state: "Nothing has been built yet".to_string(),
         log: BuildLog::default(),
         news: Vec::new(),
         changes: 0,
         shown: None,
         has_more: false,
      }
   }
}

fn is_target(id: &str) -> bool {
   targets().iter().any(|target| target.id == id)
}

impl BuildDesk {
   /// Takes up the choices remembered for a game.
   pub fn set_game(&mut self, game: &GameRef) {
      let recall = |name: &str| game.settings().text(&game.own_setting(name));
      self.build_type = recall(TYPE_SETTING)
         .and_then(|id| build_type(&id))
         .unwrap_or(&BUILD_TYPES[0]);
      self.picked_target = recall(TARGET_SETTING).unwrap_or_else(|| own_target().id.to_string());
      self.game = Some(game.clone());
      self.changes += 1;
   }

   fn remember(&mut self, name: &str, value: &str) {
      if let Some(game) = &self.game {
         game.settings().set_text(&game.own_setting(name), value);
      }

      self.changes += 1;
   }

   /// The build type chosen.
   pub fn build_type(&self) -> &'static BuildType {
      self.build_type
   }

   /// Chooses the build type; an unknown one changes nothing.
   pub fn choose_type(&mut self, id: &str) {
      if let Some(known) = build_type(id) {
         self.build_type = known;
         self.remember(TYPE_SETTING, id);
      }
   }

   /// Whether the chosen build type can be made for a target, or for [`ALL_TARGETS`].
   fn can_make(&self, choice: &str) -> bool {
      is_target(choice) || (choice == ALL_TARGETS && self.build_type.takes_all_targets)
   }

   /// What is built: the target chosen last, or this computer when the build type can't be made for that.
   pub fn target_choice(&self) -> &str {
      if self.can_make(&self.picked_target) {
         &self.picked_target
      } else {
         own_target().id
      }
   }

   /// Chooses the target: its id, or [`ALL_TARGETS`] where the build type takes them.
   pub fn choose_target(&mut self, choice: &str) {
      if self.can_make(choice) {
         self.picked_target = choice.to_string();
         self.remember(TARGET_SETTING, choice);
      }
   }

   fn emulator_setting(target: &str) -> String {
      format!("{EMULATOR_SETTING}{target}")
   }

   /// The emulator the user chose for a target.
   pub fn emulator(&self, target: &str) -> Option<String> {
      self
         .game
         .as_ref()?
         .settings()
         .text(&Self::emulator_setting(target))
   }

   /// Uses a program for a target; an empty one is looked for.
   pub fn set_emulator(&mut self, target: &str, program: &str) {
      if let Some(game) = &self.game {
         game.settings().set_text(&Self::emulator_setting(target), program);
      }

      self.changes += 1;
   }

   /// Whether there is a game to build.
   pub fn has_game(&self) -> bool {
      self.game.as_ref().is_some_and(|game| game.project().is_some())
   }

   /// Whether a build or the game it started runs.
   pub fn is_running(&self) -> bool {
      self.running.is_some()
   }

   /// Whether a build runs, and not the game.
   pub fn is_building(&self) -> bool {
      self.running.as_ref().is_some_and(|running| !running.is_game)
   }

   /// What goes on.
   pub fn state(&self) -> &str {
      &self.state
   }

   /// What was printed.
   pub fn log(&self) -> &BuildLog {
      &self.log
   }

   /// Forgets what was printed.
   pub fn clear_log(&mut self) {
      self.log.clear();
      self.changes += 1;
   }

   /// Grows with every change of what the page shows.
   pub fn revision(&self) -> u64 {
      self.changes
   }

   /// Gives the window something to tell or do.
   pub fn tell(&mut self, news: News) {
      self.news.push(news);
   }

   /// What the window should tell or do since the last call.
   pub fn take_news(&mut self) -> Vec<News> {
      std::mem::take(&mut self.news)
   }

   fn warn(&mut self, title: &str, problem: impl Into<String>) {
      let problem = problem.into();
      self.tell(News::Status(format!("{title}: {problem}")));
      self.tell(News::Problem(title.to_string(), problem));
   }

   fn set_state(&mut self, state: impl Into<String>) {
      self.state = state.into();
      self.changes += 1;
   }

   // -- building -----------------------------------------------------------------------------------------------------

   fn plans_for(&self, game: &GameRef) -> Outcome<Vec<BuildPlan>> {
      let kind = self.build_type;
      let choice = self.target_choice();
      let named = (choice != ALL_TARGETS).then(|| vec![choice.to_string()]);
      let target = targets().iter().find(|target| target.id == choice);
      let emulator = target
         .filter(|target| kind.starts && !target.is_native)
         .and_then(|target| self.emulator(target.id))
         .map(|program| command_of(&program));
      let wish = Wish {
         is_debug: kind.is_debug,
         starts: kind.starts,
         emulator: emulator.as_deref(),
      };
      game_build::plans(&game.file().to_string_lossy(), named.as_deref(), wish)
   }

   /// Starts the chosen build type for the chosen target. Everything must be saved.
   pub fn start(&mut self) {
      let title = self.build_type.title;
      let Some(game) = self.game.clone().filter(|game| game.project().is_some()) else {
         self.warn(title, "Open a game first.");
         return;
      };

      if self.is_building() {
         return;
      }

      // The game it started: the new build replaces its files.
      self.stop();
      let plans = match self.plans_for(&game) {
         Ok(plans) => plans,
         Err(problem) => {
            self.warn(title, problem.message());
            return;
         }
      };
      let titles: Vec<&str> = plans.iter().map(|plan| plan.target.title.as_str()).collect();
      let name = plans.first().map(|plan| plan.name.as_str()).unwrap_or_default();
      self
         .log
         .add(format!("==== {title}: {name} for {}", titles.join(", ")));

      if plans.iter().all(|plan| !plan.missing.is_empty()) {
         let missing: Vec<String> = plans
            .iter()
            .flat_map(|plan| {
               plan
                  .missing
                  .iter()
                  .map(|what| format!("{}: {what}", plan.target.title))
            })
            .collect();
         plans.iter().for_each(|plan| self.log_missing(plan));
         self.warn(
            title,
            format!(
               "This computer is missing what the build needs:\n\n{}",
               missing.join("\n")
            ),
         );
         self.set_state("Not built: something is missing");
         self.tell(News::ShowLog);
         return;
      }

      self.plans = plans.into();
      self.failed.clear();
      self.next_plan();
   }

   fn log_missing(&mut self, plan: &BuildPlan) {
      for what in &plan.missing {
         self
            .log
            .add(format!("error: {}: missing {what}", plan.target.title));
      }
   }

   /// Starts the next target's build, or ends.
   fn next_plan(&mut self) {
      self.plan = None;

      while let Some(plan) = self.plans.pop_front() {
         if plan.missing.is_empty() {
            self.steps = plan.steps.clone().into();
            self.plan = Some(plan);
            self.next_step();
            return;
         }

         self.log_missing(&plan);
         self.failed.push(&plan.target.title);
      }

      self.finish();
   }

   /// Starts the next program; after the last one the game, or the next target.
   fn next_step(&mut self) {
      if let Some(step) = self.steps.pop_front() {
         self.launch(&step, false);
         return;
      }

      let Some(plan) = self.plan.clone() else {
         self.finish();
         return;
      };
      let result = plan.result();
      self.log.add(format!(
         "built {} for {}: {}",
         plan.name,
         plan.target.title,
         result.as_ref().unwrap_or(&plan.folder).display()
      ));
      let problem = match &plan.start {
         Start::No => {
            self.next_plan();
            return;
         }
         Start::With(starter) if result.is_some() => {
            self.launch(&plan.start_step(starter), true);
            return;
         }
         Start::With(_) => format!("the build made no {} to start", plan.result_name()),
         Start::Impossible(problem) => problem.clone(),
      };
      self.log.add(format!("error: {problem}"));
      self.failed.push(&plan.target.title);
      self.warn(
         BUILD_AND_TEST.title,
         format!(
            "Built, but not started: {problem}.{}",
            Self::emulator_hint(plan.target)
         ),
      );
      self.next_plan();
   }

   fn emulator_hint(target: &Target) -> String {
      if target.is_native {
         return String::new();
      }

      format!(
         "\n\nThe Build menu has Choose {} emulator... under Emulators.",
         target.title
      )
   }

   fn launch(&mut self, step: &Step, is_game: bool) {
      self.log.add(format!("== {}", step.title));
      self.log.add(format!("$ {}", step.shown()));
      self.set_state(format!("{}...", step.title));
      self.tell(News::Status(self.state.clone()));

      match Job::start(step) {
         Ok(job) => {
            self.running = Some(Running {
               job,
               title: step.title.clone(),
               is_game,
            });
         }
         Err(_) => {
            let program = step.command.first().map(String::as_str).unwrap_or_default();
            self.fail(&step.title, &format!("cannot start {program}"));
         }
      }
   }

   /// A program failed: its target ends here, the others go on.
   fn fail(&mut self, title: &str, why: &str) {
      self
         .log
         .add(format!("error: {} failed ({why})", title.to_lowercase()));
      self
         .failed
         .extend(self.plan.as_ref().map(|plan| plan.target.title.as_str()));
      self.steps.clear();
      self.next_plan();
   }

   fn finish(&mut self) {
      let text = if self.failed.is_empty() {
         "Done".to_string()
      } else {
         format!("Failed: {}", self.failed.join(", "))
      };
      self.log.add(format!("==== {text}"));
      let told = if self.failed.is_empty() {
         text.to_lowercase()
      } else {
         text.clone()
      };
      self.set_state(text);
      self.tell(News::Status(format!("{BUILD}: {told}")));

      if !self.failed.is_empty() {
         self.tell(News::ShowLog);
      }
   }

   /// Takes what the running program printed, and goes on when it ended. Call it many times a second.
   pub fn look(&mut self) {
      let Some(running) = &mut self.running else {
         return;
      };
      let (lines, ended) = running.job.poll();
      self.has_more |= !lines.is_empty();
      lines.into_iter().for_each(|line| self.log.add(line));

      if self.has_more && self.shown.is_none_or(|shown| shown.elapsed() >= SHOW_TIME) {
         self.shown = Some(Instant::now());
         self.has_more = false;
         self.changes += 1;
      }

      if let Some(ended) = ended {
         self.ended(ended);
      }
   }

   fn ended(&mut self, ended: Ended) {
      let Some(running) = self.running.take() else {
         return;
      };
      self.has_more = false;
      self.changes += 1;

      match ended {
         Ended::With(code) if running.is_game => {
            self.log.add(format!("the game ended (exit status {code})"));
            self.next_plan();
         }
         Ended::Crashed(_) if running.is_game => {
            self.log.add("the game crashed");
            self.next_plan();
         }
         Ended::With(0) => self.next_step(),
         Ended::With(code) => self.fail(&running.title, &format!("exit status {code}")),
         Ended::Crashed(_) => self.fail(&running.title, "crashed"),
      }
   }

   /// Stops the build with everything after it, or the game.
   pub fn stop(&mut self) {
      let Some(running) = self.running.take() else {
         return;
      };
      let is_game = running.is_game;
      self.plans.clear();
      self.steps.clear();
      running.job.stop().into_iter().for_each(|line| self.log.add(line));

      if is_game {
         self.log.add("stopped the game");
      } else {
         self.log.add("stopped the build");
         let target = self
            .plan
            .as_ref()
            .map_or(BUILD, |plan| plan.target.title.as_str());
         self.failed.push(target);
      }

      self.plan = None;
      self.finish();
   }
}
