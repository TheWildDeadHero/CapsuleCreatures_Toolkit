//! Whole notes that repeat: the first is written once, and the others call it.

use super::events::{Event, HELD, Kind};
use super::timing::length_below;

/// The score a whole note needs to be worth a pattern.
const WORTH: u32 = 6;

/// Set in the number of a whole note others call.
pub const PATTERN_FLAG: i64 = 0x8000_0000;

/// What the first note of a whole note is compared with.
const FIRST_VELOCITY: u8 = 0x80;
const FIRST_KEY: u8 = 0x40;
/// No length.
const NO_LENGTH: i64 = i64::MIN;

/// How much a whole note writes: what changes from event to event.
fn score(events: &[Event], start: usize) -> u32 {
   let begin = events[start];
   let mut total = u32::from(begin.time > 0);
   let (mut last_first, mut last_kind) = (begin.first, begin.kind);
   let (mut velocity, mut key, mut length) = (FIRST_VELOCITY, FIRST_KEY, NO_LENGTH);

   for event in events[start + 1..]
      .iter()
      .take_while(|event| !event.kind.is_boundary())
   {
      if event.kind == Kind::Note {
         let own = if event.second < 0 {
            HELD
         } else {
            length_below(event.second)
         };
         let changes = [
            event.key != key,
            event.first != velocity,
            own != length,
            event.second < 0 || event.second != own,
         ];
         (key, velocity, length) = (event.key, event.first, own);
         total += (changes.iter().filter(|changed| **changed).count() as u32).max(1);
      } else {
         length = NO_LENGTH;
         let is_same =
            event.kind == last_kind && (event.kind != Kind::Controller || event.first == last_first);
         total += if is_same { 1 } else { 2 };
      }

      (last_first, last_kind) = (event.first, event.kind);
      total += u32::from(event.time != 0);
   }

   total
}

/// Whether a later whole note repeats another.
fn is_repeated(events: &[Event], first: usize, other: usize) -> bool {
   let begin = |at: usize| (events[at].kind, events[at].key, events[at].first, events[at].time);

   if begin(first) != begin(other) {
      return false;
   }

   // The event behind the begin counts even when it is the next whole note.
   for step in 1.. {
      if events.get(first + step) != events.get(other + step) || other + step >= events.len() {
         return false;
      }

      if events[first + step + 1].kind.is_boundary() {
         return events
            .get(other + step + 1)
            .is_some_and(|event| event.kind.is_boundary());
      }
   }

   false
}

/// Finds the whole notes that repeat and makes them patterns.
pub fn mark_patterns(events: &mut [Event]) {
   // Notes let go after the track's end stand behind it.
   let end = events
      .iter()
      .position(|event| event.kind == Kind::End)
      .unwrap_or(events.len());

   for first in 0..end {
      if events[first].kind != Kind::WholeNote || score(events, first) < WORTH {
         continue;
      }

      for other in first + 1..end {
         if events[other].kind == Kind::WholeNote && is_repeated(events, first, other) {
            events[other].kind = Kind::Pattern;
            events[other].second = events[first].second & (PATTERN_FLAG - 1);
            events[first].second |= PATTERN_FLAG;
         }
      }
   }
}
