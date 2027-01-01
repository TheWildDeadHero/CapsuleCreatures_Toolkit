//! How loud a voice is while a note is held and after it, a frame at a time.

use crate::compilers::audio::checks::whole_of;
use crate::compilers::audio::voices::TONE_KINDS;
use crate::json::Json;

/// The full level of a sample.
pub const SAMPLE_FULL: i64 = 255;

/// The full level of a tone.
pub const TONE_FULL: i64 = 15;

/// Frames shown after the note is let go, at most.
const LONGEST_TAIL: i64 = 240;

/// Attack, decay, sustain and release of a voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Envelope {
   /// How fast it gets loud.
   pub attack: i64,
   /// How fast it falls to what it holds.
   pub decay: i64,
   /// What it holds.
   pub sustain: i64,
   /// How fast it ends.
   pub release: i64,
   /// Whether it is that of a tone channel.
   pub is_tone: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
   Attack,
   Decay,
   Sustain,
   Release,
}

impl Envelope {
   /// The envelope of a voice.
   pub fn of(voice: &Json) -> Self {
      let number = |field| whole_of(voice.get(field)).unwrap_or_default();
      Self {
         attack: number("attack"),
         decay: number("decay"),
         sustain: number("sustain"),
         release: number("release"),
         is_tone: voice.text("kind").is_some_and(|kind| TONE_KINDS.contains(&kind)),
      }
   }

   /// Its full level.
   pub fn full(&self) -> i64 {
      if self.is_tone { TONE_FULL } else { SAMPLE_FULL }
   }

   /// The level of each frame of a note held for some frames, until it is silent.
   pub fn levels(&self, held: i64) -> Vec<i64> {
      if self.is_tone {
         self.tone_levels(held)
      } else {
         self.sample_levels(held)
      }
   }

   fn sample_levels(&self, held: i64) -> Vec<i64> {
      // The factors are 256ths.
      let scaled = |level: i64, factor: i64| (level * factor) >> u8::BITS;
      let mut level = self.attack.min(SAMPLE_FULL);
      let mut phase = if self.attack >= SAMPLE_FULL {
         Phase::Decay
      } else {
         Phase::Attack
      };
      let mut levels = vec![level];

      for frame in 1..held + LONGEST_TAIL {
         match phase {
            _ if frame >= held => level = scaled(level, self.release),
            Phase::Attack => {
               level = (level + self.attack).min(SAMPLE_FULL);

               if level >= SAMPLE_FULL {
                  phase = Phase::Decay;
               }
            }
            Phase::Decay => {
               level = scaled(level, self.decay);

               if level <= self.sustain {
                  level = self.sustain;
                  phase = Phase::Sustain;
               }
            }
            Phase::Sustain | Phase::Release => {}
         }

         levels.push(level);

         if level == 0 {
            break;
         }
      }

      levels
   }

   /// A tone changes by one level each time a counter runs out; one that starts at 0 does all at once.
   fn tone_levels(&self, held: i64) -> Vec<i64> {
      let kept = (TONE_FULL * self.sustain + TONE_FULL) >> 4;
      let after_attack = if self.decay == 0 {
         (kept, Phase::Sustain)
      } else {
         (TONE_FULL, Phase::Decay)
      };
      let (mut level, mut phase) = if self.attack != 0 {
         (0, Phase::Attack)
      } else {
         after_attack
      };
      let mut counter = self.attack;
      let mut levels = vec![level];

      for frame in 1..held + LONGEST_TAIL {
         if frame >= held {
            counter = if phase == Phase::Release {
               counter
            } else {
               self.release
            } - 1;
            phase = Phase::Release;

            if self.release == 0 {
               level = 0;
            } else if counter <= 0 {
               level = (level - 1).max(0);
               counter = self.release;
            }

            levels.push(level);

            if level == 0 {
               break;
            }

            continue;
         }

         counter -= 1;

         match phase {
            Phase::Attack if counter <= 0 => {
               level += 1;
               counter = self.attack;

               if level >= TONE_FULL {
                  (level, phase) = after_attack;
                  counter = self.decay;
               }
            }
            Phase::Decay if counter <= 0 => {
               level -= 1;
               counter = self.decay;

               if level <= kept {
                  (level, phase) = (kept, Phase::Sustain);
               }
            }
            _ => {}
         }

         levels.push(level);
      }

      levels
   }
}
