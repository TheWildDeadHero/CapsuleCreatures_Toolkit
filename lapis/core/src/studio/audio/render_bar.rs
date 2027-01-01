//! The bar that renders and plays: on another thread, through the engine's driver, with the playing's place.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::desk::{Desk, column, row};
use crate::audio::priority::{Priority, PriorityJob};
use crate::audio::renders::{DEFAULT_SECONDS, Render, RenderJob, RenderOptions};
use crate::audio::song_view::{FIRST_RENDER_FRAME, SongView};
use crate::audio::state_timeline::StateTimeline;
use crate::audio::wave_file::Wave;
use crate::error::{Outcome, StudioError, system_message};
use crate::studio::form::{Element, Input};
use crate::studio::page::{Answer, Ask, AskKind, Sound, SoundChange};

/// The seconds a render can last at most.
const SECONDS: (i64, i64) = (1, 600);

/// Characters of a problem shown beside the buttons; hovering shows all.
const PROBLEM_LENGTH: usize = 180;

/// Parts of a render's wave form.
const PEAKS: usize = 1200;

/// Milliseconds in a second.
const SECOND: f64 = 1000.0;

/// The name a saved file starts with.
const WAV_NAME: &str = "render.wav";

/// The bar's elements, behind its name.
const RENDER: &str = "render";
const PLAY: &str = "play";
const STOP: &str = "stop";
const OPEN: &str = "open";
const SAVE: &str = "save";
const LENGTH: &str = "seconds";
const MONO: &str = "mono";
const FINE: &str = "hq";

/// A finished render with what is played and shown of it.
pub struct Rendered {
   /// Its files and summary.
   pub render: Render,
   /// The lowest and the highest sample of each of its parts.
   pub peaks: Vec<(i16, i16)>,
   /// Seconds it lasts.
   pub seconds: f64,
   rate: u32,
   channels: u32,
   /// The driver's state in each frame, where it is shown.
   pub timeline: Option<Rc<StateTimeline>>,
   /// What came of two sounds, when two were rendered.
   pub priority: Option<Priority>,
}

/// What a render's thread gives back.
struct Finished {
   render: Render,
   wave: Wave,
   timeline: Option<StateTimeline>,
   priority: Option<Priority>,
}

/// A render on its thread.
struct Running {
   stop: Arc<AtomicBool>,
   result: Receiver<Outcome<Finished>>,
}

/// What is rendered.
enum Work {
   One(RenderJob, bool),
   Two(PriorityJob),
}

impl Work {
   fn run(self, stop: &AtomicBool) -> Outcome<Finished> {
      let (render, timeline, priority) = match self {
         Self::One(job, with_timeline) => {
            let render = job.run(stop)?;
            let timeline = with_timeline.then(|| render.timeline().ok()).flatten();
            (render, timeline, None)
         }
         Self::Two(job) => {
            let priority = job.run(stop)?;
            (priority.render.clone(), None, Some(priority))
         }
      };
      Ok(Finished {
         wave: render.wave()?,
         render,
         timeline,
         priority,
      })
   }
}

/// What the user did with the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarDeed {
   /// Nothing: the element is another one's.
   NotMine,
   /// Something the bar did itself.
   Done,
   /// Asked for a render, which the tab starts.
   Render,
}

/// What time brought.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarNews {
   /// Whether a render ended, well or not.
   pub is_finished: bool,
   /// The seconds played so far, or nothing when the playing ended; only while it plays.
   pub place: Option<Option<f64>>,
}

/// The bar.
pub struct RenderBar {
   name: &'static str,
   /// The text of the button that renders.
   action: &'static str,
   /// Whether the length and the kind of sound can be chosen.
   has_choices: bool,
   seconds: i64,
   is_mono: bool,
   is_fine: bool,
   running: Option<Running>,
   result: Option<Rendered>,
   /// What the applications play.
   samples: Rc<Vec<i16>>,
   status: String,
   tip: String,
   is_playing: bool,
   /// When the playing began, by the clock of [`Self::tick`].
   start: Option<u64>,
   sound: Option<SoundChange>,
}

impl RenderBar {
   /// A bar with a name in the tab, and the text of its first button.
   pub fn new(name: &'static str, action: &'static str) -> Self {
      Self {
         name,
         action,
         has_choices: true,
         seconds: DEFAULT_SECONDS,
         is_mono: false,
         is_fine: false,
         running: None,
         result: None,
         samples: Rc::default(),
         status: "Not rendered yet".to_string(),
         tip: String::new(),
         is_playing: false,
         start: None,
         sound: None,
      }
   }

   /// The bar without the choices of length and sound.
   pub fn plain(mut self) -> Self {
      self.has_choices = false;
      self
   }

   /// The chosen options.
   pub fn options(&self) -> RenderOptions {
      RenderOptions {
         seconds: self.seconds,
         is_mono: self.is_mono,
         is_fine: self.is_fine,
         ..RenderOptions::default()
      }
   }

   /// The last render.
   pub fn result(&self) -> Option<&Rendered> {
      self.result.as_ref()
   }

   /// Whether something renders or plays.
   pub fn is_moving(&self) -> bool {
      self.running.is_some() || self.is_playing
   }

   /// The line below the buttons.
   pub fn status(&self) -> &str {
      &self.status
   }

   /// Says something below the buttons.
   pub fn say(&mut self, line: impl Into<String>) {
      self.status = line.into();
      self.tip.clear();
   }

   /// The desktop could not play the sound: the playhead goes on, and the system's player is offered the file that is
   /// returned, if it was this bar's sound.
   pub fn sound_failed(&mut self, problem: &str) -> Option<PathBuf> {
      let played = self.result.as_ref().filter(|_| self.is_playing)?;
      let file = played.render.wav_path();
      self.say(format!("Playhead without sound; {problem}"));
      Some(file)
   }

   /// What happens to the sound since the last call.
   pub fn take_sound(&mut self) -> Option<SoundChange> {
      self.sound.take()
   }

   // -- rendering ----------------------------------------------------------------------------------------------------

   fn fail(&mut self, problem: &StudioError) {
      let text = format!("Render failed: {problem}");
      self.status = text.chars().take(PROBLEM_LENGTH).collect();
      self.tip = problem.to_string();
   }

   /// Renders what was prepared, or tells why it cannot be; the state is read too when it is shown.
   pub fn start(&mut self, job: Outcome<RenderJob>, what: &str, with_timeline: bool) {
      self.stop();

      match job {
         Ok(mut job) => {
            // Each bar keeps its files: another one's render does not change what this one plays.
            let folder = job.folder.file_name().unwrap_or_default().to_string_lossy();
            let own = job.folder.with_file_name(format!("{folder}_{}", self.name));
            job.folder = own;
            self.run(Work::One(job, with_timeline), what);
         }
         Err(problem) => self.fail(&problem),
      }
   }

   /// Renders two sounds.
   pub fn start_two(&mut self, job: PriorityJob) {
      self.stop();
      self.run(Work::Two(job), "two sounds");
   }

   fn run(&mut self, work: Work, what: &str) {
      let stop: Arc<AtomicBool> = Arc::default();
      let (sender, result) = channel();
      let is_stopped = Arc::clone(&stop);
      std::thread::spawn(move || {
         // Nobody takes the result of a bar that is gone.
         let _ = sender.send(work.run(&is_stopped));
      });
      self.running = Some(Running { stop, result });
      self.say(format!("Rendering {what}..."));
   }

   /// Takes a render that ended. Tells whether one did.
   fn take_finished(&mut self) -> bool {
      let Some(running) = &self.running else {
         return false;
      };
      let finished = match running.result.try_recv() {
         Err(TryRecvError::Empty) => return false,
         Err(TryRecvError::Disconnected) => Err(StudioError::new("the renderer stopped")),
         Ok(finished) => finished,
      };
      self.running = None;

      match finished {
         Ok(mut finished) => {
            let lines = finished.render.lines();
            self.status = lines.first().cloned().unwrap_or_default();
            self.tip = format!("{}\n{}", lines.join("\n"), finished.render.wav_path().display());
            let (peaks, seconds) = (finished.wave.peaks(PEAKS), finished.wave.seconds());
            self.samples = Rc::new(std::mem::take(&mut finished.wave.samples));
            self.result = Some(Rendered {
               render: finished.render,
               peaks,
               seconds,
               rate: finished.wave.rate,
               channels: u32::try_from(finished.wave.sides).unwrap_or(1),
               timeline: finished.timeline.map(Rc::new),
               priority: finished.priority,
            });
         }
         Err(problem) => self.fail(&problem),
      }

      true
   }

   // -- playing ------------------------------------------------------------------------------------------------------

   fn play(&mut self) {
      let Some(result) = &self.result else {
         return;
      };
      self.sound = Some(SoundChange::Play(Sound {
         rate: result.rate,
         channels: result.channels,
         samples: Rc::clone(&self.samples),
      }));
      self.is_playing = true;
      self.start = None;
   }

   /// Stops the playing.
   pub fn stop(&mut self) {
      if std::mem::take(&mut self.is_playing) {
         self.sound = Some(SoundChange::Stop);
      }
   }

   /// Time passed.
   pub fn tick(&mut self, now: u64) -> BarNews {
      let is_finished = self.take_finished();
      let length = self.result.as_ref().map_or(0.0, |result| result.seconds);
      let place = self.is_playing.then(|| {
         let start = *self.start.get_or_insert(now);
         Some(now.saturating_sub(start) as f64 / SECOND).filter(|seconds| *seconds < length)
      });

      if place == Some(None) {
         // It ended by itself: there is nothing to silence.
         self.is_playing = false;
      }

      BarNews { is_finished, place }
   }

   /// The frame of the last render at a time, from 1.
   pub fn frame_at(&self, seconds: f64) -> Option<i64> {
      let render = &self.result.as_ref()?.render;
      let given = |name: &str| Some(render.number(name)).filter(|number| *number > 0);
      let samples = given("output_samples_per_frame").or(given("samples_per_frame"))?;
      Some((seconds * given("rate")? as f64 / samples as f64) as i64 + 1)
   }

   /// The tick of a song that plays at a time.
   pub fn tick_at(&self, song: &SongView, seconds: f64) -> Option<i64> {
      let frame = self.frame_at(seconds)? - (FIRST_RENDER_FRAME - 1);
      (frame >= 1).then(|| song.tick_at(frame))
   }

   // -- the bar ------------------------------------------------------------------------------------------------------

   /// The bar with the tab's own elements behind its first button.
   pub fn form(&self, own: Vec<Element>) -> Element {
      let id = |part: &str| format!("{}.{part}", self.name);
      let has_result = self.result.is_some();
      let render = Element::button(
         id(RENDER),
         self.action,
         "Render through the engine's sound driver",
      );
      let mut elements = vec![render.when(self.running.is_none())];
      elements.extend(own);
      elements.extend([
         Element::button(id(PLAY), "Play", "Play the WAV").when(has_result),
         Element::button(id(STOP), "Stop", "").when(has_result),
         Element::button(id(OPEN), "Open in player", "Open the WAV in the system's player").when(has_result),
         Element::button(id(SAVE), "Save WAV as...", "").when(has_result),
      ]);

      if self.has_choices {
         let (first, last) = SECONDS;
         elements.extend([
            Element::number(id(LENGTH), "Length", self.seconds, first, last)
.in_unit(" s")
               .with_tip("Render at most this long (a looping song renders this long)"),
            Element::check(id(MONO), "Mono", self.is_mono),
            Element::check(id(FINE), "HQ", self.is_fine).with_tip(
               "The optional high-quality desktop mix (4x the samples, 16-bit sums); the GBA and parity runs use the \
                normal mix",
            ),
         ]);
      }

      let status = Element::text(id("status"), &self.status).with_tip(&self.tip);
      column(&id("bar"), vec![row(&id("buttons"), elements), status])
   }

   /// Takes what the user did with an element of the tab.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> BarDeed {
      let Some(part) = id.strip_prefix(self.name).and_then(|rest| rest.strip_prefix('.')) else {
         return BarDeed::NotMine;
      };

      match part {
         RENDER if self.running.is_none() => return BarDeed::Render,
         PLAY => self.play(),
         STOP => self.stop(),
         OPEN => {
            if let Some(result) = &self.result {
               desk.open_outside(result.render.wav_path());
            }
         }
         SAVE => desk.ask(Ask::path(id, AskKind::SaveFile, "Save WAV", &["*.wav"]).starting(WAV_NAME)),
         LENGTH => {
            let (first, last) = SECONDS;
            self.seconds = input
               .number()
               .map_or(self.seconds, |seconds| seconds.clamp(first, last));
         }
         MONO => self.is_mono = input.flag(),
         FINE => self.is_fine = input.flag(),
         _ => {}
      }

      BarDeed::Done
   }

   /// Takes the answer to a question. Tells whether it was the bar's.
   pub fn answer(&mut self, id: &str, answer: &Answer) -> bool {
      let is_mine = id.strip_prefix(self.name) == Some(".save");

      if is_mine && let (Some(path), Some(result)) = (answer.name("path"), &self.result) {
         let path = Path::new(path);
         let copied = std::fs::copy(result.render.wav_path(), path);
         let line = match copied {
            Ok(_) => format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()),
            Err(problem) => system_message(&problem, path),
         };
         self.say(line);
      }

      is_mine
   }
}

impl Drop for RenderBar {
   fn drop(&mut self) {
      if let Some(running) = &self.running {
         running.stop.store(true, Ordering::Relaxed);
      }
   }
}
