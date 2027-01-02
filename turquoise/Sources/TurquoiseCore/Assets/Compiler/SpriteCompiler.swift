/// Compiles sprites: equally sized frames, drawn or from images, and their animations.
enum SpriteCompiler
{
   /// The hardware's numbers for a sprite size.
   struct Form: Equatable
   {
      let shape: Int
      let size: Int
   }

   /// Most entries of an animation, and the longest an entry is shown.
   static let MAX_BYTE = 255

   /// Display frames an entry is shown when an animation doesn't say.
   static let DEFAULT_PERIOD = 8

   /// Entries of a step table.
   static let STEP_ENTRIES = 4

   /// Mirrored both across and down.
   static let MAX_FLIP = 3

   /// The sizes sprites have, in the engine's order: each shape's four.
   static let SIZES: [(w: Int, h: Int)] = [(8, 8), (16, 16), (32, 32), (64, 64), (16, 8), (32, 8), (32, 16), (64, 32),
                                           (8, 16), (8, 32), (16, 32), (32, 64)]
   static let SIZES_PER_SHAPE = 4

   private static let ANIMATION_KEYS: Set = ["frames", "period", "durations", "loop", "flips"]

   /// The hardware's numbers for a size, or nil when no sprite has it.
   static func form(_ w: Int, _ h: Int) -> Form?
   {
      return SIZES.firstIndex { $0 == (w, h) }.map { Form(shape: $0 / SIZES_PER_SHAPE, size: $0 % SIZES_PER_SHAPE) }
   }

   /// Compiles a sprite.
   static func compile(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledSprite
   {
      let (width, height) = (asset["width"], asset["height"])

      guard let w = width.whole, let h = height.whole, let form = form(w, h) else
      {
         let sizes = SIZES.map { "\($0.w)x\($0.h)" }.joined(separator: ", ")
         throw ManifestError("\(where_): \(width.words)x\(height.words) is not a sprite size (\(sizes))")
      }

      guard let frames = asset.get("frames", missing: []).array?.items, !frames.isEmpty else
      {
         throw ManifestError("\(where_): needs at least one frame")
      }

      let read = try SpriteFrames(frames, w, h, source, where_)
      let palette = try read.palette(asset["palette"])
      let pictures = try read.draw(palette.dropFirst().map(AssetValues.color))
      let animations = try AssetValues.list(asset, "animations", where_, missing: [["frames": [0], "period": 1]])
         .enumerated().map { try animation($1, frames.count, "\(where_) animation \($0)") }

      guard let streams = asset.get("stream", missing: false).flag else
      {
         throw ManifestError("\(where_): stream must be true or false")
      }

      return CompiledSprite(w: w, h: h, form: form, palette: palette, frames: pictures, animations: animations,
                            streams: streams, steps: try steps(asset["steps"], where_))
   }

   private static func steps(_ value: Json, _ where_: String) throws -> [Int]?
   {
      if value.is_null
      {
         return nil
      }

      guard let read = AssetValues.numbers(value, 0...MAX_BYTE, count: STEP_ENTRIES) else
      {
         throw ManifestError("\(where_): steps must be \(STEP_ENTRIES) animation entries")
      }

      return read
   }

   private static func animation(_ value: Json, _ frame_count: Int, _ where_: String) throws -> CompiledAnimation
   {
      let given = try Manifests.check_keys(value, ANIMATION_KEYS, where_)
      let listed = given.array("frames")?.items ?? []
      let frames = listed.compactMap { AssetValues.loose($0, 0...frame_count - 1) }

      guard !listed.isEmpty, frames.count == listed.count, frames.count <= MAX_BYTE else
      {
         throw ManifestError("\(where_): frames must be 1-255 indices below \(frame_count)")
      }

      let durations = try durations(given, count: frames.count, where_)
      var period = 0

      if durations == nil
      {
         guard let found = AssetValues.loose(given.get("period", missing: .int(DEFAULT_PERIOD)), 1...MAX_BYTE) else
         {
            throw ManifestError("\(where_): period must be 1-255")
         }

         period = found
      }

      let flips = AssetValues.numbers(given["flips"], 0...MAX_FLIP, count: frames.count)

      guard flips != nil || given["flips"].is_null else
      {
         throw ManifestError("\(where_): flips must be one 0-3 value per frame")
      }

      return CompiledAnimation(frames: frames, period: period, loops: given.get("loop", missing: true).is_truthy,
                               durations: durations, flips: flips)
   }

   private static func durations(_ given: JsonObject, count: Int, _ where_: String) throws -> [Int]?
   {
      if given["durations"].is_null
      {
         return nil
      }

      guard !given.has("period") else
      {
         throw ManifestError("\(where_): use period or durations, not both")
      }

      guard let read = AssetValues.numbers(given["durations"], 1...MAX_BYTE, count: count) else
      {
         throw ManifestError("\(where_): durations must be one 1-255 value per frame")
      }

      return read
   }
}
