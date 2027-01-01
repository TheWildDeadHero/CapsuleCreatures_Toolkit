//! The Python editor (ProjectOnyx) as this one uses it: what plugins hold in Python runs in a program of its own that
//! answers one question a line.

use std::cell::{Cell, RefCell};
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;

use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json};
use crate::refuse;

/// Environment variable naming the Python program to use.
pub const PYTHON_VARIABLE: &str = "CAPSULE_PYTHON";

/// Environment variable naming the toolkit's Python environment, as its own starters read it.
const ENVIRONMENT_VARIABLE: &str = "CAPSULE_STUDIO_VENV";

/// The folder of the toolkit's Python environment.
const ENVIRONMENT_FOLDER: &str = ".venv";

/// The Python program inside an environment.
const ENVIRONMENT_PROGRAM: &str = "bin/python";

/// The names of Python in the program folders.
const SYSTEM_PROGRAMS: [&str; 2] = ["python3", "python"];

/// The folder of the toolkit that holds the Python editor.
const EDITOR_FOLDER: &str = "editor";

/// Python's module folders.
const MODULES_VARIABLE: &str = "PYTHONPATH";

/// Keeps Python from writing its own files into the game's plugins.
const NO_CACHE_VARIABLE: &str = "PYTHONDONTWRITEBYTECODE";

/// The Python editor's command line.
const COMMAND_LINE: &str = "capsule_studio.cli";

/// What answers the questions.
const ANSWERING: &str = include_str!("python_side.py");

/// The running program with its two ends.
struct Running {
   child: Child,
   questions: ChildStdin,
   answers: BufReader<ChildStdout>,
}

impl Drop for Running {
   fn drop(&mut self) {
      // It ends by itself when its questions end; one that hangs in a plugin does not.
      let _ = self.child.kill();
      let _ = self.child.wait();
   }
}

thread_local! {
   static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };

   /// How often it was started.
   static STARTS: Cell<u64> = const { Cell::new(0) };
}

/// The number of the running program; another one knows nothing of what was told before.
pub fn current() -> Option<u64> {
   RUNNING.with_borrow(Option::is_some).then(|| STARTS.get())
}

/// Why a question has no answer.
pub enum Failure {
   /// The Python editor cannot run here.
   Missing(StudioError),
   /// A message for the user.
   Refused(StudioError),
   /// A plugin's bug: the error's type and text.
   Bug(StudioError),
}

impl Failure {
   /// What to say.
   pub fn problem(self) -> StudioError {
      match self {
         Self::Missing(problem) | Self::Refused(problem) | Self::Bug(problem) => problem,
      }
   }
}

/// A program in the program folders.
fn in_program_folders(name: &str) -> Option<PathBuf> {
   let folders = env::var_os("PATH")?;
   env::split_paths(&folders)
      .map(|folder| folder.join(name))
      .find(|file| file.is_file())
}

/// A variable that is set to something.
fn variable(name: &str) -> Option<PathBuf> {
   env::var_os(name)
      .filter(|value| !value.is_empty())
      .map(PathBuf::from)
}

/// The Python program: the one a variable names, the toolkit's own, or the system's.
fn program(toolkit: &Path) -> Outcome<PathBuf> {
   let environment = variable(ENVIRONMENT_VARIABLE).unwrap_or_else(|| toolkit.join(ENVIRONMENT_FOLDER));
   let own = environment.join(ENVIRONMENT_PROGRAM);

   if let Some(given) = variable(PYTHON_VARIABLE) {
      let found = Some(&given).filter(|given| given.is_file()).cloned();
      let found = found.or_else(|| in_program_folders(given.to_str()?));
      return found.ok_or_else(|| {
         StudioError::new(format!("{PYTHON_VARIABLE} names no program: {}", given.display()))
      });
   }

   let found = own
      .is_file()
      .then_some(own)
      .or_else(|| SYSTEM_PROGRAMS.iter().find_map(|name| in_program_folders(name)));
   found.ok_or_else(|| StudioError::new("Python was not found"))
}

/// Python with the Python editor's modules and this editor's engine.
fn python() -> Outcome<Command> {
   let explained = |problem: StudioError| {
      StudioError::new(format!(
         "this needs the Python editor (ProjectOnyx), which cannot run here: {problem}"
      ))
   };
   let toolkit = engine::toolkit().map_err(explained)?;
   let mut command = Command::new(program(&toolkit).map_err(explained)?);
   let mut modules = vec![toolkit.join(EDITOR_FOLDER)];
   modules.extend(
      env::var_os(MODULES_VARIABLE)
         .iter()
         .flat_map(|given| env::split_paths(given).collect::<Vec<_>>()),
   );

   if let Ok(joined) = env::join_paths(modules) {
      command.env(MODULES_VARIABLE, joined);
   }

   if let Ok(engine) = engine::root() {
      command.env(engine::ENGINE_VARIABLE, engine);
   }

   Ok(command)
}

/// Whether the Python editor can run: its folder and Python are there. Otherwise, why not.
pub fn check() -> Outcome<()> {
   python().map(|_| ())
}

/// Runs the Python editor's command line in this program's place: it reads and prints here. Gives its exit status.
pub fn run_command_line(words: &[String]) -> Outcome<u8> {
   let status = python()?
      .args(["-m", COMMAND_LINE])
      .env(NO_CACHE_VARIABLE, "1")
      .args(words)
      .status()
      .map_err(|e| StudioError::new(format!("the Python editor did not start: {e}")))?;
   Ok(status
      .code()
      .and_then(|code| u8::try_from(code).ok())
      .unwrap_or(1))
}

/// The command that runs one of the Python editor's modules, for a window of its own.
pub fn module(name: &str) -> Outcome<Command> {
   let mut command = python()?;
   command.args(["-m", name]);
   Ok(command)
}

fn start() -> Outcome<Running> {
   let mut child = python()?
      .args(["-X", "utf8", "-c", ANSWERING])
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .spawn()
      .map_err(|e| StudioError::new(format!("the Python editor did not start: {e}")))?;

   match (child.stdin.take(), child.stdout.take()) {
      (Some(questions), Some(answers)) => Ok(Running {
         child,
         questions,
         answers: BufReader::new(answers),
      }),
      _ => refuse!("the Python editor did not start"),
   }
}

impl Running {
   /// Writes a question and reads the answer; nothing when the program ended.
   fn ask(&mut self, question: &str) -> Option<Json> {
      writeln!(self.questions, "{question}").ok()?;
      self.questions.flush().ok()?;
      let mut line = String::new();
      self.answers.read_line(&mut line).ok()?;
      json::parse(&line).ok()
   }
}

/// Asks the Python side something; it starts with the first question. What plugins print meanwhile is printed here.
pub fn ask(call: &str, question: Json) -> Result<Json, Failure> {
   let question = json::format_ascii(&question.with(&[("call", call.into())]));
   let answered = RUNNING.with_borrow_mut(|running| {
      if running.is_none() {
         *running = Some(start().map_err(Failure::Missing)?);
         STARTS.set(STARTS.get() + 1);
      }

      let answer = running.as_mut().and_then(|running| running.ask(&question));

      if answer.is_none() {
         // The next question starts it anew.
         *running = None;
      }

      answer.ok_or_else(|| Failure::Missing(StudioError::new("the Python editor stopped without an answer")))
   })?;

   if let Some(printed) = answered.text("printed") {
      // Nobody may read it any more; that is no reason to end.
      let _ = std::io::stdout().write_all(printed.as_bytes());
   }

   if let Some(message) = answered.text("refused") {
      return Err(Failure::Refused(StudioError::new(message)));
   }

   if let Some(message) = answered.text("failed") {
      return Err(Failure::Bug(StudioError::new(message)));
   }

   Ok(answered.get("result").cloned().unwrap_or(Json::Null))
}

/// Ends the Python side, so that changed plugins are read again.
pub fn stop() {
   let running = RUNNING.with_borrow_mut(Option::take);
   drop(running);
}

/// A window of the Python editor that runs beside this program.
pub struct Window {
   child: RefCell<Child>,
   /// What it is, for messages.
   title: String,
   /// Where its error text goes.
   log: PathBuf,
}

/// The most characters of a window's last words that are shown.
const LAST_WORDS: usize = 600;

impl Window {
   /// Starts a module of the Python editor in a window of its own.
   pub fn open(title: &str, name: &str, words: &[String]) -> Outcome<Rc<Self>> {
      let failed =
         |e: std::io::Error| StudioError::new(format!("{title}: the Python editor did not start: {e}"));
      let started = std::time::SystemTime::now()
         .duration_since(std::time::UNIX_EPOCH)
         .map_or(0, |since| since.as_nanos());
      let log = env::temp_dir().join(format!("capsule-window-{}-{started}.log", std::process::id()));
      let errors = std::fs::File::create_new(&log).map_err(failed)?;
      let child = module(name)?
         .args(words)
         .stdin(Stdio::null())
         .stdout(Stdio::null())
         .stderr(errors)
         .spawn()
         .map_err(failed)?;
      Ok(Rc::new(Self {
         child: RefCell::new(child),
         title: title.to_string(),
         log,
      }))
   }

   /// Whether it still runs. When it ended badly, its last words are the error.
   pub fn is_open(&self) -> Outcome<bool> {
      let ended = self.child.borrow_mut().try_wait().ok().flatten();

      match ended {
         None => Ok(true),
         Some(status) if status.success() => Ok(false),
         Some(_) => {
            let said = std::fs::read_to_string(&self.log).unwrap_or_default();
            let said = said.trim();
            let skipped = said.chars().count().saturating_sub(LAST_WORDS);
            let shown: String = said.chars().skip(skipped).collect();
            refuse!(
               "{}: the Python editor's window closed with an error:\n{shown}",
               self.title
            )
         }
      }
   }
}

impl Drop for Window {
   fn drop(&mut self) {
      // The window stays: it may hold unsaved changes of its own.
      let _ = std::fs::remove_file(&self.log);
   }
}
