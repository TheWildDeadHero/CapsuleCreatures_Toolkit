//! Help > Record performance: notes every time the window stops answering for more than [`STALL_MS`], what the user
//! did just before, and how long the pages' calls took. Stopping gives a plain-text report with the display setup.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::project::upgrades::time_stamp;
use crate::refuse;

/// The menu entry that starts and stops recording.
pub const RECORD: &str = "help.record";

/// A time without an answer longer than this is reported as a stall, milliseconds.
const STALL_MS: f64 = 50.0;

/// Milliseconds between two calls of [`Recorder::ticked`] while recording.
pub const TICK_MS: u64 = 10;

/// Stalls kept in the report (the longest).
const MAX_STALLS: usize = 60;

/// Calls listed per table in the report.
const MAX_CALLS: usize = 35;

/// The folder of the reports, in the toolkit's checkout or in the user's data folder.
const REPORT_FOLDER: &str = "profiles";

/// The program's folder in the user's data folder.
const OWN_FOLDER: &str = "capsulecreatures-studio";

const MS_PER_SECOND: f64 = 1000.0;

/// What the user did last.
struct Done {
   /// What it was and where, such as "key on QLineEdit".
   what: String,
   at: Instant,
}

/// A time without an answer.
struct Stall {
   since_start: Duration,
   ms: f64,
   after: String,
}

/// How long the calls of one kind took.
#[derive(Clone, Copy, Default)]
struct Calls {
   count: u32,
   total: Duration,
   longest: Duration,
}

/// What was noted since recording started.
struct Notes {
   started: Instant,
   last_tick: Instant,
   last_done: Option<Done>,
   done: BTreeMap<String, u32>,
   stalls: Vec<Stall>,
   calls: BTreeMap<String, Calls>,
}

/// Records what makes the window wait. An application calls [`Recorder::ticked`] every [`TICK_MS`] while it records
/// and [`Recorder::did`] for what the user does.
pub struct Recorder {
   made: Instant,
   startup: Cell<Option<Duration>>,
   /// The toolkit, the screens and the window, one line each.
   display: RefCell<Vec<String>>,
   notes: RefCell<Option<Notes>>,
}

impl Default for Recorder {
   fn default() -> Self {
      Self {
         made: Instant::now(),
         startup: Cell::new(None),
         display: RefCell::default(),
         notes: RefCell::new(None),
      }
   }
}

fn ms(time: Duration) -> f64 {
   time.as_secs_f64() * MS_PER_SECOND
}

/// Where the reports go: the toolkit's profiles folder, or the user's data folder for an installed program.
fn report_folder() -> Outcome<PathBuf> {
   if let Ok(toolkit) = engine::toolkit() {
      return Ok(toolkit.join(REPORT_FOLDER));
   }

   let given = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
   let data = given("XDG_DATA_HOME")
      .map(PathBuf::from)
      .or_else(|| Some(PathBuf::from(given("HOME")?).join(".local/share")));

   match data {
      Some(data) => Ok(data.join(OWN_FOLDER).join(REPORT_FOLDER)),
      None => refuse!("there is no folder for the report: HOME is not set"),
   }
}

/// The operating system's name and kernel.
fn system() -> String {
   let read = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
   let release = read("/etc/os-release");
   let name = release
      .lines()
      .find_map(|line| line.strip_prefix("PRETTY_NAME="))
      .unwrap_or(std::env::consts::OS)
      .trim_matches('"')
      .to_string();
   let kernel = read("/proc/sys/kernel/osrelease");
   format!("{name}, kernel {} ({})", kernel.trim(), std::env::consts::ARCH)
}

impl Recorder {
   /// Whether it is recording.
   pub fn is_recording(&self) -> bool {
      self.notes.borrow().is_some()
   }

   /// The window is there for the first time: the report tells how long that took.
   pub fn shown(&self) {
      if self.startup.get().is_none() {
         self.startup.set(Some(self.made.elapsed()));
      }
   }

   /// Takes what the report tells about the toolkit, the screens and the window, one line each.
   pub fn set_display(&self, lines: Vec<String>) {
      self.display.replace(lines);
   }

   /// Starts recording.
   pub fn start(&self) {
      let now = Instant::now();
      self.notes.replace(Some(Notes {
         started: now,
         last_tick: now,
         last_done: None,
         done: BTreeMap::new(),
         stalls: Vec::new(),
         calls: BTreeMap::new(),
      }));
   }

   /// The user did something: its kind, such as "key", and the control it went to.
   pub fn did(&self, kind: &str, control: &str) {
      if let Some(notes) = self.notes.borrow_mut().as_mut() {
         *notes.done.entry(kind.to_string()).or_default() += 1;
         notes.last_done = Some(Done {
            what: format!("{kind} on {control}"),
            at: Instant::now(),
         });
      }
   }

   /// The window answers: [`TICK_MS`] after the last time, or later when something held it up.
   pub fn ticked(&self) {
      let mut notes = self.notes.borrow_mut();
      let Some(notes) = notes.as_mut() else {
         return;
      };
      let now = Instant::now();
      let gap = ms(now - notes.last_tick) - TICK_MS as f64;

      if gap > STALL_MS {
         let after = match &notes.last_done {
            None => "no input just before".to_string(),
            Some(done) if done.at > notes.last_tick => format!("{}, handled during it", done.what),
            Some(done) => format!(
               "{}, {:.0} ms before it began",
               done.what,
               ms(notes.last_tick - done.at)
            ),
         };
         notes.stalls.push(Stall {
            since_start: notes.last_tick - notes.started,
            ms: gap,
            after,
         });
      }

      notes.last_tick = now;
   }

   /// When a call starts, while recording: for [`Recorder::ended`].
   pub fn starting(&self) -> Option<Instant> {
      self.is_recording().then(Instant::now)
   }

   /// A call ended that started at a time.
   pub fn ended(&self, name: impl FnOnce() -> String, started: Option<Instant>) {
      if let Some(started) = started.filter(|_| self.is_recording()) {
         self.took(&name(), started.elapsed());
      }
   }

   /// A call took a time, which the application measured itself.
   pub fn took(&self, name: &str, took: Duration) {
      if let Some(notes) = self.notes.borrow_mut().as_mut() {
         let calls = notes.calls.entry(name.to_string()).or_default();
         calls.count += 1;
         calls.total += took;
         calls.longest = calls.longest.max(took);
      }
   }

   /// Stops recording and writes the report. `about` tells what the pages have open, one line each.
   pub fn stop(&self, about: &[String]) -> Outcome<PathBuf> {
      self.stop_into(&report_folder()?, about)
   }

   /// Stops recording and writes the report into a folder.
   pub fn stop_into(&self, folder: &Path, about: &[String]) -> Outcome<PathBuf> {
      let Some(notes) = self.notes.take() else {
         refuse!("nothing was recorded");
      };
      let stamp = time_stamp(SystemTime::now());
      let file = folder.join(format!("studio-{stamp}.txt"));
      let text = self.report(&notes, &stamp, about);
      std::fs::create_dir_all(folder)
         .and_then(|()| std::fs::write(&file, text))
         .map_err(|problem| StudioError::new(format!("{}: {problem}", file.display())))?;
      Ok(file)
   }

   fn report(&self, notes: &Notes, stamp: &str, about: &[String]) -> String {
      let mut out = format!(
         "CapsuleCreatures Studio performance report, {stamp}\nrecorded {:.1} s; startup to first window {:.0} \
          ms\n\nSetup:\n  Studio {}\n  OS: {}\n",
         notes.started.elapsed().as_secs_f64(),
         ms(self.startup.get().unwrap_or_default()),
         env!("CARGO_PKG_VERSION"),
         system()
      );
      let mut line = |text: String| {
         out.push_str(&text);
         out.push('\n');
      };
      self
         .display
         .borrow()
         .iter()
         .chain(about)
         .for_each(|text| line(format!("  {text}")));
      let done: Vec<_> = notes
         .done
         .iter()
         .map(|(kind, count)| format!("{kind} {count}"))
         .collect();
      let done = if done.is_empty() {
         "none".to_string()
      } else {
         done.join(", ")
      };
      line(format!("\nInput events: {done}"));

      let total = notes.stalls.iter().fold(0.0, |sum, stall| sum + stall.ms);
      line(format!(
         "\nStalls over {STALL_MS:.0} ms: {}, {total:.0} ms in all (longest first):",
         notes.stalls.len()
      ));
      let mut stalls: Vec<&Stall> = notes.stalls.iter().collect();
      stalls.sort_by(|a, b| b.ms.total_cmp(&a.ms));

      for stall in stalls.iter().take(MAX_STALLS) {
         let at = stall.since_start.as_secs_f64();
         line(format!(
            "  at {at:7.2} s: {:6.0} ms  after {}",
            stall.ms, stall.after
         ));
      }

      if stalls.is_empty() {
         line("  none".to_string());
      }

      type Order = fn(&Calls) -> Duration;
      let tables: [(&str, Order); 2] = [
         ("the most time in all first", |calls| calls.total),
         ("the longest one first", |calls| calls.longest),
      ];

      for (title, order) in tables {
         out.push_str(&table(title, order, &notes.calls));
      }

      out
   }
}

/// A table of calls in an order.
fn table(title: &str, order: fn(&Calls) -> Duration, calls: &BTreeMap<String, Calls>) -> String {
   let mut out = format!("\nCalls of the pages ({title}):\n     calls    all ms   each ms   longest  call\n");
   let mut sorted: Vec<_> = calls.iter().collect();
   sorted.sort_by_key(|(_, calls)| std::cmp::Reverse(order(calls)));

   for (name, calls) in sorted.into_iter().take(MAX_CALLS) {
      // Writing to a text cannot fail.
      let _ = writeln!(
         out,
         "  {:8} {:9.1} {:9.2} {:9.1}  {name}",
         calls.count,
         ms(calls.total),
         ms(calls.total) / f64::from(calls.count.max(1)),
         ms(calls.longest)
      );
   }

   out
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn a_stall_is_told_with_what_was_done() {
      let recorder = Recorder::default();
      recorder.did("key", "nothing yet");
      recorder.start();
      recorder.set_display(vec!["screen one".to_string()]);
      recorder.did("key", "a field");
      let started = recorder.starting();
      std::thread::sleep(Duration::from_millis(80));
      recorder.ended(|| "battle: form".to_string(), started);
      recorder.ticked();
      recorder.ticked();
      let folder = std::env::temp_dir().join(format!("studio-recorder-{}", std::process::id()));
      let file = recorder
         .stop_into(&folder, &["page battle".to_string()])
         .expect("a report");
      let text = std::fs::read_to_string(&file).expect("the report");
      let _ = std::fs::remove_dir_all(&folder);
      assert!(text.contains("  screen one\n  page battle\n"), "{text}");
      assert!(text.contains("Input events: key 1\n"), "{text}");
      assert!(text.contains("Stalls over 50 ms: 1,"), "{text}");
      assert!(text.contains("after key on a field, handled during it"), "{text}");
      assert!(text.contains("battle: form\n"), "{text}");
      assert!(!recorder.is_recording());
   }
}
