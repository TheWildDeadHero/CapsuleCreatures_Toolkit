//! The Animations tab: a tileset's tile animations, the tiles each one's frames are shown on, and how they play.

use super::super::desk::{buttons, choice_of};
use super::{TilesetPanel, View};
use crate::compilers::tileset_compiler::{
   DEFAULT_ANIMATION_PERIOD, MAX_ANIMATION_PERIOD, MAX_ANIMATION_TILES, ON_SHIFT,
};
use crate::compilers::world::rules::plain_text;
use crate::json::Json;
use crate::python_text::stripped;
use crate::studio::form::{CellForm, Element, Input, Kind, Row};
use crate::worlds::tile_animations::{self as animations, DEFAULT_ON_SHIFT, first_key, targets};
use crate::worlds::tileset_place;
use crate::worlds::tilesets::{self, TileName};

/// The tab's id.
pub const TAB: &str = "animation_tab";

/// Width the list of the animations starts with, pixels.
const NAMES_WIDTH: i32 = 140;

/// Starts the id of a field of the animation.
const FIELD_PREFIX: &str = "animation:";

/// The number that stands for no phase: the compiler spreads the map's animations.
const NO_PHASE: i64 = -1;

/// The columns of the targets' table, by their place.
const FIRST: usize = 0;
const OFFSET: usize = 1;
const PHASE: usize = 2;

const TARGETS_TIP: &str = "First tile: \"sheet:index\" (a fixed tileset: a tile of its placement); offset: the frame \
                           it shows while target 0 shows frame 0; phase: frames into the period at map entry (empty: \
                           the animation's)";

/// The value a field has when it is left out.
fn missing_value(key: &str) -> Option<Json> {
   match key {
      "count" => Some(1.into()),
      "period" => Some(DEFAULT_ANIMATION_PERIOD.into()),
      "from_sheet" => Some(false.into()),
      "on_shift" => Some(DEFAULT_ON_SHIFT.into()),
      "at" => Some(0.into()),
      _ => None,
   }
}

fn is_digits(text: &str) -> bool {
   !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// An animation's fields as the form shows them.
struct AnimationForm {
   name: String,
   first: String,
   count: i64,
   frames: String,
   period: i64,
   phase: i64,
   from_sheet: bool,
   on_shift: String,
}

impl AnimationForm {
   fn of(animation: &Json, is_fixed: bool) -> Self {
      let text = |key: &str| animation.get(key).map(plain_text).unwrap_or_default();
      let first = if is_fixed {
         animation.get("at").map_or("0".to_string(), plain_text)
      } else {
         text("tiles")
      };
      Self {
         name: text("name"),
         first,
         count: animation.integer("count").unwrap_or(1),
         frames: text("frames"),
         period: animations::period(animation),
         phase: animation.integer("phase").unwrap_or(NO_PHASE),
         from_sheet: animation.get("from_sheet").and_then(Json::as_bool) == Some(true),
         on_shift: animation.text("on_shift").unwrap_or(DEFAULT_ON_SHIFT).to_string(),
      }
   }

   fn set(&mut self, field: &str, input: &Input) {
      let text = input.text().unwrap_or_default();
      let number = |old: i64| input.number().unwrap_or(old);

      match field {
         "name" => self.name = text.to_string(),
         "first" => self.first = text.to_string(),
         "count" => self.count = number(self.count),
         "frames" => self.frames = text.to_string(),
         "period" => self.period = number(self.period),
         "phase" => self.phase = number(self.phase),
         "from_sheet" => self.from_sheet = input.flag(),
         "on_shift" => self.on_shift = text.to_string(),
         _ => {}
      }
   }

   /// The fields as the manifest takes them; null for one to leave out.
   fn fields(&self, animation: &Json, is_fixed: bool) -> Vec<(&'static str, Json)> {
      let named = |text: &str| -> Json { Some(text).filter(|text| !text.is_empty()).into() };
      let mut fields = vec![
         ("name", named(stripped(&self.name))),
         ("count", self.count.into()),
         ("frames", named(&self.frames)),
         ("period", self.period.into()),
      ];

      // The targets name the tiles and phases.
      if targets(animation).is_empty() {
         let phase = match self.phase {
            NO_PHASE => Json::Null,
            phase => phase.min(self.period - 1).into(),
         };
         fields.push(("phase", phase));
      }

      fields.push(("from_sheet", self.from_sheet.into()));
      fields.push(("on_shift", self.on_shift.as_str().into()));
      let first = stripped(&self.first);

      if !targets(animation).is_empty() {
         return fields;
      }

      if is_fixed {
         let old = animation.get("at").cloned().unwrap_or(0.into());
         let at = Some(first).filter(|first| is_digits(first));
         fields.push((
            "at",
            at.and_then(|at| at.parse::<i64>().ok()).map_or(old, Json::from),
         ));
      } else {
         let old = animation.get("tiles").cloned().unwrap_or_default();
         fields.push(("tiles", if first.is_empty() { old } else { first.into() }));
      }

      fields
   }
}

/// Whether an animation already has every field.
fn has_fields(animation: &Json, fields: &[(&str, Json)]) -> bool {
   fields.iter().all(|(key, value)| {
      let missing = missing_value(key);

      if value.is_null() {
         // A phase can be taken away again; an emptied name or sheet keeps what it was.
         *key != "phase" || !animation.has(key)
      } else {
         animation.get(key).or(missing.as_ref()) == Some(value)
      }
   })
}

/// The tiles right after the last target's: a new one's.
fn next_tiles(tileset: &Json, animation: &Json) -> Json {
   let all = animations::targets_or_own(tileset, animation);
   let last = all.last().and_then(|target| target.get(first_key(tileset)));
   let count = animation.integer("count").unwrap_or(1);

   if tileset_place::is_fixed(tileset) {
      return (last.and_then(Json::as_integer).unwrap_or_default() + count).into();
   }

   let parsed = last.and_then(Json::as_text).and_then(TileName::parse);
   match parsed {
      Some(tile) => {
         let index = tile.index + usize::try_from(count).unwrap_or_default();
         TileName::new(&tile.sheet, index).text().into()
      }
      None => last.cloned().unwrap_or_default(),
   }
}

impl TilesetPanel {
   fn chosen_animation(&self) -> Option<Json> {
      self.read(|tileset| animations::of(tileset).get(self.animation).cloned())
   }

   /// Follows the tileset: another animation may be the chosen one now.
   pub(super) fn show_animation(&mut self) {
      let count = self.read(|tileset| animations::of(tileset).len());
      self.animation = self.animation.min(count.saturating_sub(1));
      let targets = self
         .chosen_animation()
         .map_or(0, |animation| targets(&animation).len());
      self.target.take_if(|target| *target >= targets);

      if !self.target_view.is_playing() {
         self.target_view.rewind();
      }

      self.draw_targets();
   }

   /// Draws the targets as the display frame shows them.
   pub(super) fn draw_targets(&mut self) {
      let compiled = self.pictures.tileset.clone();
      let record = compiled
         .as_ref()
         .and_then(|tileset| tileset.animations.get(self.animation));
      let shown = record.zip(self.chosen_animation()).map(|(record, animation)| {
         // A fixed tileset's tiles have the colors its metatiles draw them in.
         let used = self.read(|tileset| {
            let own = animations::targets_or_own(tileset, &animation);
            let first = own.first()?.get(first_key(tileset))?.as_integer()?;
            tileset_place::bank_of_tile(tileset, first)
         });
         let bank = used
            .and_then(|bank| usize::try_from(bank).ok())
            .unwrap_or(self.bank);
         let sheet = animation.text("frames").unwrap_or_default();
         (record, self.pictures.colors_of(sheet, bank))
      });
      self.target_view.show(shown);
   }

   pub(super) fn clock(&self) -> Element {
      Element::note("clock", self.target_view.text())
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn animation_list(&self) -> Element {
      let names: Vec<String> = self.read(|tileset| {
         let name = |(at, animation): (usize, &Json)| {
            animation
               .get("name")
               .map_or(format!("animation {at}"), plain_text)
         };
         animations::of(tileset).iter().enumerate().map(name).collect()
      });
      let chosen = if names.is_empty() {
         String::new()
      } else {
         self.animation.to_string()
      };
      let row = |(at, name): (usize, &String)| Row::new(at.to_string(), [name]);
      Element::rows("animations", chosen, names.iter().enumerate().map(row).collect())
   }

   fn animation_form(&self) -> Vec<Element> {
      let animation = self.chosen_animation();
      let has_one = animation.is_some();
      let animation = animation.unwrap_or_default();
      let has_targets = !targets(&animation).is_empty();
      let form = AnimationForm::of(&animation, self.is_fixed());
      let id = |field: &str| format!("{FIELD_PREFIX}{field}");
      vec![
         Element::line(id("name"), "Name", &form.name).when(has_one),
         Element::line(id("first"), "First tile", &form.first)
            .with_tip(
               "First replaced tile: \"sheet:index\", or for a fixed tileset its number counted from the \
                placement's first tile (\"at\")",
            )
            .when(has_one && !has_targets),
         Element::number(id("count"), "Tiles", form.count, 1, MAX_ANIMATION_TILES).when(has_one),
         choice_of(
            &id("frames"),
            "Frame sheet",
            &form.frames,
            self.names("sheets"),
         )
         .when(has_one),
         Element::number(id("period"), "Period", form.period, 1, MAX_ANIMATION_PERIOD).when(has_one),
         Element::number(id("phase"), "Phase", form.phase, NO_PHASE, form.period - 1)
            .lowest_as("auto")
            .with_tip(
               "Frames into the period when a map is entered (auto: the compiler spreads the map's animations \
                over their periods)",
            )
            .when(has_one && !has_targets),
         Element::check(
            id("from_sheet"),
            "Start from the sheet's own tiles",
            form.from_sheet,
         )
         .with_tip(
            "No frame is uploaded when a map is entered: the tileset's own tiles show until the first frame change",
         )
         .when(has_one),
         choice_of(
            &id("on_shift"),
            "On a map shift",
            &form.on_shift,
            ON_SHIFT.map(|(word, _)| word),
         )
         .with_tip(
            "When the walker steps onto a connected map that runs it too: keep (runs on), reload (its tiles are \
             reloaded) or restart (reloaded and started over)",
         )
         .when(has_one),
      ]
   }

   fn target_table(&self) -> Element {
      let animation = self.chosen_animation().unwrap_or_default();
      let key = self.read(|tileset| Some(first_key(tileset)));
      let row = |(at, target): (usize, &Json)| {
         let text = |key: &str, missing: &str| target.given(key).map_or(missing.to_string(), plain_text);
         Row::new(
            at.to_string(),
            [
               text(key.unwrap_or_default(), ""),
               text("offset", "0"),
               text("phase", ""),
            ],
         )
      };
      let columns = ["First tile", "Offset", "Phase"].map(|title| (title, CellForm::Edit));
      let chosen = self.target.map(|target| target.to_string()).unwrap_or_default();
      let rows = targets(&animation).iter().enumerate().map(row).collect();
      Element::table("targets", chosen, columns, rows)
         .with_tip(TARGETS_TIP)
         .when(!targets(&animation).is_empty())
   }

   /// What the tab shows: the animations, and the chosen one's form.
   pub(super) fn animations(&self) -> Vec<Element> {
      let animation = self.chosen_animation();
      let has_targets = animation
         .as_ref()
         .is_some_and(|animation| !targets(animation).is_empty());
      let info = match &self.pictures.tileset {
         Some(tileset) => {
            let record = tileset.animations.get(self.animation);
            let frames = record.map_or(1, |record| record.frames.len());
            format!(
               "{frames} frames, offsets 0-{}; the targets of the tileset save {} bytes of ROM",
               frames.saturating_sub(1),
               animations::bytes_saved(tileset)
            )
         }
         None => "The tileset does not compile".to_string(),
      };
      let is_playing = self.target_view.is_playing();
      let list = vec![
         self.animation_list().growing(),
         buttons(
            "animation_buttons",
            [("add_animation", "Add", ""), ("remove_animation", "Remove", "")],
         ),
      ];
      let mut parts = self.animation_form();
      parts.extend([
         Element::heading("targets_heading", "Targets"),
         Element::group(
            Kind::Row,
            "target_buttons",
            vec![
               Element::check(
                  "use_targets",
                  "Several targets (the frames stored once)",
                  has_targets,
               )
               .when(animation.is_some()),
               Element::button(
                  "add_target",
                  "Add target",
                  "Another tile range showing the same frames",
               ),
               Element::button("remove_target", "Remove target", ""),
            ],
         ),
         self.target_table(),
         Element::text("target_info", info),
         Element::new(Kind::Canvas, View::Targets.id(), ""),
         Element::group(
            Kind::Row,
            "play_row",
            vec![
               Element::new(Kind::Toggle, "play", if is_playing { "Pause" } else { "Play" })
                  .with_value(is_playing),
               self.clock(),
            ],
         ),
      ]);
      vec![
         Element::group(Kind::Column, "animation_list", list).wide(NAMES_WIDTH),
         Element::group(Kind::Scroll, "animation_form", parts).growing(),
      ]
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   /// Takes an input of the tab. Tells whether it was for it.
   pub(super) fn animation_input(&mut self, id: &str, input: &Input) -> bool {
      if let Some(field) = id.strip_prefix(FIELD_PREFIX) {
         self.change_animation(field, input);
         return true;
      }

      let row = || input.text().and_then(|row| row.parse::<usize>().ok());
      let index = self.animation;

      match (id, input) {
         ("animations", _) => {
            self.animation = row().unwrap_or(self.animation);
            self.target = None;
         }
         ("add_animation", _) => self.add_animation(),
         ("remove_animation", _) => {
            if self.chosen_animation().is_some() {
               self.change("Remove animation", |tileset| animations::remove(tileset, index));
            } else {
               self.desk.explain("Remove animation", "animation");
            }
         }
         ("use_targets", _) if self.chosen_animation().is_some() => {
            self.change("Animation targets", |tileset| {
               if input.flag() {
                  animations::use_targets(tileset, index)
               } else {
                  animations::use_one_target(tileset, index)
               }
            });
         }
         ("add_target", _) => {
            if let Some(animation) = self.chosen_animation() {
               self.change("Add target", |tileset| {
                  let first = next_tiles(tileset, &animation);
                  animations::add_target(tileset, index, first, 0, None)
               });
            }
         }
         ("remove_target", _) => {
            if let Some(target) = self.target {
               self.change("Remove target", |tileset| {
                  animations::remove_target(tileset, index, target)
               });
            }
         }
         ("targets", Input::EditCell(row, column, text)) => self.change_target(row, *column, text),
         ("targets", _) => self.target = row(),
         ("play", _) => self.target_view.play(input.flag()),
         _ => return false,
      }

      true
   }

   fn change_animation(&mut self, field: &str, input: &Input) {
      let Some(animation) = self.chosen_animation() else {
         return;
      };
      let (is_fixed, index) = (self.is_fixed(), self.animation);
      let mut form = AnimationForm::of(&animation, is_fixed);
      form.set(field, input);
      let fields = form.fields(&animation, is_fixed);

      if !has_fields(&animation, &fields) {
         self.change("Animation", |tileset| animations::set(tileset, index, &fields));
      }
   }

   fn add_animation(&mut self) {
      let sheets = self.names("sheets");
      let (Some(first), Some(frames)) = (sheets.first(), sheets.last()) else {
         self
            .desk
            .say("The tileset needs a sheet first (its frames are another sheet's tiles)");
         return;
      };
      let taken: Vec<String> = self.read(|tileset| {
         let names = animations::of(tileset).iter();
         names
            .filter_map(|animation| animation.text("name"))
            .map(str::to_string)
            .collect()
      });
      let name = tilesets::unique_name(&taken, "animation");
      let mut fields = Vec::new();

      if !self.is_fixed() {
         fields.push(("tiles", TileName::new(first, 0).text().into()));
      }

      self.change("Add animation", |tileset| {
         animations::add(tileset, &name, frames, &fields)
      });
   }

   fn change_target(&mut self, row: &str, column: usize, text: &str) {
      let Ok(target) = row.parse::<usize>() else {
         return;
      };
      let (index, text, is_fixed) = (self.animation, stripped(text), self.is_fixed());
      let number = || text.parse::<i64>().ok().filter(|_| is_digits(text));
      let value: Option<Json> = match column {
         FIRST if is_fixed => number().map(Json::from),
         FIRST => Some(text).filter(|text| !text.is_empty()).map(Json::from),
         OFFSET => number().map(Json::from),
         PHASE if text.is_empty() => Some(Json::Null),
         PHASE => number().map(Json::from),
         _ => None,
      };
      let Some(value) = value else {
         self
            .desk
            .say("A target's first tile is a tile reference, its offset and phase numbers");
         return;
      };

      // Every target is written the same way: its tiles, its offset, its phase.
      self.change("Animation target", |tileset| {
         let first = first_key(tileset);
         let all = animations::of(tileset)
            .get(index)
            .map(targets)
            .unwrap_or_default();
         let items = all.iter().enumerate().map(|(at, old)| {
            let mut cells = [
               old.get(first).cloned().unwrap_or_default(),
               old.get("offset").cloned().unwrap_or(0.into()),
               old.get("phase").cloned().unwrap_or_default(),
            ];

            if let Some(cell) = cells.get_mut(column).filter(|_| at == target) {
               *cell = value.clone();
            }

            let [tiles, offset, phase] = cells;
            Json::object([(first, tiles), ("offset", offset), ("phase", phase)])
         });
         let items: Vec<Json> = items.collect();
         animations::set_targets(tileset, index, &items)
      });
   }
}
