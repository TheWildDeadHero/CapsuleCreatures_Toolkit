//! The part of the Animation tab for direction grids: rows of frames by direction, and animations by rows.

use super::desk::{Desk, buttons, choice_of, picture};
use super::picture_view::Over;
use super::playback::FrameClock;
use crate::assets::AssetReport;
use crate::assets::sprite_grid::{
   self as grids, GridEdit, MIRRORED_FROM, NEW_PERIOD, columns, right_mirrors_left, rows,
};
use crate::assets::sprites::frame_picture;
use crate::compilers::PixelImage;
use crate::compilers::assets::sprite::MAX_FRAME_DURATION;
use crate::compilers::assets::{CompiledSprite, DIRECTIONS};
use crate::error::Outcome;
use crate::json::{Json, plain, repr};
use crate::python_text::{stripped, whole_number};
use crate::studio::canvas::Paint;
use crate::studio::form::{CellForm, Element, Input, Kind, Picture, Row};
use crate::studio::page::{Answer, Ask};

/// Before the names of the part's elements.
pub const PREFIX: &str = "grid.";

/// The canvas of the four walks.
const WALKS: &str = "grid.walks";

/// Screen pixels per pixel of the cells and the walks.
const CELL_ZOOM: usize = 2;
const WALK_ZOOM: usize = 3;

/// Pixels between frames, and above them for the directions' names.
const GAP: usize = 4;
const TITLE_HEIGHT: usize = 10;

/// Least width of a cell, for the directions' names.
const LEAST_WIDTH: usize = 40;

const TITLE_COLOR: Paint = Paint(0xFF20_2020);

const EVERY_DIRECTION: &str = "all four directions";

/// The direction that can be another one mirrored, among [`DIRECTIONS`].
const MIRRORED_COLUMN: usize = 3;
const MIRRORED: &str = "right = left mirrored";
const MIRRORED_TIP: &str = "right: Not stored: the left frame mirrored horizontally";

const ADD_ROW: &str = "grid.row_add";
const RENAME_ROW: &str = "grid.row_rename";

const BAD_DURATIONS: &str = "Durations are numbers, comma separated";

/// The animations of a grid and its cells.
#[derive(Default)]
pub struct GridBox {
   grid: Json,
   row: Option<usize>,
   animation: usize,
   compiled: Option<CompiledSprite>,
   state: String,
   /// The frames of each row.
   pictures: Vec<Option<Picture>>,
   /// Frame and whether it is mirrored for each display frame, by direction.
   walks: Vec<(&'static str, Vec<(usize, bool)>)>,
   clock: FrameClock,
}

/// The names in a list with commas between them.
fn names_in(text: &str) -> Vec<String> {
   let names = text.split(',').map(stripped).filter(|name| !name.is_empty());
   names.map(str::to_string).collect()
}

/// The values of a list with a text between them.
fn joined(values: &[Json], separator: &str) -> String {
   values.iter().map(plain).collect::<Vec<_>>().join(separator)
}

/// Places pictures beside each other under their titles.
fn titled(titles: &[&str], (w, h): (usize, usize)) -> (PixelImage, Vec<Over>) {
   let across = w.max(LEAST_WIDTH) + GAP;
   let over = titles
      .iter()
      .enumerate()
      .map(|(i, title)| Over::Text((i * across) as i64, 0, title.to_string(), TITLE_COLOR));
   (
      PixelImage::new(titles.len() * across, TITLE_HEIGHT + h),
      over.collect(),
   )
}

impl GridBox {
   /// Another sprite is shown.
   pub fn reset(&mut self) {
      self.row = None;
      self.animation = 0;
      self.stop();
   }

   /// Whether the walks play.
   pub fn is_playing(&self) -> bool {
      self.clock.is_running()
   }

   /// Pauses.
   pub fn stop(&mut self) {
      self.clock.stop();
   }

   fn animations(&self) -> &[Json] {
      self.grid.entries("animations")
   }

   /// The chosen row, or the last.
   fn row_name(&self) -> Option<String> {
      let names = rows(&self.grid);
      let chosen = self.row.and_then(|row| names.get(row));
      chosen.or(names.last()).cloned()
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   /// Follows a change of the sprite.
   pub fn follow(&mut self, desk: &mut Desk, grid: &Json, report: &AssetReport) {
      self.grid = grid.clone();
      let names = rows(grid);
      self.row = self.row.map(|row| row.min(names.len().saturating_sub(1)));
      self.animation = self.animation.min(self.animations().len().saturating_sub(1));
      let compiled = report.compiled.as_ref().filter(|_| report.error.is_none());
      self.compiled = compiled.and_then(|compiled| compiled.sprites.first().cloned());
      let key = grid.text("key").unwrap_or_default();
      let session = desk.session.clone();
      let cells = grids::cell_frames(&session.document.data(), key, &session.files(), &session.page());
      let stored = self.compiled.as_ref().map_or(0, |sprite| sprite.frame_count);
      self.state = match (grids::saved_bytes(report), &report.error, &cells) {
         (Some(saved), _, _) => format!("ROM saved: {saved} bytes ({stored} frames stored)"),
         (None, Some(problem), _) => format!("error: {problem}"),
         (None, None, Err(problem)) => format!("error: {}", problem.message()),
         (None, None, Ok(_)) => "error: ".to_string(),
      };
      self.read_pictures(cells.ok().as_ref(), names.len());
      self.build_walks();
      self.show_walks(desk, 0);
   }

   /// A picture of every row: its frames facing each of [`DIRECTIONS`], beside each other.
   fn read_pictures(&mut self, cells: Option<&CompiledSprite>, count: usize) {
      let stored = columns(&self.grid);
      let picture = |row: usize| {
         let cells = cells?;
         let (w, h) = cells.pixels;
         let mut strip = PixelImage::new(DIRECTIONS.len() * (w + GAP), h);

         for column in 0..DIRECTIONS.len() {
            let is_mirrored = column >= stored;
            let frame = row * stored + if is_mirrored { MIRRORED_FROM } else { column };

            if frame < cells.frame_count {
               strip.place(&frame_picture(cells, frame, is_mirrored), column * (w + GAP), 0);
            }
         }

         Some(strip.enlarged(CELL_ZOOM).into())
      };
      self.pictures = (0..count).map(picture).collect();
   }

   fn build_walks(&mut self) {
      let Some(sprite) = &self.compiled else {
         self.walks.clear();
         return;
      };
      let walks = DIRECTIONS.into_iter().filter_map(|direction| {
         let index = grids::compiled_index(&self.grid, self.animation as i64, direction)?;
         Some((direction, grids::timeline(sprite, index, 1)))
      });
      self.walks = walks.collect();
   }

   /// Shows the walks at a display frame.
   fn show_walks(&self, desk: &mut Desk, at: usize) {
      let Some(sprite) = &self.compiled else {
         desk.show(WALKS, None, WALK_ZOOM);
         return;
      };
      let (mut image, over) = titled(&DIRECTIONS, sprite.pixels);
      let across = image.w / DIRECTIONS.len();

      for (i, direction) in DIRECTIONS.iter().enumerate() {
         let walk = self.walks.iter().find(|(own, _)| own == direction);
         let shown = walk.and_then(|(_, frames)| frames.get(at % frames.len().max(1)));

         if let Some(&(frame, is_mirrored)) = shown {
            let picture = frame_picture(sprite, frame, is_mirrored);
            image.place(&picture, i * across, TITLE_HEIGHT);
         }
      }

      desk.show(WALKS, Some(image), WALK_ZOOM);
      desk.show_over(WALKS, over);
   }

   /// Time passed.
   pub fn tick(&mut self, desk: &mut Desk, now: u64) {
      let frame = self.clock.frame(now);
      self.show_walks(desk, frame);
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   /// The part's elements.
   pub fn form(&self) -> Element {
      let head = vec![
         Element::check(
            "mirror",
            "Right mirrors left (3 columns, no right pixels stored)",
            right_mirrors_left(&self.grid),
         ),
         Element::text("state", &self.state),
      ];
      let play = if self.is_playing() { "Pause" } else { "Play" };
      let elements = vec![
         Element::group(Kind::Row, "head", head),
         Element::group(
            Kind::Split,
            "body",
            vec![self.rows_pane().growing(), self.animations_pane().growing()],
         )
         .growing(),
         Element::group(
            Kind::Row,
            "walk_row",
            vec![Element::button("play", play, ""), picture("walks")],
         ),
      ];
      Element::group(Kind::Column, "page", elements).prefixed(PREFIX)
   }

   fn rows_pane(&self) -> Element {
      let is_mirrored = right_mirrors_left(&self.grid);
      let names = rows(&self.grid).into_iter().enumerate();
      let list = names.map(|(i, name)| {
         let row = Row::new(i.to_string(), [name]).with_tip(if is_mirrored { MIRRORED_TIP } else { "" });

         match self.pictures.get(i).cloned().flatten() {
            Some(picture) => row.pictured(picture),
            None => row,
         }
      });
      let title = format!(
         "{}, {}",
         DIRECTIONS[..MIRRORED_COLUMN].join(", "),
         if is_mirrored {
            MIRRORED
         } else {
            DIRECTIONS[MIRRORED_COLUMN]
         }
      );
      let chosen = self.row.map(|row| row.to_string()).unwrap_or_default();
      Element::group(
         Kind::Column,
         "rows_pane",
         vec![
            Element::table("rows", chosen, [(title, CellForm::Text)], list.collect()).growing(),
            buttons(
               "row_buttons",
               [
                  ("add_row", "Add row...", "A copy of the chosen row at the bottom"),
                  ("rename_row", "Rename row...", "Animations naming it follow"),
                  ("remove_row", "Remove row", ""),
                  ("up", "Up", ""),
                  ("down", "Down", ""),
               ],
            ),
         ],
      )
   }

   fn animations_pane(&self) -> Element {
      let lines = self.animations().iter().enumerate().map(|(i, animation)| {
         let timing = match animation.get("durations") {
            Some(durations) => format!("durations {}", repr(durations)),
            None => format!("period {}", plain(animation.get("period").unwrap_or(&1.into()))),
         };
         let direction = animation.get("direction").map_or("all".to_string(), plain);
         let rows = joined(animation.entries("rows"), " ");
         Row::new(i.to_string(), [format!("{i}: {rows} ({timing}, {direction})")])
      });
      let chosen = self.animation.to_string();
      let mut elements = vec![
         Element::heading(
            "animations_heading",
            "Animations (by rows; each plays in the four directions)",
         ),
         Element::rows("animations", chosen, lines.collect()).growing(),
         buttons(
            "animation_buttons",
            [
               ("add_animation", "Add", "A copy of the chosen animation"),
               ("remove_animation", "Remove", ""),
            ],
         ),
      ];

      if let Some(animation) = self.animations().get(self.animation) {
         elements.extend(animation_form(animation));
      }

      Element::group(Kind::Column, "animations_pane", elements)
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn edit<T>(desk: &mut Desk, label: &str, change: impl FnOnce(&mut GridEdit) -> Outcome<T>) -> Option<T> {
      let page = desk.session.page();
      desk.edit(label, |data, files| {
         change(&mut GridEdit {
            data,
            files: *files,
            page: &page,
         })
      })
   }

   /// Takes what the user did with an element of the part.
   pub fn input(&mut self, desk: &mut Desk, key: &str, id: &str, input: &Input) {
      match id {
         "mirror" => {
            let is_mirrored = input.flag();
            let lost = Self::edit(desk, "Right mirrors left", |edit| {
               edit.set_right_mirrors_left(key, is_mirrored)
            });

            if let Some(lost) = lost.filter(|&lost| lost > 0) {
               desk.say(format!(
                  "{lost} right frame(s) differed from the left ones mirrored; undo to keep them"
               ));
            }
         }
         "rows" => self.row = input.text().and_then(|row| row.parse().ok()),
         "animations" => {
            let chosen = input.text().and_then(|number| number.parse().ok());
            self.animation = chosen.unwrap_or(self.animation);
         }
         "add_row" => desk.ask(row_question(ADD_ROW, "Add row", "")),
         "rename_row" => {
            if let Some(name) = self.row_name() {
               desk.ask(row_question(RENAME_ROW, "Rename row", &name));
            }
         }
         "remove_row" => {
            if let Some(name) = self.row_name() {
               Self::edit(desk, "Grid row", |edit| edit.remove_row(key, &name));
            }
         }
         "up" | "down" => self.move_row(desk, key, if id == "up" { -1 } else { 1 }),
         "add_animation" => self.add_animation(desk, key),
         "remove_animation" => {
            let number = self.animation as i64;
            Self::edit(desk, "Remove grid animation", |edit| {
               edit.remove_animation(key, number)
            });
         }
         "play" if self.is_playing() => self.stop(),
         "play" => self.clock.start(),
         _ => {
            if let Some(part) = id.strip_prefix("animation.") {
               self.change_animation(desk, key, part, input);
            }
         }
      }
   }

   /// Takes an answer. Tells whether it was for the part.
   pub fn answer(&mut self, desk: &mut Desk, key: &str, id: &str, answer: &Answer) -> bool {
      let is_new = id == ADD_ROW;

      if !is_new && id != RENAME_ROW {
         return false;
      }

      let name = self.row_name();

      if let Some(new) = answer.name("name") {
         Self::edit(desk, "Grid row", |edit| match name.as_deref() {
            Some(old) if !is_new => edit.rename_row(key, old, new),
            copied => edit.add_row(key, new, copied),
         });
      }

      true
   }

   fn move_row(&mut self, desk: &mut Desk, key: &str, by: i64) {
      let Some(name) = self.row_name() else {
         return;
      };
      let moved = Self::edit(desk, "Grid row", |edit| edit.move_row(key, &name, by));

      if moved.is_some() {
         let row = self.row.map_or(-1, |row| row as i64) + by;
         let last = rows(&self.grid).len() as i64 - 1;
         self.row = usize::try_from(row.min(last).max(0)).ok();
      }
   }

   fn add_animation(&mut self, desk: &mut Desk, key: &str) {
      let copied = self.animations().get(self.animation);
      let own = |name: &str| copied.and_then(|animation| animation.get(name)).cloned();
      let first = rows(&self.grid).into_iter().take(1);
      let named = match copied {
         Some(animation) => Json::Array(animation.entries("rows").to_vec()),
         None => Json::array(first),
      };
      let durations = own("durations");
      let period = match durations {
         Some(_) => None,
         None => Some(own("period").unwrap_or(NEW_PERIOD.into())),
      };
      let parts = [
         ("period", period),
         ("durations", durations),
         ("loop", own("loop")),
         ("direction", own("direction")),
      ];
      let mut animation = Json::object([("rows", named)]);

      for (name, value) in parts {
         if let Some(value) = value {
            animation.set(name, value);
         }
      }

      if let Some(number) = Self::edit(desk, "Grid animation", |edit| edit.add_animation(key, animation)) {
         self.animation = number;
      }
   }

   fn change_animation(&mut self, desk: &mut Desk, key: &str, part: &str, input: &Input) {
      let Some(animation) = self.animations().get(self.animation) else {
         return;
      };
      let text = input.text().unwrap_or_default();
      let mut named = names_in(&joined(animation.entries("rows"), ","));
      let mut is_looped = loops(animation);
      let mut direction = animation.get("direction").map(plain);
      let mut has_durations = animation.has("durations");
      let mut durations = joined(animation.entries("durations"), ",");
      let mut period = period_of(animation);

      match part {
         "rows" => named = names_in(text),
         "loop" => is_looped = input.flag(),
         "direction" => direction = Some(text.to_string()).filter(|text| text != EVERY_DIRECTION),
         "per_row" => has_durations = input.flag(),
         "durations" => durations = text.to_string(),
         _ => period = input.number().unwrap_or(period),
      }

      let looped = (!is_looped || animation.has("loop")).then(|| is_looped.into());
      let mut settings: Vec<(&str, Option<Json>)> = vec![
         ("rows", Some(Json::array(named.clone()))),
         ("loop", looped),
         ("direction", direction.map(Json::from)),
      ];

      if has_durations {
         let numbers = names_in(&durations);
         let numbers = numbers
            .iter()
            .map(|word| i64::try_from(whole_number(word, 10)?).ok());
         let Some(mut numbers) = numbers.collect::<Option<Vec<i64>>>() else {
            desk.say(BAD_DURATIONS);
            return;
         };
         numbers.resize(named.len(), animation.integer("period").unwrap_or(period));
         settings.push(("durations", Some(Json::array(numbers))));
      } else {
         settings.push(("period", Some(period.into())));
      }

      let is_same = settings
         .iter()
         .all(|(name, value)| animation.get(name) == value.as_ref());

      if !is_same {
         let number = self.animation as i64;
         Self::edit(desk, "Grid animation", |edit| {
            edit.set_animation(key, number, settings)
         });
      }
   }
}

fn row_question(id: &str, title: &str, name: &str) -> Ask {
   Ask::form(id, title, "OK", vec![Element::line("name", "Row name:", name)])
}

fn loops(animation: &Json) -> bool {
   animation.get("loop") != Some(&false.into())
}

/// The period shown: an animation with durations shows its first.
fn period_of(animation: &Json) -> i64 {
   let first = animation.entries("durations").first().and_then(Json::as_integer);
   first.or(animation.integer("period")).unwrap_or(1)
}

fn animation_form(animation: &Json) -> Vec<Element> {
   let has_durations = animation.has("durations");
   let directions = std::iter::once(EVERY_DIRECTION).chain(DIRECTIONS);
   let direction = animation
      .get("direction")
      .map_or(EVERY_DIRECTION.to_string(), plain);
   vec![
      Element::line("animation.rows", "Rows", joined(animation.entries("rows"), ", "))
         .with_tip("Row names in order, comma separated (e.g. step_a, stand, step_b, stand)"),
      Element::group(
         Kind::Row,
         "timing",
         vec![
            Element::number(
               "animation.period",
               "Period",
               period_of(animation),
               1,
               MAX_FRAME_DURATION,
            )
            .when(!has_durations),
            Element::check("animation.per_row", "a duration per row", has_durations),
            Element::line(
               "animation.durations",
               "",
               joined(animation.entries("durations"), ", "),
            )
            .with_tip("Display frames per row step, comma separated")
            .when(has_durations)
            .growing(),
         ],
      ),
      Element::check("animation.loop", "loop", loops(animation)),
      choice_of("animation.direction", "Plays", &direction, directions),
   ]
}
