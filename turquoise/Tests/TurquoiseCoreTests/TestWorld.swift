import Foundation
@testable import TurquoiseCore

/// A small world in a folder of its own: two tilesets of plain shapes and one map.
final class TestWorld
{
   private static let WORLD = """
      {"schema": "capsule.world/1", "id": "test", "behaviors": [{"name": "normal"}, {"name": "water"}],
       "tilesets": {"ground": "ground.json", "extra": "extra.json"}, "maps": {"field": "field.json"}}
      """

   private static let GROUND = """
      {"schema": "capsule.tileset/2", "id": "ground",
       "sheets": [{"name": "s", "palette": ["#ff0000", "#00ff00"], "size": [16, 8],
                   "shapes": [{"shape": "rect", "color": 1, "w": 8}, {"shape": "rect", "color": 2, "x": 8, "w": 4}]}],
       "metatiles": [{"name": "red", "tiles": ["s:0", "s:0", "s:0", "s:0"]},
                     {"name": "mixed", "tiles": ["s:1", "s:1h", "s:1", null]}]}
      """

   private static let EXTRA = """
      {"schema": "capsule.tileset/2", "id": "extra",
       "sheets": [{"name": "s", "palette": ["#0000ff"], "size": [8, 8], "shapes": [{"shape": "rect", "color": 1}]}],
       "metatiles": [{"name": "blue", "tiles": ["s:0", null, null, "s:0"]}]}
      """

   private static let FIELD = """
      {"schema": "capsule.map/2", "id": "field", "tilesets": ["ground"],
       "layers": [{"bg": 3, "priority": 3}, {"bg": 1, "priority": 1}], "metatiles": [], "chunks": [],
       "border": {"size": [1, 1], "layers": [[null], [null]]}}
      """

   /// Its files and what is in them.
   static let FILES = [("world.json", WORLD), ("ground.json", GROUND), ("extra.json", EXTRA), ("field.json", FIELD)]

   private let folder = Files.join(FileManager.default.temporaryDirectory.path, "turquoise-test-\(UUID().uuidString)")

   init() throws
   {
      try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
      try TestWorld.FILES.forEach(write)
   }

   deinit
   {
      try? FileManager.default.removeItem(atPath: folder)
   }

   func path(_ file: String) -> String { Files.join(folder, file) }

   func write(_ file: String, _ text: String) throws { try Files.write(path(file), Array(text.utf8)) }

   func open() throws -> World { try World.open(path("world.json")) }
}
