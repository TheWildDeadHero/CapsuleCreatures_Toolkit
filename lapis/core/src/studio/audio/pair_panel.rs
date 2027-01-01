//! Two sounds at once: which one has each channel, and what one takes from the other.

use std::path::PathBuf;

use super::desk::{Desk, page, picture, reading, row};
use super::priority_chart::PriorityChart;
use super::render_bar::{BarDeed, BarNews, RenderBar};
use crate::audio::priority::{DEFAULT_FRAMES, Priority};
use crate::audio::sounds::Sound;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input};
use crate::studio::page::{Answer, SoundChange};

/// The frames between the two starts, and the frames they run.
const DELAYS: (i64, i64) = (0, 600);
const FRAMES: (i64, i64) = (1, 3600);

/// The page.
pub struct PairPanel {
   first: i64,
   second: i64,
   delay: i64,
   frames: i64,
   /// The number of the last sound.
   last: i64,
   outcome: Vec<String>,
   chart: PriorityChart,
   bar: RenderBar,
}

impl Default for PairPanel {
   fn default() -> Self {
      Self {
         first: 0,
         second: 0,
         delay: 1,
         frames: DEFAULT_FRAMES,
         last: 0,
         outcome: Vec::new(),
         chart: PriorityChart::default(),
         bar: RenderBar::new("pair_bar", "Preview").plain(),
      }
   }
}

/// What came of two sounds, as text.
fn outcome_lines(outcome: &Priority, sounds: &[Sound]) -> Vec<String> {
   let named = ["first", "second"].into_iter().zip(outcome.sounds);
   let mut lines: Vec<String> = named
      .filter_map(|(label, number)| {
         let sound = sounds.get(number)?;
         let song = sound.song.as_deref().unwrap_or("None");
         Some(format!(
            "{label}: sound {number} = {song} on {} (priority {})",
            sound.player, sound.priority
         ))
      })
      .collect();
   lines.extend(["(run in the C++ core)".to_string(), String::new()]);
   lines.extend(outcome.lines());
   lines
}

impl PairPanel {
   /// Follows the song table.
   pub fn refresh(&mut self, sounds: &[Sound]) {
      self.last = (sounds.len() as i64 - 1).max(0);
      self.first = self.first.min(self.last);
      self.second = self.second.min(self.last);
   }

   /// Another sound was chosen in the table: it is the first one here.
   pub fn follow(&mut self, number: usize) {
      self.first = number as i64;
   }

   /// The page's form.
   pub fn form(&self) -> Element {
      let number = |id: &str, label: &str, value: i64, (first, last): (i64, i64)| {
         Element::number(id, label, value, first, last)
      };
      page(
         "pair_page",
         "Two sounds at once",
         vec![
            Element::heading("pair_title", "Priority and channel stealing: two sounds at once"),
            row(
               "pair_numbers",
               vec![
                  number("pair.first", "First sound", self.first, (0, self.last)),
                  number("pair.second", "then", self.second, (0, self.last)),
                  number("pair.delay", "after (frames)", self.delay, DELAYS),
                  number("pair.frames", "run (frames)", self.frames, FRAMES),
               ],
            ),
            self.bar.form(Vec::new()),
            self.chart.zoom().form("pair.zoom"),
            picture("chart"),
            reading("outcome", &self.outcome),
         ],
      )
   }

   fn render(&mut self, desk: &Desk) {
      let job = desk
         .audio
         .priority_job(self.first, self.second, self.delay, self.frames, &|_, _| {});

      match job {
         Ok(job) => self.bar.start_two(job),
         Err(problem) => self.outcome = problem.message().lines().map(str::to_string).collect(),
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

      let (place, (first, last)) = match id {
         "pair.first" => (&mut self.first, (0, self.last)),
         "pair.second" => (&mut self.second, (0, self.last)),
         "pair.delay" => (&mut self.delay, DELAYS),
         "pair.frames" => (&mut self.frames, FRAMES),
         "pair.zoom" => {
            if self.chart.zoom_mut().set(input) {
               self.chart.redraw();
            }

            return true;
         }
         _ => return false,
      };

      if let Some(number) = input.number() {
         *place = number.clamp(first, last);
      }

      true
   }

   /// Takes the answer to a question. Tells whether it was the page's.
   pub fn answer(&mut self, id: &str, answer: &Answer) -> bool {
      self.bar.answer(id, answer)
   }

   /// The chart.
   pub fn chart(&self) -> &dyn Canvas {
      &self.chart
   }

   /// The chart, for the mouse.
   pub fn chart_mut(&mut self) -> &mut dyn Canvas {
      &mut self.chart
   }

   /// Whether something renders or plays.
   pub fn is_moving(&self) -> bool {
      self.bar.is_moving()
   }

   /// Time passed.
   pub fn tick(&mut self, now: u64, desk: &Desk) -> BarNews {
      let news = self.bar.tick(now);

      if news.is_finished
         && !self.bar.status().starts_with("Render failed")
         && let Some(outcome) = self.bar.result().and_then(|result| result.priority.as_ref())
      {
         self.chart.show(outcome);
         self.outcome = outcome_lines(outcome, &desk.audio.sounds());
         let line = format!(
            "{} channels taken; the mix is ready to play",
            outcome.steals.len()
         );
         self.bar.say(line);
      }

      news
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
