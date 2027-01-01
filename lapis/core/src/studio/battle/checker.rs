//! Compiles the battle data beside the window, so that no key waits for it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use crate::battle::{BattleProject, errors_for_targets};
use crate::documents::DocumentRef;
use crate::engine;
use crate::json::Json;

/// What to compile: what changed since the last time.
struct Job {
   battle: PathBuf,
   scripts: Option<PathBuf>,
   engine: Option<PathBuf>,
   /// The documents that changed, with what they hold now.
   changed: Vec<(PathBuf, Json)>,
   /// The documents that no longer count.
   gone: Vec<PathBuf>,
   /// The state of the documents, for the answer.
   revisions: Vec<u64>,
}

/// What a compile said.
pub struct Checked {
   /// The state of the documents it was for.
   pub revisions: Vec<u64>,
   /// What is wrong, per platform.
   pub errors: Vec<String>,
}

/// The thread's ends of the channels.
struct Worker {
   jobs: Sender<Job>,
   answers: Receiver<Checked>,
}

/// A thread that compiles the battle data. It keeps the documents it was given, so only changed ones are copied.
#[derive(Default)]
pub struct Checker {
   worker: RefCell<Option<Worker>>,
   /// The state of each document the thread has, by its file.
   known: RefCell<HashMap<PathBuf, (usize, u64)>>,
   is_busy: Cell<bool>,
}

fn work(jobs: &Receiver<Job>, answers: &Sender<Checked>) {
   let mut documents: HashMap<PathBuf, Json> = HashMap::new();

   for job in jobs {
      job.engine.iter().for_each(|folder| engine::use_engine(folder));
      job.gone.iter().for_each(|path| drop(documents.remove(path)));
      documents.extend(job.changed);
      let answer = Checked {
         revisions: job.revisions,
         errors: errors_for_targets(&job.battle, job.scripts.as_deref(), &documents),
      };

      if answers.send(answer).is_err() {
         return;
      }
   }
}

/// Tells a document opened again from the one before it, and its edits from each other.
fn state_of(document: &DocumentRef) -> (usize, u64) {
   (Rc::as_ptr(document).addr(), document.revision())
}

impl Checker {
   /// Whether a compile runs.
   pub fn is_busy(&self) -> bool {
      self.is_busy.get()
   }

   /// Starts to compile the data as it is now.
   pub fn start(&self, project: &BattleProject) {
      let mut known = self.known.borrow_mut();
      let documents = project.documents();
      let now: HashMap<_, _> = documents
         .iter()
         .map(|document| (document.path().to_path_buf(), state_of(document)))
         .collect();
      let changed = documents
         .iter()
         .filter(|document| known.get(document.path()) != now.get(document.path()))
         .filter_map(|document| Some((document.path().to_path_buf(), BattleProject::source_of(document)?)))
         .collect();
      let gone = known
         .keys()
         .filter(|path| !now.contains_key(*path))
         .cloned()
         .collect();
      let job = Job {
         battle: project.battle().path().to_path_buf(),
         scripts: project.scripts_manifest(),
         engine: engine::root().ok(),
         changed,
         gone,
         revisions: project.revisions(),
      };
      *known = now;
      let mut worker = self.worker.borrow_mut();
      let worker = worker.get_or_insert_with(|| {
         let (jobs, own_jobs) = channel();
         let (own_answers, answers) = channel();
         std::thread::spawn(move || work(&own_jobs, &own_answers));
         Worker { jobs, answers }
      });
      self.is_busy.set(worker.jobs.send(job).is_ok());
   }

   /// The answer of the compile that ran, once it is there. A thread that failed gives an empty answer for no state.
   pub fn take(&self) -> Option<Checked> {
      let answer = self.worker.borrow().as_ref()?.answers.try_recv();

      match answer {
         Ok(checked) => {
            self.is_busy.set(false);
            Some(checked)
         }
         Err(TryRecvError::Empty) => None,
         Err(TryRecvError::Disconnected) => {
            self.worker.take();
            self.known.borrow_mut().clear();
            self.is_busy.set(false);
            Some(Checked {
               revisions: Vec::new(),
               errors: Vec::new(),
            })
         }
      }
   }
}
