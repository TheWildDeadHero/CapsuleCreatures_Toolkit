//! Door animations: assets whose frames show in place of a map's cells while a door opens and closes. Every change
//! is compiled first and refused when the game's build would refuse it.

use std::path::Path;

use super::door_sounds::{self, KnownSounds};
use super::{AssetFiles, AssetReport, manifest, palette_png, python_index};
use crate::compilers::assets::door::{self, CompiledDoor, DIRECTIONS};
use crate::compilers::text_encoder::default_page;
use crate::compilers::tile::TILE_SIZE;
use crate::documents::Document;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::python_text::{BY_PREFIX, DECIMAL, stripped, whole_number};
use crate::refuse;

/// The kind of a door asset.
pub const DOOR_KIND: &str = "door";

/// What the keys of doors begin with.
pub const DOOR_PREFIX: &str = "door:";

/// The ways a door's frames show: tiles loaded into the map's tile area, or map entries in place of the cells'.
pub const SHOWS: [&str; 2] = ["tiles", "override"];

/// The word for the closed door, which is the map itself.
pub const CLOSED_WORD: &str = "closed";

/// The word for a door that closes as it opens, backwards.
pub const REVERSE_WORD: &str = "reverse";

/// The word for tiles loaded at the end of the map's tile area.
pub const LOAD_END_WORD: &str = "end";

/// The two animations of a door.
pub const MOVES: [&str; 2] = ["open", "close"];

/// The tiles of a cell, for people.
pub const SLOTS: [&str; 4] = ["top-left", "top-right", "bottom-left", "bottom-right"];

/// Frames of a new door.
const NEW_FRAMES: i64 = 3;

/// Display frames each step of a new door shows.
const NEW_TICKS: i64 = 4;

/// Pixels per side of a cell.
const CELL_PIXELS: i64 = 2 * TILE_SIZE as i64;

/// The folder beside a manifest that sheets are copied to.
const SHEET_FOLDER: &str = "doors";

/// The keys that belong to one way of showing frames.
const SHOW_KEYS: [&str; 6] = ["sheet", "frame_tiles", "load_at", "entries", "frames", "show"];

/// The fields [`set_fields`] sets, in the order of their names.
const FIELDS: [&str; 4] = ["exit", "frame_tiles", "load_at", "sounds"];

/// What Python says of a place outside a list.
const NO_PLACE: &str = "list index out of range";

/// The doors of a manifest.
pub fn doors(data: &Json) -> impl Iterator<Item = &Json> {
   manifest::of_kind(data, DOOR_KIND)
}

/// The door of a key; other assets are refused.
pub fn get<'a>(data: &'a Json, key: &str) -> Outcome<&'a Json> {
   let asset = manifest::get(data, key)?;

   if asset.text("kind") != Some(DOOR_KIND) {
      let kind = plain(asset.get("kind").unwrap_or(&Json::Null));
      refuse!("{} is a {kind}, not a door", repr_text(key));
   }

   Ok(asset)
}

/// Cells across and down.
pub fn cells_of(asset: &Json) -> (i64, i64) {
   match asset.entries("cells") {
      [w, h] => (w.as_integer().unwrap_or(1), h.as_integer().unwrap_or(1)),
      _ => (1, 1),
   }
}

/// Map layers a door draws.
pub fn layers_of(asset: &Json) -> i64 {
   asset.integer("layers").unwrap_or(1)
}

/// How a door's frames show, of [`SHOWS`].
pub fn show_of(asset: &Json) -> String {
   asset.get("show").map_or(SHOWS[0].to_string(), plain)
}

fn shows_tiles(asset: &Json) -> bool {
   show_of(asset) == SHOWS[0]
}

fn empty_layer() -> Json {
   Json::array([0; SLOTS.len()])
}

/// A cell whose first layer shows a frame's own tiles.
fn tile_cell(cell: i64, layers: i64, frame_tiles: i64) -> Json {
   let slots = SLOTS.len() as i64;
   let own = (cell * slots..(cell + 1) * slots).map(|tile| {
      if tile < frame_tiles {
         Json::object([("tile", tile.into())])
      } else {
         0.into()
      }
   });
   let others = (1..layers).map(|_| empty_layer());
   Json::Array(std::iter::once(Json::array(own)).chain(others).collect())
}

/// A cell that shows tile 0.
fn plain_cell(layers: i64) -> Json {
   Json::Array((0..layers).map(|_| empty_layer()).collect())
}

/// Gives a door what a way of showing frames needs, without any picture yet.
fn set_empty_frames(asset: &mut Json, show: &str, layers: i64) {
   let (w, h) = cells_of(asset);
   let cells = 0..w.saturating_mul(h);

   if show == SHOWS[0] {
      let frame_tiles = cells.end * SLOTS.len() as i64;
      let size = [w * CELL_PIXELS, h * CELL_PIXELS * NEW_FRAMES];
      asset.set(
         "sheet",
         Json::object([("size", Json::array(size)), ("shapes", Json::Array(Vec::new()))]),
      );
      asset.set("frame_tiles", frame_tiles);
      asset.set(
         "entries",
         Json::array(cells.map(|cell| tile_cell(cell, layers, frame_tiles))),
      );
   } else {
      let frame = Json::array(cells.map(|_| plain_cell(layers)));
      asset.set("show", show);
      asset.set("frames", Json::array((0..NEW_FRAMES).map(|_| frame.clone())));
   }
}

/// Compiles a door as the game's build does.
pub fn report(data: &Json, asset: &Json, files: &AssetFiles) -> AssetReport {
   match default_page() {
      Ok(page) => manifest::compile(data, asset, files, &page),
      Err(problem) => AssetReport {
         error: Some(problem.message().to_string()),
         compiled: None,
      },
   }
}

/// Compiles a door; what is wrong with it is refused.
pub fn compiled(data: &Json, asset: &Json, files: &AssetFiles) -> Outcome<CompiledDoor> {
   let report = report(data, asset, files);

   if let Some(problem) = report.error {
      refuse!("{problem}");
   }

   let door = report.compiled.and_then(|assets| assets.doors.into_iter().next());
   match door {
      Some(door) => Ok(door),
      None => refuse!("not a door"),
   }
}

/// Adds a door that compiles.
pub fn new_door(
   data: &mut Json,
   key: &str,
   (w, h): (i64, i64),
   show: &str,
   place: Option<usize>,
   files: &AssetFiles,
) -> Outcome<()> {
   if !key.starts_with(DOOR_PREFIX) {
      refuse!("a door's key is {DOOR_PREFIX}NAME");
   }

   if !SHOWS.contains(&show) {
      refuse!("a door shows as {}", SHOWS.join(" or "));
   }

   let mut asset = Json::object([
      ("key", key.into()),
      ("kind", DOOR_KIND.into()),
      ("cells", Json::array([w, h])),
   ]);
   set_empty_frames(&mut asset, show, 1);
   let step = |frame: Json| Json::Array(vec![frame, NEW_TICKS.into()]);
   let mut steps = vec![step(CLOSED_WORD.into())];
   steps.extend((0..NEW_FRAMES).map(|frame| step(frame.into())));
   asset.set("open", Json::Array(steps));
   compiled(data, &asset, files)?;
   manifest::add(data, asset, place)
}

/// Changes a copy of a door, checks it and puts it in the door's place.
fn change(
   data: &mut Json,
   key: &str,
   files: &AssetFiles,
   change: impl FnOnce(&mut Json) -> Outcome<()>,
) -> Outcome<()> {
   let mut changed = manifest::get(data, key)?.clone();
   change(&mut changed)?;
   let report = report(data, &changed, files);

   if let Some(problem) = report.error {
      refuse!("{problem}");
   }

   *manifest::get_mut(data, key)? = changed;
   Ok(())
}

/// Cells of a door of another size: each stays where it is, counted from the bottom left.
fn resized(
   cells: &[Json],
   (old_w, old_h): (i64, i64),
   (w, h): (i64, i64),
   new: impl Fn(i64) -> Json,
) -> Json {
   let mut out = Vec::new();

   for y in 0..h {
      for x in 0..w {
         let old_y = old_h - (h - y);
         let is_old = (0..old_h).contains(&old_y) && x < old_w;
         let at = is_old
            .then_some(old_y * old_w + x)
            .and_then(|at| usize::try_from(at).ok());
         let own = at.and_then(|at| cells.get(at)).cloned();
         out.push(own.unwrap_or_else(|| new(y * w + x)));
      }
   }

   Json::Array(out)
}

/// Sets a door's size.
pub fn set_cells(data: &mut Json, key: &str, size: (i64, i64), files: &AssetFiles) -> Outcome<()> {
   change(data, key, files, |asset| {
      let (old, layers) = (cells_of(asset), layers_of(asset));
      asset.set("cells", Json::array([size.0, size.1]));

      if shows_tiles(asset) {
         let frame_tiles = asset.integer("frame_tiles").unwrap_or(0);
         let entries = resized(asset.entries("entries"), old, size, |cell| {
            tile_cell(cell, layers, frame_tiles)
         });
         asset.set("entries", entries);
      } else {
         let frames = asset.entries("frames").iter().map(|frame| {
            let cells = frame.as_array().map_or(&[][..], Vec::as_slice);
            resized(cells, old, size, |_| plain_cell(layers))
         });
         asset.set("frames", Json::Array(frames.collect()));
      }

      Ok(())
   })
}

/// Sets how many map layers a door draws.
pub fn set_layers(data: &mut Json, key: &str, layers: i64, files: &AssetFiles) -> Outcome<()> {
   let fitted = |cells: &[Json]| {
      let cells = cells.iter().map(|cell| {
         let own = cell.as_array().into_iter().flatten().cloned();
         let filled = own.chain(std::iter::repeat_with(empty_layer));
         Json::Array(filled.take(usize::try_from(layers).unwrap_or(0)).collect())
      });
      Json::Array(cells.collect())
   };
   change(data, key, files, |asset| {
      if layers == 1 {
         asset.remove("layers");
      } else {
         asset.set("layers", layers);
      }

      if shows_tiles(asset) {
         asset.set("entries", fitted(asset.entries("entries")));
      } else {
         let frames = asset.entries("frames").iter();
         let frames = frames.map(|frame| fitted(frame.as_array().map_or(&[][..], Vec::as_slice)));
         asset.set("frames", Json::Array(frames.collect()));
      }

      Ok(())
   })
}

/// Changes how a door's frames show; they are empty then.
pub fn set_show(data: &mut Json, key: &str, show: &str, files: &AssetFiles) -> Outcome<()> {
   change(data, key, files, |asset| {
      if show_of(asset) == show {
         return Ok(());
      }

      let layers = layers_of(asset);

      for name in SHOW_KEYS {
         asset.remove(name);
      }

      set_empty_frames(asset, show, layers);

      for name in MOVES {
         let Some(steps) = asset.get(name).and_then(Json::as_array) else {
            continue;
         };
         let is_kept = |step: &&Json| {
            let frame = step.as_array().and_then(|step| step.first());
            frame.is_some_and(|frame| {
               frame.as_text() == Some(CLOSED_WORD)
                  || frame.as_integer().is_some_and(|frame| frame < NEW_FRAMES)
            })
         };
         let mut kept: Vec<Json> = steps.iter().filter(is_kept).cloned().collect();

         if kept.is_empty() {
            kept.push(Json::Array(vec![CLOSED_WORD.into(), NEW_TICKS.into()]));
         }

         asset.set(name, Json::Array(kept));
      }

      Ok(())
   })
}

/// Sets a door's exit, load place, tiles of a frame or sounds; nothing or the usual value takes a field out.
pub fn set_fields(
   data: &mut Json,
   key: &str,
   fields: Vec<(&str, Option<Json>)>,
   files: &AssetFiles,
) -> Outcome<()> {
   let mut unknown: Vec<&str> = fields
      .iter()
      .map(|(name, _)| *name)
      .filter(|name| !FIELDS.contains(name))
      .collect();

   if !unknown.is_empty() {
      unknown.sort_unstable();
      refuse!(
         "set_fields() sets {}, not {}",
         FIELDS.join(", "),
         unknown.join(", ")
      );
   }

   change(data, key, files, |asset| {
      for (name, value) in fields {
         let usual = match name {
            "exit" => Some(DIRECTIONS[0]),
            "load_at" => Some(LOAD_END_WORD),
            _ => None,
         };
         let value = value.map(|value| match value {
            Json::Object(mut sounds) if name == "sounds" => {
               sounds.retain(|_, sound| sound.is_true());
               Json::Object(sounds)
            }
            value => value,
         });
         let is_usual = |value: &Json| {
            let is_empty = value.as_object().is_some_and(|value| value.is_empty());
            value.is_null() || is_empty || (usual.is_some() && value.as_text() == usual)
         };

         match value.filter(|value| !is_usual(value)) {
            Some(value) => asset.set(name, value),
            None => {
               asset.remove(name);
            }
         }
      }

      Ok(())
   })
}

/// One of the entries a door draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntryPlace {
   /// The frame, for a door whose frames are map entries.
   pub frame: i64,
   /// The cell, the top row first.
   pub cell: i64,
   /// The layer.
   pub layer: i64,
   /// The tile of the cell, of [`SLOTS`].
   pub slot: i64,
}

impl EntryPlace {
   /// The lists it is in, from the outermost.
   fn path(self, asset: &Json) -> (&'static str, Vec<i64>) {
      let places = [self.cell, self.layer, self.slot];

      if shows_tiles(asset) {
         ("entries", places.to_vec())
      } else {
         ("frames", std::iter::once(self.frame).chain(places).collect())
      }
   }
}

/// An entry of a door.
pub fn entry(asset: &Json, place: EntryPlace) -> Outcome<&Json> {
   let (list, places) = place.path(asset);
   let mut found = asset.get(list);

   for place in places {
      let list = found.and_then(Json::as_array);
      found = list.and_then(|list| list.get(python_index(place, list.len())?));
   }

   match found {
      Some(entry) => Ok(entry),
      None => refuse!("{NO_PLACE}"),
   }
}

/// Sets an entry of a door.
pub fn set_entry(
   data: &mut Json,
   key: &str,
   place: EntryPlace,
   mut entry: Json,
   files: &AssetFiles,
) -> Outcome<()> {
   for name in ["palette", "flip"] {
      if entry.get(name).is_some_and(|value| !value.is_true()) {
         entry.remove(name);
      }
   }

   change(data, key, files, |asset| {
      let (list, places) = place.path(asset);
      let mut found = asset.as_object_mut().and_then(|asset| asset.get_mut(list));

      for place in places {
         let list = found.and_then(Json::as_array_mut);
         found = list.and_then(|list| {
            let at = python_index(place, list.len())?;
            list.get_mut(at)
         });
      }

      match found {
         Some(found) => *found = entry,
         None => refuse!("{NO_PLACE}"),
      }

      Ok(())
   })
}

/// An entry for people: "t3 p1 h" for a tile of the frame, a number for a map entry.
pub fn entry_text(entry: &Json) -> Outcome<String> {
   if entry.as_object().is_none() {
      let number = match entry.as_text() {
         Some(text) => match whole_number(text, DECIMAL) {
            Some(number) => number,
            None => refuse!("invalid literal for int() with base 10: {}", repr_text(text)),
         },
         None => entry.as_integer().unwrap_or(0).into(),
      };
      return Ok(if number < 0 {
         format!("0x-{:03x}", number.unsigned_abs())
      } else {
         format!("0x{number:04x}")
      });
   }

   let mut words = vec![format!("t{}", entry.get("tile").map_or("0".to_string(), plain))];
   let part = |name: &str| entry.get(name).filter(|value| value.is_true()).map(plain);
   words.extend(part("palette").map(|bank| format!("p{bank}")));
   words.extend(part("flip"));
   Ok(words.join(" "))
}

/// Reads an entry: "tK [pB] [h|v|hv]" for a tile of the frame, or a map entry's number.
pub fn parse_entry(text: &str) -> Outcome<Json> {
   let lower = stripped(text).to_lowercase();
   let mut words = lower.split_whitespace();
   let Some(first) = words.next() else {
      refuse!("an entry is tK [pB] [h|v|hv], or a map entry");
   };
   let number = |word: &str, mark: char| {
      let digits = word.strip_prefix(mark)?;
      let is_number = !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
      is_number.then(|| digits.parse().unwrap_or(i64::MAX))
   };

   let Some(tile) = number(first, 't') else {
      return match whole_number(first, BY_PREFIX) {
         Some(entry) => Ok(i64::try_from(entry).unwrap_or(i64::MAX).into()),
         None => refuse!(
            "{} is not an entry (tK [pB] [h|v|hv], or a map entry)",
            repr_text(text)
         ),
      };
   };
   let mut entry = Json::object([("tile", tile.into())]);

   for word in words {
      if let Some(bank) = number(word, 'p') {
         entry.set("palette", bank);
      } else if ["h", "v", "hv"].contains(&word) {
         entry.set("flip", word);
      } else {
         refuse!("{}: an entry's words are tK, pB and h, v or hv", repr_text(word));
      }
   }

   Ok(entry)
}

/// Whether a door closes as it opens, backwards.
pub fn is_reverse(asset: &Json) -> bool {
   asset
      .get("close")
      .is_none_or(|close| close.as_text() == Some(REVERSE_WORD))
}

/// The steps of a door's move as they are written: a frame and its display frames.
fn written_steps<'a>(asset: &'a Json, which: &str) -> Vec<(&'a Json, &'a Json)> {
   let read = |step: &'a Json| {
      let step = step.as_array()?;
      Some((step.first()?, step.get(1)?))
   };

   if which == MOVES[1] && is_reverse(asset) {
      return asset.entries(MOVES[0]).iter().rev().filter_map(read).collect();
   }

   asset.entries(which).iter().filter_map(read).collect()
}

/// The steps of a door's move: a frame or [`CLOSED_WORD`], and display frames.
pub fn steps(asset: &Json, which: &str) -> Vec<(Json, i64)> {
   written_steps(asset, which)
      .into_iter()
      .map(|(frame, ticks)| (frame.clone(), ticks.as_integer().unwrap_or(0)))
      .collect()
}

/// Sets the steps of a door's move; for the closing nothing makes it the opening backwards.
pub fn set_steps(
   data: &mut Json,
   key: &str,
   which: &str,
   steps: Option<&[(Json, i64)]>,
   files: &AssetFiles,
) -> Outcome<()> {
   if !MOVES.contains(&which) {
      refuse!("a door's steps are its open or its close");
   }

   change(data, key, files, |asset| {
      let Some(steps) = steps else {
         if which == MOVES[0] {
            refuse!("only the close may be the open reversed");
         }

         asset.remove(which);
         return Ok(());
      };
      let steps = steps
         .iter()
         .map(|(frame, ticks)| Json::Array(vec![frame.clone(), (*ticks).into()]));
      asset.set(which, Json::Array(steps.collect()));
      Ok(())
   })
}

/// What a move shows in each display frame.
pub fn timeline(asset: &Json, which: &str) -> Vec<Json> {
   steps(asset, which)
      .into_iter()
      .flat_map(|(frame, ticks)| vec![frame; usize::try_from(ticks).unwrap_or(0)])
      .collect()
}

/// Copies a palette picture beside the manifest as a door's sheet, and gives its path there.
pub fn set_sheet_image(data: &mut Json, key: &str, picture: &Path, files: &AssetFiles) -> Outcome<String> {
   let name = key.split_once(':').map_or(key, |(_, name)| name);
   let name = stripped(name).to_lowercase().replace(' ', "_");
   let stem = if name.is_empty() { DOOR_KIND } else { &name };
   let path = files.unique_path(data, SHEET_FOLDER, stem);
   let bytes = std::fs::read(picture).map_err(|problem| palette_png::file_problem(&problem, picture))?;
   palette_png::write_file(&files.folder.join(&path), &bytes)?;
   change(data, key, files, |asset| {
      asset.set(
         "sheet",
         Json::object([("image", path.as_str().into()), ("indexed", true.into())]),
      );
      Ok(())
   })?;
   Ok(path)
}

/// The tiles of a door's sheet and how many are in a row.
pub fn sheet_tiles(asset: &Json, files: &AssetFiles) -> Outcome<(usize, Vec<crate::compilers::tile::Tile>)> {
   let key = plain(asset.get("key").unwrap_or(&Json::Null));
   let sheet = asset.get("sheet");
   let tiles = door::sheet_tiles(sheet, Some(files.folder), &key)?;
   let image = sheet.and_then(|sheet| sheet.text("image"));
   let width = match image {
      Some(image) => palette_png::read(&files.folder.join(image))?.w,
      None => {
         let size = sheet.map_or(&[][..], |sheet| sheet.entries("size"));
         let width = size.first().and_then(Json::as_integer);
         usize::try_from(width.unwrap_or(0)).unwrap_or(0)
      }
   };
   Ok((width / TILE_SIZE, tiles))
}

/// The doors of a manifest on lines of their own.
pub fn lines(document: &Document) -> Vec<String> {
   let data = document.data();
   let has_sounds = |door: &Json| door.get("sounds").is_some_and(Json::is_true);
   let known = doors(&data)
      .any(has_sounds)
      .then(|| door_sounds::known_sounds(document));
   doors(&data)
      .flat_map(|asset| summary(document, asset, known.as_ref()))
      .collect()
}

/// What a door is, and what is wrong with its sounds.
fn summary(document: &Document, asset: &Json, known: Option<&KnownSounds>) -> Vec<String> {
   let report = report(&document.data(), asset, &AssetFiles::of(document));
   let door = report.compiled.as_ref().and_then(|assets| assets.doors.first());
   let state = match (&report.error, door) {
      (None, Some(door)) => format!("{} frames", door.frame_count),
      (problem, _) => format!("error: {}", problem.as_deref().unwrap_or("None")),
   };
   let (w, h) = cells_of(asset);
   let line = format!(
      "{}: {w}x{h} cells, {}, {} layer(s), {state}",
      plain(asset.get("key").unwrap_or(&Json::Null)),
      show_of(asset),
      layers_of(asset)
   );
   let problems = known.map(|known| door_sounds::problems(asset, known));
   let problems = problems
      .into_iter()
      .flatten()
      .map(|problem| format!("  {problem}"));
   std::iter::once(line).chain(problems).collect()
}

/// A door with its steps, sounds and every entry.
pub fn detailed_lines(document: &Document, key: &str) -> Outcome<Vec<String>> {
   let data = document.data();
   let known = door_sounds::known_sounds(document);
   let mut lines = Vec::new();

   for asset in doors(&data).filter(|asset| asset.text("key") == Some(key)) {
      lines.extend(summary(document, asset, Some(&known)));
      let own = |name: &str, missing: &str| asset.get(name).map_or(missing.to_string(), plain);

      for which in MOVES {
         let how = if which == MOVES[1] && is_reverse(asset) {
            " (open reversed)"
         } else {
            ""
         };
         let steps: Vec<String> = written_steps(asset, which)
            .into_iter()
            .map(|(frame, ticks)| format!("{} x{}", plain(frame), plain(ticks)))
            .collect();
         lines.push(format!("  {which}{how}: {}", steps.join(", ")));
      }

      let sound = |which: &str| {
         let sounds = asset.get("sounds").and_then(|sounds| sounds.get(which));
         sounds.map_or("-".to_string(), plain)
      };
      lines.push(format!(
         "  sounds: open {}, close {}; exit {}",
         sound("open"),
         sound("close"),
         own("exit", DIRECTIONS[0])
      ));
      let frames = if shows_tiles(asset) {
         let image = asset.get("sheet").and_then(|sheet| sheet.get("image"));
         lines.push(format!(
            "  sheet {}, {} tiles a frame, loaded at {}",
            image.map_or("shapes".to_string(), plain),
            own("frame_tiles", "None"),
            own("load_at", LOAD_END_WORD)
         ));
         vec![(0, String::new())]
      } else {
         let count = asset.entries("frames").len() as i64;
         (0..count)
            .map(|frame| (frame, format!("frame {frame} ")))
            .collect()
      };
      let (w, h) = cells_of(asset);

      for (frame, label) in frames {
         for cell in 0..w * h {
            for layer in 0..layers_of(asset) {
               let texts = (0..SLOTS.len() as i64).map(|slot| {
                  let place = EntryPlace {
                     frame,
                     cell,
                     layer,
                     slot,
                  };
                  entry(asset, place).and_then(entry_text)
               });
               let texts: Vec<String> = texts.collect::<Outcome<_>>()?;
               lines.push(format!("  {label}cell {cell} layer {layer}: {}", texts.join(" ")));
            }
         }
      }
   }

   Ok(lines)
}
