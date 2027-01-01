/// @file
/// See empty_documents.h.
#include "documents/empty_documents.h"

#include <map>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::empty_documents
{

namespace
{

/// Documents by their schema.
using Contents = std::map<std::string, const char*, std::less<>>;

const Contents kContents = {
   {"capsule.battle/1", R"({"schema": "capsule.battle/1", "id": "untitled"})"},
   {"capsule.ruleset/2", R"({"schema": "capsule.ruleset/2", "formulas": {}})"},
   {"capsule.structure/1", R"({"schema": "capsule.structure/1"})"},
   {"capsule.effect-source/1", R"({"schema": "capsule.effect-source/1", "text": ""})"},
   {"capsule.bench/1", R"({"schema": "capsule.bench/1", "name": "scenario", "seed": 1, "parties": []})"},
   {"capsule.testsave/1", R"({"schema": "capsule.testsave/1", "pockets": {}})"},
   {"capsule.bestiary/1", R"({"schema": "capsule.bestiary/1", "entries": []})"},
   {"capsule.audio/1", R"({
      "schema": "capsule.audio/1",
      "mixer": {"rate": 13379, "channels": 5, "master_volume": 12, "dac_bits": 8, "output": "stereo"},
      "players": [
         {"name": "music", "tracks": 10, "start_check": false},
         {"name": "sfx", "tracks": 3, "start_check": true}
      ],
      "song_table": [], "samples": [], "waves": [], "keymaps": [], "voice_banks": [], "instrument_sets": [],
      "songs": [], "clips": []
   })"},
   {"capsule.assets/1", R"({"schema": "capsule.assets/1", "id": "untitled", "assets": []})"},
   {"capsule.world/1",
    R"({
      "schema": "capsule.world/1",
      "id": "untitled",
      "vehicle_classes": ["foot"],
      "behaviors": [{"name": "normal"}],
      "tilesets": {},
      "maps": {}
   })"},
   {"capsule.tileset/2", R"({"schema": "capsule.tileset/2", "id": "untitled", "sheets": [], "metatiles": []})"},
   {"capsule.map/2",
    R"({
      "schema": "capsule.map/2",
      "id": "untitled",
      "tilesets": [],
      "layers": [
        {"bg": 3, "priority": 3, "content": "tilemap", "purpose": "terrain"},
        {"bg": 2, "priority": 2, "content": "tilemap", "purpose": "terrain"},
        {"bg": 1, "priority": 1, "content": "tilemap", "purpose": "canopy"}
      ],
      "metatiles": [],
      "chunks": [],
      "border": {"size": [1, 1], "layers": [[null], [null], [null]]}
   })"},
   {"capsule.encounters/1", R"({"schema": "capsule.encounters/1", "tables": []})"},
   {"capsule.project/1",
    R"({
      "schema": "capsule.project/1",
      "name": "untitled",
      "rom": {"title": "UNTITLED", "code": "CXXX", "maker": "00"},
      "sources": []
   })"},
   {"capsule.codepage/1",
    R"({"schema": "capsule.codepage/1", "id": "en", "name": "untitled", "ranges": [], "map": {}, "aliases": {}})"},
   {"capsule.texts/1", R"({"schema": "capsule.texts/1", "language": "en", "texts": {}})"},
   {"capsule.font/2",
    R"({
      "schema": "capsule.font/2",
      "name": "untitled",
      "cell": [8, 16],
      "line_height": 16,
      "letter_spacing": 0,
      "glyphs": {}
   })"},
   {"capsule.screen-plan/1",
    R"({
      "schema": "capsule.screen-plan/1",
      "name": "untitled",
      "assets": "../assets.json",
      "mode": 0,
      "layers": [],
      "palettes": [],
      "windows": [],
      "sheets": [],
      "sprites": []
   })"},
   {"capsule.affine-anims/1", R"({"schema": "capsule.affine-anims/1", "anims": []})"},
   {"capsule.field/1", R"({"schema": "capsule.field/1", "frame": []})"},
};

} // namespace

bool knows(std::string_view schema)
{
   return kContents.contains(schema);
}

json::Object of(std::string_view schema)
{
   auto found = kContents.find(schema);

   if (found == kContents.end())
   {
      throw DocumentError(message("unknown schema ", json::repr(schema)));
   }

   return *json::parse(found->second).object();
}

} // namespace jasper::empty_documents
