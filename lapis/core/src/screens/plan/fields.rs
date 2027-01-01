//! The fields of a plan's items.

use super::engine_words::EngineList;
use super::{
   CHAR_BLOCKS, LAYERS, MAX_MAP_OFFSET, OBJECT_BANKS, OBJECT_TILES, PRIORITIES, SCREEN_BLOCKS, is_name,
};
use crate::compilers::manifests::loose_integer;
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::python_text::{BY_PREFIX, whole_number};
use crate::refuse;
use crate::screens::graphics::{GraphicKind, MAX_BANK, MAX_TILE};

/// Highest tag of a sheet or a palette.
const MAX_TAG: i64 = 0xFFFE;

/// Highest place among sprites of the same priority.
const MAX_SUBPRIORITY: i64 = 255;

/// Lowest position and scroll offset.
const MIN_POSITION: i64 = -0x8000;

/// Highest position and scroll offset.
const MAX_POSITION: i64 = 0x7FFF;

/// Most cells of a map across or down.
const MAX_WINDOW_CELLS: i64 = 64;

/// Highest color a window is cleared to.
const MAX_FILL: i64 = 15;

/// Highest number of a sprite size and of a map size.
const MAX_SIZE: i64 = 3;

/// The middle of the screen.
const MIDDLE: (i64, i64) = (120, 80);

/// A list of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
   /// Background layers.
   Layers,
   /// Palettes that are loaded.
   Palettes,
   /// Text windows.
   Windows,
   /// Sprite tiles that are loaded.
   Sheets,
   /// Sprites.
   Sprites,
}

impl Section {
   /// All of them, in a plan's order.
   pub const ALL: [Self; 5] = [
      Self::Layers,
      Self::Palettes,
      Self::Windows,
      Self::Sheets,
      Self::Sprites,
   ];

   /// The list's key in a plan.
   pub fn key(self) -> &'static str {
      match self {
         Self::Layers => "layers",
         Self::Palettes => "palettes",
         Self::Windows => "windows",
         Self::Sheets => "sheets",
         Self::Sprites => "sprites",
      }
   }

   /// The list of a key.
   pub fn of_key(key: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|section| section.key() == key)
   }

   /// The fields of its items.
   pub fn fields(self) -> &'static [Field] {
      match self {
         Self::Layers => &LAYER_FIELDS,
         Self::Palettes => &PALETTE_FIELDS,
         Self::Windows => &WINDOW_FIELDS,
         Self::Sheets => &SHEET_FIELDS,
         Self::Sprites => &SPRITE_FIELDS,
      }
   }

   /// A field by its key.
   pub fn field(self, key: &str) -> Outcome<&'static Field> {
      let fields = self.fields();
      match fields.iter().find(|field| field.key == key) {
         Some(field) => Ok(field),
         None => {
            let known: Vec<&str> = fields.iter().map(|field| field.key).collect();
            refuse!(
               "{} have no field {} (known: {})",
               self.key(),
               repr_text(key),
               known.join(", ")
            )
         }
      }
   }
}

/// What a field holds, and what it is when an item leaves it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
   /// A number.
   Number {
      /// The lowest.
      low: i64,
      /// The highest.
      high: i64,
      /// Without a value of its own.
      default: i64,
   },
   /// On or off.
   Switch {
      /// Without a value of its own.
      default: bool,
   },
   /// One of two memories.
   Target,
   /// One of the engine's words.
   Word {
      /// The words.
      list: EngineList,
      /// Without a value of its own.
      default: &'static str,
   },
   /// The key of an asset; empty for none.
   Asset(GraphicKind),
   /// A name for the exported header.
   Name {
      /// Without a value of its own.
      default: &'static str,
   },
}

/// The words of a palette's memory.
pub const TARGETS: [&str; 2] = ["bg", "obj"];

/// A field of an item.
#[derive(Clone, Copy, Debug)]
pub struct Field {
   /// Its key.
   pub key: &'static str,
   /// What it holds.
   pub kind: FieldKind,
   /// What it is for.
   pub description: &'static str,
}

const fn number(key: &'static str, default: i64, low: i64, high: i64, description: &'static str) -> Field {
   Field {
      key,
      kind: FieldKind::Number { low, high, default },
      description,
   }
}

const fn switch(key: &'static str, default: bool, description: &'static str) -> Field {
   Field {
      key,
      kind: FieldKind::Switch { default },
      description,
   }
}

const fn asset(key: &'static str, kind: GraphicKind, description: &'static str) -> Field {
   Field {
      key,
      kind: FieldKind::Asset(kind),
      description,
   }
}

const fn word(
   key: &'static str,
   list: EngineList,
   default: &'static str,
   description: &'static str,
) -> Field {
   Field {
      key,
      kind: FieldKind::Word { list, default },
      description,
   }
}

const fn name(default: &'static str) -> Field {
   Field {
      key: "name",
      kind: FieldKind::Name { default },
      description: "its name (the export's)",
   }
}

const LAYER_FIELDS: [Field; 15] = [
   number("bg", 0, 0, LAYERS - 1, "background layer"),
   number(
      "char_block",
      0,
      0,
      CHAR_BLOCKS - 1,
      "character block of its tiles (16 KB each)",
   ),
   number(
      "screen_block",
      SCREEN_BLOCKS - 1,
      0,
      SCREEN_BLOCKS - 1,
      "first screen block of its map (2 KB each)",
   ),
   number(
      "screen_size",
      0,
      0,
      MAX_SIZE,
      "0 = 32x32 cells, 1 = 64x32, 2 = 32x64, 3 = 64x64 (affine: 16 << size square)",
   ),
   switch("bpp8", false, "8bpp tiles (an affine layer's always are)"),
   number("priority", 0, 0, PRIORITIES - 1, "0 is in front"),
   number(
      "first_tile",
      0,
      0,
      MAX_TILE,
      "the tile loads and fills count from (the template's base tile)",
   ),
   asset(
      "tiles",
      GraphicKind::Tiles,
      "tiles loaded into its character block (preview)",
   ),
   number(
      "tiles_offset",
      0,
      0,
      MAX_TILE,
      "first tile of the load, from first_tile",
   ),
   asset(
      "tilemap",
      GraphicKind::Tilemap,
      "tilemap copied into its map as stored (preview)",
   ),
   number(
      "tilemap_offset",
      0,
      0,
      MAX_MAP_OFFSET,
      "first map entry the tilemap writes",
   ),
   switch("shown", true, "shown once set up (layers::show())"),
   number(
      "scroll_x",
      0,
      MIN_POSITION,
      MAX_POSITION,
      "scroll offset across, pixels",
   ),
   number(
      "scroll_y",
      0,
      MIN_POSITION,
      MAX_POSITION,
      "scroll offset down, pixels",
   ),
   switch(
      "later",
      false,
      "applied later with layers::init() (not part of the Plan)",
   ),
];

const PALETTE_FIELDS: [Field; 6] = [
   asset("palette", GraphicKind::Palette, "the palette asset"),
   Field {
      key: "target",
      kind: FieldKind::Target,
      description: "BG palette memory at a bank, or OBJ memory under a tag",
   },
   number("bank", 0, 0, MAX_BANK, "BG: the first bank it loads into"),
   number("tag", 0, 0, MAX_TAG, "OBJ: its palette tag (the first free bank)"),
   number(
      "from_bank",
      0,
      0,
      2 * OBJECT_BANKS - 1,
      "the asset's first bank loaded",
   ),
   number("banks", 1, 1, OBJECT_BANKS, "banks loaded (OBJ: one per tag)"),
];

const WINDOW_FIELDS: [Field; 9] = [
   name("window"),
   number("bg", 0, 0, LAYERS - 1, "the layer it is mirrored into"),
   number("x", 1, 0, MAX_WINDOW_CELLS - 1, "left column"),
   number("y", 1, 0, MAX_WINDOW_CELLS - 1, "top row"),
   number("w", 8, 1, MAX_WINDOW_CELLS, "columns"),
   number("h", 2, 1, MAX_WINDOW_CELLS, "rows"),
   number(
      "first_tile",
      1,
      0,
      MAX_TILE,
      "its first tile in the layer's character block",
   ),
   number("palette", 0, 0, MAX_BANK, "its palette bank"),
   number(
      "fill",
      1,
      0,
      MAX_FILL,
      "the colour index it is cleared to (preview)",
   ),
];

const SHEET_FIELDS: [Field; 3] = [
   number("tag", 1, 0, MAX_TAG, "its tile tag"),
   asset(
      "tiles",
      GraphicKind::Tiles,
      "4bpp tiles loaded (sprites::load_sheet())",
   ),
   number(
      "reserve",
      0,
      0,
      OBJECT_TILES,
      "or tiles reserved for the screen to write (sprites::reserve_sheet())",
   ),
];

const SPRITE_FIELDS: [Field; 14] = [
   name("sprite"),
   number("sheet", 1, 0, MAX_TAG, "its sheet's tag"),
   number("palette_tag", 0, 0, MAX_TAG, "its palette's tag"),
   word(
      "shape",
      EngineList::Shapes,
      "square",
      "OBJ shape (hal::video::ObjShape)",
   ),
   number(
      "size",
      1,
      0,
      MAX_SIZE,
      "OBJ size 0-3 (with the shape: its pixels)",
   ),
   number("x", MIDDLE.0, MIN_POSITION, MAX_POSITION, "centre x"),
   number("y", MIDDLE.1, MIN_POSITION, MAX_POSITION, "centre y"),
   number(
      "priority",
      0,
      0,
      PRIORITIES - 1,
      "0 is in front (over layers of the same priority)",
   ),
   number(
      "subpriority",
      0,
      0,
      MAX_SUBPRIORITY,
      "lower is in front among equal priorities",
   ),
   number(
      "frame",
      0,
      0,
      OBJECT_TILES - 1,
      "tile shown, from the sheet's first (an animation frame's value)",
   ),
   switch("hflip", false, "mirrored horizontally"),
   switch("vflip", false, "mirrored vertically"),
   word(
      "mode",
      EngineList::Modes,
      "normal",
      "drawing mode (hal::video::ObjMode)",
   ),
   word(
      "affine",
      EngineList::Affine,
      "off",
      "affine mode (double: drawn in a box twice its size)",
   ),
];

impl Field {
   /// What the field is when an item leaves it out.
   pub fn default(&self) -> Json {
      match self.kind {
         FieldKind::Number { default, .. } => default.into(),
         FieldKind::Switch { default } => default.into(),
         FieldKind::Target => TARGETS[0].into(),
         FieldKind::Word { default, .. } | FieldKind::Name { default } => default.into(),
         FieldKind::Asset(_) => "".into(),
      }
   }

   /// The words it may be; none for other kinds of fields.
   pub fn words(&self) -> Outcome<Vec<String>> {
      Ok(match self.kind {
         FieldKind::Target => TARGETS.map(str::to_string).to_vec(),
         FieldKind::Word { list, .. } => list.words()?.words().map(str::to_string).collect(),
         _ => Vec::new(),
      })
   }

   /// What it may be, for people.
   pub fn allowed(&self) -> Outcome<String> {
      Ok(match self.kind {
         FieldKind::Number { low, high, .. } => format!("{low}-{high}"),
         FieldKind::Switch { .. } => "bool".to_string(),
         FieldKind::Target | FieldKind::Word { .. } => self.words()?.join("|"),
         FieldKind::Asset(kind) => format!("{} key", kind.word()),
         FieldKind::Name { .. } => "text".to_string(),
      })
   }

   /// A value as an item holds it: words of a command become numbers and switches. What does not fit is refused.
   pub fn checked(&self, value: &Json) -> Outcome<Json> {
      let key = self.key;

      match self.kind {
         FieldKind::Number { low, high, .. } => {
            let read = |text: &str| whole_number(text, BY_PREFIX);
            let number: Json = match value.as_text() {
               Some(text) => match read(text) {
                  Some(number) => i64::try_from(number).unwrap_or(i64::MAX).into(),
                  None => refuse!("{key}: a number, got {}", repr(value)),
               },
               None => value.clone(),
            };

            if !number
               .as_integer()
               .is_some_and(|number| (low..=high).contains(&number))
            {
               refuse!("{key}: {low}-{high}, got {}", repr(&number));
            }

            Ok(number)
         }
         FieldKind::Switch { .. } => match value {
            Json::Bool(_) => Ok(value.clone()),
            Json::Text(text) => match text.to_lowercase().as_str() {
               "1" | "true" | "on" | "yes" => Ok(true.into()),
               "0" | "false" | "off" | "no" => Ok(false.into()),
               _ => refuse!("{key}: on or off, got {}", repr(value)),
            },
            _ => refuse!("{key}: true or false, got {}", repr(value)),
         },
         FieldKind::Target | FieldKind::Word { .. } => {
            let words = self.words()?;

            if !value
               .as_text()
               .is_some_and(|word| words.iter().any(|known| known == word))
            {
               refuse!("{key}: one of {}, got {}", words.join(", "), repr(value));
            }

            Ok(value.clone())
         }
         FieldKind::Asset(kind) => {
            let text = self.text_of(value)?;

            if !text.is_empty() && !text.starts_with(&kind.prefix()) {
               refuse!(
                  "{key}: a {} key ({}NAME), got {}",
                  kind.word(),
                  kind.prefix(),
                  repr(value)
               );
            }

            Ok(value.clone())
         }
         FieldKind::Name { .. } => {
            if !is_name(self.text_of(value)?) {
               refuse!("{key}: snake_case (the export's names), got {}", repr(value));
            }

            Ok(value.clone())
         }
      }
   }

   fn text_of<'v>(&self, value: &'v Json) -> Outcome<&'v str> {
      match value.as_text() {
         Some(text) => Ok(text),
         None => refuse!("{}: a word, got {}", self.key, repr(value)),
      }
   }
}

/// An item of a plan with the defaults of what it leaves out.
#[derive(Clone, Copy, Debug)]
pub struct Item<'a> {
   /// The list it is in.
   pub section: Section,
   /// The item.
   pub data: &'a Json,
}

impl<'a> Item<'a> {
   /// A field's value, or its default.
   pub fn value(&self, key: &str) -> Json {
      let own = self.data.get(key).cloned();
      own.or_else(|| Some(self.section.field(key).ok()?.default()))
         .unwrap_or(Json::Null)
   }

   /// A number; 0 when the item has something else there.
   pub fn number(&self, key: &str) -> i64 {
      loose_integer(&self.value(key)).unwrap_or(0)
   }

   /// A switch.
   pub fn is_on(&self, key: &str) -> bool {
      self.value(key).is_true()
   }

   /// A word, a key or a name.
   pub fn text(&self, key: &str) -> String {
      plain(&self.value(key))
   }

   /// The key of an asset; nothing when none is set.
   pub fn asset(&self, key: &str) -> Option<&'a str> {
      self.data.text(key).filter(|key| !key.is_empty())
   }
}

/// The items of a list of a plan.
pub fn items(plan: &Json, section: Section) -> impl Iterator<Item = Item<'_>> {
   plan
      .entries(section.key())
      .iter()
      .map(move |data| Item { section, data })
}
