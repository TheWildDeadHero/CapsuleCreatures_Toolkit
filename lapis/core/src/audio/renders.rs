//! Renders of songs, sounds and clips: what is asked for, the job that makes one, and what it gives.
//!
//! A job owns everything it needs, so it can run on another thread than the editor.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::renderer::files::{STATE_FILE, SUMMARY_FILE, WAV_FILE};
use super::renderer::{ClipSound, Request, Table, render_files};
use super::state_timeline::StateTimeline;
use super::wave_file::{self, Wave};
use crate::compilers::audio::wav_sample::BASE_KEY;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, plain};
use crate::refuse;

/// Seconds a render lasts at most, unless another number is given: a song that loops lasts as long.
pub const DEFAULT_SECONDS: i64 = 30;

/// Frames played after a sound ended, unless another number is given.
pub const DEFAULT_TAIL: i64 = 30;

/// Frames that count as a second in the length of a render.
const FRAMES_PER_SECOND: i64 = 60;

/// Highest numbers the engine's renderer takes.
const LONG_MAX: i64 = i32::MAX as i64;

/// How long a render is, and how it sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderOptions {
   /// Seconds at most.
   pub seconds: i64,
   /// Frames after the end.
   pub tail: i64,
   /// Whether it is mono.
   pub is_mono: bool,
   /// Whether it has the finer sound of desktops.
   pub is_fine: bool,
   /// Whether the driver's state is written too.
   pub with_state: bool,
}

impl Default for RenderOptions {
   fn default() -> Self {
      Self {
         seconds: DEFAULT_SECONDS,
         tail: DEFAULT_TAIL,
         is_mono: false,
         is_fine: false,
         with_state: true,
      }
   }
}

/// The message about a number that is out of its range, as the engine's renderer tells it.
fn bad_argument(name: &str) -> StudioError {
   StudioError::new(format!(
      "audio_render failed (2): audio_render: bad argument {name}\n\
       usage: capsule_audio_render (--sound N | --song KEY | --clip N | --tour | --list) [--out DIR]\n       \
       [--frames F | --tail T --max-frames M] [--mono] [--clip-volume V --clip-pan P --clip-pitch P\n       \
       --clip-hold T --clip-release R --clip-chorus C --clip-priority P --clip-offset S]\n       \
       [--then N@F] [--no-wav] [--no-state] [--quiet]"
   ))
}

/// A number the renderer takes, when it is in the number's type.
fn argument<T: TryFrom<i64>>(value: i64, name: &str) -> Outcome<T> {
   T::try_from(value).map_err(|_| bad_argument(name))
}

/// A number from a first to the highest of 31 bits.
pub(super) fn frames_argument(value: i64, first: i64, name: &str) -> Outcome<u32> {
   if (first..=LONG_MAX).contains(&value) {
      argument(value, name)
   } else {
      Err(bad_argument(name))
   }
}

impl RenderOptions {
   /// What the renderer is asked for.
   pub fn request(&self, play: super::renderer::Play) -> Outcome<Request> {
      let frames = self.seconds.max(1).saturating_mul(FRAMES_PER_SECOND);
      Ok(Request {
         play,
         then: None,
         tail: frames_argument(self.tail, 0, "--tail")?,
         most_frames: frames_argument(frames, 1, "--max-frames")?,
         is_fixed: false,
         is_mono: self.is_mono,
         is_fine: self.is_fine,
      })
   }
}

/// How a clip is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipOptions {
   /// 0 to 127.
   pub volume: i64,
   /// The place between left and right.
   pub pan: i64,
   /// The key times 256.
   pub pitch: i64,
   /// Ticks before it is let go.
   pub hold: i64,
   /// Its release.
   pub release: i64,
   /// The tuning of a second track; 0 for none.
   pub chorus: i64,
   /// Its priority.
   pub priority: i64,
   /// Samples left out at its start.
   pub offset: i64,
}

impl Default for ClipOptions {
   fn default() -> Self {
      Self {
         volume: i8::MAX.into(),
         pan: 0,
         pitch: BASE_KEY << u8::BITS,
         hold: 0,
         release: 0,
         chorus: 0,
         priority: 0,
         offset: 0,
      }
   }
}

impl ClipOptions {
   /// The clip as the driver takes it.
   pub fn sound(&self, clip: usize) -> Outcome<ClipSound> {
      let volume = argument::<i8>(self.volume, "--clip-volume")?;
      Ok(ClipSound {
         clip,
         volume: u8::try_from(volume).map_err(|_| bad_argument("--clip-volume"))?,
         pan: argument(self.pan, "--clip-pan")?,
         pitch: argument(self.pitch, "--clip-pitch")?,
         hold: argument(self.hold, "--clip-hold")?,
         release: argument(self.release, "--clip-release")?,
         chorus: argument(self.chorus, "--clip-chorus")?,
         priority: argument(self.priority, "--clip-priority")?,
         offset: frames_argument(self.offset, 0, "--clip-offset")?,
      })
   }
}

/// A render to make.
pub struct RenderJob {
   /// What the driver plays from.
   pub(super) table: Table,
   /// What it plays.
   pub(super) request: Request,
   /// Where the files go.
   pub folder: PathBuf,
   /// Whether the state is written too.
   pub(super) with_state: bool,
   /// What is rendered, in words.
   pub what: String,
}

impl RenderJob {
   /// Renders. Another thread stops it by setting the flag.
   pub fn run(&self, stop: &AtomicBool) -> Outcome<Render> {
      let failed = |problem| StudioError::new(system_message(&problem, &self.folder));
      std::fs::create_dir_all(&self.folder).map_err(failed)?;

      if !self.with_state {
         // That of an earlier render would be taken for this one's.
         let _ = std::fs::remove_file(self.folder.join(STATE_FILE));
      }

      let is_stopped = || stop.load(Ordering::Relaxed);
      let summary = render_files(
         &self.table,
         &self.request,
         &self.folder,
         self.with_state,
         &is_stopped,
      )?;
      Ok(Render {
         folder: self.folder.clone(),
         summary,
         what: self.what.clone(),
      })
   }
}

/// A finished render.
#[derive(Clone, Debug, PartialEq)]
pub struct Render {
   /// Its folder.
   pub folder: PathBuf,
   /// Its length, its ends and its hashes.
   pub summary: Json,
   /// What was rendered, in words.
   pub what: String,
}

impl Render {
   /// Opens the folder of a render.
   pub fn open(folder: &Path) -> Outcome<Self> {
      let summary = json::load(&folder.join(SUMMARY_FILE)).map_err(|problem| {
         StudioError::new(format!("{}: not a render folder ({problem})", folder.display()))
      })?;
      let name = folder.file_name().unwrap_or_default().to_string_lossy();
      Ok(Self {
         folder: folder.to_path_buf(),
         summary,
         what: name.into_owned(),
      })
   }

   /// A number of the summary.
   pub fn number(&self, name: &str) -> i64 {
      self.summary.integer(name).unwrap_or_default()
   }

   /// The file with the samples.
   pub fn wav_path(&self) -> PathBuf {
      self.folder.join(WAV_FILE)
   }

   /// The samples.
   pub fn wave(&self) -> Outcome<Wave> {
      wave_file::read(&self.wav_path())
   }

   /// The state in each frame.
   pub fn timeline(&self) -> Outcome<StateTimeline> {
      let path = self.folder.join(STATE_FILE);

      if !path.is_file() {
         refuse!("this render has no state (rendered with --no-state)");
      }

      StateTimeline::read(&path)
   }

   /// What it was, as text.
   pub fn lines(&self) -> Vec<String> {
      let shown = |name: &str| self.summary.get(name).map_or("None".to_string(), plain);
      let ending = |frame: &str, status: &str| {
         if self.summary.get(frame).is_some_and(Json::is_true) {
            format!("ends on frame {} (status {})", shown(frame), shown(status))
         } else {
            "did not end".to_string()
         }
      };
      let mut lines = vec![format!(
         "{}: {} frames, {}, {} Hz",
         self.what,
         shown("frames"),
         ending("end_frame", "status_end_frame"),
         shown("rate")
      )];

      if self.summary.has("then_end_frame") {
         let end = ending("then_end_frame", "then_status_end_frame");
         lines.push(format!("second sound: {end}"));
      }

      let hashes = ["l1", "l2", "l3", "l4"].map(|name| format!("{} {}", name.to_uppercase(), shown(name)));
      lines.push(hashes.join("  "));
      lines
   }
}
