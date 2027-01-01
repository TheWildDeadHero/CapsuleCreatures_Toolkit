//! Text box styles: the window a text is typed in, its frame, its fonts and colors. A style is an asset of the
//! manifest; the functions here find, add, change and check one.

use std::path::Path;

use super::box_fields::{
   FieldGroup, Limits, MOST_COLORS, checked_list, compiled_arrow, field, frame_number, limits,
   new_preview_colors, window_number,
};
use super::drawing::{BANK_COLORS, glyph_rows};
use super::menus;
use crate::assets::asset_tables::posix;
use crate::assets::manifest::{self, compile_text_box_style, control_fonts};
use crate::compilers::assets::text_box::{ARROW_KEYS, MAX_CONTROL_FONTS};
use crate::compilers::font_compiler::CompiledFont;
use crate::compilers::manifests::is_absolute;
use crate::compilers::text_encoder::CODE_END;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, plain, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The kind of a style among the assets.
pub const KIND: &str = "text_box";

/// Beginning of a style's key.
pub const KEY_PREFIX: &str = "text_box:";

/// Where older studios kept their styles, in the manifest's editor data.
const LEGACY_KEY: &str = "text_boxes";

/// Entries of a drawn frame: the outer and the inner line.
pub const FRAME_LINES: usize = 2;

/// The entries of a new style's drawn frame.
pub const NEW_FRAME_ENTRIES: [i64; FRAME_LINES] = [4, 5];

/// A new style's window.
const NEW_WINDOW: [(&str, i64); 9] = [
   ("x", 2),
   ("y", 15),
   ("width", 26),
   ("height", 4),
   ("top", 1),
   ("lines", 2),
   ("background", 1),
   ("ink", 2),
   ("shadow", 3),
];

/// Begins a check's message about something the build or the game refuses.
pub const ERROR_MARK: &str = "error:";

/// The styles of a manifest.
pub fn styles(data: &Json) -> impl Iterator<Item = &Json> {
   manifest::of_kind(data, KIND)
}

/// The keys of a manifest's styles.
pub fn keys(data: &Json) -> Vec<String> {
   styles(data).map(key_of).collect()
}

fn key_of(style: &Json) -> String {
   plain(style.get("key").unwrap_or(&Json::Null))
}

/// A style by its key.
pub fn find<'a>(data: &'a Json, key: &str) -> Outcome<&'a Json> {
   styles(data)
      .find(|style| style.text("key") == Some(key))
      .ok_or_else(|| no_style(key))
}

fn no_style(key: &str) -> StudioError {
   StudioError::new(format!("no text box style {}", repr_text(key)))
}

fn place_of(data: &Json, key: &str) -> Outcome<usize> {
   let is_it = |asset: &Json| asset.text("kind") == Some(KIND) && asset.text("key") == Some(key);
   data
      .entries("assets")
      .iter()
      .position(is_it)
      .ok_or_else(|| no_style(key))
}

/// A style by its key, to change it.
pub fn find_mut<'a>(data: &'a mut Json, key: &str) -> Outcome<&'a mut Json> {
   let place = place_of(data, key)?;
   Ok(&mut data.list_or_new("assets")[place])
}

/// The key a user means: "NAME" stands for "text_box:NAME".
pub fn full_key(key: &str) -> Outcome<String> {
   let key = stripped(key);

   if key.is_empty() {
      refuse!("a style has a key (text_box:NAME)");
   }

   Ok(if key.starts_with(KEY_PREFIX) {
      key.to_string()
   } else {
      format!("{KEY_PREFIX}{key}")
   })
}

fn new_style(key: &str, font: Option<&str>) -> Json {
   let mut style = Json::object([("key", key.into()), ("kind", KIND.into())]);

   if let Some(font) = font.filter(|font| !font.is_empty()) {
      style.set("font", font);
   }

   style.set(
      "window",
      Json::object(NEW_WINDOW.map(|(key, value)| (key, value.into()))),
   );
   style.set("frame", Json::object([("pad_left", 1.into())]));
   let preview = Json::object([
      ("frame_entries", Json::array(NEW_FRAME_ENTRIES)),
      ("colors", new_preview_colors()),
   ]);
   style.set("editor", Json::object([("preview", preview)]));
   style
}

/// Adds a style, new or like another one. Gives its key.
pub fn add_style(data: &mut Json, key: &str, font: Option<&str>, like: Option<&str>) -> Outcome<String> {
   let key = full_key(key)?;
   manifest::check_new_key(data, Some(&key.as_str().into()), None)?;
   let mut style = match like {
      Some(like) => find(data, like)?.clone(),
      None => new_style(&key, font),
   };
   style.set("key", key.as_str());

   if let Some(font) = font {
      style.set("font", font);
   }

   data.list_or_new("assets").push(style);
   Ok(key)
}

/// Removes a style.
pub fn remove_style(data: &mut Json, key: &str) -> Outcome<()> {
   let place = place_of(data, key)?;
   data.list_or_new("assets").remove(place);
   Ok(())
}

/// Where a setting is: in the window, the frame, the editors' preview, or the style itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
   /// A group of the engine's settings.
   Group(FieldGroup),
   /// The preview in the editors.
   Preview,
   /// The style.
   Style,
}

impl Place {
   /// The place a setting's prefix names ("window.x"); any other is the style itself.
   pub fn of(prefix: &str) -> Self {
      match FieldGroup::of(prefix) {
         Some(group) => Self::Group(group),
         None if prefix == "preview" => Self::Preview,
         None => Self::Style,
      }
   }

   /// Whether a setting there is a picture or colors the game stores.
   pub fn is_art(self, name: &str) -> bool {
      matches!(
         (self, name),
         (Self::Style, "palette")
            | (Self::Group(FieldGroup::Frame), "palette" | "image")
            | (Self::Group(FieldGroup::Window), "arrow_image")
      )
   }
}

/// Changes a setting of a style; nothing leaves it out.
pub fn set_value(data: &mut Json, key: &str, place: Place, name: &str, value: Option<Json>) -> Outcome<()> {
   let at = place_of(data, key)?;

   if place == Place::Style && name == "key" {
      let new = full_key(&value.map_or("None".to_string(), |value| plain(&value)))?;
      manifest::check_new_key(data, Some(&new.as_str().into()), Some(at))?;
      data.list_or_new("assets")[at].set("key", new);
      return Ok(());
   }

   let style = &mut data.list_or_new("assets")[at];

   match place {
      _ if place.is_art(name) => set_art(style, place, name, value),
      Place::Group(group) => set_number(style, group, name, value),
      Place::Preview => {
         let preview = style.object_or_new("editor").object_or_new("preview");
         set_preview(preview, name, value.unwrap_or(Json::Null))
      }
      Place::Style if name == "font" => {
         match value.filter(Json::is_true) {
            Some(font) => style.set("font", font),
            None => {
               style.remove("font");
            }
         }

         Ok(())
      }
      Place::Style => refuse!("a style has no setting {}", repr_text(name)),
   }
}

/// Takes a group out of a style when nothing is left in it.
fn drop_when_empty(style: &mut Json, group: FieldGroup) {
   if !style.get(group.key()).is_some_and(Json::is_true) {
      style.remove(group.key());
   }
}

fn set_number(style: &mut Json, group: FieldGroup, name: &str, value: Option<Json>) -> Outcome<()> {
   let Some(field) = field(group, name) else {
      refuse!(
         "the engine's text_box has no {} setting {}",
         group.key(),
         repr_text(name)
      );
   };
   let part = style.object_or_new(group.key());

   match value {
      None => {
         part.remove(name);
      }
      Some(value) if !field.words.is_empty() => {
         if !value.as_text().is_some_and(|word| field.words.contains(&word)) {
            refuse!("{name} is one of {}", field.words.join(", "));
         }

         part.set(name, value);
      }
      Some(value) => {
         let fits = value
            .as_integer()
            .is_some_and(|value| (field.low..=field.high).contains(&value));

         if !fits {
            refuse!("{name} is {}-{}", field.low, field.high);
         }

         part.set(name, value);
      }
   }

   drop_when_empty(style, group);
   Ok(())
}

/// An image's path as a manifest writes it.
fn image_path(value: Option<&Json>) -> Outcome<String> {
   let text = value.filter(|value| value.is_true()).map_or(String::new(), plain);
   let text = stripped(&text).replace('\\', "/");

   if text.is_empty() || is_absolute(&text) {
      refuse!("an image is a path relative to the manifest");
   }

   Ok(posix(&text))
}

fn set_art(style: &mut Json, place: Place, name: &str, value: Option<Json>) -> Outcome<()> {
   let part = match place {
      Place::Group(group) => style.object_or_new(group.key()),
      _ => &mut *style,
   };
   let value = match (name, value) {
      (_, None) => None,
      ("palette", Some(value)) => Some(checked_list(&value, 1, MOST_COLORS, || {
         format!("a palette is 1-{MOST_COLORS} colours (#rrggbb) for entries 1-{MOST_COLORS}")
      })?),
      ("image", Some(value)) => Some(image_path(Some(&value))?.into()),
      (_, Some(mut arrow)) => {
         let Some(entries) = arrow.as_object() else {
            refuse!("an arrow image is {{image, height, steps, delay}}");
         };
         let mut unknown: Vec<&str> = entries.keys().map(String::as_str).collect();
         unknown.retain(|key| !ARROW_KEYS.contains(key));
         unknown.sort_unstable();

         if !unknown.is_empty() {
            refuse!(
               "an arrow image has no setting {} (it takes {})",
               unknown.join(", "),
               ARROW_KEYS.join(", ")
            );
         }

         let path = image_path(arrow.get("image"))?;
         arrow.set("image", path);
         Some(arrow)
      }
   };

   match value {
      Some(value) => part.set(name, value),
      None => {
         part.remove(name);
      }
   }

   if let Place::Group(group) = place {
      drop_when_empty(style, group);
   }

   Ok(())
}

fn set_preview(preview: &mut Json, name: &str, value: Json) -> Outcome<()> {
   match name {
      "colors" => {
         let colors = checked_list(&value, 0, BANK_COLORS, || {
            format!("colors are at most {BANK_COLORS} hex colours (#rrggbb)")
         })?;
         preview.set("colors", colors);
      }
      "frame_entries" => {
         let is_entry = |entry: &Json| {
            entry
               .as_integer()
               .is_some_and(|entry| (0..BANK_COLORS as i64).contains(&entry))
         };
         let fits = value
            .as_array()
            .is_some_and(|entries| entries.len() == FRAME_LINES && entries.iter().all(is_entry));

         if !fits {
            refuse!("frame_entries are {FRAME_LINES} palette entries (outer, inner)");
         }

         preview.set("frame_entries", value);
      }
      "frame_image" if value.is_true() => preview.set("frame_image", posix(&plain(&value))),
      "frame_image" => {
         preview.remove("frame_image");
      }
      _ => refuse!("a style's preview has no setting {}", repr_text(name)),
   }

   Ok(())
}

/// Sets the font a style's font control chooses by a number; nothing takes it out.
pub fn set_control_font(data: &mut Json, key: &str, number: i64, font: Option<&str>) -> Outcome<()> {
   if !(0..MAX_CONTROL_FONTS as i64).contains(&number) {
      refuse!("a Font control's number is 0-{}", MAX_CONTROL_FONTS - 1);
   }

   let style = find_mut(data, key)?;
   let table = style.object_or_new("fonts");
   let number = number.to_string();

   match font.filter(|font| !font.is_empty()) {
      Some(font) => table.set(&number, font),
      None => {
         table.remove(&number);
      }
   }

   let mut fonts: Vec<(i64, Json)> = Vec::new();

   for (number, font) in table.as_object().into_iter().flatten() {
      let Ok(place) = number.parse() else {
         refuse!("invalid literal for int() with base 10: {}", repr_text(number));
      };
      fonts.push((place, font.clone()));
   }

   fonts.sort_by_key(|(number, _)| *number);

   if fonts.is_empty() {
      style.remove("fonts");
   } else {
      let fonts: JsonObject = fonts
         .into_iter()
         .map(|(number, font)| (number.to_string(), font))
         .collect();
      style.set("fonts", fonts);
   }

   Ok(())
}

/// The styles an older studio kept in the manifest's editor data.
pub fn legacy_styles(data: &Json) -> &[Json] {
   data
      .get("editor")
      .map_or(&[], |editor| editor.entries(LEGACY_KEY))
}

/// The key a style of an older studio gets: its name in capitals, other characters as "_".
fn legacy_key(name: &str) -> String {
   let parts: Vec<&str> = name
      .split(|c: char| !c.is_ascii_alphanumeric())
      .filter(|part| !part.is_empty())
      .collect();
   let name = parts.join("_").to_uppercase();
   let name = if name.is_empty() { "STYLE" } else { &name };
   format!("{KEY_PREFIX}{name}")
}

/// A style that was made an asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Migrated {
   /// Its old name.
   pub name: String,
   /// Its key now.
   pub key: String,
   /// The settings the engine no longer takes.
   pub dropped: Vec<String>,
}

/// Makes the styles of an older studio assets.
pub fn migrate(data: &mut Json) -> Vec<Migrated> {
   let mut done = Vec::new();

   for old in legacy_styles(data).to_vec() {
      let name = old.get("name").map_or("style".to_string(), plain);
      let first = legacy_key(&name);
      let mut key = first.clone();
      let mut count = 1;

      while manifest::find(data, &key).is_some() {
         count += 1;
         key = format!("{first}_{count}");
      }

      let mut asset = Json::object([("key", key.as_str().into()), ("kind", KIND.into())]);

      if let Some(font) = old.get("font").filter(|font| font.is_true()) {
         asset.set("font", font.clone());
      }

      let mut dropped = Vec::new();

      for group in FieldGroup::ALL {
         let mut part = Json::object([]);
         let given = old.get(group.key()).and_then(Json::as_object);

         for (setting, value) in given.into_iter().flatten() {
            if setting == "arrow" && value.as_integer() == Some(CODE_END.into()) {
               continue;
            }

            let is_kept = field(group, setting)
               .filter(|field| field.words.is_empty())
               .zip(value.as_integer())
               .is_some_and(|(field, value)| (field.low..=field.high).contains(&value));

            if is_kept {
               part.set(setting, value.clone());
            } else {
               dropped.push(format!("{}.{setting}", group.key()));
            }
         }

         if part.is_true() {
            asset.set(group.key(), part);
         }
      }

      if let Some(preview) = old.get("preview").filter(|preview| preview.as_object().is_some()) {
         asset.set("editor", Json::object([("preview", preview.clone())]));
      }

      data.list_or_new("assets").push(asset);
      done.push(Migrated { name, key, dropped });
   }

   if let Some(editor) = data.get_mut("editor") {
      editor.remove(LEGACY_KEY);
   }

   if data
      .get("editor")
      .and_then(Json::as_object)
      .is_some_and(JsonObject::is_empty)
   {
      data.remove("editor");
   }

   done
}

/// The cells of a style's frame with the part each shows.
pub fn frame_cells(style: &Json, limits: &Limits) -> Vec<((i64, i64), usize)> {
   let [x, y, width, height] = ["x", "y", "width", "height"].map(|name| window_number(style, name));
   let [left, top, right, bottom] =
      ["pad_left", "pad_top", "pad_right", "pad_bottom"].map(|name| frame_number(style, name));
   let (first_x, first_y) = (x - left - 1, y - top - 1);
   let (last_x, last_y) = (x + width + right, y + height + bottom);
   let part = |at: i64, first: i64, last: i64| {
      if at == first {
         0
      } else if at == last {
         limits.frame_columns - 1
      } else {
         1
      }
   };
   let is_inside = |column: i64, row: i64| (x..x + width).contains(&column) && (y..y + height).contains(&row);
   let mut cells = Vec::new();

   for row in first_y..=last_y {
      for column in first_x..=last_x {
         if column >= 0 && row >= 0 && !is_inside(column, row) {
            let shown = part(row, first_y, last_y) * limits.frame_columns + part(column, first_x, last_x);
            cells.push(((column, row), shown as usize));
         }
      }
   }

   cells
}

/// What is wrong with a style. The messages that begin with [`ERROR_MARK`] are about what the build or the game
/// refuses; the others are warnings. The known fonts are the manifest's; the font is the style's, compiled.
pub fn check(
   style: &Json,
   font: Option<&CompiledFont>,
   known_fonts: Option<&[String]>,
   folder: &Path,
) -> Outcome<Vec<String>> {
   let mut found = Vec::new();
   let mut error = |message: String| found.push(format!("{ERROR_MARK} {message}"));

   if let Err(problem) = compile_text_box_style(style, folder) {
      error(problem.to_string());
   }

   if let Some(known) = known_fonts {
      let is_known = |key: &str| known.iter().any(|own| own == key);

      match style.get("font").filter(|font| font.is_true()).map(plain) {
         None => {
            error("the style names no font (\"font\": a font asset of the manifest)".to_string());
         }
         Some(key) if !is_known(&key) => {
            error(format!(
               "font {} is no font asset of this manifest",
               repr_text(&key)
            ));
         }
         Some(_) => {}
      }

      let mut controls = control_fonts(style);
      controls.sort_unstable();

      for (number, key) in controls.iter().filter(|(_, key)| !is_known(key)) {
         error(format!(
            "Font control {number}: {} is no font asset of this manifest",
            repr_text(key)
         ));
      }
   }

   let limits = limits()?;
   check_places(style, &limits, &mut found);

   if let Some(font) = font {
      check_lines(style, &limits, font, folder, &mut found);
   }

   found.extend(menus::check(style, font));
   Ok(found)
}

/// Checks that a window and its frame fit the hardware.
fn check_places(style: &Json, limits: &Limits, found: &mut Vec<String>) {
   let window = |name: &str| window_number(style, name);
   let frame = |name: &str| frame_number(style, name);
   let Limits {
      layers,
      banks,
      max_tile,
      map_cells,
      screen: (right, bottom),
      ..
   } = *limits;
   let (width, height) = (window("width"), window("height"));
   let cells = width * height;
   let mut check = |is_wrong: bool, message: String| {
      if is_wrong {
         found.push(message);
      }
   };
   check(
      cells > limits.max_tiles,
      format!(
         "error: the window covers {cells} cells; a window has {} tiles (window::kMaxTiles)",
         limits.max_tiles
      ),
   );
   check(
      width == 0 || height == 0,
      "error: the window has no cells".to_string(),
   );
   check(
      window("bg") >= layers,
      format!("error: layer {}: there are {layers}", window("bg")),
   );
   check(
      window("palette_bank") >= banks,
      format!(
         "error: palette bank {}: a map cell names 0-{}",
         window("palette_bank"),
         banks - 1
      ),
   );
   check(
      frame("palette_bank") >= banks,
      format!(
         "error: frame palette bank {}: 0-{}",
         frame("palette_bank"),
         banks - 1
      ),
   );
   let last_tile = window("first_tile") + cells.max(1) - 1;
   check(
      last_tile > max_tile,
      format!("error: the window's tiles end at {last_tile}; a map cell names tiles 0-{max_tile}"),
   );
   check(
      frame("first_tile") + limits.frame_parts - 1 > max_tile,
      format!("error: the frame's tiles end past {max_tile}"),
   );
   let (end_x, end_y) = (window("x") + width, window("y") + height);
   check(
      end_x > map_cells || end_y > map_cells,
      format!("error: the window leaves the layer's {map_cells}x{map_cells} map"),
   );
   let ring = if style.given("frame").is_some() {
      frame_cells(style, limits)
   } else {
      Vec::new()
   };
   let passes = |x: i64, y: i64| ring.iter().any(|((column, row), _)| *column >= x || *row >= y);
   check(
      passes(right, bottom) || end_x > right || end_y > bottom,
      format!("warning: the box reaches past the {right}x{bottom}-cell screen"),
   );
   check(
      passes(map_cells, map_cells),
      "error: the frame leaves the layer's map".to_string(),
   );
}

/// Checks that a style's lines fit its window.
fn check_lines(style: &Json, limits: &Limits, font: &CompiledFont, folder: &Path, found: &mut Vec<String>) {
   let window = |name: &str| window_number(style, name);
   let (lines, top) = (window("lines"), window("top"));
   let height = window("height") * limits.tile;
   let line_height = font.line_height as i64;
   let last_line = top + (lines - 1).max(0) * line_height;
   let needed = last_line + inked_rows(font);

   if needed > height {
      found.push(format!(
         "warning: {lines} lines of {line_height} pixels from {top} reach pixel row {needed}; the window is \
          {height} high (the last line is cut)"
      ));
   }

   if window("left") >= window("width") * limits.tile {
      found.push("error: the text starts past the window's right edge".to_string());
   }

   if let Some(arrow) = compiled_arrow(style, folder)
      && last_line + arrow.height as i64 > height
   {
      found.push(format!(
         "warning: the arrow image ({} rows) at the last line reaches past the window's {height} pixel rows (cut)",
         arrow.height
      ));
   }
}

/// The lowest row any glyph of a font has a pixel in, from 1.
fn inked_rows(font: &CompiledFont) -> i64 {
   let (_, height) = font.cell;
   let lowest = font
      .glyphs
      .iter()
      .filter_map(|packed| {
         let row_bytes = packed.len() / height.max(1);
         let last = packed.iter().rposition(|&byte| byte != 0)?;
         Some(last / row_bytes.max(1) + 1)
      })
      .max();
   lowest.unwrap_or(0).min(glyph_rows(font)) as i64
}

/// The box a text table needs for a style's window: its width and its lines.
pub fn fitted_box(style: &Json) -> Outcome<(i64, i64)> {
   let width = window_number(style, "width") * limits()?.tile - window_number(style, "left");
   Ok((width.max(0), window_number(style, "lines")))
}
