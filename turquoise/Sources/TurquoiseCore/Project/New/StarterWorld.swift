/// The world every new game starts with: a tileset of simple shapes and a small map, enough to build the game and to
/// have something to paint with.
enum StarterWorld
{
   static let TILESET = "basic"
   static let MAP = "start"
   private static let SHEET = "shapes"

   /// The metatiles, left to right on the sheet.
   private static let GROUND = "ground"
   private static let PATH = "path"
   private static let WALL = "wall"
   private static let METATILES = [GROUND, PATH, WALL]

   /// The colors, which shapes name by their place counted from 1.
   private static let PALETTE = ["#58a838", "#387828", "#d0b070", "#a08048", "#888888", "#505050"]
   private static let GROUND_COLOR = 1
   private static let GROUND_DOT_COLOR = 2
   private static let PATH_COLOR = 3
   private static let PATH_DOT_COLOR = 4
   private static let WALL_COLOR = 5
   private static let WALL_LINE_COLOR = 6

   private static let GROUND_DOTS = 8
   private static let PATH_DOTS = 6

   /// The dots of every new game are in the same places.
   private static let GROUND_SEED = 1
   private static let PATH_SEED = 2
   private static let DOT = 1
   private static let LINE = 1

   private static let TILE = 8
   private static let SIDE = 16
   private static let HALF = 2
   private static let QUARTER = 4

   private static let SCREEN_HEADER = "capsule/hal/video.h"
   private static let SCREEN = (w: 240, h: 160)

   private static let TILESET_NOTES = "New game's tileset: simple shapes drawn by the engine's compiler (no image). " +
                                      "Add sheets and metatiles on the Tileset tab, or replace it."
   private static let MAP_NOTES = "New game's first map: ground in a ring of wall (blocked), a path across the " +
                                  "middle where the world starts. Paint it on the Map tab."

   // -- the tileset --------------------------------------------------------------------------------------------------

   private static func shape(_ kind: String, _ area: CellArea, _ color: Int,
                             _ more: [(String, Json)] = []) -> Json
   {
      return .object(JsonObject([("shape", .string(kind)), ("x", .int(area.x)), ("y", .int(area.y)),
                                 ("w", .int(area.w)), ("h", .int(area.h)), ("color", .int(color))] + more))
   }

   private static func speckled(_ block: CellArea, _ color: Int, _ dot_color: Int, _ count: Int, _ seed: Int) -> [Json]
   {
      return [shape("rect", block, color),
              shape("dots", block, dot_color, [("count", .int(count)), ("seed", .int(seed)), ("size", .int(DOT))])]
   }

   /// Stone in a frame, with a seam across and one down in each half, so it looks like bricks.
   private static func wall(_ block: CellArea) -> [Json]
   {
      let seam = SIDE / HALF - LINE
      return [shape("rect", block, WALL_COLOR),
              shape("frame", block, WALL_LINE_COLOR, [("width", .int(LINE))]),
              shape("rect", CellArea(block.x, seam, SIDE, LINE), WALL_LINE_COLOR),
              shape("rect", CellArea(block.x + SIDE / HALF, 0, LINE, seam), WALL_LINE_COLOR),
              shape("rect", CellArea(block.x + SIDE / QUARTER, seam, LINE, SIDE - seam), WALL_LINE_COLOR)]
   }

   private static func add_tileset(_ world: World) throws
   {
      let document = try world.add_tileset(TILESET)

      try document.edit("Starter tileset")
      {
         let blocks = METATILES.indices.map { CellArea($0 * SIDE, 0, SIDE, SIDE) }
         let shapes = speckled(blocks[0], GROUND_COLOR, GROUND_DOT_COLOR, GROUND_DOTS, GROUND_SEED) +
                      speckled(blocks[1], PATH_COLOR, PATH_DOT_COLOR, PATH_DOTS, PATH_SEED) + wall(blocks[2])
         let width = METATILES.count * SIDE
         document.data["editor"] = ["notes": .string(TILESET_NOTES)]
         document.data.array_or_new("sheets").append(["name": .string(SHEET), "palette": .strings(PALETTE),
                                                      "size": .integers([width, SIDE]),
                                                      "shapes": .array(JsonArray(shapes))])

         for (column, name) in METATILES.enumerated()
         {
            let tiles = SIDE / TILE
            let pick = SheetPick(sheet: SHEET, index: column * tiles, w: tiles, h: tiles)
            let block = TilesetEdits.block(pick, columns: width / TILE, flips: 0)
            _ = TilesetEdits.add_metatile(document.data, name, block.flatMap { $0 })
         }
      }
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   /// The map's size: the screen, in whole chunks.
   private static func size(_ engine: String) -> (w: Int, h: Int)
   {
      let chunk = SIDE * MapFormat.CHUNK
      let cells = { (name: String, missing: Int) in
         (HeaderNumbers.constant(engine, SCREEN_HEADER, name, missing: missing) + chunk - 1) / chunk * MapFormat.CHUNK
      }
      return (cells("kScreenWidth", SCREEN.w), cells("kScreenHeight", SCREEN.h))
   }

   private static func add_map(_ world: World, _ w: Int, _ h: Int) throws
   {
      let document = try world.add_map(MAP, tilesets: [TILESET], group: [])

      try document.edit("Starter map")
      {
         let map = document.data
         map["editor"] = ["notes": .string(MAP_NOTES)]
         let tiles = try METATILES.map { try MapDictionary.index(of: "\(TILESET)/\($0)", in: map,
                                                                 world.metatile_names) }
         let paint = { (area: CellArea, tile: Int) in try MapCells.paint_all(map, layer: 0, area.cells) { _ in tile } }
         try paint(CellArea(0, 0, w, h), tiles[0])
         try paint(CellArea(0, h / HALF, w, 1), tiles[1])

         for side in [CellArea(0, 0, w, 1), CellArea(0, h - 1, w, 1), CellArea(0, 0, 1, h), CellArea(w - 1, 0, 1, h)]
         {
            try paint(side, tiles[2])
            try side.cells.forEach { try MapCells.set_attribute(map, $0, .collision, 1) }
         }

         // Outside of the map there is wall.
         var border = MapBorder(of: map)
         border.patterns[0] = [tiles[2]]
         border.store(in: map)
      }

      try world.file.edit("Start position")
      {
         world.file.data["start"] = ["map": .string(MAP), "x": .int(w / HALF), "y": .int(h / HALF), "facing": "down"]
      }
   }

   /// Adds the tileset and the map to a world and starts it on the map; `World.save_all` writes them.
   /// - Returns: what was added, for the user.
   static func fill(_ world: World, engine: String) throws -> [String]
   {
      guard !world.tileset_names.contains(TILESET), !world.map_names.contains(MAP) else
      {
         throw DocumentError("the world has a tileset '\(TILESET)' or a map '\(MAP)' already")
      }

      let (w, h) = size(engine)
      try add_tileset(world)
      try add_map(world, w, h)
      return ["tileset \(TILESET): \(METATILES.count) simple-shape metatiles (\(METATILES.joined(separator: ", ")))",
              "map \(MAP): \(w) x \(h), start at \(w / HALF),\(h / HALF) facing down"]
   }
}
