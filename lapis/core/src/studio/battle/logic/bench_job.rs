//! A build and a run of the bench beside the window: a thread does them and tells what it is at.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use crate::battle::bench::results::BenchRun;
use crate::battle::bench::runner::{BenchPlan, Cancel, Phase};
use crate::json::Json;

/// What a job tells.
pub enum News {
   /// What it is at.
   Progress(String),
   /// Its run, or why there is none.
   Ended(Result<BenchRun, String>),
}

/// A build and a run that go on. Dropping it stops them.
pub struct BenchJob {
   cancel: Cancel,
   news: Receiver<News>,
   thread: Option<JoinHandle<()>>,
   /// Whether the run is compared with what the scenario expects.
   pub is_check: bool,
}

fn phase_word(phase: Phase) -> &'static str {
   match phase {
      Phase::Configure => "configure",
      Phase::Build => "build",
      Phase::Log => "log",
      Phase::Run => "run",
      Phase::Done => "done",
   }
}

fn work(plan: &BenchPlan, scenario: &Json, traces: &[String], cancel: &Cancel, news: &Sender<News>) {
   // When nobody listens any more, the job is being stopped.
   let mut progress = |phase: Phase, text: &str| {
      let _ = news.send(News::Progress(format!("{}: {text}", phase_word(phase))));
   };
   let result = plan
      .build_and_run(scenario, traces, cancel, &mut progress)
      .map_err(|problem| problem.to_string());
   let _ = news.send(News::Ended(result));
}

impl BenchJob {
   /// Starts to build and run a scenario.
   pub fn start(plan: BenchPlan, scenario: Json, traces: Vec<String>, is_check: bool) -> Self {
      let (sender, news) = channel();
      let cancel = Cancel::default();
      let own_cancel = cancel.clone();
      let thread = std::thread::spawn(move || work(&plan, &scenario, &traces, &own_cancel, &sender));
      Self {
         cancel,
         news,
         thread: Some(thread),
         is_check,
      }
   }

   /// Stops the build or the run soon.
   pub fn cancel(&self) {
      self.cancel.cancel();
   }

   /// Whether it was stopped.
   pub fn is_cancelled(&self) -> bool {
      self.cancel.is_cancelled()
   }

   /// What it told since the last time.
   pub fn news(&self) -> Vec<News> {
      self.news.try_iter().collect()
   }

   /// Whether its thread is over, without having told how it ended.
   pub fn is_lost(&self) -> bool {
      self.thread.as_ref().is_none_or(JoinHandle::is_finished)
   }
}

impl Drop for BenchJob {
   fn drop(&mut self) {
      self.cancel();

      // A thread that panicked has nothing more to tell.
      if let Some(thread) = self.thread.take() {
         let _ = thread.join();
      }
   }
}
