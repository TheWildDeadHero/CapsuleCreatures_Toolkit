/// One animation of a compiled sprite.
struct CompiledAnimation
{
   /// The frames shown, by number.
   var frames: [Int]

   /// Display frames each is shown, or 0 when `durations` says it.
   let period: Int

   /// Whether it starts over at its end.
   let loops: Bool

   /// Display frames of each entry, or nil.
   let durations: [Int]?

   /// How each entry is mirrored (1 across, 2 down), or nil.
   let flips: [Int]?
}

/// A sprite as the engine's compiler makes it.
struct CompiledSprite
{
   let w: Int
   let h: Int

   /// The hardware's shape number (square, wide or tall) and its size number within the shape.
   let form: SpriteCompiler.Form

   /// 16 colors as BGR555.
   let palette: [Int]

   /// The frames' pictures.
   var frames: [IndexedImage]
   var animations: [CompiledAnimation]

   /// Whether only the shown frame is in video memory.
   let streams: Bool

   /// The walk's step table, or nil.
   let steps: [Int]?

   /// A direction grid's row names, or nil for a plain sprite.
   var rows: [String]?

   /// A direction grid's columns.
   var columns = 0

   /// Bytes a direction grid saves with the frames it leaves out.
   var saved_bytes = 0

   /// Tiles of one frame.
   var frame_tiles: Int { w * h / Tile.PIXELS }

   /// Tiles it takes in video memory.
   var tiles_total: Int { streams ? frame_tiles : frame_tiles * frames.count }

   /// The colors of entries 1 to 15.
   var colors: [Color5] { palette.dropFirst().map(AssetValues.color) }

   /// The frames' tiles as video memory holds them.
   var words: [Int] { frames.flatMap(\.tiles).flatMap { $0.words(bits: Tile.BITS_4BPP) } }
}
