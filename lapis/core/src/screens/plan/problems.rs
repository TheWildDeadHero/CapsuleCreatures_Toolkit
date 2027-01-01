//! What would go wrong with a plan on the GBA.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use super::engine_words::{EngineList, max_sprites, max_steps, object_size};
use super::fades::{TRANSITIONS, check_exit, exit_of, out_calls, read_fade, transition};
use super::fields::{Section, items};
use super::memory::{
   BACKGROUND_BYTES, Layer, PlanAssets, Region, RegionKind, active_layers, layers_of_mode, object_banks,
   place_sheets, regions, window_storage,
};
use super::{MODES, OBJECT_TILES, is_name, mode_of, plan_files, steps_of};
use crate::compilers::assets::screen::BitsPerPixel;
use crate::compilers::tile::TILE_SIZE;
use crate::documents::Document;
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr, repr_text};
use crate::screens::graphics::{BANK_SIZE, BANKS, color_of};
use crate::texts::window::max_tiles;

/// How bad a problem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
   /// The screen would be wrong.
   Error,
   /// It may be meant.
   Warning,
}

/// Something wrong with a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
   /// How bad it is.
   pub severity: Severity,
   /// The part of the plan: a list and a place in it, or a word.
   pub place: String,
   /// What is wrong.
   pub message: String,
}

impl fmt::Display for Problem {
   fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
      let severity = match self.severity {
         Severity::Error => "error",
         Severity::Warning => "warning",
      };
      write!(f, "{severity}: {}: {}", self.place, self.message)
   }
}

/// The problems found so far.
#[derive(Default)]
struct Findings(Vec<Problem>);

impl Findings {
   fn error(&mut self, place: impl Into<String>, message: impl Into<String>) {
      self.add(Severity::Error, place.into(), message.into());
   }

   fn warning(&mut self, place: impl Into<String>, message: impl Into<String>) {
      self.add(Severity::Warning, place.into(), message.into());
   }

   fn add(&mut self, severity: Severity, place: String, message: String) {
      self.0.push(Problem {
         severity,
         place,
         message,
      });
   }
}

/// Looks for problems of a plan, errors first; without a manifest only for those the plan has by itself.
pub fn check(plan: &Json, manifest: Option<&Document>, with_later: bool) -> Outcome<Vec<Problem>> {
   let mut findings = Findings::default();

   if !plan.text("name").is_some_and(is_name) {
      let name = repr(plan.get("name").unwrap_or(&Json::Null));
      findings.error("plan", format!("name {name} is not snake_case"));
   }

   let Ok(mode) = mode_of(plan) else {
      let mode = repr(plan.get("mode").unwrap_or(&Json::Null));
      findings.error("plan", format!("mode {mode}: 0-{}", MODES - 1));
      return Ok(findings.0);
   };
   check_fields(plan, &mut findings);
   check_names(plan, &mut findings);
   check_layers(plan, mode, &mut findings);
   check_steps(plan, &mut findings)?;

   for moment in TRANSITIONS {
      match read_fade(&transition(plan, moment)) {
         Ok(Some(fade)) => {
            color_of(&fade.color)?;
         }
         Ok(None) => {}
         Err(problem) => findings.error(format!("transition {moment}"), problem.message()),
      }
   }

   check_exit_of(plan, manifest, &mut findings);

   for (i, window) in items(plan, Section::Windows).enumerate() {
      let storage = window_storage(window);

      if !storage.fits() {
         findings.error(
            format!("windows {i}"),
            format!(
               "it covers {} cells; a window has at most {} tiles (window::kMaxTiles)",
               storage.tiles(),
               max_tiles()
            ),
         );
      }
   }

   if let Some(manifest) = manifest {
      let assets = PlanAssets::new(manifest);
      check_layer_assets(plan, mode, &assets, &mut findings);
      check_windows(plan, with_later, &mut findings);
      check_memory(&regions(plan, &assets, with_later), &mut findings);
      check_sheets(plan, &assets, &mut findings);
      check_palettes(plan, &assets, &mut findings);
      check_sprites(plan, &assets, &mut findings)?;
   }

   findings.0.sort_by_key(|problem| problem.severity);
   Ok(findings.0)
}

fn check_fields(plan: &Json, findings: &mut Findings) {
   for section in Section::ALL {
      for (i, item) in items(plan, section).enumerate() {
         for (key, value) in item.data.as_object().into_iter().flatten() {
            let checked = section.field(key).and_then(|field| field.checked(value));

            if let Err(problem) = checked {
               findings.error(format!("{} {i}", section.key()), problem.message());
            }
         }
      }
   }
}

fn check_names(plan: &Json, findings: &mut Findings) {
   for section in [Section::Windows, Section::Sprites] {
      let key = section.key();
      let mut known: HashMap<String, usize> = HashMap::new();

      for (i, item) in items(plan, section).enumerate() {
         let name = item.text("name");

         if let Some(first) = known.get(&name) {
            findings.error(
               format!("{key} {i}"),
               format!(
                  "the name {} is {key} {first}'s too (the export names a constant after it)",
                  repr_text(&name)
               ),
            );
         }

         known.entry(name).or_insert(i);
      }
   }
}

fn check_layers(plan: &Json, mode: i64, findings: &mut Findings) {
   let mut known: BTreeMap<i64, usize> = BTreeMap::new();

   for (i, item) in items(plan, Section::Layers).enumerate() {
      let layer = Layer::new(item, mode);
      let (background, place) = (layer.background, format!("layers {i}"));

      if !item.is_on("later")
         && let Some(first) = known.insert(background, i)
      {
         findings.error(
            &*place,
            format!("BG{background} is in the plan twice (layers {first} and {i})"),
         );
      }

      if !layers_of_mode(mode).contains(&background) {
         let shown: Vec<String> = layers_of_mode(mode).iter().map(|bg| format!("BG{bg}")).collect();
         findings.error(
            &*place,
            format!(
               "mode {mode} has no BG{background} (it shows {})",
               shown.join(", ")
            ),
         );
      }

      if layer.is_affine && !item.is_on("bpp8") {
         findings.warning(
            place,
            format!("BG{background} is affine in mode {mode}: its tiles are 8bpp (bpp8 on)"),
         );
      }
   }
}

fn check_steps(plan: &Json, findings: &mut Findings) -> Outcome<()> {
   let known = EngineList::Steps.words()?;
   let is_list = plan.get("steps").is_none_or(|steps| steps.as_array().is_some());
   let steps = steps_of(plan)?;

   if !is_list {
      findings.error("steps", "steps is a list of words");
   } else if steps.iter().any(|step| !known.has(step)) || steps.len() as i64 > max_steps() {
      findings.error(
         "steps",
         format!("steps are at most {} of {}", max_steps(), known.joined(", ")),
      );
   }

   Ok(())
}

fn check_exit_of(plan: &Json, manifest: Option<&Document>, findings: &mut Findings) {
   if let Some(Err(problem)) = plan.get("exit").map(check_exit) {
      findings.error("exit", problem.message());
      return;
   }

   let exit = exit_of(plan);
   let calls = out_calls(plan).unwrap_or(0);

   if exit.is_at_once() && calls > 0 {
      findings.warning(
         "exit",
         format!(
            "{}() never plays the out fade ({calls} calls): the screen must fade itself first (or set out to none, \
             or leave with close())",
            exit.call
         ),
      );
   }

   if !exit.is_replaced() {
      return;
   }

   if exit.next.is_empty() {
      findings.warning("exit", format!("{}() names no next screen", exit.call));
      return;
   }

   let Some(manifest) = manifest else {
      return;
   };
   let has_name =
      |path: &std::path::PathBuf| json::load(path).is_ok_and(|plan| plan.text("name") == Some(&exit.next));

   if !plan_files(manifest).iter().any(has_name) {
      findings.warning(
         "exit",
         format!(
            "next screen {} is no plan beside the manifest",
            repr_text(&exit.next)
         ),
      );
   }
}

fn layer_kind(is_affine: bool) -> &'static str {
   if is_affine { "affine" } else { "a text" }
}

fn check_layer_assets(plan: &Json, mode: i64, assets: &PlanAssets, findings: &mut Findings) {
   for (i, item) in items(plan, Section::Layers).enumerate() {
      let layer = Layer::new(item, mode);
      let (background, place) = (layer.background, format!("layers {i}"));

      match assets.tiles(item) {
         Some(Err(problem)) => findings.error(&*place, format!("{}: {problem}", item.text("tiles"))),
         Some(Ok(tiles)) if tiles.depth != layer.depth() => findings.error(
            &*place,
            format!(
               "{} is {}bpp; BG{background} takes {}bpp tiles",
               item.text("tiles"),
               tiles.depth.bits(),
               layer.depth().bits()
            ),
         ),
         _ => {}
      }

      let map = match assets.tilemap(item) {
         Some(Ok(map)) => map,
         Some(Err(problem)) => {
            findings.error(place, format!("{}: {problem}", item.text("tilemap")));
            continue;
         }
         None => continue,
      };

      if map.is_affine != layer.is_affine {
         let own = if map.is_affine { "an affine" } else { "a text" };
         findings.error(
            &*place,
            format!(
               "{} is {own} map; BG{background} is {} layer in mode {mode}",
               item.text("tilemap"),
               layer_kind(layer.is_affine)
            ),
         );
      }

      let (w, h) = layer.cells();
      let room = w * h - item.number("tilemap_offset");

      if map.cells.len() as i64 > room {
         let offset = item.data.get("tilemap_offset").map_or("0".to_string(), plain);
         findings.warning(
            place,
            format!(
               "{} has {} entries; the map has room for {} from entry {offset} (the rest is not copied)",
               item.text("tilemap"),
               map.cells.len(),
               room.max(0)
            ),
         );
      }
   }
}

fn check_windows(plan: &Json, with_later: bool, findings: &mut Findings) {
   let layers = active_layers(plan, with_later);

   for (i, window) in items(plan, Section::Windows).enumerate() {
      let (place, background) = (format!("windows {i}"), window.number("bg"));
      let Some(layer) = layers.get(&background) else {
         findings.error(place, format!("BG{background} is not in the plan"));
         continue;
      };
      let (w, h) = layer.cells();
      let ends_past = |at: &str, size: &str, cells: i64| window.number(at) + window.number(size) > cells;

      if ends_past("x", "w", w) || ends_past("y", "h", h) {
         findings.error(place, format!("it goes past BG{background}'s {w} x {h} map"));
      }
   }
}

fn check_memory(found: &[Region], findings: &mut Findings) {
   for region in found.iter().filter(|region| region.end > BACKGROUND_BYTES) {
      findings.error(
         format!("BG{}", region.background),
         format!(
            "{} ends at 0x{:X}, past background video memory (0x{BACKGROUND_BYTES:X})",
            region.owner, region.end
         ),
      );
   }

   for (i, first) in found.iter().enumerate() {
      for second in &found[i + 1..] {
         let are_tiles = first.kind == RegionKind::Tiles && second.kind == RegionKind::Tiles;
         let is_same_load = are_tiles && first.source == second.source && first.start == second.start;

         if first.start >= second.end || second.start >= first.end || is_same_load {
            continue;
         }

         let place = format!("BG{}", second.background);

         if are_tiles {
            findings.warning(place, format!("{} overwrite {}", second.owner, first.owner));
            continue;
         }

         let how = match second.kind {
            RegionKind::Map => "is written over",
            RegionKind::Tiles => "overwrite",
         };
         findings.error(
            place,
            format!(
               "{} ({}) {how} {} ({})",
               second.owner,
               second.span(),
               first.owner,
               first.span()
            ),
         );
      }
   }
}

fn check_sheets(plan: &Json, assets: &PlanAssets, findings: &mut Findings) {
   let mut tags: HashMap<i64, usize> = HashMap::new();
   let places = place_sheets(plan, assets);

   for (i, (sheet, sheet_place)) in items(plan, Section::Sheets).zip(places).enumerate() {
      let place = format!("sheets {i}");
      let has_reserve = sheet.is_on("reserve");

      if let Some(first) = tags.get(&sheet_place.tag) {
         findings.error(
            &*place,
            format!("tag {} is sheets {first}'s too", sheet_place.tag),
         );
      }

      tags.entry(sheet_place.tag).or_insert(i);

      match assets.tiles(sheet) {
         None if !has_reserve => findings.error(&*place, "neither tiles nor a reserve"),
         None => {}
         Some(tiles) => {
            let key = sheet.text("tiles");

            match tiles {
               Err(problem) => findings.error(&*place, format!("{key}: {problem}")),
               Ok(tiles) if tiles.depth != BitsPerPixel::Four => {
                  findings.error(&*place, format!("{key} is 8bpp; sprite sheets are 4bpp"));
               }
               Ok(_) => {}
            }

            if has_reserve {
               findings.warning(
                  &*place,
                  "it loads tiles and reserves some: the reserve is ignored",
               );
            }
         }
      }

      if sheet_place.count != 0 && sheet_place.start.is_none() {
         findings.error(
            place,
            format!(
               "its {} tiles do not fit in sprite memory after the sheets before it ({OBJECT_TILES} tiles)",
               sheet_place.count
            ),
         );
      }
   }
}

fn check_palettes(plan: &Json, assets: &PlanAssets, findings: &mut Findings) {
   let banks = object_banks(plan);

   for (i, item) in items(plan, Section::Palettes).enumerate() {
      let place = format!("palettes {i}");
      let is_object = item.text("target") == "obj";
      let palette = match assets.palette(item) {
         Some(Ok(palette)) => palette,
         Some(Err(problem)) => {
            findings.error(place, format!("{}: {problem}", item.text("palette")));
            continue;
         }
         None => {
            findings.error(place, "no palette: pick a palette asset");
            continue;
         }
      };
      let from = item.number("from_bank");
      let has = palette.colors.len().div_ceil(BANK_SIZE) as i64 - from;
      let wanted = if is_object { 1 } else { item.number("banks") };

      if has < wanted {
         findings.warning(
            &*place,
            format!(
               "{} has {} bank(s) from bank {from}; {wanted} are loaded",
               item.text("palette"),
               has.max(0)
            ),
         );
      }

      let first = item.number("bank");

      if !is_object && first + wanted > BANKS as i64 {
         findings.error(
            &*place,
            format!("banks {first}-{}: BG memory has {BANKS}", first + wanted - 1),
         );
      }

      if is_object && !banks.contains_key(&item.number("tag")) {
         let tag = plain(item.data.get("tag").unwrap_or(&Json::Null));
         findings.error(place, format!("no OBJ bank is free for tag {tag}"));
      }
   }
}

fn check_sprites(plan: &Json, assets: &PlanAssets, findings: &mut Findings) -> Outcome<()> {
   let banks = object_banks(plan);
   let count = items(plan, Section::Sprites).count();

   if count as i64 > max_sprites() {
      findings.error(
         "sprites",
         format!("{count} sprites; a screen has {}", max_sprites()),
      );
   }

   // Of sheets with the same tag the last counts here.
   let sheets: HashMap<i64, i64> = place_sheets(plan, assets)
      .into_iter()
      .map(|place| (place.tag, place.count))
      .collect();

   for (i, sprite) in items(plan, Section::Sprites).enumerate() {
      let place = format!("sprites {i}");
      let (sheet, palette) = (sprite.number("sheet"), sprite.number("palette_tag"));

      if let Some(count) = sheets.get(&sheet) {
         let side = TILE_SIZE as i64;
         let (w, h) = object_size(&sprite.text("shape"), sprite.number("size"))?;
         let frame = sprite.number("frame");
         let needed = frame + w / side * (h / side);

         if needed > *count {
            findings.warning(
               &*place,
               format!(
                  "its frame shows tiles {frame}-{} of sheet {sheet}, which has {count}",
                  needed - 1
               ),
            );
         }
      } else {
         findings.error(&*place, format!("no sheet has tag {sheet}"));
      }

      if !banks.contains_key(&palette) {
         findings.error(place, format!("no OBJ palette has tag {palette}"));
      }
   }

   Ok(())
}
