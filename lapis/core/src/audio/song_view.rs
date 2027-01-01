//! A song as players and viewers show it: the notes of its tracks, its tempo, and when it ends.
//!
//! Ticks become frames as the sequencer does it: a frame adds the tempo to a counter, and a tick runs for every 150
//! in it.

use crate::compilers::audio::Assembled;
use crate::compilers::audio::commands::{self, COMMAND_FIRST, is_note, is_running, ticks_of};
use crate::compilers::audio::decoder::decode;
use crate::compilers::audio::midi::{Step, walk};
use crate::compilers::audio::wav_sample::BASE_KEY;
use crate::error::Outcome;
use crate::refuse;

/// The counter's value that runs a tick.
const TICK: i64 = 150;

/// What a frame adds before the first TEMPO.
const START_TEMPO: i64 = 150;

/// TEMPO's argument times this is what a frame adds.
const TEMPO_FACTOR: i64 = 2;

/// Frames of the hardware's display in a second.
const FRAMES_PER_SECOND: f64 = 59.7275;

/// Ticks of a beat.
pub const TICKS_PER_BEAT: i64 = 24;

/// Ticks a track is followed for: one that neither ended nor jumped back by then runs on.
pub const WALK_LIMIT: i64 = 1 << 16;

/// The frame of a render a song's first tick runs in: the first is empty.
pub const FIRST_RENDER_FRAME: i64 = 2;

/// Bytes a song can have: its jumps are 16 bits.
const MAX_BYTES: usize = 0x10000;

/// A note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
   /// Its track.
   pub track: usize,
   /// The tick it starts at.
   pub tick: i64,
   /// Ticks it sounds.
   pub length: i64,
   /// Its key as the song has it.
   pub key: i64,
   /// The key it plays, after the track's TRANSPOSE.
   pub played: i64,
   /// How hard it is hit.
   pub velocity: i64,
   /// The track's voice; nothing before its first PROGRAM.
   pub program: Option<i64>,
   /// Whether it lasts until it is let go.
   pub is_held: bool,
   /// Where its command is.
   pub offset: usize,
}

/// How a track goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
   /// It ends at a tick.
   End(i64),
   /// It jumps back at a tick, to an offset.
   Loop(i64, i64),
   /// It does neither for as long as it was followed.
   RunsOn,
   /// It cannot be followed.
   Broken(String),
}

/// A track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackView {
   /// Its number.
   pub index: usize,
   /// Where it starts in the song.
   pub start: i64,
   /// The commands it runs until it ends or jumps back.
   pub steps: Vec<Step>,
   /// Its notes.
   pub notes: Vec<Note>,
   /// How it goes on.
   pub ending: Ending,
   /// The voices it uses, in the order it begins to.
   pub programs: Vec<i64>,
}

/// A TEMPO command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempoChange {
   /// The tick it runs at.
   pub tick: i64,
   /// Its track.
   pub track: usize,
   /// Beats in a minute.
   pub beats: i64,
}

/// A song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongView {
   /// Its commands.
   pub code: Assembled,
   /// Its tracks.
   pub tracks: Vec<TrackView>,
   /// Its changes of tempo, by their ticks.
   pub tempo: Vec<TempoChange>,
   /// The frame each tick runs in; the first is 1.
   tick_frames: Vec<i64>,
}

/// The step a REPEAT without an end jumps back at: that is where its track loops.
fn endless_repeat(steps: &[Step]) -> Option<usize> {
   steps.iter().position(|step| {
      step.command == commands::REPEAT
         && matches!(step.arguments[..], [0, target, ..] if target <= step.offset as i64)
   })
}

/// Follows a track and finds its notes.
fn track_view(data: &[u8], index: usize, start: i64) -> TrackView {
   let mut view = TrackView {
      index,
      start,
      steps: Vec::new(),
      notes: Vec::new(),
      ending: Ending::RunsOn,
      programs: Vec::new(),
   };

   match walk(data, start, WALK_LIMIT) {
      Ok(run) => {
         view.steps = run.steps;

         if let Some(tick) = run.end_tick {
            view.ending = Ending::End(tick);
         } else if let Some((tick, target)) = run.jump_back {
            view.ending = Ending::Loop(tick, target);
         } else if let Some(place) = endless_repeat(&view.steps) {
            view.ending = Ending::Loop(view.steps[place].tick, view.steps[place].arguments[1]);
            view.steps.truncate(place + 1);
         }
      }
      Err(problem) => {
         view.ending = Ending::Broken(problem.to_string());
         return view;
      }
   }

   view.find_notes();
   view
}

impl TrackView {
   /// The tick it ends or jumps back at.
   pub fn last_tick(&self) -> i64 {
      match self.ending {
         Ending::End(tick) | Ending::Loop(tick, _) => tick,
         Ending::RunsOn => WALK_LIMIT,
         Ending::Broken(_) => 0,
      }
   }

   fn find_notes(&mut self) {
      let (mut key, mut velocity, mut transpose) = (BASE_KEY, 0, 0);
      let mut program = None;
      let mut held: Vec<usize> = Vec::new();

      for step in &self.steps {
         let argument = |place: usize| step.arguments.get(place).copied();

         match step.command {
            command if is_note(command) => {
               key = argument(0).unwrap_or(key);
               velocity = argument(1).unwrap_or(velocity);
               let ticks = i64::from(ticks_of(command));
               let is_held = ticks == 0;

               if is_held {
                  held.push(self.notes.len());
               }

               self.notes.push(Note {
                  track: self.index,
                  tick: step.tick,
                  length: ticks + argument(2).unwrap_or(0),
                  key,
                  played: key + transpose,
                  velocity,
                  program,
                  is_held,
                  offset: step.offset,
               });
            }
            commands::NOTE_OFF => {
               key = argument(0).unwrap_or(key);

               if let Some(place) = held.iter().position(|note| self.notes[*note].key == key) {
                  let note = &mut self.notes[held.remove(place)];
                  note.length = step.tick - note.tick;
               }
            }
            commands::PROGRAM => {
               program = argument(0).or(program);

               if let Some(number) = program
                  && !self.programs.contains(&number)
               {
                  self.programs.push(number);
               }
            }
            commands::TRANSPOSE => transpose = argument(0).map_or(transpose, |keys| i64::from(keys as i8)),
            _ => {}
         }
      }

      // What is still held sounds until the track ends or jumps back.
      let last = self.last_tick();

      for note in held {
         let note = &mut self.notes[note];
         note.length = (last - note.tick).max(1);
      }
   }
}

/// The frame each tick up to the last runs in; fewer when the tempo becomes 0.
fn tick_frames(tempo: &[TempoChange], last: i64) -> Vec<i64> {
   let mut frames = Vec::new();
   let mut changes = tempo.iter().peekable();
   let (mut rate, mut counter, mut tick, mut frame) = (START_TEMPO, 0, 0, 0);

   while tick <= last {
      frame += 1;
      counter += rate;

      while counter >= TICK && tick <= last {
         counter -= TICK;

         while let Some(change) = changes.next_if(|change| change.tick <= tick) {
            rate = change.beats * TEMPO_FACTOR;
         }

         frames.push(frame);
         tick += 1;
      }

      if rate == 0 && counter < TICK {
         break;
      }
   }

   frames
}

/// Frames as seconds of the hardware's display.
pub fn seconds(frames: i64) -> f64 {
   frames as f64 / FRAMES_PER_SECOND
}

impl SongView {
   /// Follows a song's tracks.
   pub fn of(code: Assembled) -> Self {
      let starts = code.tracks.iter().enumerate();
      let tracks: Vec<TrackView> = starts
         .map(|(index, start)| track_view(&code.data, index, *start))
         .collect();
      let mut tempo: Vec<TempoChange> = Vec::new();

      for track in &tracks {
         let steps = track.steps.iter().filter(|step| step.command == commands::TEMPO);
         tempo.extend(steps.filter_map(|step| {
            Some(TempoChange {
               tick: step.tick,
               track: track.index,
               beats: *step.arguments.first()?,
            })
         }));
      }

      tempo.sort_by_key(|change| (change.tick, change.track));
      let mut view = Self {
         code,
         tracks,
         tempo,
         tick_frames: Vec::new(),
      };
      view.tick_frames = tick_frames(&view.tempo, view.length());
      view
   }

   /// Ticks a viewer shows: until everything ended or jumped back.
   pub fn length(&self) -> i64 {
      let ends = self.tracks.iter().map(|track| match track.ending {
         Ending::End(tick) | Ending::Loop(tick, _) => tick,
         _ => 0,
      });
      let notes = self.tracks.iter().flat_map(|track| &track.notes);
      ends
         .chain(notes.map(|note| note.tick + note.length))
         .fold(0, i64::max)
   }

   /// Whether it plays until it is stopped.
   pub fn is_endless(&self) -> bool {
      let mut endings = self.tracks.iter().map(|track| &track.ending);
      endings.any(|ending| matches!(ending, Ending::Loop(..) | Ending::RunsOn))
   }

   /// The frame its last track ends in; nothing when one does not.
   pub fn end_frame(&self) -> Option<i64> {
      let mut last = 0;

      for track in &self.tracks {
         let Ending::End(tick) = track.ending else {
            return None;
         };
         last = last.max(tick);
      }

      if self.tracks.is_empty() {
         return Some(1);
      }

      self.tick_frames.get(last as usize).copied()
   }

   /// The frame a tick runs in.
   pub fn frame_of(&self, tick: i64) -> i64 {
      let last = self.tick_frames.len().saturating_sub(1);
      let place = usize::try_from(tick).unwrap_or(0).min(last);
      self.tick_frames.get(place).copied().unwrap_or(1)
   }

   /// The last tick that ran by a frame.
   pub fn tick_at(&self, frame: i64) -> i64 {
      let ran = self.tick_frames.partition_point(|own| *own <= frame);
      ran.saturating_sub(1) as i64
   }

   /// A track's commands with their ticks, jumps and calls followed.
   pub fn listing(&self, track: usize) -> Vec<String> {
      let track = &self.tracks[track];
      let steps = track.steps.iter();
      let mut lines: Vec<String> = steps
         .map(|step| format!("{:7} @{:05} {}", step.tick, step.offset, step.text()))
         .collect();
      lines.push(match &track.ending {
         Ending::Broken(problem) => format!("error: {problem}"),
         Ending::End(tick) => format!("{tick:7} end"),
         Ending::Loop(tick, target) => format!("{tick:7} loops to @{target:05}"),
         Ending::RunsOn => {
            format!("{WALK_LIMIT:7} runs on (no END and no jump back within {WALK_LIMIT} ticks)")
         }
      });
      lines
   }
}

/// How many bytes behind a command its jump's target is.
fn target_place(command: u8) -> Option<usize> {
   match command {
      commands::JUMP | commands::CALL => Some(1),
      commands::REPEAT => Some(2),
      commands::VAR => Some(4),
      _ => None,
   }
}

/// The song with some tracks silent. They run a copy of the commands whose volumes are 0, so they keep their time and
/// still take channels.
pub fn muted(code: &Assembled, muted: &[usize]) -> Outcome<Assembled> {
   if !muted.iter().any(|track| *track < code.tracks.len()) {
      return Ok(code.clone());
   }

   let length = code.data.len();

   if length + length > MAX_BYTES {
      refuse!("the song's {length} bytes are too many to mute a track (the copy passes 64 KiB)");
   }

   let mut copy = code.data.clone();
   let mut running = None;

   for decoded in decode(&code.data) {
      let first = code.data[decoded.at];
      let (command, argument) = if first >= COMMAND_FIRST {
         if is_running(first) {
            running = Some(first);
         }

         (Some(first), decoded.at + 1)
      } else {
         (running, decoded.at)
      };

      if command == Some(commands::VOLUME) && argument < length && decoded.problem.is_none() {
         copy[argument] = 0;
      }

      if let (Some(target), Some(place)) = (decoded.target, target_place(first)) {
         let at = decoded.at + place;
         let moved = (usize::from(target) + length) as u16;
         copy[at..at + size_of::<u16>()].copy_from_slice(&moved.to_le_bytes());
      }
   }

   let tracks = code.tracks.iter().enumerate();
   let start = |(number, start): (usize, &i64)| {
      if muted.contains(&number) {
         start + length as i64
      } else {
         *start
      }
   };
   Ok(Assembled {
      tracks: tracks.map(start).collect(),
      data: [code.data.as_slice(), &copy].concat(),
   })
}

/// The tracks that are silent: all but the solo ones when there are any, and the muted ones.
pub fn silent_tracks(count: usize, solo: &[usize], muted: &[usize]) -> Vec<usize> {
   (0..count)
      .filter(|track| muted.contains(track) || (!solo.is_empty() && !solo.contains(track)))
      .collect()
}
