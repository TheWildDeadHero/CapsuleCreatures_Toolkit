//! The animations of a tileset.

use super::*;

fn phase_of(given: &Json, period: i64, at: &str) -> Outcome<Option<i64>> {
   given
      .given("phase")
      .map(|phase| integer(Some(phase), 0, period - 1, &format!("{at} phase")))
      .transpose()
}

fn animation_flags(given: &Json, at: &str) -> Outcome<i64> {
   let from_sheet = flag(given, "from_sheet", false, at)?;
   let word = if given.has("on_shift") {
      given.text("on_shift")
   } else {
      Some(ON_SHIFT[0].0)
   };
   let Some((_, bits)) = ON_SHIFT.iter().find(|(name, _)| Some(*name) == word) else {
      refuse!(
         "{at}: on_shift must be one of {}",
         ON_SHIFT.map(|(name, _)| name).join(", ")
      );
   };
   Ok(bits | if from_sheet { FROM_SHEET } else { 0 })
}

/// Tiles an animation target replaces.
struct Span {
   sheet: Option<String>,
   first: usize,
   count: usize,
   name: String,
}

/// Refuses two animation targets that replace the same tile.
fn check_overlap(mut spans: Vec<Span>, at: &str) -> Outcome<()> {
   spans.sort_by(|a, b| (&a.sheet, a.first).cmp(&(&b.sheet, b.first)));

   for pair in spans.windows(2) {
      let [a, b] = pair else {
         continue;
      };

      if a.sheet == b.sheet && b.first < a.first + a.count {
         refuse!(
            "{at}: animation targets {} and {} both replace tile {}",
            a.name,
            b.name,
            b.first
         );
      }
   }

   Ok(())
}

/// A quotient as Python shows it with "%g": up to six digits, without zeros at the end.
fn short_quotient(tiles: usize, count: usize) -> String {
   const SIGNIFICANT_DIGITS: usize = 6;
   let value = tiles as f64 / count as f64;
   let whole_digits = (value as u64).to_string().len();
   let text = format!("{value:.*}", SIGNIFICANT_DIGITS.saturating_sub(whole_digits));
   if text.contains('.') {
      text.trim_end_matches('0').trim_end_matches('.').to_string()
   } else {
      text
   }
}

fn check_frame_count(tiles: usize, count: usize, is_fixed: bool, at: &str) -> Outcome<()> {
   let frames = tiles / count;
   let in_range = (MIN_ANIMATION_FRAMES..=MAX_ANIMATION_FRAMES).contains(&frames);

   if is_fixed && (!in_range || !tiles.is_multiple_of(count)) {
      refuse!(
         "{at}: frame sheet holds {tiles} tiles, so {} frames of {count}; needs a whole \
          {MIN_ANIMATION_FRAMES}-{MAX_ANIMATION_FRAMES}",
         short_quotient(tiles, count)
      );
   }

   if !in_range {
      refuse!(
         "{at}: frame sheet holds {tiles} tiles, so {frames} frames; needs \
          {MIN_ANIMATION_FRAMES}-{MAX_ANIMATION_FRAMES}"
      );
   }

   Ok(())
}

impl TilesetCompiler<'_> {
   pub(super) fn compile_animations(&mut self) -> Outcome<()> {
      let is_fixed = self.tileset.place.is_some();
      let mut animations = Vec::new();
      let mut spans = Vec::new();

      for (i, given) in self.list("animations")?.iter().enumerate() {
         let at = format!("{} animation {i}", self.at);
         check_keys(
            Some(given),
            if is_fixed {
               FIXED_ANIMATION_KEYS
            } else {
               ANIMATION_KEYS
            },
            &at,
         )?;
         let count = integer_or(
            given,
            "count",
            1,
            (1, MAX_ANIMATION_TILES),
            &format!("{at} count"),
         )? as usize;
         let Some(sheet) = given
            .text("frames")
            .and_then(|name| self.tileset.sheets.get(name))
         else {
            refuse!("{at}: frames must name a sheet of this tileset");
         };

         check_frame_count(sheet.tile_count(), count, is_fixed, &at)?;
         let frame_count = sheet.tile_count() / count;
         let range = (1, MAX_ANIMATION_PERIOD);
         let period = integer_or(
            given,
            "period",
            DEFAULT_ANIMATION_PERIOD,
            range,
            &format!("{at} period"),
         )?;
         let mut targets = self.compile_targets(given, sheet, count, frame_count, period, &at)?;

         // Frames are stored from the first target's offset on, so its offset is 0 and the others' are relative.
         let turn = targets[0].offset;
         let mut frames = Vec::with_capacity(frame_count);

         for target in &mut targets {
            target.offset = (target.offset + frame_count - turn) % frame_count;
         }

         for k in 0..frame_count {
            let first = (k + turn) % frame_count * count;
            frames.push(
               (first..first + count)
                  .map(|tile| sheet.tile(tile, &at))
                  .collect::<Outcome<Vec<_>>>()?,
            );
         }

         let name = match given.get("name") {
            None => format!("animation {i}"),
            Some(Json::Text(name)) => name.clone(),
            Some(_) => refuse!("{at}: name must be text"),
         };

         for (k, target) in targets.iter().enumerate() {
            let shown = format!("{} target {k}", repr_text(&name));
            spans.push(Span {
               sheet: target.sheet.clone(),
               first: target.first,
               count,
               name: shown,
            });
         }

         animations.push(TileAnimation {
            name,
            count,
            period,
            flags: animation_flags(given, &at)?,
            frames,
            targets,
         });
      }

      check_overlap(spans, self.at)?;
      self.tileset.animations = animations;
      Ok(())
   }

   fn compile_targets(
      &self,
      given: &Json,
      frames: &Sheet,
      count: usize,
      frame_count: usize,
      period: i64,
      at: &str,
   ) -> Outcome<Vec<AnimationTarget>> {
      let is_fixed = self.tileset.place.is_some();
      let key = if is_fixed { "at" } else { "tiles" };
      let Some(raw) = given.given("targets") else {
         let phase = phase_of(given, period, at)?;
         let target = self.resolve_target(given.get(key), frames, count, at)?;
         return Ok(vec![AnimationTarget { phase, ..target }]);
      };

      if given.has(key) {
         refuse!("{at}: an animation with targets names its tiles in them (no '{key}')");
      }

      let most = MAX_ANIMATION_TARGETS + 1;
      let Some(listed) = raw.as_array().filter(|listed| (1..=most).contains(&listed.len())) else {
         refuse!("{at}: targets lists 1-{most} targets");
      };

      let mut targets = Vec::new();

      for (k, target) in listed.iter().enumerate() {
         let here = format!("{at} target {k}");
         check_keys(
            Some(target),
            if is_fixed { FIXED_TARGET_KEYS } else { TARGET_KEYS },
            &here,
         )?;
         let resolved = self.resolve_target(target.get(key), frames, count, &here)?;
         let range = (0, frame_count as i64 - 1);
         let offset = integer_or(
            target,
            "offset",
            0,
            range,
            &format!("{here} offset (a frame index)"),
         )? as usize;
         let phase = if target.has("phase") {
            phase_of(target, period, &here)?
         } else {
            phase_of(given, period, at)?
         };
         targets.push(AnimationTarget {
            offset,
            phase,
            ..resolved
         });
      }

      Ok(targets)
   }

   fn resolve_target(
      &self,
      value: Option<&Json>,
      frames: &Sheet,
      count: usize,
      at: &str,
   ) -> Outcome<AnimationTarget> {
      if let Some(place) = &self.tileset.place {
         let most = place.tiles as i64 - count as i64;
         let first = integer(
            value,
            0,
            most,
            &format!("{at} at (the place owns {} tiles)", place.tiles),
         )?;
         return Ok(AnimationTarget {
            sheet: None,
            first: first as usize,
            offset: 0,
            phase: None,
         });
      }

      let Some(target) = self
         .parse_ref(value, &format!("{at} tiles"))?
         .filter(|target| target.flips == 0)
      else {
         refuse!("{at}: tiles must be an unflipped 'sheet:index'");
      };
      let sheet = &self.tileset.sheets[&target.sheet];

      if target.index + count > sheet.tile_count() {
         let named = value.and_then(Json::as_text).unwrap_or_default();
         refuse!("{at}: {count} tiles from {named} run past the sheet (the frames' tiles must fit)");
      }

      if frames.group != sheet.group {
         let owner = sheet.group.split_once('/').map_or("", |(_, owner)| owner);
         refuse!(
            "{at}: frame sheet {} must share the palette of {} (\"palette\": \"@{owner}\")",
            repr_text(&frames.name),
            repr_text(&sheet.name)
         );
      }

      Ok(AnimationTarget {
         sheet: Some(target.sheet),
         first: target.index,
         offset: 0,
         phase: None,
      })
   }
}
