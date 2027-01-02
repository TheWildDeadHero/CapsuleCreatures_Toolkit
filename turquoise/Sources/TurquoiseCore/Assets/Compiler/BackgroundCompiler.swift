/// A background as the engine's compiler makes it.
struct CompiledBackground
{
   /// Its different tiles; the first is blank.
   let tiles: [Tile]

   /// Its map entries, rows first.
   let map: [Int]

   /// 16 colors as BGR555.
   let palette: [Int]

   /// Tiles across and down.
   let cells: Int

   /// Whether it is for a layer that turns and scales.
   let is_affine: Bool

   /// 0 in front to 3 behind.
   let priority: Int
}

/// Compiles backgrounds: square pictures drawn from shapes, with each different tile stored once.
enum BackgroundCompiler
{
   private static let REGULAR_SIZE = 256
   private static let DEFAULT_AFFINE_SIZE = 128
   private static let MAX_AFFINE_TILES = 256
   private static let BACK_PRIORITY = 3
   private static let BOTH = "both"

   /// Compiles a background: one form, or the regular and the affine one ("affine": "both").
   static func compile(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> [CompiledBackground]
   {
      let palette = try AssetValues.palette(asset["palette"], source.palettes, where_)
      let color_count = asset.array("palette")?.count ?? Quantizer.MAX_COLORS

      func form(_ asset: JsonObject, affine: Bool) throws -> CompiledBackground
      {
         return try compile(asset, affine: affine, palette, color_count, where_)
      }

      switch asset.get("affine", missing: false)
      {
         case .string(BOTH):
            let regular = asset.shallow_copy()
            regular.remove("size")
            return [try form(regular, affine: false), try form(asset, affine: true)]

         case .bool(true):
            return [try form(asset, affine: true)]

         case .bool(false), .int(0), .int(1):
            return [try form(asset, affine: false)]

         default:
            throw ManifestError("\(where_): affine must be false, true or \"both\"")
      }
   }

   private static func compile(_ asset: JsonObject, affine: Bool, _ palette: [Int], _ color_count: Int,
                               _ where_: String) throws -> CompiledBackground
   {
      guard let priority = AssetValues.loose(asset.get("priority", missing: 0), 0...BACK_PRIORITY) else
      {
         throw ManifestError("\(where_): priority must be 0 (front) to 3 (back)")
      }

      let size = asset.get("size", missing: .int(affine ? DEFAULT_AFFINE_SIZE : REGULAR_SIZE)).whole ?? 0

      guard !affine || size == DEFAULT_AFFINE_SIZE || size == REGULAR_SIZE else
      {
         throw ManifestError("\(where_): affine size must be 128 or 256")
      }

      guard affine || size == REGULAR_SIZE else
      {
         throw ManifestError("\(where_): regular backgrounds are 256x256 (omit 'size')")
      }

      let fill = asset.get("fill", missing: 0)

      guard let color = AssetValues.strict(fill, 0...Quantizer.MAX_COLORS) else
      {
         throw ManifestError("\(where_): color must be 0 (transparent) or 1-\(Quantizer.MAX_COLORS), got " +
                             JsonText.repr(fill))
      }

      let picture = try AssetValues.draw(size, size, fill: color, AssetValues.list(asset, "shapes", where_),
                                         color_count: color_count, where_)
      let (tiles, map) = pack(picture, mirrors: !affine)

      guard !affine || tiles.count <= MAX_AFFINE_TILES else
      {
         throw ManifestError("\(where_): \(tiles.count) unique tiles; an affine layer holds at most 256")
      }

      return CompiledBackground(tiles: tiles, map: map, palette: palette, cells: size / Tile.SIZE, is_affine: affine,
                                priority: priority)
   }

   /// A picture's different tiles, and a map entry for each place.
   private static func pack(_ picture: IndexedImage, mirrors: Bool) -> (tiles: [Tile], map: [Int])
   {
      var tiles = [Tile.BLANK]
      var known = [Tile.BLANK: 0]

      let map = picture.tiles.map { tile -> Int in
         if let entry = known[tile]
         {
            return entry
         }

         // A regular layer mirrors tiles, so one tile serves all four ways round.
         let entry = tiles.count

         for (flips, turned) in mirrors ? tile.orientations : [(0, tile)] where known[turned] == nil
         {
            known[turned] = entry | flips
         }

         tiles.append(tile)
         return entry
      }

      return (tiles, map)
   }
}
