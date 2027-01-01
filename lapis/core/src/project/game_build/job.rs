//! Running a build's programs: one that is waited for, and one in the background.

use std::io::{BufRead, BufReader, PipeReader, Read, Result};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use super::{BuildPlan, Start, Step};
use crate::error::system_message;

/// How long the rest of a program's output is waited for after its end: what it started may keep the pipe open.
const REST_TIME: Duration = Duration::from_millis(300);

/// Starts a step's program. Everything it prints comes out of one pipe.
fn spawn(step: &Step, is_group: bool) -> Result<(Child, PipeReader)> {
   let (reader, writer) = std::io::pipe()?;
   let mut command = Command::new(step.program());
   command
      .args(step.command.iter().skip(1))
      .current_dir(&step.folder)
      .envs(&step.environment)
      .stdin(Stdio::null())
      .stdout(writer.try_clone()?)
      .stderr(writer);

   if is_group {
      lead_group(&mut command);
   }

   Ok((command.spawn()?, reader))
}

/// Lets a program lead a group of its own, so it is stopped with everything it starts.
#[cfg(unix)]
fn lead_group(command: &mut Command) {
   use std::os::unix::process::CommandExt;
   command.process_group(0);
}

#[cfg(not(unix))]
fn lead_group(_: &mut Command) {}

/// Stops a program and everything it started.
fn stop_group(child: &mut Child) {
   let id = child.id();
   let mut stop = if cfg!(windows) {
      let mut stop = Command::new("taskkill");
      stop.args(["/T", "/F", "/PID", &id.to_string()]);
      stop
   } else {
      let mut stop = Command::new("sh");
      stop.args(["-c", &format!("kill -KILL -{id}")]);
      stop
   };
   let _ = stop
      .stdin(Stdio::null())
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .status();
   let _ = child.kill();
   let _ = child.wait();
}

/// How a program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
   /// By itself, with a status.
   With(i32),
   /// By a signal.
   Crashed(i32),
}

impl Ended {
   fn of(status: ExitStatus) -> Self {
      match (status.code(), signal_of(status)) {
         (Some(code), _) => Self::With(code),
         (None, signal) => Self::Crashed(signal),
      }
   }
}

#[cfg(unix)]
fn signal_of(status: ExitStatus) -> i32 {
   use std::os::unix::process::ExitStatusExt;
   status.signal().unwrap_or(0)
}

#[cfg(not(unix))]
fn signal_of(_: ExitStatus) -> i32 {
   0
}

/// A line of a program's output without its end.
fn line_of(bytes: &[u8]) -> String {
   let text = String::from_utf8_lossy(bytes);
   text.trim_end_matches('\n').trim_end_matches('\r').to_string()
}

/// Gives each line of an output to a function, which tells whether it wants more.
fn read_lines(output: impl Read, mut take: impl FnMut(String) -> bool) {
   let mut output = BufReader::new(output);
   let mut line = Vec::new();

   while output.read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
      if !take(line_of(&line)) {
         return;
      }

      line.clear();
   }
}

/// A program that runs in the background. It is stopped when the job is dropped.
pub struct Job {
   child: Child,
   lines: Receiver<String>,
   /// How it ended, and when that was seen.
   ended: Option<(Ended, Instant)>,
}

impl Job {
   /// Starts a step.
   pub fn start(step: &Step) -> Result<Self> {
      let (child, output) = spawn(step, true)?;
      let (sender, lines) = mpsc::channel();
      thread::spawn(move || read_lines(output, |line| sender.send(line).is_ok()));
      Ok(Self {
         child,
         lines,
         ended: None,
      })
   }

   /// What it printed since the last call, and how it ended once everything it printed was given.
   pub fn poll(&mut self) -> (Vec<String>, Option<Ended>) {
      if self.ended.is_none()
         && let Ok(Some(status)) = self.child.try_wait()
      {
         self.ended = Some((Ended::of(status), Instant::now()));
      }

      let mut lines = Vec::new();
      let is_read = loop {
         match self.lines.try_recv() {
            Ok(line) => lines.push(line),
            Err(rest) => break rest == TryRecvError::Disconnected,
         }
      };
      let ended = self
         .ended
         .filter(|(_, seen)| is_read || seen.elapsed() > REST_TIME)
         .map(|(ended, _)| ended);
      (lines, ended)
   }

   /// Stops it with everything it started, and gives what it printed until then.
   pub fn stop(mut self) -> Vec<String> {
      stop_group(&mut self.child);
      self.ended = Some((Ended::Crashed(0), Instant::now()));
      let mut lines = Vec::new();

      while let Ok(line) = self.lines.recv_timeout(REST_TIME) {
         lines.push(line);
      }

      lines
   }
}

impl Drop for Job {
   fn drop(&mut self) {
      if self.ended.is_none() {
         stop_group(&mut self.child);
      }
   }
}

/// The status of a build that failed before a program ran.
const FAILED: i32 = 1;

/// Runs steps one after another until one fails. Gives the last one's status.
fn run_steps(steps: &[Step], echo: &mut dyn FnMut(&str)) -> i32 {
   for step in steps {
      echo(&format!("== {}", step.title));
      echo(&format!("$ {}", step.shown()));
      let (mut child, output) = match spawn(step, false) {
         Ok(started) => started,
         Err(problem) => {
            let name = step.command.first().map(String::as_str).unwrap_or_default();
            echo(&format!(
               "error: cannot start {name}: {}",
               system_message(&problem, &step.program())
            ));
            return FAILED;
         }
      };
      read_lines(output, |line| {
         echo(&line);
         true
      });
      let status = match child.wait().map(Ended::of) {
         Ok(Ended::With(code)) => code,
         Ok(Ended::Crashed(signal)) => -signal,
         Err(_) => FAILED,
      };

      if status != 0 {
         echo(&format!(
            "error: {} failed (exit status {status})",
            step.title.to_lowercase()
         ));
         return status;
      }
   }

   0
}

/// Builds a plan and starts its result, giving every line of the log to a function. Gives the exit status.
pub fn run_plan(plan: &BuildPlan, echo: &mut dyn FnMut(&str)) -> i32 {
   if !plan.missing.is_empty() {
      for missing in &plan.missing {
         echo(&format!("error: {}: missing {missing}", plan.target.title));
      }

      return FAILED;
   }

   let status = run_steps(&plan.steps, echo);

   if status != 0 {
      return status;
   }

   let result = plan.result();
   echo(&format!(
      "built {} for {}: {}",
      plan.name,
      plan.target.title,
      result.as_ref().unwrap_or(&plan.folder).display()
   ));

   match &plan.start {
      Start::No => 0,
      Start::Impossible(problem) => {
         echo(&format!("error: {problem}"));
         FAILED
      }
      Start::With(_) if result.is_none() => {
         echo(&format!(
            "error: the build made no {} to start",
            plan.result_name()
         ));
         FAILED
      }
      Start::With(command) => run_steps(&[plan.start_step(command)], echo),
   }
}

#[cfg(test)]
mod tests {
   use super::*;
   use std::collections::BTreeMap;
   use std::path::PathBuf;

   fn shell(script: &str) -> Step {
      Step {
         title: "A step".to_string(),
         command: ["sh", "-c", script].map(str::to_string).to_vec(),
         folder: PathBuf::from("/"),
         environment: BTreeMap::from([("WORD".to_string(), "hello".to_string())]),
      }
   }

   fn finish(job: &mut Job) -> (Vec<String>, Ended) {
      let mut all = Vec::new();

      loop {
         let (lines, ended) = job.poll();
         all.extend(lines);

         if let Some(ended) = ended {
            return (all, ended);
         }

         thread::sleep(Duration::from_millis(5));
      }
   }

   #[test]
   #[cfg(unix)]
   fn runs_in_the_background() {
      let mut job = Job::start(&shell("echo $WORD; printf 'last' >&2; exit 3")).expect("a shell");
      assert_eq!(
         finish(&mut job),
         (vec!["hello".to_string(), "last".to_string()], Ended::With(3))
      );
   }

   #[test]
   #[cfg(unix)]
   fn stops_with_everything_it_started() {
      let mut job = Job::start(&shell("sleep 60 & echo $!; wait")).expect("a shell");
      let child = loop {
         if let Some(line) = job.poll().0.pop() {
            break line;
         }

         thread::sleep(Duration::from_millis(5));
      };
      let start = Instant::now();
      job.stop();
      assert!(start.elapsed() < Duration::from_secs(5));
      let is_there = Command::new("sh")
         .args([
            "-c",
            &format!("kill -0 {child} 2>/dev/null && ! grep -q 'State:.Z' /proc/{child}/status"),
         ])
         .status();
      assert!(!is_there.expect("a shell").success());
   }
}
