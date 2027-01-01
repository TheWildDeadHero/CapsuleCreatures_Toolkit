//! What a new manifest of each kind holds, and the images a manifest names.

use crate::compilers::audio::checks::AUDIO_SCHEMA;
use crate::json::{self, Json};

/// Schema of an asset manifest.
pub const ASSETS_SCHEMA: &str = "capsule.assets/1";

/// Schema of the document a `.ceffect` source is; its file is the text alone.
pub const EFFECT_SOURCE_SCHEMA: &str = "capsule.effect-source/1";

/// The key of such a document's text.
pub const SOURCE_TEXT_KEY: &str = "text";

/// Schema of a tileset.
const TILESET_SCHEMA: &str = "capsule.tileset/2";

/// New manifests, one per line.
const EMPTY: &str = r##"
{"schema": "capsule.assets/1", "id": "untitled", "assets": []}
{"schema": "capsule.world/1", "id": "untitled", "vehicle_classes": ["foot"], "behaviors": [{"name": "normal"}], "tilesets": {}, "maps": {}}
{"schema": "capsule.tileset/2", "id": "untitled", "sheets": [], "metatiles": []}
{"schema": "capsule.map/2", "id": "untitled", "tilesets": [], "layers": [{"bg": 3, "priority": 3, "content": "tilemap", "purpose": "terrain"}, {"bg": 2, "priority": 2, "content": "tilemap", "purpose": "terrain"}, {"bg": 1, "priority": 1, "content": "tilemap", "purpose": "canopy"}], "metatiles": [], "chunks": [], "border": {"size": [1, 1], "layers": [[null], [null], [null]]}}
{"schema": "capsule.battle/1", "id": "untitled"}
{"schema": "capsule.ruleset/2", "formulas": {}}
{"schema": "capsule.structure/1"}
{"schema": "capsule.effect-source/1", "text": ""}
{"schema": "capsule.bench/1", "name": "scenario", "seed": 1, "parties": []}
{"schema": "capsule.testsave/1", "pockets": {}}
{"schema": "capsule.encounters/1", "tables": []}
{"schema": "capsule.project/1", "name": "untitled", "rom": {"title": "UNTITLED", "code": "CXXX", "maker": "00"}, "sources": []}
{"schema": "capsule.codepage/1", "id": "en", "name": "untitled", "ranges": [], "map": {}, "aliases": {}}
{"schema": "capsule.texts/1", "language": "en", "texts": {}}
{"schema": "capsule.font/2", "name": "untitled", "cell": [8, 16], "line_height": 16, "letter_spacing": 0, "glyphs": {}}
{"schema": "capsule.screen-plan/1", "name": "untitled", "assets": "../assets.json", "mode": 0, "layers": [], "palettes": [], "windows": [], "sheets": [], "sprites": []}
{"schema": "capsule.audio/1", "players": [], "song_table": []}
{"schema": "capsule.affine-anims/1", "anims": []}
{"schema": "capsule.field/1", "frame": []}
{"schema": "capsule.bestiary/1", "entries": []}
"##;

/// A new manifest of a kind; nothing for a kind the editors do not know.
pub fn empty(schema: &str) -> Option<Json> {
   let manifests = EMPTY.lines().filter(|line| !line.is_empty());
   let mut parsed = manifests.map(|line| json::parse(line).expect("the manifests above are JSON"));
   parsed.find(|manifest| manifest.text("schema") == Some(schema))
}

/// Every data file an audio manifest names: its samples, and its songs' commands, texts and MIDI files.
pub fn data_paths(manifest: &Json) -> Vec<String> {
   if manifest.text("schema") != Some(AUDIO_SCHEMA) {
      return Vec::new();
   }

   let entries = manifest
      .entries("samples")
      .iter()
      .chain(manifest.entries("songs"));
   let files = entries.flat_map(|entry| ["data", "asm", "midi"].map(|field| entry.text(field)));
   files.flatten().map(str::to_string).collect()
}

/// Every image a manifest names (sprite frames, sheets), in order, each once.
pub fn image_paths(manifest: &Json) -> Vec<String> {
   let mut sources: Vec<&Json> = Vec::new();

   match manifest.text("schema") {
      Some(ASSETS_SCHEMA) => {
         let of_kind = |kind| {
            manifest
               .entries("assets")
               .iter()
               .filter(move |asset| asset.text("kind") == Some(kind))
         };
         let grids = || of_kind("sprite").filter_map(|asset| asset.get("grid"));
         sources.extend(of_kind("sprite").flat_map(|asset| asset.entries("frames")));

         // A direction grid's sheet, or its cells one by one, and a door's sheet.
         sources.extend(grids());
         sources.extend(of_kind("door").filter_map(|asset| asset.get("sheet")));
         let cells = grids()
            .filter_map(Json::as_array)
            .flatten()
            .filter_map(Json::as_array)
            .flatten();
         sources.extend(cells);
      }
      Some(TILESET_SCHEMA) => sources.extend(manifest.entries("sheets")),
      _ => {}
   }

   let mut paths: Vec<String> = Vec::new();

   for path in sources.into_iter().filter_map(|source| source.text("image")) {
      if !paths.iter().any(|known| known == path) {
         paths.push(path.to_string());
      }
   }

   paths
}
