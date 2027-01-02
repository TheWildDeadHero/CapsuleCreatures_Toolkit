@testable import TurquoiseCore

/// An asset manifest's assets, compiled one by one, and the whole manifest.
enum AssetCalls
{
   /// How the names of these calls start.
   static let PREFIX = "asset "

   private static let DIGEST_BASIS: UInt64 = 0xCBF2_9CE4_8422_2325
   private static let DIGEST_PRIME: UInt64 = 0x100_0000_01B3

   /// The project last asked for; reading it anew for every request takes too long.
   private static var kept: (path: String, project: AssetProject)?

   static func project(_ request: JsonObject) throws -> AssetProject
   {
      let path = request.text("path") ?? ""

      if let kept, kept.path == path
      {
         return kept.project
      }

      let project = try AssetProject.open(path)
      kept = (path, project)
      return project
   }

   static func answer(_ call: String, _ request: JsonObject) throws -> Json
   {
      switch call
      {
         case "compile":
            return try compile(request)

         case "check":
            return try check(request)

         case "script bank":
            return try MachineCalls.bank(request)

         case "extensions":
            return try MachineCalls.extensions(request)

         case "extension game":
            return MachineCalls.game(request)

         case "affine edits":
            return try MotionCalls.affine(request)

         case "scanline":
            return try MotionCalls.scanline(request)

         case "scenes":
            return try MotionCalls.scenes(request)

         case "edits":
            return try AssetEditCalls.run(request)

         case "clock":
            return .integers((request.array("frames")?.integers ?? []).map(DisplayClock.milliseconds))

         case "picture":
            return try SpriteCalls.picture(request)

         case "data":
            return try data(request)

         case "text files":
            return try TextCalls.files(request)

         case "table edits":
            return try TextCalls.edit_table(request)

         case "plan edits":
            return try PlanCalls.run(request)

         case "font edits":
            return try TextCalls.edit_font(request)

         default:
            throw DocumentError("unknown call \(call)")
      }
   }

   static func compile(_ request: JsonObject) throws -> Json
   {
      return shown(try project(request).compile(request.child("asset") ?? JsonObject()))
   }

   static func check(_ request: JsonObject) throws -> Json
   {
      let project = try project(request)
      let (problems, reports) = project.validate()
      return [.strings(problems), .array(JsonArray(reports.map(shown))), .strings(AssetTables.font_keys(project))]
   }

   static func digest(_ words: some Sequence<Int>) -> Json
   {
      let made = words.reduce(DIGEST_BASIS) { ($0 ^ UInt64(truncatingIfNeeded: $1)) &* DIGEST_PRIME }
      return .string(String(made))
   }

   static func shown(_ report: AssetReport) -> Json
   {
      return [.optional(report.error), report.compiled.map(shown) ?? .null]
   }

   private static func shown(_ compiled: CompiledAsset) -> Json
   {
      switch compiled
      {
         case .sprite(let sprite):
            return shown(sprite)

         case .door(let door):
            return shown(door)

         case .backgrounds(let forms):
            return .array(JsonArray(forms.map(shown)))

         case .font(let font):
            return shown(font)

         case .text_box(let box):
            return shown(box)

         case .tiles(let tiles):
            return [digest(tiles.data.map(Int.init)), .int(tiles.count), .int(tiles.bits), .int(tiles.columns)]

         case .tilemap(let map):
            return [.integers(map.cells), .bool(map.is_affine), .int(map.columns)]

         case .palette(let numbers), .text(let numbers), .list(let numbers):
            return .integers(numbers)
      }
   }

   private static func shown(_ sprite: CompiledSprite) -> Json
   {
      let animations = sprite.animations.map { animation -> Json in
         [.integers(animation.frames), .int(animation.period), .bool(animation.loops),
          animation.durations.map { .integers($0) } ?? .null, animation.flips.map { .integers($0) } ?? .null]
      }

      return [.int(sprite.form.shape), .int(sprite.form.size), .integers(sprite.palette), .int(sprite.frames.count),
              .int(sprite.tiles_total), digest(sprite.words), .array(JsonArray(animations)), .bool(sprite.streams),
              sprite.steps.map { .integers($0) } ?? .null, sprite.rows.map { .strings($0) } ?? .null,
              .int(sprite.columns), .int(sprite.saved_bytes)]
   }

   private static func shown(_ door: CompiledDoor) -> Json
   {
      func steps(_ steps: [DoorStep]) -> Json { .array(JsonArray(steps.map { [.int($0.frame), .int($0.ticks)] })) }

      let look = door.look
      return [.int(door.w), .int(door.h), .int(door.layers), .bool(door.is_override), .int(look.frames),
              .int(look.frame_tiles), .int(look.load_at), digest(words(look.tiles, bits: Tile.BITS_4BPP)),
              .integers(look.entries), steps(door.open), steps(door.close),
              .array(JsonArray(door.sounds.map { [.int($0.key), .optional($0.name)] })), .int(door.exit)]
   }

   private static func words(_ tiles: [Tile], bits: Int) -> [Int] { tiles.flatMap { $0.words(bits: bits) } }

   private static func shown(_ form: CompiledBackground) -> Json
   {
      let bits = form.is_affine ? Tile.BITS_8BPP : Tile.BITS_4BPP
      return [.int(form.tiles.count), digest(words(form.tiles, bits: bits)), digest(form.map), .integers(form.palette),
              .int(form.cells), .bool(form.is_affine), .int(form.priority)]
   }

   private static func shown(_ font: CompiledFont) -> Json
   {
      let codes = font.glyphs.keys.sorted()
      return [.int(font.w), .int(font.h), .int(font.line_height), .int(font.letter_spacing), .int(font.glyph_height),
              .integers(codes), .integers(codes.map(font.width))]
   }

   private static func numbers(_ values: [String: Int]) -> Json
   {
      return .object(JsonObject(values.sorted { $0.key < $1.key }.map { ($0.key, .int($0.value)) }))
   }

   private static func shown(_ box: CompiledTextBox) -> Json
   {
      let arrow = box.arrow.map { arrow -> Json in
         [digest(arrow.image.indices.map(Int.init)), .int(arrow.height), .integers(arrow.steps), .int(arrow.delay)]
      }

      return [.int(box.font),
              .array(JsonArray(box.fonts.sorted { $0.key < $1.key }.map { [.int($0.key), .int($0.value)] })),
              numbers(box.window), numbers(box.frame), arrow ?? .null, box.menu.map(numbers) ?? .null,
              box.palette.map { .integers($0) } ?? .null, box.frame_palette.map { .integers($0) } ?? .null,
              box.frame_tiles.map { digest(words($0, bits: Tile.BITS_4BPP)) } ?? .null]
   }

   /// The fit report of the whole manifest.
   /// Any file as the read-only view shows it: its banner, and its entries with what is inside them.
   private static func data(_ request: JsonObject) throws -> Json
   {
      func inside(_ entry: DataView.Entry, _ depth: Int) -> Json
      {
         let entries = depth > 0 ? entry.entries.map { inside($0, depth - 1) } : []
         return [.string(entry.name), .string(entry.summary), .bool(entry.is_container), .array(JsonArray(entries))]
      }

      let file = try DataView(request.text("path") ?? "")
      return [.string(file.banner), .optional(file.schema), inside(file.top, request.integer("depth") ?? 0)]
   }
}
