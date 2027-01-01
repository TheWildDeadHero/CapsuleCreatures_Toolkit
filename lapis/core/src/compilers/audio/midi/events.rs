//! The events of a track and their order.

/// What an event is. The numbers are the order of events at the same time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
   /// A note that sounds no more; it only ends a pattern.
   Silent = 0x00,
   /// A held note is let go.
   Release = 0x01,
   /// A place to jump to.
   Label = 0x11,
   /// The loop's end.
   LoopEnd = 0x12,
   /// The loop's end where another begins.
   LoopEndBegin = 0x13,
   /// The loop's begin.
   LoopBegin = 0x14,
   /// A time signature that changed the length of a whole note.
   OriginalSignature = 0x15,
   /// A whole note begins.
   WholeNote = 0x16,
   /// A whole note that repeats another.
   Pattern = 0x17,
   /// A time signature.
   Signature = 0x18,
   /// A tempo.
   Tempo = 0x19,
   /// Another voice.
   Program = 0x21,
   /// A controller's value.
   Controller = 0x22,
   /// The pitch bends.
   Bend = 0x23,
   /// A note.
   Note = 0x40,
   /// A gap goes on.
   Split = 0xFE,
   /// The track ends.
   End = 0xFF,
}

impl Kind {
   /// Whether a pattern ends before it.
   pub fn is_boundary(self) -> bool {
      self == Self::End || self <= Self::Pattern
   }
}

/// The length of a note that is held until its [`Kind::Release`].
pub const HELD: i64 = -1;

/// An event of a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
   /// When it is, or later the wait behind it.
   pub time: i64,
   /// What it is.
   pub kind: Kind,
   /// A note's key.
   pub key: u8,
   /// A velocity, a controller's number, a program or a label's number.
   pub first: u8,
   /// A length, a value, a tempo or a whole note's number.
   pub second: i64,
}

impl Event {
   /// An event that only has a time.
   pub fn new(time: i64, kind: Kind) -> Self {
      Self {
         time,
         kind,
         key: 0,
         first: 0,
         second: 0,
      }
   }

   /// What events are ordered by: their time, their kind (notes after their keys), and the keys let go.
   pub fn order(&self) -> (i64, u16, u8) {
      let raised = if self.kind == Kind::Note { self.key } else { 0 };
      let released = if self.kind == Kind::Release { self.key } else { 0 };
      (self.time, self.kind as u16 + u16::from(raised), released)
   }

   /// Whether it comes before another.
   pub fn is_before(&self, other: &Self) -> bool {
      self.order() < other.order()
   }
}

/// Merges a track with the first track's events, which come first where both are the same. Both end with
/// [`Kind::End`]; the later one counts.
pub fn merge(track: Vec<Event>, sequence: &[Event]) -> Vec<Event> {
   let mut merged = Vec::with_capacity(track.len() + sequence.len());
   let mut own = track.into_iter().peekable();
   let mut shared = sequence.iter().copied().peekable();
   let is_open = |event: &&Event| event.kind != Kind::End;

   loop {
      let next = match (own.peek().filter(is_open), shared.peek().filter(is_open)) {
         (Some(a), Some(b)) if a.is_before(b) => own.next(),
         (_, Some(_)) => shared.next(),
         (Some(_), None) => own.next(),
         (None, None) => break,
      };
      merged.extend(next);
   }

   let ends = [own.next(), shared.next()];
   merged.extend(match ends {
      [Some(own), Some(shared)] => Some(if own.is_before(&shared) { shared } else { own }),
      [own, shared] => own.or(shared),
   });
   merged
}
