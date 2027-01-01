//! The Screen graphics tab: tiles, tilemaps and palettes of full-screen scenes.

mod form;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, asset_list, buttons, picture, still_there};
use super::picture_view::{Hit, Over, swatch_area, swatch_at, swatches};
use super::session::AssetSession;
use crate::assets::{AssetFiles, manifest};
use crate::compilers::assets::CompiledAssets;
use crate::compilers::assets::screen::{BitsPerPixel, MAX_SCREEN_COLORS};
use crate::compilers::colors::{Color5, Rgb};
use crate::compilers::tile::{FLIP_H, FLIP_V, TILE_SIZE};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::python_text::{BY_PREFIX, stripped, whole_number};
use crate::screens::drawing::{PreviewOptions, SWATCH, draw_tiles, palette_colors, preview};
use crate::screens::exchange::{ImportOptions, export_png, import_png};
use crate::screens::graphics::{
   self, BANK_SIZE, DEFAULT_SHEET_COLUMNS, GraphicKind, MAX_AFFINE_TILE, MAX_BANK, MAX_TILE, NEW_MAP_ROWS,
   NEW_TILES_SIZE, Paint, ROW_CELLS, map_columns,
};
use crate::studio::canvas::Paint as Ink;
use crate::studio::form::{Element, Input, Kind};
use crate::studio::json_text::JsonText;
use crate::studio::page::{Answer, Ask, AskKind};

/// Screen pixels per pixel of the preview at first, at most, and of the strip of tiles.
const PREVIEW_ZOOM: i64 = 3;
const MOST_ZOOM: i64 = 9;
const PICKER_ZOOM: usize = 2;

/// Width the preview starts with, in pixels.
const PREVIEW_WIDTH: i32 = 620;

/// Most pixels of a side of a canvas of tiles, and most rows of a map.
const MAX_CANVAS: i64 = 512;
const MAX_ROWS: i64 = 256;

/// Most tiles of a row that is recorded, and highest index of 8-bit tiles.
const MAX_COLUMNS: i64 = 255;
const MAX_INDEX: i64 = 255;

/// Around the chosen color.
const CHOSEN_FRAME: Ink = Ink(0xFFFF_3030);

const PNG_PATTERNS: [&str; 1] = ["*.png"];

const GRAY: &str = "(gray ramp)";
const NO_TILES: &str = "(none)";

const IMPORT: &str = "screen.import";
const IMPORT_AS: &str = "screen.import_as";
const EXPORT: &str = "screen.export";
const RENAME: &str = "screen.rename";
const NEW_PREFIX: &str = "screen.new.";

/// The two ways to import a picture.
const SCREEN_WAY: &str = "screen";
const SPRITES_WAY: &str = "sprites";

/// What a click on a map paints.
#[derive(Clone, Copy, Debug)]
struct Brush {
   tile: i64,
   bank: i64,
   is_flipped_h: bool,
   is_flipped_v: bool,
   w: i64,
   h: i64,
   step: i64,
}

/// The Screen graphics tab.
pub struct ScreenGraphicsPanel {
   desk: Desk,
   key: Option<String>,
   asset: Option<Json>,
   kind: Option<GraphicKind>,
   compiled: Option<CompiledAssets>,
   problem: Option<String>,
   shapes: JsonText,
   brush: Brush,
   /// The color chosen in the palette.
   color: usize,
   /// What the preview is drawn with; empty: chosen to be none.
   palette: Option<String>,
   tiles: Option<String>,
   bank: i64,
   first_tile: i64,
   zoom: i64,
   /// Tiles beside each other in the strip.
   strip_columns: usize,
   /// The picture that waits for a name.
   picture: PathBuf,
}

/// The key chosen, if one is.
fn chosen(key: &Option<String>) -> Option<&str> {
   key.as_deref().filter(|key| !key.is_empty())
}

/// Chooses the first key when the chosen one is gone.
fn follow(key: &mut Option<String>, keys: &[String]) {
   let is_known = |key: &String| key.is_empty() || keys.contains(key);

   if !key.as_ref().is_some_and(is_known) {
      *key = keys.first().cloned();
   }
}

impl ScreenGraphicsPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      Self {
         desk: Desk::new(session),
         key: None,
         asset: None,
         kind: None,
         compiled: None,
         problem: None,
         shapes: JsonText::default(),
         brush: Brush {
            tile: 0,
            bank: 0,
            is_flipped_h: false,
            is_flipped_v: false,
            w: 1,
            h: 1,
            step: 0,
         },
         color: 0,
         palette: None,
         tiles: None,
         bank: 0,
         first_tile: 0,
         zoom: PREVIEW_ZOOM,
         strip_columns: 1,
         picture: PathBuf::new(),
      }
   }

   fn keys(&self) -> Vec<String> {
      let data = self.desk.session.document.data();
      graphics::graphics(&data)
         .filter_map(|asset| asset.text("key").map(str::to_string))
         .collect()
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn edit(&mut self, label: &str, change: impl FnOnce(&mut Json, &str, &AssetFiles) -> Outcome<()>) -> bool {
      let Some(key) = self.key.clone() else {
         return false;
      };
      self
         .desk
         .edit(label, |data, files| change(data, &key, files))
         .is_some()
   }

   fn set(&mut self, name: &str, value: Option<Json>) {
      let is_same = self
         .asset
         .as_ref()
         .is_none_or(|asset| asset.get(name) == value.as_ref());

      if !is_same {
         self.edit(&format!("Set {name}"), |data, key, files| {
            graphics::set_fields(data, key, vec![(name.to_string(), value)], files)
         });
      }
   }

   fn is_affine(&self) -> bool {
      let affine = self.asset.as_ref().and_then(|asset| asset.get("affine"));
      affine.is_some_and(Json::is_true)
   }

   /// The map entry a click paints.
   fn entry(&self) -> i64 {
      let brush = self.brush;

      if self.is_affine() {
         return brush.tile & MAX_AFFINE_TILE;
      }

      let mut flips = 0;

      if brush.is_flipped_h {
         flips |= FLIP_H;
      }

      if brush.is_flipped_v {
         flips |= FLIP_V;
      }

      graphics::make_entry(brush.tile, brush.bank, flips).map_or(0, i64::from)
   }

   fn paint(&mut self, x: i64, y: i64) {
      let Some(asset) = &self.asset else {
         return;
      };
      let Some(cells) = asset.list("cells") else {
         self
            .desk
            .say("This tilemap reads a data file: Turn into cells first to paint it");
         return;
      };
      let columns = map_columns(asset);
      let rows = (cells.len() as i64 + columns - 1) / columns;
      let paint = Paint {
         x,
         y,
         w: self.brush.w.min(columns - x),
         h: self.brush.h.min(rows - y),
         entry: self.entry(),
         step: self.brush.step,
      };
      self.edit("Paint tilemap", |data, key, files| {
         graphics::paint(data, key, paint, files)
      });
   }

   fn colors(&self) -> &[Color5] {
      let palette = self
         .compiled
         .as_ref()
         .and_then(|compiled| compiled.palettes.first());
      palette.map_or(&[], |palette| &palette.colors)
   }

   fn set_color(&mut self, text: &str) {
      let text = stripped(text);
      let color: Json = if text.starts_with('#') {
         text.into()
      } else {
         match whole_number(text, BY_PREFIX) {
            Some(number) => i64::try_from(number).unwrap_or(i64::MAX).into(),
            None => {
               let text = repr_text(text);
               self
                  .desk
                  .say(format!("{text}: a colour is #rrggbb or a BGR555 number"));
               return;
            }
         }
      };
      let place = self.color as i64;
      self.edit("Set colour", |data, key, files| {
         graphics::set_color(data, key, place, color, files)
      });
   }

   fn change_block(&mut self, id: &str, input: &Input) {
      let block = self.asset.as_ref().and_then(|asset| asset.list("block"));
      let side = |at: usize| {
         let side = block.and_then(|block| block.get(at)).and_then(Json::as_integer);
         side.unwrap_or(1)
      };
      let (mut w, mut h) = (side(0), side(1));

      match id {
         "use_block" if !input.flag() => {
            self.set("block", None);
            return;
         }
         "block_w" => w = input.number().unwrap_or(w),
         "block_h" => h = input.number().unwrap_or(h),
         _ => {}
      }

      if id == "use_block" || block.is_some() {
         self.set("block", Some(Json::array([w, h])));
      }
   }

   fn change_brush(&mut self, part: &str, input: &Input) {
      let number = input.number().unwrap_or(0);

      match part {
         "tile" => self.brush.tile = number.clamp(0, MAX_TILE),
         "bank" => self.brush.bank = number.clamp(0, MAX_BANK),
         "h_flip" => self.brush.is_flipped_h = input.flag(),
         "v_flip" => self.brush.is_flipped_v = input.flag(),
         "w" => self.brush.w = number.clamp(1, 2 * ROW_CELLS),
         "h" => self.brush.h = number.clamp(1, 2 * ROW_CELLS),
         _ => self.brush.step = number.clamp(0, MAX_TILE),
      }
   }

   // -- pictures -----------------------------------------------------------------------------------------------------

   fn draw(&mut self) {
      let session = Rc::clone(&self.desk.session);
      let zoom = usize::try_from(self.zoom).unwrap_or(1);
      let Some(key) = &self.key else {
         self.desk.show("preview", None, zoom);
         self.desk.show("strip", None, PICKER_ZOOM);
         return;
      };
      let data = session.document.data();
      let options = PreviewOptions {
         palette: chosen(&self.palette),
         bank: self.bank,
         tiles: chosen(&self.tiles),
         first_tile: self.first_tile,
      };
      let shown = preview(&data, key, options, &session.files());
      let image = shown.map_err(|problem| self.problem = Some(problem.message().to_string()));
      self.desk.show("preview", image.ok(), zoom);
      let strip = self.strip(&data);
      self.desk.show("strip", strip, PICKER_ZOOM);

      if self.kind == Some(GraphicKind::Palette) {
         let colors: Vec<Option<Rgb>> = self.colors().iter().map(|color| Some(color.expanded())).collect();
         let count = colors.len().next_multiple_of(BANK_SIZE).max(BANK_SIZE);
         let mut shown = colors;
         shown.resize(count, None);
         self.desk.show("swatches", Some(swatches(&shown, BANK_SIZE)), 2);
         let frame = Over::Frame(swatch_area(self.color, BANK_SIZE), CHOSEN_FRAME);
         self.desk.show_over("swatches", vec![frame]);
      }
   }

   /// The tiles of a map to choose from.
   fn strip(&mut self, data: &Json) -> Option<crate::compilers::PixelImage> {
      let session = Rc::clone(&self.desk.session);
      let key = chosen(&self.tiles).filter(|_| self.kind == Some(GraphicKind::Tilemap))?;
      let compiled = graphics::compiled(data, manifest::find(data, key)?, &session.files()).ok()?;
      let tiles = compiled.tiles.first()?;
      let colors = palette_colors(data, chosen(&self.palette), &session.files());
      let columns = DEFAULT_SHEET_COLUMNS as usize;
      let strip = draw_tiles(tiles, &colors, self.brush.bank, columns, None);
      self.strip_columns = (strip.w / TILE_SIZE).max(1);
      Some(strip)
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   // -- questions ----------------------------------------------------------------------------------------------------

   fn make(&mut self, kind: &str, name: &str) {
      let Some(kind) = GraphicKind::of_word(kind) else {
         return;
      };
      let key = kind.key(name);
      let label = format!("New {}", kind.word());
      let made = self.desk.edit(&label, |data, files| match kind {
         GraphicKind::Tiles => graphics::new_tiles(data, &key, NEW_TILES_SIZE, BitsPerPixel::Four, files),
         GraphicKind::Tilemap => graphics::new_tilemap(data, &key, (ROW_CELLS, NEW_MAP_ROWS), false, files),
         GraphicKind::Palette => graphics::new_palette(data, &key, 1, files),
      });

      if made.is_some() {
         self.key = made;
      }
   }

   fn ask_import(&mut self, path: PathBuf) {
      let stem = path
         .file_stem()
         .unwrap_or_default()
         .to_string_lossy()
         .to_uppercase();
      let ways = [
         (SCREEN_WAY, "a screen background (tiles, tilemap, palette)"),
         (SPRITES_WAY, "sprite frames (tiles in reading order, palette)"),
      ];
      let elements = vec![
         Element::choice("way", "Import as:", SCREEN_WAY, ways),
         Element::line("name", "Name:", stem),
      ];
      self.picture = path;
      self
         .desk
         .ask(Ask::form(IMPORT_AS, "Import indexed PNG", "Import", elements));
   }

   fn import(&mut self, name: &str, makes_map: bool) {
      let path = std::mem::take(&mut self.picture);
      let options = ImportOptions {
         makes_map,
         ..ImportOptions::default()
      };
      let added = self.desk.edit("Import screen graphics", |data, files| {
         import_png(data, name, &path, options, files)
      });

      if let Some(added) = added {
         self.key = added.first().cloned().or(self.key.take());
         self.desk.say(format!("Imported {}", added.join(", ")));
      }
   }

   fn export(&mut self, path: &Path) {
      let session = Rc::clone(&self.desk.session);
      let Some(key) = &self.key else {
         return;
      };
      let data = session.document.data();
      let written = export_png(
         &data,
         key,
         path,
         chosen(&self.palette),
         self.bank,
         &session.files(),
      );
      self.desk.say(match written {
         Ok(()) => format!("Wrote {}", path.display()),
         Err(problem) => problem.message().to_string(),
      });
   }
}

impl Panel for ScreenGraphicsPanel {
   fn id(&self) -> &'static str {
      "screen_graphics"
   }

   fn title(&self) -> &'static str {
      "Screen graphics"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let session = Rc::clone(&self.desk.session);
      let data = session.document.data();
      self.key = still_there(self.key.as_deref(), &self.keys());
      self.asset = self
         .key
         .as_ref()
         .and_then(|key| manifest::find(&data, key).cloned());
      self.kind = self.asset.as_ref().and_then(GraphicKind::of);
      let palettes = graphics::keys(&data, GraphicKind::Palette);
      let tiles = graphics::keys(&data, GraphicKind::Tiles);

      follow(&mut self.palette, &palettes);
      follow(&mut self.tiles, &tiles);
      let report = self
         .asset
         .as_ref()
         .map(|asset| graphics::report(&data, asset, &session.files()))
         .unwrap_or_default();
      drop(data);
      self.problem = report.error;
      self.compiled = report.compiled;
      let shapes = self.asset.as_ref().and_then(|asset| asset.get("shapes").cloned());
      self.shapes.show(shapes.unwrap_or(Json::Array(Vec::new())));
      let count = self.colors().len().next_multiple_of(BANK_SIZE).max(BANK_SIZE);
      self.color = self.color.min(count - 1);
      self.draw();
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "graphics_page",
         vec![
            self.list_pane().wide(LIST_WIDTH),
            self.asset_pane().growing(),
            self.preview_pane().wide(PREVIEW_WIDTH),
         ],
      )
   }

   fn hit(&mut self, view: &str, hit: Hit) {
      let Hit::Press(_, x, y) = hit else {
         return;
      };
      let tile = TILE_SIZE as i64;

      match (view, self.kind) {
         ("preview", Some(GraphicKind::Tilemap)) => {
            let (across, down) = self.desk.view(view).map(|view| view.pixels()).unwrap_or_default();

            if (0..across as i64).contains(&x) && (0..down as i64).contains(&y) {
               self.paint(x / tile, y / tile);
            }
         }
         ("preview", Some(GraphicKind::Palette)) => {
            let swatch = SWATCH as i64;
            let place = usize::try_from(y / swatch * BANK_SIZE as i64 + x / swatch);

            if let Some(place) = place.ok().filter(|_| x >= 0 && y >= 0) {
               self.color = place;
            }
         }
         ("swatches", _) => {
            let count = self.colors().len().next_multiple_of(BANK_SIZE).max(BANK_SIZE);

            if let Some(place) = swatch_at(x, y, BANK_SIZE, count) {
               self.color = place;
            }
         }
         ("strip", _) if x >= 0 && y >= 0 => {
            let place = y / tile * self.strip_columns as i64 + x / tile;
            self.brush.tile = (self.first_tile + place).clamp(0, MAX_TILE);
         }
         _ => return,
      }

      self.desk.touch();
      self.refresh();
   }

   fn input(&mut self, id: &str, input: Input) {
      let number = input.number().unwrap_or(0);
      let text = input.text().unwrap_or_default().to_string();

      if let Some(kind) = id.strip_prefix("new.") {
         let line = Element::line("name", "Name:", "NEW");
         let ask = Ask::form(
            &format!("{NEW_PREFIX}{kind}"),
            &format!("New {kind}"),
            "OK",
            vec![line],
         );
         self.desk.ask(ask);
         return;
      }

      if let Some(part) = id.strip_prefix("paint.") {
         self.change_brush(part, &input);
         return;
      }

      if let Some(part) = id.strip_prefix("shapes.") {
         if let Some(shapes) = self.shapes.input(part, &input) {
            self.edit("Tile shapes", |data, key, files| {
               graphics::set_shapes(data, key, shapes, files)
            });
         }

         return;
      }

      match id {
         "graphics" => self.key = Some(text),
         "import" => {
            let ask = Ask::path(IMPORT, AskKind::OpenFile, "Import indexed PNG", &PNG_PATTERNS);
            self.desk.ask(ask);
         }
         "rename" => {
            if let Some(key) = &self.key.clone() {
               self.desk.ask_key(RENAME, "Rename", key);
            }
         }
         "delete" => {
            if self.edit("Delete asset", |data, key, _| manifest::remove(data, key)) {
               self.key = None;
            }
         }
         "export" => {
            let key = self.key.as_deref().unwrap_or_default();
            let name = key.split_once(':').map_or(key, |(_, name)| name).to_lowercase();
            let ask = Ask::path(EXPORT, AskKind::SaveFile, "Export tiles", &PNG_PATTERNS)
               .starting(format!("{name}.png"));
            self.desk.ask(ask);
         }
         "bpp" | "width" | "height" | "fill" => self.set(id, Some(number.into())),
         "columns" => self.set(id, (number != 0).then(|| number.into())),
         "use_block" | "block_w" | "block_h" => self.change_block(id, &input),
         "map_columns" => self.set("columns", (number != ROW_CELLS).then(|| number.into())),
         "rows" => {
            self.edit("Tilemap rows", |data, key, files| {
               graphics::set_rows(data, key, number, files)
            });
         }
         "affine" => self.set(id, input.flag().then_some(true.into())),
         "to_cells" => {
            self.edit("Tilemap to cells", graphics::to_cells);
         }
         "banks" => {
            self.edit("Palette banks", |data, key, files| {
               graphics::set_banks(data, key, number, files)
            });
         }
         "color" | "color_text" => self.set_color(&text),
         "palette" => self.palette = Some(text),
         "tiles" => self.tiles = Some(text),
         "bank" => self.bank = number.clamp(0, MAX_BANK),
         "first_tile" => self.first_tile = number.clamp(0, MAX_TILE),
         "zoom" => self.zoom = number.clamp(1, MOST_ZOOM),
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let name = answer.name("name");
      let path = answer.name("path").map(PathBuf::from);

      match (id, name, path) {
         (IMPORT, _, Some(path)) => self.ask_import(path),
         (IMPORT_AS, Some(name), _) => self.import(name, answer.value("way") != Some(SPRITES_WAY)),
         (EXPORT, _, Some(path)) => self.export(&path),
         (RENAME, _, _) => {
            if let (Some(new), Some(old)) = (answer.name("key"), self.key.clone())
               && self.desk.rename("Rename asset", &old, new)
            {
               self.key = Some(new.to_string());
            }
         }
         (_, Some(name), _) => {
            if let Some(kind) = id.strip_prefix(NEW_PREFIX) {
               self.make(kind, name);
            }
         }
         _ => {}
      }
   }
}
