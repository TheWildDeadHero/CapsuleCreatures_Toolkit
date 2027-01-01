//! The files of a render: the samples as a WAV file, what was mixed and written, and the driver's state.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::chip::PlayedFrame;
use super::driver::{Driver, rate_of};
use super::fine_mixer::FINENESS;
use super::run::{Ends, FrameTaker, Request, render};
use super::state::{Channel, Player, SAMPLE_CHANNELS, Track};
use super::table::Table;
use crate::audio::wave_file;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::Json;
use crate::refuse;

/// The samples.
pub const WAV_FILE: &str = "out.wav";
/// The driver's state, a line for each frame.
pub const STATE_FILE: &str = "state.jsonl";
/// Every byte written to the sound chip.
pub const TONES_FILE: &str = "tones.txt";
/// The mixed samples of each frame, right and then left.
pub const SEGMENTS_FILE: &str = "segments.bin";
/// What the render was.
pub const SUMMARY_FILE: &str = "summary.json";

/// The message of a render that was stopped.
pub const CANCELLED: &str = "cancelled";

/// Fades and changes a game makes, which renders never have.
const UNUSED: i64 = 0;

/// A file and the hash of what goes into it.
struct Stream {
   file: Option<(PathBuf, BufWriter<File>)>,
   hash: u64,
}

impl Stream {
   fn new(path: Option<PathBuf>) -> Outcome<Self> {
      const BASIS: u64 = 0xCBF2_9CE4_8422_2325;
      let file = match path {
         Some(path) => {
            let file =
               File::create(&path).map_err(|problem| StudioError::new(system_message(&problem, &path)))?;
            Some((path, BufWriter::new(file)))
         }
         None => None,
      };
      Ok(Self { file, hash: BASIS })
   }

   fn write(&mut self, bytes: &[u8]) -> Outcome<()> {
      const PRIME: u64 = 0x0100_0000_01B3;

      for byte in bytes {
         self.hash = (self.hash ^ u64::from(*byte)).wrapping_mul(PRIME);
      }

      self.on_file(|file| file.write_all(bytes))
   }

   fn on_file(&mut self, action: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>) -> Outcome<()> {
      match &mut self.file {
         Some((path, file)) => {
            action(file).map_err(|problem| StudioError::new(system_message(&problem, path)))
         }
         None => Ok(()),
      }
   }
}

/// Writes the frames of a render.
struct Files<'a> {
   is_stopped: &'a dyn Fn() -> bool,
   states: Option<Stream>,
   segments: Stream,
   tones: Stream,
   samples: Stream,
   sample_bytes: u32,
   samples_per_frame: usize,
   frames: u32,
}

impl FrameTaker for Files<'_> {
   fn take(&mut self, number: u32, driver: &Driver, played: &PlayedFrame) -> Outcome<()> {
      if (self.is_stopped)() {
         refuse!("{CANCELLED}");
      }

      let start = driver.segment * driver.frame_samples;

      for side in [&driver.right, &driver.left] {
         let mixed = &side[start..start + driver.frame_samples];
         let bytes: Vec<u8> = mixed.iter().map(|level| *level as u8).collect();
         self.segments.write(&bytes)?;
      }

      let mut lines = String::new();

      for (register, value) in &played.writes {
         let _ = writeln!(lines, "{number} {register:02x} {value:02x}");
      }

      self.tones.write(lines.as_bytes())?;
      let bytes: Vec<u8> = played
         .samples
         .iter()
         .flat_map(|sample| sample.to_le_bytes())
         .collect();
      self.samples.write(&bytes)?;
      self.sample_bytes += bytes.len() as u32;
      self.samples_per_frame = played.samples.len() / wave_file::SIDES;
      self.frames = number;

      if let Some(states) = &mut self.states {
         states.write(state_line(number, driver).as_bytes())?;
      }

      Ok(())
   }
}

/// Renders into a folder: every file, or all but the state, until it is stopped. Gives the summary.
pub fn render_files(
   table: &Table,
   request: &Request,
   folder: &Path,
   with_state: bool,
   is_stopped: &dyn Fn() -> bool,
) -> Outcome<Json> {
   let stream = |name: &str| Stream::new(Some(folder.join(name)));
   let mut files = Files {
      is_stopped,
      states: with_state.then(|| stream(STATE_FILE)).transpose()?,
      segments: stream(SEGMENTS_FILE)?,
      tones: stream(TONES_FILE)?,
      samples: stream(WAV_FILE)?,
      sample_bytes: 0,
      samples_per_frame: 0,
      frames: 0,
   };
   let frame_samples = Driver::new(table, false).frame_samples;
   let fineness = if request.is_fine { FINENESS as u32 } else { 1 };
   let rate = rate_of(frame_samples) * fineness;
   files
      .samples
      .on_file(|file| file.write_all(&wave_file::header(rate, 0)))?;

   let ends = render(table, request, &mut files)?;
   let header = wave_file::header(rate, files.sample_bytes);
   files.samples.on_file(|file| {
      file.seek(SeekFrom::Start(0))?;
      file.write_all(&header)
   })?;

   let summary = summary(&files, ends, rate, frame_samples);
   let mut streams = vec![&mut files.segments, &mut files.tones, &mut files.samples];
   streams.extend(files.states.as_mut());

   for stream in streams {
      stream.on_file(Write::flush)?;
   }

   let path = folder.join(SUMMARY_FILE);
   let text = summary_text(&summary);
   std::fs::write(&path, text).map_err(|problem| StudioError::new(system_message(&problem, &path)))?;
   Ok(summary)
}

fn summary(files: &Files<'_>, ends: Ends, rate: u32, frame_samples: usize) -> Json {
   const BASIS: &str = "cbf29ce484222325";
   let hash = |stream: &Stream| Json::from(format!("{:016x}", stream.hash));
   Json::object([
      ("frames", files.frames.into()),
      ("end_frame", ends.sound.frame.into()),
      ("status_end_frame", ends.sound.status_frame.into()),
      ("then_end_frame", ends.then.frame.into()),
      ("then_status_end_frame", ends.then.status_frame.into()),
      ("rate", rate.into()),
      ("samples_per_frame", frame_samples.into()),
      ("output_samples_per_frame", files.samples_per_frame.into()),
      ("l1", files.states.as_ref().map_or_else(|| BASIS.into(), hash)),
      ("l2", hash(&files.segments)),
      ("l3", hash(&files.tones)),
      ("l4", hash(&files.samples)),
   ])
}

/// The summary as the engine's renderer writes it, without spaces.
fn summary_text(summary: &Json) -> String {
   let entries = summary.as_object().into_iter().flatten();
   let entries: Vec<String> = entries
      .map(|(name, value)| match value {
         Json::Text(text) => format!("\"{name}\":\"{text}\""),
         other => format!("\"{name}\":{}", crate::json::number_text(other)),
      })
      .collect();
   format!("{{{}}}\n", entries.join(","))
}

/// Writes objects of numbers.
struct Line(String);

impl Line {
   fn fields(&mut self, fields: &[(&str, i64)]) {
      for (name, value) in fields {
         let comma = if self.0.ends_with('{') { "" } else { "," };
         let _ = write!(self.0, "{comma}\"{name}\":{value}");
      }
   }

   fn numbers(&mut self, name: &str, values: impl IntoIterator<Item = i64>) {
      let values: Vec<String> = values.into_iter().map(|value| value.to_string()).collect();
      let _ = write!(self.0, ",\"{name}\":[{}]", values.join(","));
   }

   fn list<T>(&mut self, name: &str, items: impl IntoIterator<Item = T>, write: impl Fn(&mut Self, T)) {
      let _ = write!(self.0, ",\"{name}\":[");

      for (index, item) in items.into_iter().enumerate() {
         self.0.push_str(if index == 0 { "{" } else { ",{" });
         write(self, item);
         self.0.push('}');
      }

      self.0.push(']');
   }
}

/// The driver's state after a frame, with the engine's names.
fn state_line(number: u32, driver: &Driver) -> String {
   let mut line = Line("{".to_string());
   line.fields(&[
      ("frame", number.into()),
      ("player_count", driver.player_count as i64),
      ("track_count", driver.track_count as i64),
      ("sampled_channels", driver.channel_count as i64),
      ("reverb", driver.reverb.into()),
      ("dma_counter", driver.frames_left.into()),
      ("segment", driver.segment as i64),
      ("master_volume", driver.master_volume.into()),
      ("mono", driver.is_mono.into()),
      ("envelope_clock", driver.tone_clock.into()),
   ]);
   line.numbers("var", driver.shared.iter().map(|byte| i64::from(*byte)));
   line.list("players", driver.active_players().enumerate(), write_player);
   line.list(
      "tracks",
      driver.tracks[..driver.track_count].iter().enumerate(),
      write_track,
   );
   line.list("channels", driver.active_channels(), write_channel);
   line.0.push_str("}\n");
   line.0
}

fn write_player(line: &mut Line, (index, player): (usize, &Player)) {
   line.fields(&[
      ("index", index as i64),
      ("status", player.status.into()),
      ("clock", player.clock.into()),
      ("sound", player.sound.into()),
      ("tempo_d", player.tempo.into()),
      ("tempo_u", player.tempo_scale.into()),
      ("tempo_i", player.tempo_step.into()),
      ("tempo_c", player.tempo_sum.into()),
      ("fade_oi", UNUSED),
      ("fade_oc", UNUSED),
      ("fade_ov", UNUSED),
      ("priority", player.priority.into()),
      ("track_count", player.track_count.into()),
      ("first_track", player.first_track.into()),
      ("start_check", player.has_start_check.into()),
   ]);
}

/// A channel's number, or the one for none.
fn channel_number(channel: Option<u8>) -> i64 {
   const NONE: i64 = 0xFF;
   channel.map_or(NONE, i64::from)
}

fn write_track(line: &mut Line, (index, track): (usize, &Track)) {
   line.fields(&[
      ("rank", index as i64 + 1),
      ("events", track.events.into()),
      ("start_offset", track.start_offset.into()),
      ("offset", track.offset.into()),
      ("hold", track.hold.into()),
      ("flags", track.flags.into()),
      ("wait", track.wait.into()),
      ("call_depth", track.call_depth.into()),
      ("repeat", track.repeat.into()),
      ("gate", track.gate.into()),
      ("key", track.key.into()),
      ("velocity", track.velocity.into()),
      ("running", track.running.into()),
      ("program", track.program.into()),
      ("voice_kind", track.voice.kind.into()),
      ("voice_key", track.voice.key.into()),
      ("key_m", track.key_added.into()),
      ("pit_m", track.fine_added.into()),
      ("key_shift", track.transpose.into()),
      ("key_shift_x", UNUSED),
      ("tune", track.tune.into()),
      ("pit_x", UNUSED),
      ("bend", track.bend.into()),
      ("bend_range", track.bend_range.into()),
      ("vol_mr", track.right.into()),
      ("vol_ml", track.left.into()),
      ("vol", track.volume.into()),
      ("vol_x", track.volume_scale.into()),
      ("pan", track.pan.into()),
      ("pan_x", UNUSED),
      ("mod_m", track.modulation.into()),
      ("mod", track.depth.into()),
      ("mod_type", track.modulated.into()),
      ("lfo_speed", track.wave_speed.into()),
      ("lfo_phase", track.wave_phase.into()),
      ("lfo_delay", track.wave_delay.into()),
      ("lfo_delay_count", track.wave_delay_left.into()),
      ("priority", track.priority.into()),
      ("echo_volume", track.echo_volume.into()),
      ("echo_length", track.echo_length.into()),
      ("channel", channel_number(track.channel)),
   ]);
   line.numbers("stack", track.stack.iter().map(|offset| i64::from(*offset)));
}

fn write_channel(line: &mut Line, (index, channel): (usize, &Channel)) {
   debug_assert!(index < SAMPLE_CHANNELS || channel.side_bits != 0);
   let [attack, decay, sustain, release] = channel.envelope.map(i64::from);
   line.fields(&[
      ("index", index as i64),
      ("frequency", channel.frequency.into()),
      ("position", channel.position.into()),
      ("count", channel.count.into()),
      ("fraction", channel.fraction.into()),
      ("status", channel.status.into()),
      ("kind", channel.kind.into()),
      ("track", channel.track.into()),
      ("key", channel.key.into()),
      ("midi_key", channel.note_key.into()),
      ("velocity", channel.velocity.into()),
      ("priority", channel.priority.into()),
      ("gate", channel.gate.into()),
      ("rhythm_pan", channel.drum_pan.into()),
      ("right", channel.right.into()),
      ("left", channel.left.into()),
      ("env", channel.level.into()),
      ("env_right", channel.level_right.into()),
      ("env_left", channel.level_left.into()),
      ("attack", attack),
      ("decay", decay),
      ("sustain", sustain),
      ("release", release),
      ("echo_volume", channel.echo_volume.into()),
      ("echo_length", channel.echo_length.into()),
      ("sustain_goal", channel.sustain_goal.into()),
      ("pan", channel.sides.into()),
      ("n4", channel.control.into()),
      ("length", channel.length.into()),
      ("sweep", channel.sweep.into()),
      ("next", channel_number(channel.next)),
   ]);
}
