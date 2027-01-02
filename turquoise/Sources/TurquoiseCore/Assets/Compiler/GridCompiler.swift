/// Compiles direction grids: sprites whose frames are a grid of named rows and one column for each direction. Each
/// animation of rows becomes one for every direction.
enum GridCompiler
{
   /// The "layout" of such a sprite.
   static let LAYOUT = "direction_grid"

   /// Columns of a grid whose right is its left, mirrored.
   static let MIRRORED_COLUMNS = 3

   /// The column right mirrors when there is none for it.
   static let MIRRORED_FROM = 2

   /// The directions, in the order of the columns.
   static let DIRECTIONS = ["down", "up", "left", "right"]

   /// The keys only a grid has.
   static let KEYS = ["grid", "rows", "columns"]

   private static let SHEET_KEYS: Set = ["image", "indexed"]
   private static let TIMING_KEYS: Set = ["period", "durations", "loop"]
   private static let ANIMATION_KEYS = TIMING_KEYS.union(["rows", "direction"])
   private static let WORD_BYTES = 4

   /// A direction grid as a plain sprite, with the grid's columns and row names.
   typealias Expanded = (plain: JsonObject, columns: Int, rows: [String])

   /// Compiles a direction grid. Frames that look the same are stored once.
   static func compile(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledSprite
   {
      let (plain, columns, rows) = try expand(asset, where_)
      var sprite = try SpriteCompiler.compile(plain, source, where_)
      var kept: [IndexedImage] = []
      var known: [[UInt8]: Int] = [:]

      let numbers = sprite.frames.map { frame -> Int in
         if let number = known[frame.indices]
         {
            return number
         }

         known[frame.indices] = kept.count
         kept.append(frame)
         return kept.count - 1
      }

      let never_stored = columns == MIRRORED_COLUMNS ? rows.count : 0
      let frame_bytes = sprite.frame_tiles * Tile.WORDS_4BPP * WORD_BYTES
      sprite.saved_bytes = (sprite.frames.count - kept.count + never_stored) * frame_bytes
      sprite.frames = kept
      sprite.rows = rows
      sprite.columns = columns

      for i in sprite.animations.indices
      {
         sprite.animations[i].frames = sprite.animations[i].frames.map { numbers[$0] }
      }

      return sprite
   }

   /// A direction grid as a plain sprite.
   static func expand(_ asset: JsonObject, _ where_: String) throws -> Expanded
   {
      guard !asset.has("frames") else
      {
         throw ManifestError("\(where_): a direction grid's frames are its grid")
      }

      let listed = asset.array("rows")?.items ?? []
      let rows = listed.compactMap(\.text)

      guard !rows.isEmpty, rows.count == listed.count, Set(rows).count == rows.count, !rows.contains("") else
      {
         throw ManifestError("\(where_): rows names the grid's rows, each once")
      }

      let (frames, columns) = try cells(asset, rows.count, where_)
      let standing: Json = [["rows": [.string(rows[0])], "period": 1]]
      let animations = try AssetValues.list(asset, "animations", where_, missing: standing).enumerated()
         .flatMap { try directions($1, rows, columns, "\(where_) animation \($0)") }
      let plain = JsonObject(asset.entries.filter { $0.0 != "layout" && !KEYS.contains($0.0) }.map { ($0, $1) })
      plain["frames"] = .array(JsonArray(frames))
      plain["animations"] = .array(JsonArray(animations))
      return (plain, columns, rows)
   }

   private static func cells(_ asset: JsonObject, _ row_count: Int,
                             _ where_: String) throws -> (frames: [Json], columns: Int)
   {
      if let sheet = asset.child("grid")
      {
         let given = asset.get("columns", missing: .int(MIRRORED_COLUMNS)).whole

         guard let columns = given, columns == MIRRORED_COLUMNS || columns == DIRECTIONS.count else
         {
            throw ManifestError("\(where_): columns is 3 (right mirrors left) or 4")
         }

         try Manifests.check_keys(.object(sheet), SHEET_KEYS, "\(where_) grid")

         guard sheet["indexed"].flag == true else
         {
            throw ManifestError("\(where_) grid: a grid sheet is an indexed image (\"indexed\": true)")
         }

         return ((0..<row_count * columns).map { ["image": sheet["image"], "frame": .int($0), "indexed": true] },
                 columns)
      }

      guard let grid = asset.array("grid")?.items, grid.count == row_count else
      {
         throw ManifestError("\(where_): grid is an indexed sheet or one row of frames per row name")
      }

      let columns = grid.first?.array?.count ?? 0

      guard columns == MIRRORED_COLUMNS || columns == DIRECTIONS.count,
            asset.get("columns", missing: .int(columns)).whole == columns,
            grid.allSatisfy({ $0.array?.count == columns }) else
      {
         throw ManifestError("\(where_): every grid row has 3 frames (down, up, left) or 4 (and right)")
      }

      return (grid.flatMap { $0.array?.items ?? [] }, columns)
   }

   /// The plain animations of one animation of rows: one for each direction it shows.
   private static func directions(_ value: Json, _ rows: [String], _ columns: Int, _ where_: String) throws -> [Json]
   {
      let given = try Manifests.check_keys(value, ANIMATION_KEYS, where_)
      let listed = given.array("rows")?.items ?? []
      let numbers = listed.compactMap { name in name.text.flatMap { rows.firstIndex(of: $0) } }

      guard !listed.isEmpty, numbers.count == listed.count else
      {
         throw ManifestError("\(where_): rows lists row names of the grid (\(rows.joined(separator: ", ")))")
      }

      guard given.has("direction") else
      {
         return DIRECTIONS.indices.map { one_direction(given, numbers, $0, columns) }
      }

      guard let direction = given.text("direction").flatMap({ DIRECTIONS.firstIndex(of: $0) }) else
      {
         throw ManifestError("\(where_): direction is one of \(DIRECTIONS.joined(separator: ", "))")
      }

      return [one_direction(given, numbers, direction, columns)]
   }

   private static func one_direction(_ given: JsonObject, _ rows: [Int], _ direction: Int, _ columns: Int) -> Json
   {
      let is_mirrored = direction == columns
      let column = is_mirrored ? MIRRORED_FROM : direction
      let made = JsonObject(given.entries.filter { TIMING_KEYS.contains($0.0) }.map { ($0, $1) })
      made["frames"] = .integers(rows.map { $0 * columns + column })

      if is_mirrored
      {
         made["flips"] = .integers(rows.map { _ in 1 })
      }

      return .object(made)
   }
}
