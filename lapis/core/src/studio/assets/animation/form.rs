//! The form of the sprites panel.

use super::*;

const NO_SPRITE: &str = "No sprite. Use New... or From images...";

/// The column with a step's picture.
const FRAME_COLUMN: usize = 0;

impl AnimationPanel {
   pub(super) fn list_pane(&self) -> Element {
      let session = &self.desk.session;
      let grid_tip = "A sprite whose frames are a grid: columns down, up, left (right mirrors left), one row per \
                      named frame";
      Element::group(
         Kind::Column,
         "list_pane",
         vec![
            Element::heading("sprites_heading", "Sprites"),
            asset_list(
               "sprites",
               self.key.as_deref(),
               &keys_of(session, "sprite"),
               session,
            ),
            buttons(
               "new_buttons",
               [
                  ("new", "New...", "Add an empty sprite"),
                  (
                     "from_images",
                     "From images...",
                     "Create a sprite from bitmap files",
                  ),
               ],
            ),
            Element::button("new_grid", "New direction grid...", grid_tip),
            buttons(
               "sprite_buttons",
               [("rename", "Rename...", ""), ("delete", "Delete", "")],
            ),
         ],
      )
   }

   /// The settings of the sprite; switched off without one.
   fn settings(&self, sprite: &Json) -> Vec<Element> {
      let is_there = self.sprite.is_some();
      let count = sprite.entries("animations").len().max(1);
      let is_streamed = sprite.get("stream") == Some(&true.into());
      let (used, limit) = sprites::tile_budget(sprite);
      let budget = is_there.then(|| {
         format!(
            "{} frames, {used}/{limit} tiles{}",
            sprite.entries("frames").len(),
            if is_streamed { " (streamed: one frame)" } else { "" }
         )
      });
      let stream_tip = "Only the frame shown is in the sprite slot's tiles (uploaded when it changes), so the frames \
                        together may use more tiles than a slot holds; one frame must fit";
      let table_tip = "The walk animations pause on one of two standing entries between steps and a new step starts \
                       after the other one, so the feet alternate: first stand, second stand, after the second, after \
                       the first";
      let table = self.step_table();
      let mut table_row = vec![
         Element::check("stream", "Streamed", is_streamed)
            .with_tip(stream_tip)
            .when(is_there),
         Element::check("has_steps", "Step table", table.is_some())
            .with_tip(table_tip)
            .when(is_there),
      ];
      table_row.extend((0..STEP_ENTRIES).map(|entry| {
         let value = table.as_ref().and_then(|table| table.get(entry)).copied();
         Element::number(
            format!("step.{entry}"),
            "",
            value.unwrap_or(0),
            0,
            MAX_TABLE_ENTRY,
         )
         .when(table.is_some())
      }));
      let numbers = (0..count).map(|number| (number.to_string(), number.to_string()));
      let row = |id: &str, elements: Vec<Element>| Element::group(Kind::Row, id, elements);
      vec![
         row(
            "sprite_row",
            vec![
               size_choice("size", "Size", self.size()).when(is_there),
               Element::choice("animation", "Animation", self.animation.to_string(), numbers).when(is_there),
               Element::button("add_animation", "+", "Add an animation (copy of this one)"),
               Element::button("remove_animation", "-", "Remove this animation"),
               Element::check("loop", "Loop", self.is_looped).when(is_there),
            ],
         ),
         row(
            "budget_row",
            vec![
               Element::text("budget", budget.unwrap_or_default()),
               picture("palette"),
            ],
         ),
         row("table_row", table_row),
      ]
   }

   fn steps_table(&self, sprite: &Json) -> Element {
      let frames = sprite.entries("frames");
      let rows = self.steps.iter().enumerate().map(|(i, step)| {
         let frame = step
            .frame
            .as_integer()
            .and_then(|frame| usize::try_from(frame).ok());
         let source = match frame.and_then(|frame| frames.get(frame)) {
            Some(frame) => frame.text("image").unwrap_or("shapes").to_string(),
            None => "?".to_string(),
         };
         let duration = step.duration.as_integer().unwrap_or(0);
         let flip = step.flip.as_integer().and_then(|flip| usize::try_from(flip).ok());
         let flip = flip
            .and_then(|flip| FLIP_NAMES.get(flip))
            .unwrap_or(&FLIP_NAMES[0]);
         let row = Row::new(
            i.to_string(),
            [
               format!("frame {}", plain(&step.frame)),
               plain(&step.duration),
               sprites::milliseconds(duration).to_string(),
               flip.to_string(),
            ],
         )
         .with_cell_tip(FRAME_COLUMN, source);

         match frame.and_then(|frame| self.pictures.get(frame)?.clone()) {
            Some(picture) => row.pictured(picture),
            None => row,
         }
      });
      let flips = FLIP_NAMES.map(|name| Choice {
         key: name.to_string(),
         label: name.to_string(),
      });
      let columns = [
         ("Frame", CellForm::Text),
         ("Duration (frames)", CellForm::Edit),
         ("ms", CellForm::Text),
         ("Mirrored", CellForm::Choice(flips.to_vec())),
      ];
      let chosen: Vec<String> = self.rows.iter().map(usize::to_string).collect();
      let mark = KEY_MARK.to_string();
      let mut table = Element::table("steps", chosen.join(&mark), columns, rows.collect())
         .growing()
         .when(self.sprite.is_some());
      table.many = true;
      table
   }

   pub(super) fn frames_pane(&self) -> Element {
      let none = Json::Null;
      let sprite = self.sprite.as_ref().unwrap_or(&none);
      let mut elements = self.settings(sprite);
      let problem = match &self.sprite {
         Some(_) => self.report.error.as_deref(),
         None => Some(NO_SPRITE),
      };
      elements.extend(problem.map(|problem| Element::problem("problem", problem)));
      let sheet_tip = "Add every frame of a palette PNG of frames of the sprite's size, its palette indices used as \
                       they are (imported sprites; the sprite needs a palette of its own)";
      elements.extend([
         self.steps_table(sprite),
         buttons(
            "step_buttons",
            [
               (
                  "import_images",
                  "Import images...",
                  "Add bitmap files as new frames",
               ),
               (
                  "replace_image",
                  "Replace image...",
                  "New bitmap for the selected step's frame",
               ),
               ("sheet", "Indexed sheet...", sheet_tip),
               (
                  "duplicate",
                  "Duplicate",
                  "Repeat the selected steps (no new tiles)",
               ),
               ("remove", "Remove", ""),
               ("up", "Up", ""),
               ("down", "Down", ""),
            ],
         ),
         Element::group(
            Kind::Row,
            "duration_row",
            vec![
               Element::number(
                  "duration",
                  "Selected steps show for",
                  self.duration,
                  1,
                  MAX_FRAME_DURATION,
               )
               .in_unit(" frames")
               .when(self.sprite.is_some()),
               Element::button("apply_duration", "Apply", ""),
            ],
         ),
      ]);
      Element::group(Kind::Column, "frames_pane", elements)
   }

   pub(super) fn playback_pane(&self) -> Element {
      let play = if self.clock.is_running() { "Pause" } else { "Play" };
      let slow_tip = "Preview the animation at half speed, as the engine plays a slow walk in place \
                      (gfx::sprites::set_half_speed())";
      Element::group(
         Kind::Scroll,
         "playback_pane",
         vec![
            picture("playback"),
            Element::group(
               Kind::Row,
               "play_row",
               vec![
                  Element::button("play", play, ""),
                  Element::number("zoom", "x", self.zoom, 1, MAX_ZOOM),
                  Element::check("half_speed", "Half speed", self.is_slow).with_tip(slow_tip),
               ],
            ),
            Element::text("position", &self.position_text),
         ],
      )
   }
}
