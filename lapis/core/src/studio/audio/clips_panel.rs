//! The clips of the saved table, played with the numbers a game gives.

use std::path::PathBuf;

use super::desk::{Desk, column, page, row};
use super::render_bar::{BarDeed, BarNews, RenderBar};
use crate::audio::renders::ClipOptions;
use crate::audio::voices::voice_line;
use crate::audio::{AudioManifest, Kind};
use crate::compilers::audio::commands::BYTE_MAX;
use crate::json::plain;
use crate::studio::form::{Element, Input, Row};
use crate::studio::page::{Answer, SoundChange};

/// What the numbers' ids begin with.
const NUMBER: &str = "clip.";

/// The numbers: the name, the lowest and the highest.
const NUMBERS: [(&str, i64, i64); 7] = [
   ("volume", 0, i8::MAX as i64),
   ("pan", -64, 63),
   ("pitch", i16::MIN as i64, i16::MAX as i64),
   ("hold", 0, u16::MAX as i64),
   ("release", 0, BYTE_MAX),
   ("chorus", 0, BYTE_MAX),
   ("priority", 0, BYTE_MAX),
];

/// The page.
pub struct ClipsPanel {
   clips: Vec<String>,
   chosen: usize,
   options: ClipOptions,
   bar: RenderBar,
}

impl Default for ClipsPanel {
   fn default() -> Self {
      Self {
         clips: Vec::new(),
         chosen: 0,
         options: ClipOptions::default(),
         bar: RenderBar::new("clip_bar", "Play clip"),
      }
   }
}

fn number<'a>(options: &'a mut ClipOptions, name: &str) -> Option<&'a mut i64> {
   Some(match name {
      "volume" => &mut options.volume,
      "pan" => &mut options.pan,
      "pitch" => &mut options.pitch,
      "hold" => &mut options.hold,
      "release" => &mut options.release,
      "chorus" => &mut options.chorus,
      "priority" => &mut options.priority,
      _ => return None,
   })
}

impl ClipsPanel {
   /// Follows the manifest.
   pub fn refresh(&mut self, audio: &AudioManifest) {
      let data = audio.document.data();
      let clips = data.entries(Kind::Clip.section()).iter().enumerate();
      let clips = clips.map(|(at, clip)| {
         let how = match clip.get("reverse_of") {
            Some(other) => format!("reverse of {}", plain(other)),
            None => voice_line(clip.get("voice")),
         };
         format!(
            "{at}: {}  {how}",
            clip.get("key").map_or("None".to_string(), plain)
         )
      });
      self.clips = clips.collect();

      if self.chosen >= self.clips.len() {
         self.chosen = 0;
      }
   }

   /// The page's form.
   pub fn form(&self) -> Element {
      let rows = self.clips.iter().enumerate();
      let rows = rows.map(|(at, clip)| Row::new(at.to_string(), [clip.as_str()]));
      let mut options = self.options;
      let numbers = NUMBERS.iter().filter_map(|(name, first, last)| {
         let value = *number(&mut options, name)?;
         Some(Element::number(
            format!("{NUMBER}{name}"),
            *name,
            value,
            *first,
            *last,
         ))
      });
      page(
         "clips_page",
         "Clips",
         vec![
            Element::heading("clips_title", "Clips (the saved table)"),
            row(
               "clips_row",
               vec![
                  Element::rows("clips", self.chosen.to_string(), rows.collect()).growing(),
                  column("clip_numbers", numbers.collect()),
               ],
            ),
            self.bar.form(Vec::new()),
         ],
      )
   }

   fn render(&mut self, desk: &Desk) {
      if self.chosen < self.clips.len() {
         let options = self.bar.options();
         let job = desk
            .audio
            .clip_job(self.chosen as i64, &self.options, &options, &|_, _| {});
         self.bar.start(job, &format!("clip {}", self.chosen), false);
      }
   }

   /// Takes what the user did. Tells whether it was for the page.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      match self.bar.input(desk, id, input) {
         BarDeed::NotMine => {}
         BarDeed::Done => return true,
         BarDeed::Render => {
            self.render(desk);
            return true;
         }
      }

      if id == "clips" {
         let row = input.text().and_then(|row| row.parse().ok());
         self.chosen = row.unwrap_or(self.chosen);
         return true;
      }

      let Some(name) = id.strip_prefix(NUMBER) else {
         return false;
      };
      let limits = NUMBERS.iter().find(|(own, ..)| *own == name);

      if let (Some((_, first, last)), Some(value), Some(own)) =
         (limits, input.number(), number(&mut self.options, name))
      {
         *own = value.clamp(*first, *last);
      }

      true
   }

   /// Takes the answer to a question. Tells whether it was the page's.
   pub fn answer(&mut self, id: &str, answer: &Answer) -> bool {
      self.bar.answer(id, answer)
   }

   /// Whether something renders or plays.
   pub fn is_moving(&self) -> bool {
      self.bar.is_moving()
   }

   /// Time passed.
   pub fn tick(&mut self, now: u64) -> BarNews {
      self.bar.tick(now)
   }

   /// Stops the playing.
   pub fn stop(&mut self) {
      self.bar.stop();
   }

   /// What happens to the sound since the last call.
   /// The desktop could not play the sound. Gives the file for the system's player if it was played here.
   pub fn sound_failed(&mut self, problem: &str) -> Option<PathBuf> {
      self.bar.sound_failed(problem)
   }

   /// What happens to the sound since the last call.
   pub fn take_sound(&mut self) -> Option<SoundChange> {
      self.bar.take_sound()
   }
}
