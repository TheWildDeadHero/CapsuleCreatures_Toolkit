//! Builds a bench and runs scenarios on it, in child processes that can be stopped from another thread.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::DEFAULT_GENERATOR;
use super::form_text::check_traces;
use super::generators::{Generator, generator};
use super::results::BenchRun;
use super::scenario_checks::{check_shape, is_generator_name, shape_problems};
use super::toolchain::{CMAKE, missing_tools, missing_tools_text};
use crate::battle::game_files::game_folder;
use crate::battle::project::BattleProject;
use crate::compilers::manifest_paths::resolved;
use crate::engine;
use crate::error::{Outcome, StudioError, system_message, system_reason};
use crate::json::{self, Json, python_line};
use crate::python_text::plain_line_ends;
use crate::refuse;

/// The folder of a game's benches, one for each generator.
const CACHE_FOLDER: [&str; 2] = ["build", "bench"];

/// What CMake remembers of a configured folder.
const CMAKE_CACHE: &str = "CMakeCache.txt";

/// The program of a bench, and what CMake calls it.
const PROGRAM: &str = "capsule_bench_game";

/// The names CMake remembers a bench's battle, generator and generator's source under.
const MANIFEST_SETTING: &str = "CAPSULE_BENCH_MANIFEST";
const GENERATOR_SETTING: &str = "CAPSULE_BENCH_RNG";
const SOURCE_SETTING: &str = "CAPSULE_BENCH_RNG_SOURCE";

/// Most characters of a failed build's output in its message: the last ones.
const LOG_LENGTH: usize = 4000;

/// How long a scenario may run.
const RUN_TIMEOUT: Duration = Duration::from_secs(120);

/// Time between two looks at whether the work was cancelled.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// What a runner is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
   /// Setting up a build folder for the first time.
   Configure,
   /// Building what changed.
   Build,
   /// A line the build wrote.
   Log,
   /// The bench runs.
   Run,
   /// Finished.
   Done,
}

/// Takes the progress of a build or a run.
pub type Progress<'a> = &'a mut dyn FnMut(Phase, &str);

/// Stops the work of a runner; copies stop the same work.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
   /// Stops the work soon.
   pub fn cancel(&self) {
      self.0.store(true, Ordering::Relaxed);
   }

   /// Whether the work was stopped.
   pub fn is_cancelled(&self) -> bool {
      self.0.load(Ordering::Relaxed)
   }
}

/// How a build is made; everything else follows from the battle and the scenario.
#[derive(Clone, Debug, Default)]
pub struct BuildOptions {
   /// The generator; without one, the scenario's.
   pub generator: Option<String>,
   /// The build folder; without one, the game's.
   pub folder: Option<PathBuf>,
   /// Files compiled at once; without a number, one for each processor.
   pub jobs: Option<i64>,
}

/// Everything a build needs, apart from the documents.
#[derive(Clone, Debug)]
pub struct BenchPlan {
   generator: Generator,
   manifest: PathBuf,
   folder: PathBuf,
   /// The build folder as messages show it.
   shown_folder: String,
   engine: PathBuf,
   jobs: Option<i64>,
}

/// The generator a scenario names, or the engine's own.
pub fn scenario_generator(scenario: &Json) -> &str {
   let named = scenario.text("rng").filter(|name| is_generator_name(name));
   named.unwrap_or(DEFAULT_GENERATOR)
}

/// Reads a scenario's file.
fn read_scenario(path: &Path) -> Outcome<Json> {
   let shown = path.display();
   let text = fs::read_to_string(path)
      .map_err(|e| StudioError::new(format!("{shown}: cannot read ({})", system_reason(&e))))?;
   json::parse(&text).map_err(|e| StudioError::new(format!("{shown}: {}", e.message())))
}

/// Reads a scenario's file and checks its shape.
pub fn load_scenario(path: &Path) -> Outcome<Json> {
   let data = read_scenario(path)?;
   let problems = shape_problems(&data);

   if !problems.is_empty() {
      refuse!("{}: {}", path.display(), problems.join("; "));
   }

   Ok(data)
}

impl BattleProject {
   /// Prepares a bench for a scenario from the battle as it is saved.
   pub fn bench_plan(&self, scenario: Option<&Json>, options: &BuildOptions) -> Outcome<BenchPlan> {
      let named = options.generator.as_deref().filter(|name| !name.is_empty());
      let named = named.or(scenario.map(scenario_generator));
      let generator = generator(named.unwrap_or(DEFAULT_GENERATOR))?;
      let folder = options.folder.clone().unwrap_or_else(|| {
         let game = game_folder(self.battle().path());
         let benches = CACHE_FOLDER.iter().fold(game, |folder, name| folder.join(name));
         benches.join(&generator.name)
      });
      Ok(BenchPlan {
         generator,
         manifest: resolved(self.battle().path()),
         shown_folder: self.relative_name(&folder),
         folder: resolved(&folder),
         engine: engine::root()?,
         jobs: options.jobs,
      })
   }
}

/// Puts a child process in a group of its own, so the ones it starts can be stopped with it.
fn with_own_group(command: &mut Command) -> &mut Command {
   #[cfg(unix)]
   std::os::unix::process::CommandExt::process_group(command, 0);
   command
}

/// Stops a child process and the ones it started.
fn stop_group(child: u32) {
   let mut command = if cfg!(windows) {
      let mut command = Command::new("taskkill");
      command.args(["/T", "/F", "/PID"]).arg(child.to_string());
      command
   } else {
      let mut command = Command::new("kill");
      command.args(["-TERM", "--"]).arg(format!("-{child}"));
      command
   };
   // A process that ended by itself meanwhile is as good as one that was stopped.
   let _ = command
      .stdin(Stdio::null())
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .status();
}

/// The exit status as a number; a process ended by a signal has the signal's number below zero.
fn status_number(status: ExitStatus) -> i32 {
   #[cfg(unix)]
   if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
      return -signal;
   }

   status.code().unwrap_or(-1)
}

/// What CMake remembers of a build folder under a name.
fn remembered(folder: &Path, setting: &str) -> Option<String> {
   let text = fs::read_to_string(folder.join(CMAKE_CACHE)).ok()?;
   text.lines().find_map(|line| {
      let (name, value) = line.split_once('=')?;
      (name.split(':').next() == Some(setting)).then(|| value.to_string())
   })
}

/// The last characters of a log.
fn log_end(log: &str) -> &str {
   let start = log.char_indices().rev().nth(LOG_LENGTH - 1);
   start.map_or(log, |(at, _)| &log[at..])
}

/// Starts a command whose output and errors come out of one pipe.
fn start_with_log(command: &mut Command) -> std::io::Result<(Child, std::io::PipeReader)> {
   let (reader, writer) = std::io::pipe()?;
   let child = with_own_group(command)
      .stdin(Stdio::null())
      .stdout(writer.try_clone()?)
      .stderr(writer)
      .spawn()?;
   // The pipe ends when the child's copies of its writing end are the only ones left and close.
   command.stdout(Stdio::null()).stderr(Stdio::null());
   Ok((child, reader))
}

/// Runs a step of a build; its lines are the progress.
fn build_step(command: &mut Command, what: &str, cancel: &Cancel, progress: Progress<'_>) -> Outcome<()> {
   let program = command.get_program().to_os_string();
   let (mut child, reader) = start_with_log(command).map_err(|e| {
      StudioError::new(format!(
         "{what} failed: {}",
         system_message(&e, Path::new(&program))
      ))
   })?;
   let (sender, lines) = mpsc::channel();
   thread::spawn(move || {
      let mut reader = BufReader::new(reader);
      let mut line = Vec::new();

      while reader.read_until(b'\n', &mut line).is_ok_and(|length| length > 0) {
         let text = plain_line_ends(&String::from_utf8_lossy(&line));

         if sender.send(text).is_err() {
            return;
         }

         line.clear();
      }
   });
   let mut log = String::new();

   loop {
      if cancel.is_cancelled() {
         stop_group(child.id());
         let _ = child.wait();
         refuse!("{what}: cancelled");
      }

      match lines.recv_timeout(LOOK_AGAIN) {
         Ok(line) => {
            log.push_str(&line);
            progress(Phase::Log, line.trim_end_matches('\n'));
         }
         Err(RecvTimeoutError::Timeout) => {}
         Err(RecvTimeoutError::Disconnected) => break,
      }
   }

   if !child.wait().is_ok_and(|status| status.success()) {
      refuse!("{what} failed:\n{}", log_end(&log));
   }

   Ok(())
}

impl BenchPlan {
   /// Whether the build folder was configured for something else, or not at all.
   fn is_unprepared(&self) -> bool {
      let manifest = self.manifest.to_string_lossy();
      let is_same = |setting: &str, value: &str| remembered(&self.folder, setting).as_deref() == Some(value);
      let source = remembered(&self.folder, SOURCE_SETTING).unwrap_or_default();
      !is_same(MANIFEST_SETTING, &manifest)
         || !is_same(GENERATOR_SETTING, &self.generator.name)
         || source != self.source_text()
   }

   fn source_text(&self) -> String {
      let source = self.generator.source.as_deref();
      source
         .map(|source| source.to_string_lossy().into_owned())
         .unwrap_or_default()
   }

   /// Builds the bench, or only what changed since the last time. Gives the program.
   pub fn build(&self, cancel: &Cancel, progress: Progress<'_>) -> Outcome<PathBuf> {
      let missing = missing_tools();

      if !missing.is_empty() {
         refuse!("{}", missing_tools_text(&missing));
      }

      if self.folder.join(CMAKE_CACHE).is_file() {
         progress(
            Phase::Build,
            "rebuilding the bench (only what changed since the last build)",
         );
      } else {
         let text = format!(
            "configuring the bench in {} (the first build of this folder compiles the engine's battle modules: a \
             minute or two)",
            self.shown_folder
         );
         progress(Phase::Configure, &text);
      }

      let processors = || thread::available_parallelism().map_or(1, |count| count.get() as i64);
      let jobs = self.jobs.unwrap_or_else(processors);

      if jobs < 1 {
         refuse!("jobs: a positive number, got {jobs}");
      }

      if !self.manifest.is_file() {
         refuse!("{}: no such manifest", self.manifest.display());
      }

      if self.is_unprepared() {
         let mut configure = Command::new(CMAKE);
         configure
            .arg("-S")
            .arg(&self.engine)
            .arg("-B")
            .arg(&self.folder)
            .args(["-DCAPSULE_PLATFORM=headless", "-DCMAKE_BUILD_TYPE=Release"])
            .arg(format!("-D{MANIFEST_SETTING}={}", self.manifest.display()))
            .arg(format!("-D{GENERATOR_SETTING}={}", self.generator.name))
            .arg(format!("-D{SOURCE_SETTING}={}", self.source_text()));
         build_step(&mut configure, "configuring the bench", cancel, progress)?;
      }

      let mut build = Command::new(CMAKE);
      build.arg("--build").arg(&self.folder);
      build.args(["--target", PROGRAM, "-j", &jobs.to_string()]);
      build_step(&mut build, "building the bench", cancel, progress)?;
      let program = self
         .folder
         .join(format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX));

      if !program.is_file() {
         refuse!("{}: the build made no bench", program.display());
      }

      Ok(program)
   }

   /// Runs a scenario on the bench that was built.
   pub fn run(
      &self,
      program: &Path,
      scenario: &Json,
      traces: &[String],
      cancel: &Cancel,
      progress: Progress<'_>,
   ) -> Outcome<BenchRun> {
      check_traces(traces)?;
      check_shape(scenario)?;

      progress(Phase::Run, "running the scenario");
      let mut command = Command::new(program);
      command.arg("-");

      if !traces.is_empty() {
         command.args(["--trace", &traces.join(",")]);
      }

      let run = run_with_input(&mut command, python_line(scenario), cancel)?;
      let output = String::from_utf8_lossy(&run.stdout);
      let errors = plain_line_ends(&String::from_utf8_lossy(&run.stderr));
      let run = BenchRun::from_output(
         &plain_line_ends(&output),
         status_number(run.status),
         errors,
         &self.generator.name,
      )?;
      progress(
         Phase::Done,
         if run.is_fine() {
            "done"
         } else {
            "the bench reported errors"
         },
      );
      Ok(run)
   }

   /// Builds the bench and runs a scenario on it.
   pub fn build_and_run(
      &self,
      scenario: &Json,
      traces: &[String],
      cancel: &Cancel,
      progress: Progress<'_>,
   ) -> Outcome<BenchRun> {
      check_shape(scenario)?;

      let program = self.build(cancel, progress)?;
      self.run(&program, scenario, traces, cancel, progress)
   }

   /// Runs a saved scenario and compares its transcript with the one it expects. Gives what differs.
   pub fn check(&self, path: &Path, cancel: &Cancel, progress: Progress<'_>) -> Outcome<Vec<String>> {
      let program = self.build(cancel, progress)?;
      progress(Phase::Run, "checking the transcript");
      let scenario = read_scenario(path)?;
      let run = self.run(&program, &scenario, &[], cancel, &mut |_, _| {})?;
      run.expectation_problems(path)
   }
}

/// Runs a program to its end with a text as its input.
fn run_with_input(command: &mut Command, input: String, cancel: &Cancel) -> Outcome<std::process::Output> {
   if cancel.is_cancelled() {
      refuse!("cancelled");
   }

   let path = PathBuf::from(command.get_program());
   let name = path
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned();
   let mut child = with_own_group(command)
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .stderr(Stdio::piped())
      .spawn()
      .map_err(|e| StudioError::new(format!("cannot start {name}: {}", system_message(&e, &path))))?;
   let id = child.id();
   let pipe = child.stdin.take();
   thread::spawn(move || {
      // A program that ends before it read everything says why by itself.
      let _ = pipe.map(|mut pipe| pipe.write_all(input.as_bytes()));
   });
   let (sender, receiver) = mpsc::channel();
   thread::spawn(move || sender.send(child.wait_with_output()));
   let start = Instant::now();

   loop {
      match receiver.recv_timeout(LOOK_AGAIN) {
         Ok(output) => {
            return output.map_err(|e| StudioError::new(format!("cannot run the bench: {e}")));
         }
         Err(RecvTimeoutError::Disconnected) => refuse!("cannot run the bench"),
         Err(RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
            stop_group(id);
            refuse!("cancelled");
         }
         Err(RecvTimeoutError::Timeout) if start.elapsed() > RUN_TIMEOUT => {
            stop_group(id);
            refuse!("{name} took longer than {} s", RUN_TIMEOUT.as_secs());
         }
         Err(RecvTimeoutError::Timeout) => {}
      }
   }
}

#[cfg(all(test, unix))]
mod tests {
   use super::*;

   #[test]
   fn stops_what_runs_with_everything_it_started() {
      let start = Instant::now();
      let cancel = Cancel::default();
      let other = cancel.clone();
      thread::spawn(move || {
         thread::sleep(LOOK_AGAIN);
         other.cancel();
      });
      let mut command = Command::new("sh");
      command.args(["-c", "echo begun; sleep 60 & sleep 60"]);
      let mut lines = Vec::new();
      let stopped = build_step(&mut command, "waiting", &cancel, &mut |_, line| {
         lines.push(line.to_string());
      });
      assert_eq!(stopped.unwrap_err().message(), "waiting: cancelled");
      assert_eq!(lines, ["begun"]);

      let stopped = run_with_input(&mut Command::new("cat"), String::new(), &cancel);
      assert_eq!(stopped.unwrap_err().message(), "cancelled");
      assert!(start.elapsed() < Duration::from_secs(20));
   }

   #[test]
   fn tells_the_end_of_a_failed_log() {
      let mut command = Command::new("sh");
      command.args(["-c", "echo first; echo wrong >&2; exit 3"]);
      let failed = build_step(&mut command, "building", &Cancel::default(), &mut |_, _| {});
      assert_eq!(failed.unwrap_err().message(), "building failed:\nfirst\nwrong\n");
      assert_eq!(log_end(&"é".repeat(LOG_LENGTH + 1)).chars().count(), LOG_LENGTH);
   }

   #[test]
   fn gives_a_program_its_input() {
      let output = run_with_input(&mut Command::new("cat"), "words".to_string(), &Cancel::default());
      assert_eq!(output.unwrap().stdout, b"words");
   }
}
