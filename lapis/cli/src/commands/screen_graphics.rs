//! `capsule-studio screen-gfx ...`: the tiles, tilemaps and palettes of full-screen scenes.

use std::path::Path;

use studio_core::assets::{AssetFiles, manifest};
use studio_core::compilers::assets::screen::BitsPerPixel;
use studio_core::compilers::png_file;
use studio_core::documents::{ASSETS_SCHEMA, Document, DocumentRef};
use studio_core::json::{self, Json, repr_text};
use studio_core::python_text::{BY_PREFIX, whole_number};
use studio_core::screens::drawing::{PreviewOptions, preview};
use studio_core::screens::exchange::{self, ImportOptions};
use studio_core::screens::graphics::{
   self, GraphicKind, NEW_MAP_ROWS, NEW_TILES_SIZE, Paint, ROW_CELLS, bare_name,
};
use studio_core::{Outcome, refuse};

use super::common::{edit_and_save, open_or_new, size, unless_left_out};
use crate::parser::{Arguments, Parser};

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("screen-gfx", "screen graphics assets: tiles, tilemaps, palettes");
   group
      .argument("manifest")
      .help("asset manifest (capsule.assets/1)");
   group.commands_named("ACTION");

   let command = group.command("list", "the manifest's tiles, tilemaps and palettes");
   command.run(list);

   let command = group.command("show", "one asset (a palette's banks, a tilemap's rows)");
   command.argument("key");
   command.run(show);

   let command = group.command(
      "new",
      "a new asset: tiles (an empty shapes canvas), tilemap (tile 0 cells) or palette (gray ramps)",
   );
   command
      .argument("kind")
      .choices(GraphicKind::ALL.map(GraphicKind::word));
   command.argument("name").help("NAME or KIND:NAME");
   command
      .argument("--size")
      .help("tiles: WIDTHxHEIGHT pixels (default 32x8); tilemap: COLUMNSxROWS (default 32x32)");
   depth_argument(command);
   command
      .argument("--banks")
      .whole()
      .default(1)
      .help("palette banks");
   command
      .argument("--affine")
      .flag()
      .help("tilemap: one tile byte a cell");
   command.run(new);

   let command = group.command(
      "set",
      "fields FIELD=VALUE (JSON values; - removes a field), e.g. bpp=8 block=[2,2]",
   );
   command.argument("key");
   command.argument("fields").some();
   command.run(set);

   let command = group.command("color", "one palette entry: INDEX #rrggbb or a BGR555 number");
   command.argument("key");
   command.argument("index").whole();
   command.argument("value");
   command.run(color);

   let command = group.command("banks", "a palette's bank count (new banks are gray ramps)");
   command.argument("key");
   command.argument("count").whole();
   command.run(banks);

   let command = group.command(
      "paint",
      "write an entry into a cells tilemap: X Y ENTRY ('t3 p1 h' or a number)",
   );
   command.argument("key");
   command.argument("x").whole();
   command.argument("y").whole();
   command.argument("entry");
   command
      .argument("--size")
      .default("1x1")
      .help("WIDTHxHEIGHT cells (default 1x1)");
   command
      .argument("--step")
      .whole()
      .default(0)
      .help("tile step per cell (a run of tiles)");
   command.run(paint);

   let command = group.command("rows", "a cells tilemap's stored rows");
   command.argument("key");
   command.argument("count").whole();
   command.run(rows);

   let command = group.command(
      "to-cells",
      "a tilemap read from a data file becomes cells in the manifest",
   );
   command.argument("key");
   command.run(to_cells);

   let command = group.command(
      "import",
      "an indexed PNG to tiles (a data file beside the manifest), a tilemap and a palette",
   );
   command.argument("name");
   command.argument("image");
   depth_argument(command);
   command
      .argument("--no-map")
      .flag()
      .help("tiles only, in reading order");
   command.argument("--no-palette").flag();
   command
      .argument("--no-dedupe")
      .flag()
      .help("keep identical tiles");
   command
      .argument("--no-flips")
      .flag()
      .help("share only unflipped copies");
   command.run(import);

   let command = group.command("export", "a tiles asset as an indexed PNG");
   command.argument("key");
   command.argument("out");
   command
      .argument("--palette")
      .help("palette key (default: a gray ramp)");
   command.argument("--bank").whole().default(0);
   command.run(export);

   let command = group.command(
      "render",
      "a picture of an asset (tiles in a palette's bank, a tilemap with its tiles, a palette's swatches)",
   );
   command.argument("key");
   command.argument("out");
   command.argument("--palette").help("palette key");
   command.argument("--bank").whole().default(0);
   command
      .argument("--tiles")
      .help("tilemap: the tiles key it is drawn with");
   command
      .argument("--first-tile")
      .whole()
      .default(0)
      .help("tilemap: the tiles' first number");
   command.run(render);
}

fn depth_argument(command: &mut Parser) {
   let depths = [BitsPerPixel::Four, BitsPerPixel::Eight].map(|depth| depth.bits().to_string());
   command.argument("--bpp").whole().choices(depths).default(4);
}

fn depth(given: &Arguments) -> BitsPerPixel {
   if given.whole("bpp") == BitsPerPixel::Eight.bits() as i64 {
      BitsPerPixel::Eight
   } else {
      BitsPerPixel::Four
   }
}

/// A command's word as a value: JSON, or else a text.
pub fn json_or_text(text: &str) -> Json {
   json::parse(text).unwrap_or_else(|_| text.into())
}

/// "FIELD=VALUE" words, in their order; of a field given twice the last counts.
pub fn assignments(words: &[String]) -> Outcome<Vec<(String, String)>> {
   let mut fields: Vec<(String, String)> = Vec::new();

   for word in words {
      let Some((name, value)) = word.split_once('=').filter(|(name, _)| !name.is_empty()) else {
         refuse!("fields look like FIELD=VALUE, got {}", repr_text(word));
      };

      match fields.iter_mut().find(|(known, _)| known == name) {
         Some((_, known)) => *known = value.to_string(),
         None => fields.push((name.to_string(), value.to_string())),
      }
   }

   Ok(fields)
}

fn open(given: &Arguments) -> Outcome<DocumentRef> {
   open_or_new(Path::new(given.text("manifest")), ASSETS_SCHEMA)
}

/// The manifest a command names, which has the screen graphics it names.
fn open_with_key(given: &Arguments) -> Outcome<(DocumentRef, &str)> {
   let document = open(given)?;
   let key = given.text("key");
   graphics::get(&document.data(), key)?;
   Ok((document, key))
}

fn print_asset(document: &Document, key: &str) -> Outcome<()> {
   for line in graphics::detailed_lines(&document.data(), key, &AssetFiles::of(document))? {
      println!("{line}");
   }

   Ok(())
}

fn print_summary(document: &Document, key: &str) -> Outcome<()> {
   let data = document.data();
   let asset = manifest::get(&data, key)?;
   println!("{}", graphics::describe(&data, asset, &AssetFiles::of(document)));
   Ok(())
}

fn list(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let lines = graphics::lines(&document.data(), &AssetFiles::of(&document));

   if lines.is_empty() {
      println!("no tiles, tilemaps or palettes");
   }

   for line in lines {
      println!("{line}");
   }

   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_with_key(given)?;
   print_asset(&document, key)?;
   Ok(0)
}

fn new(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let kind = given.text("kind");
   let name = bare_name(given.text("name"));
   let given_size = given.maybe("size").filter(|size| !size.is_empty());
   let files = AssetFiles::of(&document);
   let key = edit_and_save(
      &document,
      &format!("New {kind}"),
      |data| match GraphicKind::of_word(kind) {
         Some(GraphicKind::Tiles) => {
            let size = given_size.map_or(Ok(NEW_TILES_SIZE), size)?;
            graphics::new_tiles(data, name, size, depth(given), &files)
         }
         Some(GraphicKind::Tilemap) => {
            let size = given_size.map_or(Ok((ROW_CELLS, NEW_MAP_ROWS)), size)?;
            graphics::new_tilemap(data, name, size, given.flag("affine"), &files)
         }
         _ => graphics::new_palette(data, name, given.whole("banks"), &files),
      },
   )?;
   print_asset(&document, &key)?;
   Ok(0)
}

/// Changes the asset a command names and saves the manifest.
fn edit(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut Json, &str, &AssetFiles) -> Outcome<()>,
) -> Outcome<DocumentRef> {
   let (document, key) = open_with_key(given)?;
   let files = AssetFiles::of(&document);
   edit_and_save(&document, label, |data| change(data, key, &files))?;
   Ok(document)
}

fn set(given: &Arguments) -> Outcome<u8> {
   open_with_key(given)?;
   let fields = assignments(&given.list("fields"))?
      .into_iter()
      .map(|(name, value)| (name, unless_left_out(&value).map(json_or_text)))
      .collect();
   let document = edit(given, "Set fields", |data, key, files| {
      graphics::set_fields(data, key, fields, files)
   })?;
   print_asset(&document, given.text("key"))?;
   Ok(0)
}

fn color(given: &Arguments) -> Outcome<u8> {
   open_with_key(given)?;
   let text = given.text("value");
   let color: Json = if text.starts_with('#') {
      text.into()
   } else {
      match whole_number(text, BY_PREFIX).map(i64::try_from) {
         Some(number) => number.unwrap_or(i64::MAX).into(),
         None => refuse!("invalid literal for int() with base 0: {}", repr_text(text)),
      }
   };
   let document = edit(given, "Set colour", |data, key, files| {
      graphics::set_color(data, key, given.whole("index"), color, files)
   })?;
   print_asset(&document, given.text("key"))?;
   Ok(0)
}

fn banks(given: &Arguments) -> Outcome<u8> {
   let document = edit(given, "Palette banks", |data, key, files| {
      graphics::set_banks(data, key, given.whole("count"), files)
   })?;
   print_asset(&document, given.text("key"))?;
   Ok(0)
}

fn paint(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_with_key(given)?;
   let (w, h) = size(given.text("size"))?;
   let is_affine = manifest::get(&document.data(), key)?
      .get("affine")
      .is_some_and(Json::is_true);
   let entry = graphics::parse_entry(given.text("entry"), is_affine)?;
   let (x, y, step) = (given.whole("x"), given.whole("y"), given.whole("step"));
   edit(given, "Paint tilemap", |data, key, files| {
      let paint = Paint {
         x,
         y,
         w,
         h,
         entry,
         step,
      };
      graphics::paint(data, key, paint, files)
   })?;
   println!(
      "{key}: {} cell(s) from {x},{y} = {}",
      w * h,
      graphics::entry_text(entry, false)
   );
   Ok(0)
}

fn rows(given: &Arguments) -> Outcome<u8> {
   let document = edit(given, "Tilemap rows", |data, key, files| {
      graphics::set_rows(data, key, given.whole("count"), files)
   })?;
   print_summary(&document, given.text("key"))?;
   Ok(0)
}

fn to_cells(given: &Arguments) -> Outcome<u8> {
   let document = edit(given, "Tilemap to cells", graphics::to_cells)?;
   print_summary(&document, given.text("key"))?;
   Ok(0)
}

fn import(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let options = ImportOptions {
      depth: depth(given),
      makes_map: !given.flag("no_map"),
      makes_palette: !given.flag("no_palette"),
      shares_tiles: !given.flag("no_dedupe"),
      shares_flipped: !given.flag("no_flips"),
   };
   let files = AssetFiles::of(&document);
   let picture = Path::new(given.text("image"));
   let added = edit_and_save(&document, "Import screen graphics", |data| {
      exchange::import_png(data, given.text("name"), picture, options, &files)
   })?;

   for key in added {
      print_summary(&document, &key)?;
   }

   Ok(0)
}

fn export(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_with_key(given)?;
   let path = given.text("out");
   exchange::export_png(
      &document.data(),
      key,
      Path::new(path),
      given.maybe("palette"),
      given.whole("bank"),
      &AssetFiles::of(&document),
   )?;
   println!("wrote {path}");
   Ok(0)
}

fn render(given: &Arguments) -> Outcome<u8> {
   let (document, key) = open_with_key(given)?;
   let options = PreviewOptions {
      palette: given.maybe("palette"),
      bank: given.whole("bank"),
      tiles: given.maybe("tiles"),
      first_tile: given.whole("first_tile"),
   };
   let picture = preview(&document.data(), key, options, &AssetFiles::of(&document))?;
   let path = given.text("out");
   png_file::write(Path::new(path), &picture)?;
   println!("wrote {path} ({}x{})", picture.w, picture.h);
   Ok(0)
}
