/// One 8 x 8 tile of palette indices. Tiles with the same pixels are equal.
public struct Tile: Hashable, Sendable
{
   /// Pixels per side.
   public static let SIZE = 8

   /// Pixels of a tile.
   public static let PIXELS = SIZE * SIZE

   /// Map entry bit: drawn flipped left to right.
   public static let FLIP_H = 0x400

   /// Map entry bit: drawn flipped top to bottom.
   public static let FLIP_V = 0x800

   /// Position in a row or column counted from the other end: position ^ FAR.
   private static let FAR = SIZE - 1

   /// The empty tile.
   public static let BLANK = Tile(pixels: Array(repeating: 0, count: PIXELS))

   /// 64 palette indices, rows first.
   private let pixels: [UInt8]

   public init(pixels: [UInt8])
   {
      self.pixels = pixels
   }

   /// The tile unflipped, flipped across, down, and both, with their entry bits.
   var orientations: [(flips: Int, tile: Tile)]
   {
      return [0, Tile.FLIP_H, Tile.FLIP_V, Tile.FLIP_H | Tile.FLIP_V].map { ($0, flipped($0)) }
   }

   /// The palette index a pixel shows when the tile is drawn with some flip bits.
   public func pixel(_ x: Int, _ y: Int, flips: Int) -> Int
   {
      let column = flips & Tile.FLIP_H != 0 ? x ^ Tile.FAR : x
      let row = flips & Tile.FLIP_V != 0 ? y ^ Tile.FAR : y
      return Int(pixels[row * Tile.SIZE + column])
   }

   private func flipped(_ flips: Int) -> Tile
   {
      return Tile(pixels: (0..<Tile.PIXELS).map { UInt8(pixel($0 % Tile.SIZE, $0 / Tile.SIZE, flips: flips)) })
   }
}

/// A reference to a tile of a tileset's sheet.
public struct TileRef
{
   /// Sheet name.
   public let sheet: String

   /// Tile number, row by row.
   public let index: Int

   /// Entry bits of its flips.
   public let flips: Int
}

/// One of a tileset's metatiles.
public enum Metatile
{
   /// Four tile references (nil: transparent).
   case tiles([TileRef?])

   /// Four map entries, in a fixed tileset.
   case entries([Int])
}

/// Tiles an animation replaces.
public struct AnimationTarget
{
   /// The sheet they are in (nil: counted from a fixed tileset's place).
   public let sheet: String?

   /// The first of them.
   public let first: Int

   /// Frames the target runs ahead of the animation.
   public var offset = 0

   /// Frames into the period at map entry (nil: the compiler spreads the animations).
   public var phase: Int?
}

/// A tile animation.
public struct TileAnimation
{
   /// Its name.
   public let name: String

   /// Tiles per frame.
   public let count: Int

   /// Screen frames per animation frame.
   public let period: Int

   /// How it starts, and what a map shift does to it.
   public let flags: Int

   /// Its frames.
   public let frames: [[Tile]]

   /// What it replaces; the first target's offset is 0.
   public let targets: [AnimationTarget]
}

/// Where a fixed tileset's tiles and palettes load.
public struct FixedPlace
{
   /// The sheet loaded there.
   public let sheet: String

   /// First VRAM tile.
   public let tile: Int

   /// VRAM tiles owned.
   public let tiles: Int

   /// First palette bank.
   public let palette: Int

   /// Banks owned.
   public let palettes: Int
}

/// A tile sheet as indices, with the palette it uses.
public struct Sheet
{
   /// Name inside the tileset.
   public let name: String

   /// The palette group: "tileset/sheet" of the sheet owning the palette.
   public let group: String

   /// Width, tiles.
   public let w: Int

   /// Its tiles, row by row.
   private let tiles: [Tile]

   /// Cuts a drawn sheet into tiles.
   init(name: String, group: String, image: IndexedImage)
   {
      let columns = image.w / Tile.SIZE
      self.name = name
      self.group = group
      w = columns

      tiles = (0..<columns * (image.h / Tile.SIZE)).map { index in
         let start = index / columns * Tile.SIZE * image.w + index % columns * Tile.SIZE
         let rows = (0..<Tile.SIZE).map { start + $0 * image.w }
         return Tile(pixels: rows.flatMap { image.indices[$0..<$0 + Tile.SIZE] })
      }
   }

   /// Tiles in the sheet.
   public var tile_count: Int { tiles.count }

   /// One tile.
   public func tile(_ index: Int, _ where_: String) throws -> Tile
   {
      guard tiles.indices.contains(index) else
      {
         throw ManifestError("\(where_): sheet \(JsonText.repr(name)) has tiles 0-\(tile_count - 1), not \(index)")
      }

      return tiles[index]
   }
}

/// A compiled tileset.
public final class Tileset
{
   /// Name in the world.
   public let name: String

   /// Sheets by name.
   public internal(set) var sheets: [String: Sheet] = [:]

   /// Palettes by group: 15 colors each (entry 0 is transparent and not stored).
   public internal(set) var palettes: [String: [Color5]] = [:]

   /// Metatiles by name, in order.
   public internal(set) var metatiles = OrderedMap<String, Metatile>()

   /// Tile animations.
   public internal(set) var animations: [TileAnimation] = []

   /// Where a fixed tileset loads, or nil for a tileset packed per map.
   public internal(set) var place: FixedPlace?

   /// A fixed tileset's palette banks: 15 colors each.
   public internal(set) var bank_colors: [[Color5]] = []

   /// Image files the compile read.
   public internal(set) var files: [String] = []

   init(name: String)
   {
      self.name = name
   }
}
