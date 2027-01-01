using Jade.Core.Json;

namespace Jade.Core.Documents;

/// <summary>What a new file of each kind starts with.</summary>
public static class EmptyDocuments
{
   private static readonly Dictionary<string, string> contents = new()
   {
      ["capsule.assets/1"] = """
         {"schema": "capsule.assets/1", "id": "untitled", "assets": []}
         """,
      ["capsule.world/1"] = """
         {
            "schema": "capsule.world/1",
            "id": "untitled",
            "vehicle_classes": ["foot"],
            "behaviors": [{"name": "normal"}],
            "tilesets": {},
            "maps": {}
         }
         """,
      ["capsule.tileset/2"] = """
         {"schema": "capsule.tileset/2", "id": "untitled", "sheets": [], "metatiles": []}
         """,
      ["capsule.map/2"] = """
         {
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
         }
         """,
      ["capsule.battle/1"] = """
         {"schema": "capsule.battle/1", "id": "untitled"}
         """,
      ["capsule.ruleset/2"] = """
         {"schema": "capsule.ruleset/2", "formulas": {}}
         """,
      ["capsule.structure/1"] = """
         {"schema": "capsule.structure/1"}
         """,
      ["capsule.effect-source/1"] = """
         {"schema": "capsule.effect-source/1", "text": ""}
         """,
      ["capsule.bench/1"] = """
         {"schema": "capsule.bench/1", "name": "scenario", "seed": 1, "parties": []}
         """,
      ["capsule.testsave/1"] = """
         {"schema": "capsule.testsave/1", "pockets": {}}
         """,
      ["capsule.encounters/1"] = """
         {"schema": "capsule.encounters/1", "tables": []}
         """,
      ["capsule.project/1"] = """
         {
            "schema": "capsule.project/1",
            "name": "untitled",
            "rom": {"title": "UNTITLED", "code": "CXXX", "maker": "00"},
            "sources": []
         }
         """,
      ["capsule.codepage/1"] = """
         {"schema": "capsule.codepage/1", "id": "en", "name": "untitled", "ranges": [], "map": {}, "aliases": {}}
         """,
      ["capsule.texts/1"] = """
         {"schema": "capsule.texts/1", "language": "en", "texts": {}}
         """,
      ["capsule.font/2"] = """
         {
            "schema": "capsule.font/2",
            "name": "untitled",
            "cell": [8, 16],
            "line_height": 16,
            "letter_spacing": 0,
            "glyphs": {}
         }
         """,
      ["capsule.screen-plan/1"] = """
         {
            "schema": "capsule.screen-plan/1",
            "name": "untitled",
            "assets": "../assets.json",
            "mode": 0,
            "layers": [],
            "palettes": [],
            "windows": [],
            "sheets": [],
            "sprites": []
         }
         """,
      ["capsule.audio/1"] = """
         {
            "schema": "capsule.audio/1",
            "mixer": {"rate": 13379, "channels": 5, "master_volume": 12, "dac_bits": 8, "output": "stereo"},
            "players": [
              {"name": "music", "tracks": 10, "start_check": false},
              {"name": "sfx", "tracks": 3, "start_check": true}
            ],
            "song_table": [],
            "samples": [],
            "waves": [],
            "keymaps": [],
            "voice_banks": [],
            "instrument_sets": [],
            "songs": [],
            "clips": []
         }
         """,
      ["capsule.affine-anims/1"] = """
         {"schema": "capsule.affine-anims/1", "anims": []}
         """,
      ["capsule.field/1"] = """
         {"schema": "capsule.field/1", "frame": []}
         """,
      ["capsule.bestiary/1"] = """
         {"schema": "capsule.bestiary/1", "entries": []}
         """,
   };

   /// <summary>Whether a schema is one of the editor's own.</summary>
   public static bool knows(string schema) => contents.ContainsKey(schema);

   /// <summary>A schema's empty content.</summary>
   /// <exception cref="DocumentError">The schema is unknown.</exception>
   public static JsonObject of(string schema)
   {
      return contents.TryGetValue(schema, out string? text)
         ? (JsonObject)JsonText.parse(text)!
         : throw new DocumentError($"unknown schema {JsonText.repr(schema)}");
   }
}
