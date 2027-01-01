//! Times as ticks of the song, whole notes, held notes and the waits between events.

use super::events::{Event, HELD, Kind};
use super::file::WHOLE;
use super::options::{CLOCKS_PER_BEAT, Options};
use crate::compilers::audio::commands::LENGTHS;

/// Highest velocity, and the steps velocities are rounded up to.
const VELOCITY_MAX: u8 = 127;
const VELOCITY_STEP: u8 = 4;

/// The longest length a NOTE or WAIT has that is not above some ticks.
pub fn length_below(ticks: i64) -> i64 {
   let mut lengths = LENGTHS.iter().rev().map(|length| i64::from(*length));
   lengths.find(|length| *length <= ticks).unwrap_or_default()
}

/// A velocity, rounded up.
pub fn round_velocity(velocity: u8) -> u8 {
   velocity
      .div_ceil(VELOCITY_STEP)
      .saturating_mul(VELOCITY_STEP)
      .min(VELOCITY_MAX)
}

fn to_ticks(events: &mut [Event], division: i64, options: &Options) {
   let scale = |time: i64| {
      let wide = i128::from(CLOCKS_PER_BEAT * options.factor()) * i128::from(time) / i128::from(division);
      i64::try_from(wide).unwrap_or(i64::MAX)
   };

   for event in events {
      event.time = scale(event.time);

      if event.kind == Kind::Note {
         let length = scale(event.second).max(1);
         event.first = round_velocity(event.first);
         event.second = if options.is_exact || length >= WHOLE {
            length
         } else {
            length_below(length)
         };
      }
   }
}

/// Puts an event where each whole note begins. A time signature begins one, too.
fn with_whole_notes(events: &[Event], factor: i64, is_first: bool) -> Vec<Event> {
   let mut marked = Vec::with_capacity(events.len());
   let mut mark = Event {
      second: WHOLE * factor,
      ..Event::new(0, Kind::Signature)
   };

   for event in events {
      while mark.is_before(event) {
         marked.push(mark);
         mark.time += mark.second;
      }

      if event.kind == Kind::Signature {
         if is_first && event.second != mark.second {
            marked.push(Event {
               kind: Kind::OriginalSignature,
               ..*event
            });
         }

         mark.second = event.second;
         mark.time = event.time + mark.second;
      }

      marked.push(*event);
   }

   marked
}

/// Notes longer than any NOTE are held and let go.
fn with_held_notes(events: &[Event]) -> Vec<Event> {
   let mut held = Vec::with_capacity(events.len());

   for event in events {
      if event.kind != Kind::Note || event.second <= WHOLE {
         held.push(*event);
         continue;
      }

      held.push(Event {
         second: HELD,
         ..*event
      });
      held.push(Event {
         key: event.key,
         ..Event::new(event.time.saturating_add(event.second), Kind::Release)
      });
   }

   held
}

/// Splits the gaps between events into lengths a WAIT has.
fn with_splits(events: &[Event]) -> Vec<Event> {
   let mut split = Vec::with_capacity(events.len());
   let mut time = 0;

   for event in events {
      while event.time - time > WHOLE {
         time += WHOLE;
         split.push(Event::new(time, Kind::Split));
      }

      let gap = event.time - time;
      let length = length_below(gap);

      if length != gap {
         split.push(Event::new(time + length, Kind::Split));
      }

      time = event.time;
      split.push(*event);
   }

   split
}

/// Turns each time into the wait to the next event and numbers the whole notes. Gives the wait before the first.
fn to_waits(events: &mut [Event]) -> i64 {
   let first = events.first().map_or(0, |event| event.time);
   let mut count = 0;

   for at in 1..events.len() {
      let next = events[at].time;
      let event = &mut events[at - 1];

      if event.kind == Kind::End {
         break;
      }

      event.time = next - event.time;

      if event.kind == Kind::Signature {
         event.kind = Kind::WholeNote;
         event.second = count;
         count += 1;
      }
   }

   first
}

/// Makes a track's merged events ready to be written. Gives the wait before the first.
pub fn prepare(events: &mut Vec<Event>, division: i64, options: &Options, is_first: bool) -> i64 {
   to_ticks(events, division, options);
   let marked = with_whole_notes(events, options.factor(), is_first);
   let mut held = with_held_notes(&marked);
   held.sort_by_key(Event::order);
   *events = with_splits(&held);
   to_waits(events)
}
