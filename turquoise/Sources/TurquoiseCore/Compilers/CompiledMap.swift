/// A chunk of a compiled map.
public struct CompiledChunk
{
   /// Its position, in chunks.
   public let at: Cell

   /// Its attribute cells with the world's behavior numbers, rows first.
   public let cells: [Int]

   /// Per tile layer, its metatile ids, rows first.
   public let layers: [[Int]]
}

/// A tile animation as a map loads it.
public struct MapAnimation
{
   /// "tileset/name".
   public let name: String

   /// The tileset's animation.
   public let source: TileAnimation

   /// The first VRAM tile of each of its targets.
   public let first: [Int]
}

/// A cell change of an override set.
public struct OverrideCell
{
   /// The cell.
   public let cell: Cell

   /// The tile layer.
   public let layer: Int

   /// Four map entries, or nil when it shows a metatile.
   public let entries: [Int]?

   /// The metatile id shown (`CompiledMap.NO_METATILE`: nothing).
   public let metatile: Int
}

/// Cells a script can switch to another look.
public struct OverrideSet
{
   /// Its name.
   public let name: String

   /// Where its state is kept: "map", "flag" or "var".
   public let persist: String

   /// The flag's or variable's name, or nil.
   public let persist_name: String?

   /// The variable's value.
   public let value: Int

   /// What it changes.
   public let cells: [OverrideCell]
}

/// A map compiled against its tilesets: what the engine loads, before it is written as C++.
public final class CompiledMap
{
   /// Metatile id of a cell that shows nothing on a layer.
   public static let NO_METATILE = 0xFFFF

   /// Attribute cell of an unpainted cell.
   public static let UNPAINTED = 0xFFFFFFFF

   /// Map entry bits of the tile number.
   static let ENTRY_TILE_MASK = 0x3FF

   /// Position of the palette bank in a map entry.
   static let ENTRY_BANK_SHIFT = 12

   /// The map's name.
   public let name: String

   /// The map's asset key.
   public let key: UInt32

   /// The tile layers as (background, priority).
   public internal(set) var layers: [(bg: Int, priority: Int)] = []

   /// The resolved metatile dictionary.
   public internal(set) var dictionary: [String] = []

   /// Four map entries per metatile: tile, flips and palette bank.
   public internal(set) var metatiles: [[Int]] = []

   /// The tiles loaded into VRAM.
   public internal(set) var tiles: [Tile] = []

   /// The palette banks loaded: 15 colors each.
   public internal(set) var palettes: [[Color5]] = []

   /// The tile animations running.
   public internal(set) var animations: [MapAnimation] = []

   /// The chunks, by row, then column.
   public internal(set) var chunks: [CompiledChunk] = []

   /// The rectangle of chunk positions the map spans.
   public internal(set) var grid = CellArea(0, 0, 0, 0)

   /// The border's size and phase.
   public internal(set) var border_area = CellArea(0, 0, 1, 1)

   /// Per tile layer, the border's metatile ids, rows first.
   public internal(set) var border: [[Int]] = []

   /// The color behind every layer.
   public internal(set) var backdrop = Color5.BLACK

   /// Whether running is off, and whether an escape rope leads here, as bits.
   public internal(set) var flags = 0

   /// The darkness level (0: lit).
   public internal(set) var darkness = 0

   /// A bit per map tag of the world.
   public internal(set) var tags = 0

   /// Cells around the walker objects spawn in: left, right, up, down.
   public internal(set) var object_view: [Int] = []

   /// The override sets.
   public internal(set) var override_sets: [OverrideSet] = []

   private lazy var index = Dictionary(uniqueKeysWithValues: chunks.map { ($0.at, $0) })

   init(name: String, key: UInt32)
   {
      self.name = name
      self.key = key
   }

   /// The map with other tiles loaded from a place on, for drawing; the space before it is blank.
   func loading(_ loaded: [Tile], at start: Int) -> CompiledMap
   {
      let map = CompiledMap(name: name, key: key)
      (map.layers, map.metatiles, map.palettes, map.backdrop) = (layers, metatiles, palettes, backdrop)
      (map.chunks, map.border_area, map.border) = (chunks, border_area, border)
      map.tiles = tiles + Array(repeating: .BLANK, count: max(0, start + loaded.count - tiles.count))
      map.tiles.replaceSubrange(start..<start + loaded.count, with: loaded)
      return map
   }

   /// The metatile id a layer shows at a cell, the border included.
   public func metatile(layer: Int, at cell: Cell) -> Int
   {
      let position = (cell.y & MapFormat.CHUNK_MASK) * MapFormat.CHUNK + (cell.x & MapFormat.CHUNK_MASK)

      if let chunk = index[MapCells.chunk_of(cell)], chunk.cells[position] != CompiledMap.UNPAINTED
      {
         return chunk.layers[layer][position]
      }

      // Elsewhere the border pattern repeats, shifted by its phase.
      let column = Stamp.wrap(cell.x + border_area.x, border_area.w)
      let row = Stamp.wrap(cell.y + border_area.y, border_area.h)
      return border[layer][row * border_area.w + column]
   }
}
