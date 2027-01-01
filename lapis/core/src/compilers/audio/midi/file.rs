//! A MIDI file, read with the rules of its running status.

use super::events::{Event, Kind};
use crate::error::Outcome;
use crate::refuse;

/// Channels of a track.
pub const CHANNELS: u8 = 16;

/// Bit of a status byte.
const STATUS: u8 = 0x80;
/// The byte before a meta event.
const META: u8 = 0xFF;
/// The first status of the system.
const SYSTEM: u8 = 0xF0;

/// Kinds of a channel's events: the status byte's high half.
const NOTE_OFF: u8 = 0x8;
const NOTE_ON: u8 = 0x9;
const CONTROL: u8 = 0xB;
const PROGRAM: u8 = 0xC;
const PRESSURE: u8 = 0xD;
const BEND: u8 = 0xE;

/// Meta events.
const TEXTS: std::ops::RangeInclusive<u8> = 1..=7;
const END_OF_TRACK: u8 = 0x2F;
const TEMPO: u8 = 0x51;
const SIGNATURE: u8 = 0x58;

/// Bytes of the meta events with numbers.
const TEMPO_BYTES: usize = 3;
const SIGNATURE_BYTES: usize = 4;

/// Bytes of the header behind its name and length.
const HEADER_BYTES: u64 = 6;
/// Where the first track begins.
const FIRST_TRACK: usize = 14;
/// Set in a time division that counts frames instead of beats.
const FRAMES_DIVISION: i64 = 0x8000;

/// Ticks of a whole note.
pub const WHOLE: i64 = 96;
/// Ticks a whole note stays below, whatever the time signature.
const WHOLE_LIMIT: i64 = 0x10000;
/// A time signature's denominator is 2 to the power of less than this.
const EXPONENT_LIMIT: u8 = 16;

/// A file's header, and what every track shares.
pub struct File {
   /// Ticks of a quarter note in the file.
   pub division: i64,
   /// Where each track's events begin.
   pub tracks: Vec<usize>,
   /// The first track's labels, loops, tempos and time signatures, and its end.
   pub sequence: Vec<Event>,
}

/// What a status byte begins.
enum Status {
   /// An event of a channel, with a number of bytes.
   Channel(u8, usize),
   /// An event of the system.
   System,
   /// An event about the file.
   Meta,
}

/// Reads a file. A track's events may run past its chunk, as with the hardware's converter.
pub struct Reader<'a> {
   data: &'a [u8],
   at: usize,
   status: u8,
}

/// The loop or label a text means.
fn marker(text: &[u8]) -> Option<Kind> {
   match text {
      b"[" => Some(Kind::LoopBegin),
      b"][" => Some(Kind::LoopEndBegin),
      b"]" => Some(Kind::LoopEnd),
      b":" => Some(Kind::Label),
      _ => None,
   }
}

impl<'a> Reader<'a> {
   /// Reads a file from its begin.
   pub fn new(data: &'a [u8]) -> Self {
      Self {
         data,
         at: 0,
         status: 0,
      }
   }

   fn go_to(&mut self, at: usize) {
      self.at = at;
      self.status = 0;
   }

   fn byte(&mut self) -> Outcome<u8> {
      let Some(byte) = self.data.get(self.at) else {
         refuse!("unexpected end of file");
      };
      self.at += 1;
      Ok(*byte)
   }

   fn number(&mut self, bytes: usize) -> Outcome<u64> {
      (0..bytes).try_fold(0, |value, _| Ok(value << u8::BITS | u64::from(self.byte()?)))
   }

   /// A number of 7 bits a byte.
   fn length(&mut self) -> Outcome<i64> {
      const BITS: u32 = 7;
      let mut value: i64 = 0;

      loop {
         let byte = self.byte()?;
         // Numbers beyond any file stay large.
         value = value.saturating_mul(1 << BITS) | i64::from(byte & !STATUS);

         if byte & STATUS == 0 {
            return Ok(value);
         }
      }
   }

   fn skip(&mut self, bytes: usize) {
      self.at = self.at.saturating_add(bytes);
   }

   fn skip_block(&mut self) -> Outcome<()> {
      let length = self.length()?;
      self.skip(usize::try_from(length).unwrap_or(usize::MAX));
      Ok(())
   }

   fn next_status(&mut self) -> Outcome<Status> {
      let mut status = self.byte()?;

      if status < STATUS {
         self.at -= 1;
         status = self.status;
      }

      match status {
         META => {
            self.status = 0;
            Ok(Status::Meta)
         }
         SYSTEM.. => {
            self.status = 0;
            Ok(Status::System)
         }
         STATUS.. => {
            self.status = status;
            let bytes = if matches!(status >> 4, PROGRAM | PRESSURE) {
               1
            } else {
               2
            };
            Ok(Status::Channel(status, bytes))
         }
         _ => refuse!("invalid event (a data byte without running status)"),
      }
   }

   /// The first track's events that count for every track.
   fn sequence(&mut self, start: usize, factor: i64) -> Outcome<Vec<Event>> {
      self.go_to(start);
      let mut events = Vec::new();
      let (mut time, mut labels) = (0_i64, 0_u8);

      loop {
         time = time.saturating_add(self.length()?);
         match self.next_status()? {
            Status::Channel(_, bytes) => {
               self.skip(bytes);
               continue;
            }
            Status::System => {
               self.skip_block()?;
               continue;
            }
            Status::Meta => {}
         }

         let mut event = Event::new(time, Kind::End);

         match self.byte()? {
            meta if TEXTS.contains(&meta) => {
               let length = self.length()?;

               if length == 0 {
                  refuse!("failed to read event text");
               }

               let begin = self.at.min(self.data.len());
               self.skip(usize::try_from(length).unwrap_or(usize::MAX));
               let text = &self.data[begin..self.at.min(self.data.len())];

               let Some(kind) = marker(text) else {
                  continue;
               };

               event.kind = kind;
               event.first = labels;
               labels = labels.wrapping_add(1);
            }
            END_OF_TRACK => self.skip_block()?,
            TEMPO => {
               if self.length()? != TEMPO_BYTES as i64 {
                  refuse!("invalid tempo size");
               }

               event.kind = Kind::Tempo;
               event.second = self.number(TEMPO_BYTES)? as i64;
            }
            SIGNATURE => {
               if self.length()? != SIGNATURE_BYTES as i64 {
                  refuse!("invalid time signature size");
               }

               let (numerator, exponent) = (self.byte()?, self.byte()?);

               if exponent >= EXPONENT_LIMIT {
                  refuse!("invalid time signature denominator");
               }

               self.skip(SIGNATURE_BYTES - 2);
               event.kind = Kind::Signature;
               event.second = WHOLE * i64::from(numerator) * factor / (1 << exponent);

               if !(1..WHOLE_LIMIT).contains(&event.second) {
                  refuse!("invalid time signature");
               }
            }
            _ => {
               self.skip_block()?;
               continue;
            }
         }

         events.push(event);

         if event.kind == Kind::End {
            return Ok(events);
         }
      }
   }

   /// How long the note just read lasts: until its key is let go on its channel.
   fn note_length(&mut self, channel: u8, key: u8) -> Outcome<i64> {
      let (at, status) = (self.at, self.status);
      let mut length = 0_i64;

      loop {
         length = length.saturating_add(self.length()?);
         match self.next_status()? {
            Status::Channel(status, bytes) => {
               let is_note = matches!(status >> 4, NOTE_OFF | NOTE_ON);

               if status % CHANNELS != channel || !is_note {
                  self.skip(bytes);
                  continue;
               }

               let (own, velocity) = (self.byte()?, self.byte()?);

               if own == key && (status >> 4 == NOTE_OFF || velocity == 0) {
                  break;
               }
            }
            Status::System => self.skip_block()?,
            Status::Meta => {
               let meta = self.byte()?;
               self.skip_block()?;

               if meta == END_OF_TRACK {
                  refuse!("a note doesn't end");
               }
            }
         }
      }

      (self.at, self.status) = (at, status);
      Ok(length)
   }

   /// A channel's events of a track, up to its end, and whether a note among them sounds.
   pub fn track(&mut self, start: usize, channel: u8) -> Outcome<(Vec<Event>, bool)> {
      self.go_to(start);
      let mut events = Vec::new();
      let (mut time, mut has_notes) = (0_i64, false);

      loop {
         time = time.saturating_add(self.length()?);
         let (status, bytes) = match self.next_status()? {
            Status::Channel(status, bytes) => (status, bytes),
            Status::System => {
               self.skip_block()?;
               continue;
            }
            Status::Meta => {
               let meta = self.byte()?;
               self.skip_block()?;

               if meta == END_OF_TRACK {
                  events.push(Event::new(time, Kind::End));
                  return Ok((events, has_notes));
               }

               continue;
            }
         };

         let mut event = Event::new(time, Kind::Silent);

         match status >> 4 {
            _ if status % CHANNELS != channel => {
               self.skip(bytes);
               continue;
            }
            NOTE_ON => {
               let (key, velocity) = (self.byte()?, self.byte()?);

               if velocity != 0 {
                  let length = self.note_length(channel, key)?;
                  has_notes |= length > 0;
                  event = Event {
                     kind: Kind::Note,
                     key,
                     first: velocity,
                     second: length,
                     ..event
                  };
               }
            }
            CONTROL | BEND => {
               let is_control = status >> 4 == CONTROL;
               event.kind = if is_control { Kind::Controller } else { Kind::Bend };
               event.first = self.byte()?;
               event.second = self.byte()?.into();
            }
            PROGRAM => {
               event.kind = Kind::Program;
               event.first = self.byte()?;
            }
            _ => {
               self.skip(bytes);
               continue;
            }
         }

         events.push(event);
      }
   }
}

impl File {
   /// Reads the header, finds the tracks, and reads what they share.
   pub fn read(data: &[u8], factor: i64) -> Outcome<Self> {
      if !data.starts_with(b"MThd") {
         refuse!("not a MIDI file");
      }

      let mut reader = Reader::new(data);
      reader.go_to(4);

      if reader.number(4)? != HEADER_BYTES {
         refuse!("the MIDI header's length isn't 6");
      }

      let (format, count, division) = (reader.number(2)?, reader.number(2)?, reader.number(2)? as i64);

      if format > 1 {
         refuse!("unsupported MIDI format ({format})");
      }

      if division & FRAMES_DIVISION != 0 || division == 0 {
         refuse!("unsupported MIDI time division ({division})");
      }

      let mut tracks = Vec::new();
      let mut at = FIRST_TRACK;

      for _ in 0..count {
         if !data.get(at..).is_some_and(|rest| rest.starts_with(b"MTrk")) {
            refuse!("a track header doesn't start with MTrk");
         }

         reader.go_to(at + 4);
         let size = reader.number(4)? as usize;
         tracks.push(reader.at);
         at = reader.at + size;
      }

      let Some(first) = tracks.first() else {
         refuse!("no tracks");
      };
      let sequence = reader.sequence(*first, factor)?;
      Ok(Self {
         division,
         tracks,
         sequence,
      })
   }
}
