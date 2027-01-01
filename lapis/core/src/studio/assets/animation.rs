//! The Animation tab: sprites, their frames and how long each is shown, with a playback.

mod form;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, asset_list, buttons, keys_of, picture, still_there};
use super::picture_view::swatches;
use super::playback::FrameClock;
use super::session::AssetSession;
use super::sprite_grid::{self, GridBox};
use super::sprite_import::{IMPORT, Import, Purpose, size_choice, size_of};
use crate::assets::picture_files::PICTURE_PATTERNS;
use crate::assets::pictures::turned;
use crate::assets::sprite_grid::{GridEdit, NEW_ROWS, NEW_SIZE, is_grid};
use crate::assets::sprites::{
   self, DEFAULT_DURATION, MAX_FLIP, MAX_TABLE_ENTRY, NewSteps, STEP_ENTRIES, Step, frame_picture,
};
use crate::assets::{AssetFiles, AssetReport, manifest};
use crate::compilers::PixelImage;
use crate::compilers::assets::sprite::MAX_FRAME_DURATION;
use crate::compilers::colors::Rgb;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::python_text::whole_number;
use crate::studio::form::{CellForm, Choice, Element, Input, KEY_MARK, Kind, Picture, Row};
use crate::studio::page::{Answer, Ask, AskKind};

/// The size a new sprite starts with.
const NEW_SPRITE_SIZE: (usize, usize) = (32, 32);

/// Names of the flips of a step, by number.
const FLIP_NAMES: [&str; MAX_FLIP as usize + 1] = ["none", "horizontal", "vertical", "both"];
const FLIP_ACROSS: i64 = 1;
const FLIP_DOWN: i64 = 2;

/// Display frames per frame shown at half speed.
const HALF_SPEED: usize = 2;

/// Screen pixels per pixel of the playback at first and at most.
const PLAYBACK_ZOOM: i64 = 4;
const MAX_ZOOM: i64 = 12;

/// Width the playback starts with, in pixels.
const PLAYBACK_WIDTH: i32 = 300;

/// Colors beside each other in the palette.
const PALETTE_COLUMNS: usize = 16;

const NEW: &str = "sprite.new";
const NEW_GRID: &str = "sprite.new_grid";
const RENAME: &str = "sprite.rename";
const FILES: &str = "sprite.files";
const SHEET: &str = "sprite.sheet";

/// The columns of the steps that can be changed.
const DURATION_COLUMN: usize = 1;
const FLIP_COLUMN: usize = 3;

/// The step on the screen in a display frame.
#[derive(Clone, Copy, Debug)]
struct Shown {
   frame: usize,
   flip: i64,
}

/// The Animation tab.
pub struct AnimationPanel {
   desk: Desk,
   key: Option<String>,
   sprite: Option<Json>,
   animation: usize,
   /// The chosen steps, in order.
   rows: Vec<usize>,
   steps: Vec<Step>,
   report: AssetReport,
   /// The sprite and page the report is of.
   reported: Option<(Json, u64)>,
   pictures: Vec<Option<Picture>>,
   timeline: Vec<Shown>,
   is_looped: bool,
   duration: i64,
   zoom: i64,
   is_slow: bool,
   clock: FrameClock,
   /// Display frames from the start of the animation.
   position: usize,
   position_text: String,
   import: Import,
   grid: GridBox,
}

impl AnimationPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         key: None,
         sprite: None,
         animation: 0,
         rows: Vec::new(),
         steps: Vec::new(),
         report: AssetReport::default(),
         reported: None,
         pictures: Vec::new(),
         timeline: Vec::new(),
         is_looped: true,
         duration: DEFAULT_DURATION,
         zoom: PLAYBACK_ZOOM,
         is_slow: false,
         clock: FrameClock::default(),
         position: 0,
         position_text: String::new(),
         import: Import::default(),
         grid: GridBox::default(),
      }
   }

   fn is_grid(&self) -> bool {
      self.sprite.as_ref().is_some_and(is_grid)
   }

   fn number(&self) -> i64 {
      self.animation as i64
   }

   fn size(&self) -> (usize, usize) {
      let side = |name: &str| {
         let side = self.sprite.as_ref().and_then(|sprite| sprite.integer(name));
         side.and_then(|side| usize::try_from(side).ok()).unwrap_or(0)
      };
      (side("width"), side("height"))
   }

   fn choose(&mut self, key: Option<String>) {
      self.key = key;
      self.animation = 0;
      self.rows.clear();
      self.position = 0;
      self.grid.reset();
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn edit<T>(
      &mut self,
      label: &str,
      change: impl FnOnce(&mut Json, &str, &AssetFiles) -> Outcome<T>,
   ) -> Option<T> {
      let key = self.key.clone()?;
      self.sprite.as_ref()?;
      self.desk.edit(label, |data, files| change(data, &key, files))
   }

   /// Changes the chosen steps and chooses the ones that come of it.
   fn edit_rows(
      &mut self,
      label: &str,
      change: impl FnOnce(&mut Json, &str, &[usize], i64) -> Outcome<Vec<usize>>,
   ) {
      let (rows, number) = (self.rows.clone(), self.number());

      if rows.is_empty() {
         return;
      }

      if let Some(rows) = self.edit(label, |data, key, _| change(data, key, &rows, number)) {
         self.follow_rows(rows);
      }
   }

   /// Chooses steps; the playback shows the first of them.
   fn follow_rows(&mut self, rows: Vec<usize>) {
      self.rows = rows;
      self.refresh();
      let Some(&first) = self.rows.first() else {
         return;
      };
      let lengths = self
         .steps
         .iter()
         .map(|step| step.duration.as_integer().unwrap_or(0));
      self.duration = lengths.clone().nth(first).unwrap_or(DEFAULT_DURATION);

      if !self.clock.is_running() {
         let before: i64 = lengths.take(first).sum();
         self.position = usize::try_from(before).unwrap_or(0);
      }
   }

   fn edit_cell(&mut self, row: &str, column: usize, text: &str) {
      let Ok(row) = row.parse::<usize>() else {
         return;
      };
      let number = self.number();

      if column == DURATION_COLUMN {
         let duration = whole_number(text, 10).and_then(|number| i64::try_from(number).ok());
         let Some(duration) = duration.filter(|duration| (1..=MAX_FRAME_DURATION).contains(duration)) else {
            self
               .desk
               .say(format!("Durations are 1-{MAX_FRAME_DURATION} display frames"));
            return;
         };
         self.edit("Set duration", |data, key, _| {
            sprites::set_durations(data, key, &[row], duration, number)
         });
         self.follow_rows(vec![row]);
      } else if column == FLIP_COLUMN {
         let Some(flip) = FLIP_NAMES.iter().position(|name| *name == text) else {
            return;
         };
         let rows = if self.rows.contains(&row) {
            self.rows.clone()
         } else {
            vec![row]
         };
         self.edit("Mirror steps", |data, key, _| {
            sprites::set_flips(data, key, &rows, flip as i64, number)
         });
         self.follow_rows(rows);
      }
   }

   /// The table of a walk's steps, or none.
   fn step_table(&self) -> Option<Vec<i64>> {
      let table = self.sprite.as_ref()?.list("steps")?;
      Some(
         table
            .iter()
            .map(|entry| entry.as_integer().unwrap_or(0))
            .collect(),
      )
   }

   fn change_step_table(&mut self, id: &str, input: &Input) {
      let old = self.step_table();
      let mut table = old.clone().unwrap_or_default();
      table.resize(STEP_ENTRIES, 0);
      let has_table = match id.strip_prefix("step.") {
         None => input.flag(),
         Some(entry) => {
            let entry = entry.parse::<usize>().ok().and_then(|entry| table.get_mut(entry));

            if let Some((entry, number)) = entry.zip(input.number()) {
               *entry = number;
            }

            old.is_some()
         }
      };
      let new = has_table.then_some(table);

      if new != old {
         self.edit("Step table", |data, key, _| {
            sprites::set_step_table(data, key, new.as_deref())
         });
      }
   }

   fn change_animations(&mut self, adds: bool) {
      let number = self.animation;
      let shown = if adds {
         self.edit("Add animation", |data, key, _| {
            sprites::add_animation(data, key, Some(number))
         })
      } else {
         let removed = self.edit("Remove animation", |data, key, _| {
            sprites::remove_animation(data, key, number)
         });
         removed.map(|()| number.saturating_sub(1))
      };

      if let Some(shown) = shown {
         self.animation = shown;
         self.rows.clear();
      }
   }

   // -- questions ----------------------------------------------------------------------------------------------------

   fn ask_files(&mut self, purpose: Purpose) {
      self.import.purpose = purpose;
      self
         .desk
         .ask(Ask::path(FILES, AskKind::OpenFile, purpose.title(), &PICTURE_PATTERNS).several());
   }

   fn ask_import(&mut self, files: Vec<PathBuf>) {
      match self.import.ask(files) {
         Ok(ask) => self.desk.ask(ask),
         Err(problem) => {
            let title = self.import.purpose.title();
            self.desk.warn(title, problem.message());
         }
      }
   }

   fn import(&mut self, answer: &Answer) {
      let Some(options) = self.import.options(answer) else {
         return;
      };
      let number = self.number();
      let size = self.size();

      match self.import.purpose {
         Purpose::NewSprite => {
            let key = options.key.clone();
            let made = self.desk.edit("New sprite from images", |data, files| {
               let (w, h) = options.size;
               sprites::new_sprite(data, &key, w as i64, h as i64, None)?;
               let place = NewSteps {
                  animation: 0,
                  before: None,
                  duration: options.duration,
               };
               sprites::add_images(data, files, &key, options.images(options.size)?, place)
            });

            if made.is_some() {
               self.choose(Some(options.key));
            }
         }
         Purpose::Frames => {
            let place = NewSteps {
               animation: number,
               before: self.rows.last().map(|&row| row as i64 + 1),
               duration: options.duration,
            };
            let added = self.edit("Import frames", |data, key, files| {
               sprites::add_images(data, files, key, options.images(size)?, place)
            });

            if let Some(rows) = added {
               self.follow_rows(rows.collect());
            }
         }
         Purpose::Replacement => {
            let first = self.rows.first().and_then(|&row| self.steps.get(row));
            let Some(frame) = first
               .and_then(|step| step.frame.as_integer())
               .and_then(|frame| usize::try_from(frame).ok())
            else {
               return;
            };
            self.edit("Replace image", |data, key, files| {
               match options.images(size)?.pop() {
                  Some(new) => {
                     sprites::replace_image(data, files, key, frame, new.image, new.name.as_deref())
                  }
                  None => Ok(()),
               }
            });
         }
      }
   }

   fn make_grid(&mut self, key: &str) {
      let page = self.desk.session.page();
      let names = NEW_ROWS.map(str::to_string);
      let made = self.desk.edit("New grid sprite", |data, files| {
         let mut edit = GridEdit {
            data,
            files: *files,
            page: &page,
         };
         edit.add_grid(key, NEW_SIZE, &names, true, None)
      });

      if made.is_some() {
         self.choose(Some(key.to_string()));
      }
   }

   // -- pictures -----------------------------------------------------------------------------------------------------

   /// Compiles the sprite when it changed.
   fn compile(&mut self) {
      let session = Rc::clone(&self.desk.session);
      let wanted = self
         .sprite
         .clone()
         .map(|sprite| (sprite, session.data_revision()));

      if wanted == self.reported {
         return;
      }

      self.report = match &wanted {
         Some((sprite, _)) => session.compile(sprite),
         None => AssetReport::default(),
      };
      self.reported = wanted;
   }

   /// The frames' pictures: as the game shows them, or as the files are while the sprite does not compile.
   fn read_pictures(&mut self) {
      let frames = self.sprite.as_ref().map(|sprite| sprite.entries("frames"));
      let frames = frames.unwrap_or_default();
      let compiled = self
         .report
         .compiled
         .as_ref()
         .and_then(|compiled| compiled.sprites.first());

      if let Some(sprite) = compiled.filter(|sprite| sprite.frame_count == frames.len()) {
         self.pictures = (0..sprite.frame_count)
            .map(|frame| Some(frame_picture(sprite, frame, false).into()))
            .collect();
         let colors: Vec<Option<Rgb>> = sprite
            .palette
            .iter()
            .map(|color| Some(color.expanded()))
            .collect();
         let strip = swatches(&colors, PALETTE_COLUMNS);
         self.desk.show("palette", Some(strip), 1);
         return;
      }

      let document = &self.desk.session.document;
      let read = frames.iter().map(|frame| {
         let image = document.images().get(document.folder(), frame.text("image")?)?;
         Some(Picture::new((*image).clone()))
      });
      self.pictures = read.collect();
      self.desk.show("palette", None, 1);
   }

   fn follow_steps(&mut self) {
      let has_frames = |sprite: &&Json| !sprite.entries("frames").is_empty();
      let steps = self
         .sprite
         .as_ref()
         .filter(has_frames)
         .map(|sprite| sprites::steps(sprite, self.number()));
      self.steps = steps.and_then(Result::ok).unwrap_or_default();
      let count = self.steps.len();
      self.rows.retain(|&row| row < count);
      let shown = self.steps.iter().flat_map(|step| {
         let shown = Shown {
            frame: usize::try_from(step.frame.as_integer().unwrap_or(-1)).unwrap_or(usize::MAX),
            flip: step.flip.as_integer().unwrap_or(0),
         };
         let duration = step.duration.as_integer().unwrap_or(0);
         std::iter::repeat_n(shown, usize::try_from(duration).unwrap_or(0))
      });
      self.timeline = shown.collect();
   }

   /// The picture of a step.
   fn picture_of(&self, shown: Shown) -> Option<PixelImage> {
      let image = self.pictures.get(shown.frame)?.as_ref()?;
      Some(turned(
         image,
         shown.flip & FLIP_ACROSS != 0,
         shown.flip & FLIP_DOWN != 0,
      ))
   }

   fn show_position(&mut self) {
      let count = self.timeline.len();

      if count == 0 {
         self.position_text.clear();
         self.desk.show("playback", None, 1);
         return;
      }

      let at = if self.is_looped {
         self.position % count
      } else {
         self.position.min(count - 1)
      };
      let shown = self.timeline[at];
      self.position_text = format!(
         "frame {}  ·  {}/{count}  ({} ms)",
         shown.frame,
         at + 1,
         sprites::milliseconds(at as i64)
      );
      let image = self.picture_of(shown);
      let zoom = usize::try_from(self.zoom).unwrap_or(1);
      self.desk.show("playback", image, zoom);
   }

   // -- the form -----------------------------------------------------------------------------------------------------
}

impl Panel for AnimationPanel {
   fn id(&self) -> &'static str {
      "animation"
   }

   fn title(&self) -> &'static str {
      "Animation"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let session = Rc::clone(&self.desk.session);
      self.key = still_there(self.key.as_deref(), &keys_of(&session, "sprite"));
      let data = session.document.data();
      self.sprite = self
         .key
         .as_ref()
         .and_then(|key| manifest::find(&data, key).cloned());
      drop(data);
      self.compile();

      if let Some(sprite) = self.sprite.as_ref().filter(|sprite| is_grid(sprite)) {
         self.clock.stop();
         self.grid.follow(&mut self.desk, sprite, &self.report);
         return;
      }

      self.grid.stop();
      let animations = self.sprite.as_ref().map(|sprite| sprite.entries("animations"));
      let animations = animations.unwrap_or_default();
      self.animation = self.animation.min(animations.len().saturating_sub(1));
      self.is_looped = animations
         .get(self.animation)
         .and_then(|animation| animation.get("loop"))
         .is_none_or(Json::is_true);
      self.follow_steps();
      self.read_pictures();
      self.show_position();
   }

   fn form(&self) -> Element {
      let mut panes = vec![self.list_pane().wide(LIST_WIDTH)];

      if self.is_grid() {
         panes.push(self.grid.form().growing());
      } else {
         panes.push(self.frames_pane().growing());
         panes.push(self.playback_pane().wide(PLAYBACK_WIDTH));
      }

      Element::group(Kind::Split, "animation_page", panes)
   }

   fn input(&mut self, id: &str, input: Input) {
      if let Some(part) = id.strip_prefix(sprite_grid::PREFIX) {
         if let Some(key) = self.key.clone().filter(|_| self.is_grid()) {
            self.grid.input(&mut self.desk, &key, part, &input);
         }

         return;
      }

      let text = input.text().unwrap_or_default().to_string();
      let number = self.number();

      match id {
         "sprites" => {
            if self.key.as_ref() != Some(&text) {
               self.choose(Some(text));
            }
         }
         "new" => {
            let elements = vec![
               Element::line("key", "Key:", "sprite:NEW SPRITE"),
               size_choice("size", "Size:", NEW_SPRITE_SIZE),
            ];
            self.desk.ask(Ask::form(NEW, "New sprite", "OK", elements));
         }
         "from_images" => self.ask_files(Purpose::NewSprite),
         "import_images" if self.sprite.is_none() => self.ask_files(Purpose::NewSprite),
         "import_images" => self.ask_files(Purpose::Frames),
         "replace_image" if !self.rows.is_empty() => self.ask_files(Purpose::Replacement),
         "new_grid" => self
            .desk
            .ask_key(NEW_GRID, "New direction grid", "sprite:NEW NPC"),
         "rename" => {
            if let Some(key) = self.key.clone() {
               self.desk.ask_key(RENAME, "Rename sprite", &key);
            }
         }
         "delete" => {
            let removed = self.edit("Delete sprite", |data, key, _| manifest::remove(data, key));

            if removed.is_some() {
               self.choose(None);
            }
         }
         "sheet" if self.sprite.is_some() => {
            let ask = Ask::path(SHEET, AskKind::OpenFile, "Indexed sheet", &["*.png"]);
            self.desk.ask(ask);
         }
         "size" => {
            if let Some((w, h)) = size_of(&text).filter(|size| *size != self.size()) {
               self.edit("Resize sprite", |data, key, files| {
                  sprites::resize(data, files, key, w as i64, h as i64)
               });
            }
         }
         "animation" => {
            if let Ok(animation) = text.parse() {
               self.animation = animation;
               self.rows.clear();
               self.position = 0;
            }
         }
         "add_animation" | "remove_animation" => self.change_animations(id == "add_animation"),
         "loop" => {
            let is_looped = input.flag();
            self.edit("Loop", |data, key, _| {
               sprites::set_loop(data, key, is_looped, number)
            });
         }
         "stream" => {
            let is_streamed = input.flag();
            self.edit("Stream", |data, key, _| {
               sprites::set_stream(data, key, is_streamed)
            });
         }
         "steps" => match &input {
            Input::EditCell(row, column, text) => self.edit_cell(row, *column, text),
            _ => {
               let mut rows: Vec<usize> = input.keys().iter().filter_map(|key| key.parse().ok()).collect();
               rows.sort_unstable();
               self.follow_rows(rows);
            }
         },
         "duplicate" => self.edit_rows("Duplicate steps", |data, key, rows, number| {
            Ok(sprites::duplicate_steps(data, key, rows, number)?.collect())
         }),
         "remove" => self.edit_rows("Remove steps", |data, key, rows, number| {
            sprites::remove_steps(data, key, rows, number)?;
            Ok(vec![rows[0].saturating_sub(1)])
         }),
         "up" | "down" => {
            let by = if id == "up" { -1 } else { 1 };
            self.edit_rows("Move steps", |data, key, rows, number| {
               Ok(sprites::move_steps(data, key, rows, by, number)?.collect())
            });
         }
         "duration" => self.duration = input.number().unwrap_or(self.duration),
         "apply_duration" => {
            let duration = self.duration;
            self.edit_rows("Set duration", |data, key, rows, number| {
               sprites::set_durations(data, key, rows, duration, number)?;
               Ok(rows.to_vec())
            });
         }
         "play" if self.clock.is_running() => self.clock.stop(),
         "play" => self.clock.start(),
         "zoom" => self.zoom = input.number().unwrap_or(self.zoom),
         "half_speed" => self.is_slow = input.flag(),
         _ if id == "has_steps" || id.starts_with("step.") => self.change_step_table(id, &input),
         _ => {}
      }
   }

   fn ask_follows(&self, id: &str, filled: &Answer) -> Vec<Element> {
      if id == IMPORT {
         Import::follows(filled)
      } else {
         Vec::new()
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if id == IMPORT {
         self.import(answer);
         return;
      }

      if let Some(path) = answer.value("path") {
         if id == FILES {
            self.ask_import(answer.paths());
         } else if id == SHEET {
            let place = NewSteps {
               animation: self.number(),
               before: None,
               duration: DEFAULT_DURATION,
            };
            let added = self.edit("Indexed sheet", |data, key, files| {
               sprites::add_sheet_frames(data, files, key, Path::new(path), place)
            });

            if let Some(rows) = added {
               self.follow_rows(rows.collect());
            }
         }

         return;
      }

      if let Some(key) = self.key.clone().filter(|_| self.is_grid())
         && self.grid.answer(&mut self.desk, &key, id, answer)
      {
         return;
      }

      let Some(new) = answer.name("key") else {
         return;
      };

      match id {
         NEW => {
            let (w, h) = answer.value("size").and_then(size_of).unwrap_or(NEW_SPRITE_SIZE);
            let made = self.desk.edit("New sprite", |data, _| {
               sprites::new_sprite(data, new, w as i64, h as i64, None)
            });

            if made.is_some() {
               self.choose(Some(new.to_string()));
            }
         }
         NEW_GRID => self.make_grid(new),
         RENAME => {
            let old = self.key.clone().filter(|old| old != new);

            if old.is_some_and(|old| self.desk.rename("Rename sprite", &old, new)) {
               self.key = Some(new.to_string());
            }
         }
         _ => {}
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      if self.is_grid() {
         return Vec::new();
      }

      vec![Element::text("position", &self.position_text)]
   }

   fn is_moving(&self) -> bool {
      self.clock.is_running() || self.grid.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.grid.is_playing() {
         self.grid.tick(&mut self.desk, now);
      } else if self.clock.is_running() {
         let speed = if self.is_slow { HALF_SPEED } else { 1 };
         self.position = self.clock.frame(now) / speed;
         self.show_position();
      }
   }

   fn hidden(&mut self) {
      self.clock.stop();
      self.grid.stop();
   }
}
