//! MIDI files as songs of the engine, converted by the rules of the hardware's own converter.
//!
//! The first track's texts, tempos and time signatures go into every track. Each channel of each track that has notes
//! becomes a track of the song. Times become ticks, long notes are held and let go, and whole notes that repeat
//! become patterns.

mod compression;
mod events;
mod file;
mod options;
mod timing;
mod walk;
mod writer;

pub use options::{CLOCKS_PER_BEAT, Options};
pub use walk::{Step, TrackRun, frames_to_end, walk};

use super::assembler::MAX_TRACKS;
use super::checks::MAX_REVERB;
use super::commands::BYTE_MAX;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;
use events::Kind;
use file::{CHANNELS, File, Reader};
use writer::{TrackCode, TrackWriter};

/// Bytes a song has at most.
const MAX_BYTES: usize = 0x10000;

/// Ticks a track is followed for in a report.
const WALK_LIMIT: i64 = 1 << 20;

/// A converted song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
   /// Its name: the key is "song:" and this.
   pub name: String,
   /// The key of its instrument set.
   pub instruments: String,
   /// Its priority.
   pub priority: i64,
   /// Its reverb; nothing leaves the mixer's.
   pub reverb: Option<i64>,
   /// The commands of every track.
   pub data: Vec<u8>,
   /// Where each track begins.
   pub tracks: Vec<u32>,
   /// The MIDI track and channel each track comes from.
   pub sources: Vec<(usize, u8)>,
}

impl Song {
   /// Its entry in a manifest, in the compiled form.
   pub fn entry(&self, key: &str, file: &str) -> Json {
      Json::object([
         ("key", key.into()),
         ("instruments", self.instruments.as_str().into()),
         ("priority", self.priority.into()),
         ("reverb", self.reverb.into()),
         ("data", file.into()),
         ("tracks", Json::array(self.tracks.iter().copied())),
      ])
   }

   /// What each track does, alone.
   pub fn runs(&self) -> Outcome<Vec<TrackRun>> {
      let run = |start: &u32| walk(&self.data, i64::from(*start), WALK_LIMIT);
      self.tracks.iter().map(run).collect()
   }

   /// Each track's commands with their ticks.
   pub fn listing(&self) -> Outcome<String> {
      let mut lines = Vec::new();

      for (number, (run, (track, channel))) in self.runs()?.iter().zip(&self.sources).enumerate() {
         lines.push(format!("track {number} (MIDI track {track}, channel {channel}):"));
         let steps = run.steps.iter();
         lines.extend(steps.map(|step| format!("   {:6} @{:05} {}", step.tick, step.offset, step.text())));
         lines.push(match (run.end_tick, run.jump_back) {
            (Some(end), _) => format!("   end {end}"),
            (None, Some((tick, target))) => format!("   loops at {tick} to @{target}"),
            (None, None) => "   loops at None to @None".to_string(),
         });
      }

      Ok(lines.join("\n") + "\n")
   }
}

/// Lays the tracks out one behind the other and points their jumps.
fn join(codes: &[TrackCode]) -> Outcome<(Vec<u8>, Vec<u32>)> {
   let mut data = Vec::new();
   let mut tracks = Vec::new();

   for (number, code) in (1..).zip(codes) {
      let base = data.len();
      tracks.push(base as u32);
      data.extend(&code.bytes);

      for (at, label) in &code.jumps {
         let Some(target) = code.labels.get(label) else {
            refuse!("track {number}: undefined label {label}");
         };
         let at = base + at;
         // A song too long for its jumps is refused below.
         data[at..at + 2].copy_from_slice(&((base + target) as u16).to_le_bytes());
      }
   }

   if data.len() > MAX_BYTES {
      refuse!("{} bytes of song data (at most {MAX_BYTES})", data.len());
   }

   Ok((data, tracks))
}

/// Converts a MIDI file. The name counts when the options give none.
pub fn convert(data: &[u8], options: &Options, name: &str) -> Outcome<Song> {
   let is_byte = |value: &i64| (0..=BYTE_MAX).contains(value);

   if !is_byte(&options.priority) || !is_byte(&options.volume) {
      refuse!("priority and volume must be 0-255");
   }

   if options
      .reverb
      .is_some_and(|reverb| !(0..=MAX_REVERB).contains(&reverb))
   {
      refuse!("reverb must be 0-{MAX_REVERB}");
   }

   let file = File::read(data, options.factor())?;
   let mut reader = Reader::new(data);
   let mut sequence = file.sequence;
   let mut writer = TrackWriter::new(options);
   let mut codes = Vec::new();
   let mut sources = Vec::new();

   for (number, start) in file.tracks.iter().enumerate() {
      for channel in 0..CHANNELS {
         let (events, has_notes) = reader.track(*start, channel)?;

         if !has_notes {
            continue;
         }

         let is_first = codes.is_empty();
         let mut merged = events::merge(events, &sequence);

         if is_first {
            // Only the first track sets the tempo.
            sequence.retain(|event| event.kind != Kind::Tempo);
         }

         let first_wait = timing::prepare(&mut merged, file.division, options, is_first);

         if options.is_compressed {
            compression::mark_patterns(&mut merged);
         }

         codes.push(writer.track(&merged, first_wait)?);
         sources.push((number, channel));
      }
   }

   if codes.len() > MAX_TRACKS {
      refuse!("{} tracks (at most {MAX_TRACKS})", codes.len());
   }

   let (data, tracks) = join(&codes)?;
   Ok(Song {
      name: options.name.clone().unwrap_or_else(|| name.to_string()),
      instruments: options.instruments.clone(),
      priority: options.priority,
      reverb: options.reverb,
      data,
      tracks,
      sources,
   })
}
