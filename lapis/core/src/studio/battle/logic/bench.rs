//! The panel of the battle test bench: the game's scenarios, a form for one, its runs on the engine with everything
//! that happened, and the transcript it is expected to give.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use super::bench_form::{FormDeed, ScenarioForm};
use super::bench_job::{BenchJob, News};
use super::effects::source_place;
use crate::battle::bench::generators::usable_generators;
use crate::battle::bench::results::{BenchRun, LINE, trace_position, transcript_problem};
use crate::battle::bench::runner::{BuildOptions, scenario_generator};
use crate::battle::bench::scenario_edits::{expected_path, expected_text, save_expected, set_scenario};
use crate::battle::bench::scenarios::NewScenario;
use crate::battle::bench::toolchain::{missing_tools, missing_tools_text};
use crate::battle::bench::{DEFAULT_GENERATOR, runner::BenchPlan};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::battle::{BattleSession, Desk, EFFECTS_PANEL, Manifest, Panel, choice_of, column, row};
use crate::studio::canvas::Paint;
use crate::studio::form::{CellForm, Element, Input, Kind, Row, Tone};
use crate::studio::page::Answer;

const SCENARIOS: &str = "scenarios";
const NEW: &str = "scenario.new";
const RELOAD: &str = "scenario.reload";
const SAVE: &str = "scenario.save";
const MIGRATE: &str = "scenario.migrate";
const GENERATOR: &str = "generator";
const RUN: &str = "run";
const CANCEL: &str = "cancel";
const RUN_ON_SAVE: &str = "run_on_save";
const RECHECK: &str = "recheck";
const WORDS: &str = "words";
const EVENTS: &str = "events";
const EXPECT: &str = "expect";
const CHECK: &str = "check";

/// Starts the name of a filter's check box.
const FILTER: &str = "filter.";

const GENERATOR_TIP: &str = "default: the engine's generator; others: the ones the reference repo declares \
                             (compat/generators.json)";

/// A filter of the events: its label, and the kinds of records it shows.
type Filter = (&'static str, &'static [&'static str]);

/// The filters of the events.
const FILTERS: [Filter; 5] = [
   ("Transcript", &[LINE]),
   ("RNG", &["rng"]),
   ("VM", &["vm"]),
   (EVENTS_FILTER, &["event"]),
   ("Other", &["request", "trapped", "note", "stop", "error"]),
];

/// The filter of the battle's events, which the bench only tells when it is asked to.
const EVENTS_FILTER: &str = "Events";

/// The traces every run asks for, and the one of the battle's events.
const TRACES: [&str; 2] = ["rng", "vm"];
const EVENTS_TRACE: &str = "events";

const DRAWS_COLUMN: usize = 2;
const TEXT_COLUMN: usize = 4;

/// Behind the count of random draws before a line.
const DRAWS_COLOR: Paint = Paint::of(0xF6, 0xE3, 0x9A, 0xFF);

/// Milliseconds after a save until the bench runs; files saved together make one run.
const SAVE_QUIET: u64 = 250;

/// Widths the scenarios and the form start with, in pixels.
const SCENARIOS_WIDTH: i32 = 190;
const FORM_WIDTH: i32 = 520;

/// How the last run compares with the expected transcript.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict {
   Said(String),
   Pass(String),
   Fail(String),
}

/// The panel.
pub struct BenchPanel {
   desk: Desk,
   paths: Vec<PathBuf>,
   selected: Option<PathBuf>,
   form: ScenarioForm,
   has_former_keys: bool,
   /// The state of the scenarios that was looked at for retired keys.
   keys_seen: Option<u64>,
   generators: Vec<String>,
   generator: String,
   generators_problem: Option<String>,
   /// What building lacks here; nothing before the first look.
   missing: Option<Vec<String>>,
   job: Option<BenchJob>,
   run: Option<BenchRun>,
   /// The scenario that is running, or ran last.
   ran: Option<PathBuf>,
   progress: String,
   verdict: Option<Verdict>,
   filters: [bool; FILTERS.len()],
   words: String,
   rows: Vec<Row>,
   runs_on_save: bool,
   /// The files that were unsaved at the last look, and when to run because one of them no longer is.
   unsaved: BTreeSet<PathBuf>,
   run_at: Option<u64>,
   now: u64,
   /// The state of the battle's documents that is shown.
   seen: Option<Vec<u64>>,
}

impl BenchPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Ruleset),
         paths: Vec::new(),
         selected: None,
         form: ScenarioForm::default(),
         has_former_keys: false,
         keys_seen: None,
         generators: vec![DEFAULT_GENERATOR.to_string()],
         generator: DEFAULT_GENERATOR.to_string(),
         generators_problem: None,
         missing: None,
         job: None,
         run: None,
         ran: None,
         progress: "Not run yet.".to_string(),
         verdict: None,
         filters: FILTERS.map(|(label, _)| label != EVENTS_FILTER),
         words: String::new(),
         rows: Vec::new(),
         runs_on_save: false,
         unsaved: BTreeSet::new(),
         run_at: None,
         now: 0,
         seen: None,
      }
   }

   fn scenario(&self) -> Option<DocumentRef> {
      self.read_scenario()?.ok()
   }

   fn read_scenario(&self) -> Option<Outcome<DocumentRef>> {
      self
         .selected
         .as_ref()
         .map(|path| self.desk.project.scenario(path))
   }

   fn unsaved_files(&self) -> BTreeSet<PathBuf> {
      let project = &self.desk.project;
      let documents = project.documents().into_iter().chain(project.open_scenarios());
      let unsaved = documents.filter(|document| document.is_dirty());
      unsaved.map(|document| document.path().to_path_buf()).collect()
   }

   // -- following ----------------------------------------------------------------------------------------------------

   /// Reads the scenarios' folder and everything that follows from the battle data.
   fn reload(&mut self) {
      let project = Rc::clone(&self.desk.project);
      self.paths = project.scenario_paths();

      for open in project.open_scenarios() {
         let path = open.path().to_path_buf();

         // One with something wrong in it still belongs to the page that changes it.
         if !self.paths.contains(&path) && path.is_file() {
            self.paths.push(path);
         }
      }

      let is_there = |path: &PathBuf| self.paths.contains(path);

      if !self.selected.as_ref().is_some_and(is_there) {
         self.selected = self.paths.first().cloned();
         self.follow_generator();
      }

      self.keys_seen = None;
      self.form.set_names(&project);
      self.fill_generators();
   }

   fn look_for_former_keys(&mut self) {
      let open = self.desk.project.open_scenarios();
      let revision = open.iter().map(|own| own.revision()).sum();

      if self.keys_seen != Some(revision) {
         self.has_former_keys = !self.desk.project.scenarios_to_migrate().is_empty();
         self.keys_seen = Some(revision);
      }
   }

   fn fill_generators(&mut self) {
      let (found, problem) = usable_generators();
      self.generators = found.into_iter().map(|own| own.name).collect();

      if let Some(problem) = problem
         .as_ref()
         .filter(|own| Some(*own) != self.generators_problem.as_ref())
      {
         let text = format!("only the engine's generator: {problem}");
         self.desk.warn("Bench generators", &text);
      }

      self.generators_problem = problem;
   }

   /// Takes the generator the chosen scenario was made with.
   fn follow_generator(&mut self) {
      if let Some(scenario) = self.scenario() {
         self.generator = scenario_generator(&scenario.data()).to_string();
      }
   }

   fn pick(&mut self, path: PathBuf) {
      if self.selected.as_ref() != Some(&path) {
         self.selected = Some(path);
         self.follow_generator();
         self.compare(false);
         let data = self.scenario().map(|own| own.data().clone());
         self.form.show(&self.desk.project, data.as_ref());
      }
   }

   fn look_for_tools(&mut self) {
      self.missing = Some(missing_tools());
   }

   fn lacks_tools(&self) -> Option<String> {
      let missing = self.missing.as_ref().filter(|missing| !missing.is_empty())?;
      Some(missing_tools_text(missing))
   }

   /// Runs soon after something that was unsaved is saved.
   fn watch_saves(&mut self) {
      let unsaved = self.unsaved_files();
      let is_saved = self.unsaved.difference(&unsaved).next().is_some();
      self.unsaved = unsaved;

      if is_saved && self.runs_on_save {
         self.run_at = Some(self.now + SAVE_QUIET);
      }
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn write(&mut self, label: &str, data: Json) {
      if let Some(scenario) = self.scenario()
         && let Err(problem) = set_scenario(&scenario, label, data)
      {
         self.desk.warn(label, problem.message());
      }
   }

   fn save(&mut self) {
      let Some(scenario) = self.scenario() else {
         return;
      };

      match scenario.save() {
         Ok(()) => {
            let name = scenario.path().file_name().unwrap_or_default();
            self.desk.say(format!("Saved {}", name.to_string_lossy()));
            self.seen = None;
         }
         Err(problem) => self.desk.warn("Save scenario", problem.message()),
      }
   }

   fn migrate(&mut self) {
      match self.desk.project.migrate_scenarios() {
         Ok(done) if done.is_empty() => self.desk.say("No scenario to migrate"),
         Ok(done) => self.desk.say(format!(
            "Migrated {} poke key(s); Save all writes them",
            done.len()
         )),
         Err(problem) => self.desk.warn("Migrate scenarios", problem.message()),
      }

      self.seen = None;
   }

   /// The last run, when it is one of the chosen scenario.
   fn own_run(&self) -> Option<&BenchRun> {
      self.run.as_ref().filter(|_| self.ran == self.selected)
   }

   fn save_expected(&mut self) {
      let (Some(scenario), Some(run)) = (self.scenario(), self.own_run()) else {
         return;
      };

      match save_expected(&scenario, &run.transcript()) {
         Ok(path) => {
            let name = |path: &std::path::Path| {
               path
                  .file_name()
                  .unwrap_or_default()
                  .to_string_lossy()
                  .into_owned()
            };
            self
               .desk
               .say(format!("Saved {} and {}", name(scenario.path()), name(&path)));
            self.seen = None;
            self.compare(false);
         }
         Err(problem) => self.desk.warn("Save as expected", problem.message()),
      }
   }

   // -- running ------------------------------------------------------------------------------------------------------

   fn start(&mut self, is_check: bool) {
      let Some(scenario) = self.scenario().filter(|_| self.job.is_none()) else {
         return;
      };

      if let Some(text) = self.lacks_tools() {
         self.progress = text;
         return;
      }

      if self.desk.project.is_dirty() {
         self
            .desk
            .say("The bench runs the battle data as saved: save to include the unsaved edits.");
      }

      let data = scenario.data().clone();
      let options = BuildOptions {
         generator: Some(self.generator.clone()),
         ..BuildOptions::default()
      };
      let plan: BenchPlan = match self.desk.project.bench_plan(Some(&data), &options) {
         Ok(plan) => plan,
         Err(problem) => {
            self.progress = format!("Failed: {problem}");
            return;
         }
      };
      let mut traces: Vec<String> = TRACES.map(str::to_string).to_vec();
      let shows_events = FILTERS
         .iter()
         .zip(self.filters)
         .any(|((label, _), is_on)| *label == EVENTS_FILTER && is_on);

      if shows_events || self.form.asks_for(EVENTS_TRACE) {
         traces.push(EVENTS_TRACE.to_string());
      }

      self.ran = self.selected.clone();
      self.job = Some(BenchJob::start(plan, data, traces, is_check));
      self.progress = "starting...".to_string();
      self.verdict = None;
   }

   /// Takes what the job told.
   fn follow_job(&mut self) {
      let Some(job) = &self.job else {
         return;
      };
      let is_lost = job.is_lost();
      let (is_check, is_cancelled) = (job.is_check, job.is_cancelled());
      let mut result = None;

      for news in job.news() {
         self.desk.touch();

         match news {
            News::Progress(text) => self.progress = text,
            News::Ended(ended) => result = Some(ended),
         }
      }

      let Some(result) =
         result.or_else(|| is_lost.then(|| Err("the bench's thread ended unexpectedly".to_string())))
      else {
         return;
      };
      self.job = None;
      self.desk.touch();

      match result {
         Ok(run) => self.show_run(run, is_check),
         Err(_) if is_cancelled => self.progress = "Cancelled.".to_string(),
         Err(problem) => {
            self.look_for_tools();
            self.progress = self.lacks_tools().unwrap_or(format!("Failed: {problem}"));
         }
      }
   }

   fn show_run(&mut self, run: BenchRun, is_check: bool) {
      let errors = run.errors();
      self.progress = if errors.is_empty() {
         format!(
            "Ran with the {} generator: {} transcript lines, {} draws, {} VM steps.",
            run.generator,
            run.of(LINE).count(),
            run.of("rng").count(),
            run.of("vm").count()
         )
      } else {
         errors.join("; ")
      };
      self.run = Some(run);
      self.fill_events();
      self.compare(is_check);
   }

   /// Compares the last run with the transcript its scenario expects; `says_all` tells when there is none, too.
   fn compare(&mut self, says_all: bool) {
      let (Some(scenario), Some(run)) = (self.scenario(), self.own_run()) else {
         self.verdict = None;
         return;
      };
      let Some(path) = expected_path(&scenario) else {
         let text = "No expected transcript yet: Save as expected makes one.";
         self.verdict = says_all.then(|| Verdict::Said(text.to_string()));
         return;
      };
      let name = path
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned();
      self.verdict = Some(match expected_text(&scenario) {
         Err(problem) => Verdict::Fail(problem.to_string()),
         Ok(None) => Verdict::Fail(format!("The expected transcript {name} is missing.")),
         Ok(Some(wanted)) => match transcript_problem(&wanted, &run.transcript(), &name) {
            Some(problem) => Verdict::Fail(format!("FAIL: {problem}")),
            None => Verdict::Pass(format!("PASS: the transcript matches {name}")),
         },
      });
   }

   fn fill_events(&mut self) {
      let words = self.words.trim().to_lowercase();
      let filters = FILTERS.iter().zip(self.filters);
      let shown: Vec<&str> = filters
         .filter(|(_, is_on)| *is_on)
         .flat_map(|((_, kinds), _)| kinds.iter().copied())
         .collect();
      let Some(run) = &self.run else {
         self.rows.clear();
         return;
      };
      let events = run.events(|kind| shown.contains(&kind)).into_iter();
      let events = events.filter(|event| event.text.to_lowercase().contains(&words));
      let row = events.map(|event| {
         let draws = if event.draws == 0 {
            String::new()
         } else {
            event.draws.to_string()
         };
         let tone = match event.kind.as_str() {
            "error" => Tone::Problem,
            "note" => Tone::Warning,
            "stop" => Tone::Good,
            "event" => Tone::Faint,
            _ => Tone::Plain,
         };
         let place_tip = trace_position(&run.records[event.index]).and_then(|place| {
            if !place.file.is_empty() {
               return Some("Activate to open the source line in Logic > Effects".to_string());
            }

            (!place.template.is_empty()).then(|| {
               format!(
                  "Code of the {} template (no source line): activate to open the owner in Logic > Effects",
                  place.template
               )
            })
         });

         let cells = [
            event.index.to_string(),
            event.turn.to_string(),
            draws,
            event.kind,
            event.text,
         ];
         let mut row = Row::new(event.index.to_string(), cells).with_cell_tone(TEXT_COLUMN, tone);

         if let Some(tip) = place_tip {
            row = row.with_cell_tip(TEXT_COLUMN, tip);
         }

         if event.draws > 0 {
            let tip = format!("{} random draw(s) before this line", event.draws);
            row.shaded(DRAWS_COLUMN, DRAWS_COLOR)
               .with_cell_tip(DRAWS_COLUMN, tip)
         } else {
            row
         }
      });
      self.rows = row.collect();
   }

   /// Shows where a record comes from: its owner's logic, at its line.
   fn open_record(&mut self, index: usize) {
      let record = self.run.as_ref().and_then(|run| run.records.get(index));
      let Some(place) = record
         .and_then(trace_position)
         .filter(|place| !place.owner.is_empty())
      else {
         return;
      };

      if self.desk.project.effects().contains_key(&place.file) {
         let target = source_place(&place.owner, &place.file, place.line, place.column);
         self.desk.session.jump_to(EFFECTS_PANEL, &target);
         return;
      }

      // Logic the compiler made itself is in no source.
      let what = match (place.template.as_str(), place.file.as_str()) {
         ("", "") => "generated code".to_string(),
         ("", file) => file.to_string(),
         (template, _) => format!("the {template} template"),
      };
      self.desk.say(format!(
         "{} {} pc {}: {what} (no source line to show)",
         place.owner, place.hook, place.instruction
      ));
      self.desk.session.jump_to(EFFECTS_PANEL, &place.owner);
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   fn scenarios_side(&self) -> Element {
      let project = &self.desk.project;
      let open = project.open_scenarios();
      let rows = self.paths.iter().map(|path| {
         let is_dirty = open.iter().any(|own| own.path() == path && own.is_dirty());
         let mark = if is_dirty { " *" } else { "" };
         let key = path.to_string_lossy();
         Row::new(key, [format!("{}{mark}", project.relative_name(path))])
      });
      let chosen = self
         .selected
         .as_ref()
         .map(|path| path.to_string_lossy().into_owned());
      let is_dirty = self.scenario().is_some_and(|own| own.is_dirty());
      let mut elements = vec![
         Element::heading("scenarios_title", "Scenarios (bench/)"),
         Element::rows(SCENARIOS, chosen.unwrap_or_default(), rows.collect()).growing(),
         row(
            "scenario.buttons",
            vec![
               Element::button(NEW, "New...", "A scenario from the battle data's parties"),
               Element::button(RELOAD, "Reload", "Read the bench folder again"),
            ],
         ),
         Element::button(SAVE, "Save scenario", "Write the scenario's file").when(is_dirty),
      ];

      if self.has_former_keys {
         let tip = "Rename the retired poke keys (status_turns -> status_counter, escalation -> status_aux) in every \
                    scenario; Save all writes them";
         elements.push(Element::button(MIGRATE, "Migrate scenarios", tip));
      }

      column("scenarios_side", elements).wide(SCENARIOS_WIDTH)
   }

   fn controls(&self) -> Element {
      let scenario = self.scenario();
      let is_running = self.job.is_some();
      let can_run = scenario.is_some() && !is_running && self.lacks_tools().is_none();
      let tip = match &self.generators_problem {
         Some(problem) => format!("Only the engine's generator: {problem}"),
         None => GENERATOR_TIP.to_string(),
      };
      let mut controls = vec![
         choice_of(GENERATOR, "Generator", &self.generator, &self.generators).with_tip(tip),
         Element::button(RUN, "Run", "Build the bench from the saved battle data and run").when(can_run),
         Element::button(CANCEL, "Cancel", "Stop the build or the run").when(is_running),
         Element::check(RUN_ON_SAVE, "Run on save", self.runs_on_save),
      ];

      if self.lacks_tools().is_some() {
         controls.push(Element::button(
            RECHECK,
            "Check again",
            "Look for CMake and a compiler",
         ));
      }

      row("controls", controls)
   }

   fn run_side(&self) -> Element {
      let scenario = self.scenario();
      let is_running = self.job.is_some();
      let has_expected = scenario.as_ref().is_some_and(|own| expected_path(own).is_some());
      let can_run = scenario.is_some() && !is_running && self.lacks_tools().is_none();
      let is_fine = self.own_run().is_some_and(BenchRun::is_fine);
      let mut filters: Vec<Element> = FILTERS
         .iter()
         .zip(self.filters)
         .map(|((label, _), is_on)| Element::check(format!("{FILTER}{label}"), *label, is_on))
         .collect();
      filters.push(
         Element::new(Kind::Search, WORDS, "filter: owner, hook or text")
            .with_value(&self.words)
            .growing(),
      );
      let columns = ["#", "Turn", "Draws", "Kind", "What happened"].map(|title| (title, CellForm::Text));
      let mut elements = vec![self.controls(), Element::text("progress", &self.progress)];

      if is_running {
         elements.push(Element::new(Kind::Progress, "running", ""));
      }

      elements.extend([
         row("filters", filters),
         Element::table(EVENTS, "", columns, self.rows.clone()).growing(),
         row(
            "expected",
            vec![
               Element::button(
                  EXPECT,
                  "Save as expected",
                  "Save the scenario and its transcript as a regression test (NAME.expected.txt)",
               )
               .when(scenario.is_some() && is_fine && !is_running),
               Element::button(
                  CHECK,
                  "Check",
                  "Run and compare the transcript with the expected one",
               )
               .when(can_run && has_expected),
            ],
         ),
      ]);
      elements.extend(self.verdict.as_ref().map(|verdict| match verdict {
         Verdict::Said(text) => Element::text("verdict", text),
         Verdict::Pass(text) => Element::text("verdict", text).toned(Tone::Good).bold(),
         Verdict::Fail(text) => Element::problem("verdict", text),
      }));
      column("run_side", elements).growing()
   }
}

impl Panel for BenchPanel {
   fn id(&self) -> &'static str {
      "bench"
   }

   fn title(&self) -> String {
      "Bench".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      self.scenario()
   }

   fn refresh(&mut self) {
      if self.missing.is_none() {
         self.look_for_tools();
      }

      let now = self.desk.project.revisions();

      if self.seen.as_ref() != Some(&now) {
         self.seen = Some(now);
         self.reload();
         self.form.check(&self.desk.project);
      }

      self.look_for_former_keys();
      let data = self.scenario().map(|own| own.data().clone());
      self.form.follow(&self.desk.project, data.as_ref());
      self.watch_saves();
   }

   fn form(&self) -> Element {
      let mut elements = Vec::new();
      elements.extend(self.lacks_tools().map(|text| Element::problem("banner", text)));
      elements.push(
         Element::group(
            Kind::Split,
            "bench.split",
            vec![
               self.scenarios_side(),
               self.form.form().wide(FORM_WIDTH),
               self.run_side(),
            ],
         )
         .growing(),
      );
      elements.push(match self.read_scenario() {
         Some(Err(problem)) => Element::problem("errors", problem.to_string()),
         _ => self.desk.errors(),
      });
      column("bench", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if let Some(deed) = self.form.input(&self.desk.project, id, &input) {
         match deed {
            FormDeed::Done => {}
            FormDeed::Write(label, data) => self.write(label, data),
            FormDeed::Say(line) => self.desk.say(line),
         }

         return;
      }

      match (id, &input) {
         (SCENARIOS, Input::Value(path)) => self.pick(PathBuf::from(path)),
         (NEW, _) => self
            .desk
            .ask_name(NEW, "New scenario", "Name (bench/NAME.json):", ""),
         (RELOAD, _) => self.seen = None,
         (SAVE, _) => self.save(),
         (MIGRATE, _) => self.migrate(),
         (GENERATOR, Input::Value(name)) => self.generator = name.clone(),
         (RUN | CHECK, _) => self.start(id == CHECK),
         (CANCEL, _) => self.job.iter().for_each(BenchJob::cancel),
         (RUN_ON_SAVE, _) => self.runs_on_save = input.flag(),
         (RECHECK, _) => self.look_for_tools(),
         (WORDS, Input::Value(words)) => {
            self.words = words.clone();
            self.fill_events();
         }
         (EVENTS, Input::ActivateRow(index)) => {
            if let Ok(index) = index.parse() {
               self.open_record(index);
            }
         }
         (EXPECT, _) => self.save_expected(),
         _ => {
            let label = id.strip_prefix(FILTER);
            let at = FILTERS.iter().position(|(own, _)| Some(*own) == label);

            if let Some(at) = at {
               self.filters[at] = input.flag();
               self.fill_events();
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let Some(name) = answer.name("name").filter(|_| id == NEW) else {
         return;
      };

      match self.desk.project.create_scenario(name, &NewScenario::default()) {
         Ok(scenario) => {
            self.pick(scenario.path().to_path_buf());
            self.seen = None;
         }
         Err(problem) => self.desk.warn("New scenario", problem.message()),
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      match self.desk.project.find_scenario(what) {
         Ok(path) => {
            self.seen = None;
            self.pick(path);
            true
         }
         Err(_) => false,
      }
   }

   fn is_moving(&self) -> bool {
      let is_saved_now = self.runs_on_save && self.unsaved != self.unsaved_files();
      self.job.is_some() || self.run_at.is_some() || is_saved_now
   }

   fn tick(&mut self, now: u64) {
      self.now = now;
      self.watch_saves();
      self.follow_job();

      if self.run_at.is_some_and(|at| at <= now) {
         self.run_at = None;

         if self.job.is_none() && self.runs_on_save {
            self.start(false);
            self.desk.touch();
         }
      }
   }
}
