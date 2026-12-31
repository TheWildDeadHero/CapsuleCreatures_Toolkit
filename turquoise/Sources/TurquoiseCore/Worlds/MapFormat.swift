/// Numbers and words of the map and tileset formats, as the engine's map compiler defines them.
public enum MapFormat
{
   /// World manifest schema.
   public static let WORLD_SCHEMA = "capsule.world/1"

   /// Tileset manifest schema.
   public static let TILESET_SCHEMA = "capsule.tileset/2"

   /// Map manifest schema.
   public static let MAP_SCHEMA = "capsule.map/2"

   /// Metatiles per chunk side.
   public static let CHUNK = 8

   /// Shift from a metatile coordinate to its chunk's.
   public static let CHUNK_SHIFT = 3

   /// Mask of a metatile coordinate's position inside its chunk.
   public static let CHUNK_MASK = CHUNK - 1

   /// Cells of a chunk.
   public static let CHUNK_CELLS = CHUNK * CHUNK

   /// Tile layers a map may have, one per GBA background.
   public static let MAX_LAYERS = 4

   /// The highest background number.
   public static let MAX_BG = MAX_LAYERS - 1

   /// The backmost draw priority; 0 is the front.
   public static let MAX_PRIORITY = 3

   /// Entries a map's metatile dictionary may hold.
   public static let MAX_METATILES = 0xFFF

   /// 4bpp tiles a map's VRAM holds.
   public static let MAX_TILES = 1024

   /// Background palette banks a map may use.
   public static let MAX_PALETTES = 13

   /// Tile animations a map may run.
   public static let MAX_ANIMATIONS = 32

   /// Entries a map's behavior dictionary may hold.
   public static let MAX_BEHAVIORS = 256

   /// Largest border side, in metatiles.
   public static let MAX_BORDER_SIZE = 8

   /// Map tags a world may declare.
   public static let MAX_MAP_TAGS = 16

   /// Darkness levels a world may declare.
   public static let MAX_DARKNESS = 15

   /// Darkness levels of a world that states none.
   public static let DEFAULT_DARKNESS_LEVELS = 4

   /// Tile references of a metatile (2 x 2 tiles).
   public static let METATILE_TILES = 4

   /// The "metatiles" value of a map whose dictionary is every metatile of its tilesets.
   public static let ALL_METATILES = "all"

   /// The behavior of a world that names none.
   public static let DEFAULT_BEHAVIOR = "normal"

   /// The backdrop color of a map that names none.
   public static let DEFAULT_BACKDROP = "#000000"

   /// The purpose of a layer that names none.
   public static let DEFAULT_PURPOSE = "terrain"

   /// The content of every tile layer.
   public static let LAYER_CONTENT = "tilemap"

   /// Layer purposes, in the order editors offer them.
   public static let PURPOSES =
      ["terrain", "geometry", "canopy", "infrastructure", "backdrop", "environment_effect", "unused"]

   /// Tile layers of a new map, back to front: background, priority and purpose. BG0 stays free for text windows.
   public static let DEFAULT_LAYERS = [(bg: 3, priority: 3, purpose: "terrain"),
                                       (bg: 2, priority: 2, purpose: "terrain"),
                                       (bg: 1, priority: 1, purpose: "canopy")]
}

/// A cell of a map, in metatiles.
public struct Cell: Hashable
{
   /// Column.
   public var x: Int

   /// Row.
   public var y: Int

   public init(_ x: Int, _ y: Int)
   {
      self.x = x
      self.y = y
   }
}

/// A rectangle of a map, in metatiles.
public struct CellArea: Hashable
{
   /// Left column.
   public var x: Int

   /// Top row.
   public var y: Int

   /// Columns.
   public var w: Int

   /// Rows.
   public var h: Int

   public init(_ x: Int, _ y: Int, _ w: Int, _ h: Int)
   {
      self.x = x
      self.y = y
      self.w = w
      self.h = h
   }

   /// The smallest area holding two cells.
   public static func between(_ a: Cell, _ b: Cell) -> CellArea
   {
      return CellArea(min(a.x, b.x), min(a.y, b.y), abs(a.x - b.x) + 1, abs(a.y - b.y) + 1)
   }

   /// The smallest area holding some cells, or nil without any.
   public static func around(_ cells: [Cell]) -> CellArea?
   {
      guard let left = cells.map(\.x).min(), let right = cells.map(\.x).max(),
            let top = cells.map(\.y).min(), let bottom = cells.map(\.y).max() else
      {
         return nil
      }

      return between(Cell(left, top), Cell(right, bottom))
   }

   /// The cells, rows first.
   public var cells: [Cell]
   {
      return (y..<y + h).flatMap { row in (x..<x + w).map { Cell($0, row) } }
   }

   /// Whether a cell is inside.
   public func contains(_ cell: Cell) -> Bool
   {
      return cell.x >= x && cell.x < x + w && cell.y >= y && cell.y < y + h
   }
}

/// A field of an attribute cell. The raw value is the name the manifests' tools give it.
public enum AttributeField: String, CaseIterable
{
   /// 0 passable, 1-3 blocked.
   case collision

   /// The level, 0-15.
   case elevation

   /// Index into the map's behavior dictionary.
   case behavior

   /// Whether wild encounters happen here.
   case encounter

   /// Which of the map's encounter tables the cell uses.
   case slot

   /// Environment tag, 0-255.
   case env

   /// Highest value and bit position in the cell.
   fileprivate var layout: (highest: Int, shift: Int)
   {
      switch self
      {
         case .collision: return (0x3, 16)
         case .elevation: return (0xF, 18)
         case .behavior: return (0xFF, 0)
         case .encounter: return (0x1, 22)
         case .slot: return (0xF, 23)
         case .env: return (0xFF, 8)
      }
   }

   /// The highest value of the field.
   public var highest: Int { layout.highest }
}

/// Packs and unpacks attribute cells (one 32-bit number per painted cell).
public enum AttributeCell
{
   /// Every bit a field uses.
   public static let CELL_BITS = 0x07FFFFFF

   /// A newly painted cell: the first behavior, everything else 0.
   public static let DEFAULT = 0

   /// A field's value.
   public static func get(_ cell: Int, _ field: AttributeField) -> Int
   {
      return (cell >> field.layout.shift) & field.highest
   }

   /// The cell with one field changed.
   public static func with(_ cell: Int, _ field: AttributeField, _ value: Int) throws -> Int
   {
      let (highest, shift) = field.layout

      guard (0...highest).contains(value) else
      {
         throw DocumentError("\(field.rawValue) is 0-\(highest)")
      }

      return cell & ~(highest << shift) | value << shift
   }
}
