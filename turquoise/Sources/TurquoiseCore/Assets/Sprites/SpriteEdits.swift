/// A step of an animation: the frame it shows, how long, and how it is mirrored. The values stay as the manifest has
/// them, also when they are no numbers.
struct SpriteStep: Equatable
{
   var frame: Json
   var duration: Json
   var flips: Json = 0

   /// Display frames it is shown; 0 when the manifest holds something else.
   var ticks: Int { max(0, duration.integer ?? 0) }

   /// The bits of a step mirrored across and down.
   static let ACROSS = 1
   static let DOWN = 2

   /// The number of its frame; -1 when the manifest holds something else.
   var number: Int { frame.integer ?? -1 }
   var is_mirrored: Bool { (flips.integer ?? 0) & SpriteStep.ACROSS != 0 }
   var is_upside_down: Bool { (flips.integer ?? 0) & SpriteStep.DOWN != 0 }
}

/// Changes of an asset manifest's sprites. Call them inside an edit.
enum SpriteEdits
{
   static let KIND = AssetCompiler.Kind.SPRITE
   static let DEFAULT_DURATION = 8
   static let MAX_DURATION = SpriteCompiler.MAX_BYTE
   static let MAX_STEPS = SpriteCompiler.MAX_BYTE

   /// The sizes sprites have, the smallest first.
   static let SIZES = SpriteCompiler.SIZES.sorted { ($0.w * $0.h, $0.w, $0.h) < ($1.w * $1.h, $1.w, $1.h) }

   private static let AUTOMATIC = "auto"
   private static let FALLBACK_NAME = "sprite"
   private static let FRAMES = "frames"
   private static let ANIMATIONS = "animations"
   private static let PERIOD = "period"
   private static let DURATIONS = "durations"
   private static let FLIPS = "flips"
   private static let STEPS = "steps"
   private static let STREAM = "stream"

   private static var empty_animation: Json { [FRAMES: [], DURATIONS: []] }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The smallest sprite size a picture fits in, or the largest there is.
   static func smallest_size(_ w: Int, _ h: Int) -> (w: Int, h: Int)
   {
      return SIZES.first { $0.w >= w && $0.h >= h } ?? SIZES[SIZES.count - 1]
   }

   /// Tiles the sprite takes of a slot in video memory; a streamed one keeps a single frame there.
   static func tiles_used(_ sprite: JsonObject) -> Int
   {
      let (w, h) = (sprite.integer("width") ?? Tile.SIZE, sprite.integer("height") ?? Tile.SIZE)
      let frames = sprite["stream"].flag == true ? 1 : sprite.array(FRAMES)?.count ?? 0
      return w / Tile.SIZE * (h / Tile.SIZE) * frames
   }

   /// The steps of an animation, however it stores them.
   static func steps(_ sprite: JsonObject, _ animation: Int) throws -> [SpriteStep]
   {
      let listed = sprite.array(ANIMATIONS)?.items ?? []
      let animations = listed.isEmpty ? [[FRAMES: [0], PERIOD: 1] as Json] : listed

      guard animations.indices.contains(animation), let given = animations[animation].object else
      {
         throw DocumentError("the sprite has no animation \(animation)")
      }

      let frames = given.array(FRAMES)?.items ?? []
      let durations = given.array(DURATIONS)?.items
         ?? Array(repeating: given.get(PERIOD, missing: .int(SpriteCompiler.DEFAULT_PERIOD)), count: frames.count)
      var steps = zip(frames, durations).map { SpriteStep(frame: $0, duration: $1) }

      if let flips = given.array(FLIPS)?.items, flips.count == steps.count
      {
         for i in steps.indices
         {
            steps[i].flips = flips[i]
         }
      }

      return steps
   }

   /// The step shown on each display frame of one pass.
   static func timeline(_ steps: [SpriteStep]) -> [SpriteStep]
   {
      return steps.flatMap { Array(repeating: $0, count: $0.ticks) }
   }

   /// The entries of the walk's step table, or nil: first stand, second stand, after the second, after the first.
   static func step_table(_ sprite: JsonObject) -> [Json]? { sprite.array(STEPS)?.items }

   // -- sprites ------------------------------------------------------------------------------------------------------

   /// Adds a sprite without frames. It compiles once it has one.
   static func add_sprite(_ project: AssetProject, _ key: String, _ w: Int, _ h: Int, at index: Int? = nil) throws
   {
      try check_size(w, h)
      try project.add(JsonObject([("key", .string(key)), ("kind", .string(KIND)), ("width", .int(w)),
                                  ("height", .int(h)), ("palette", .string(AUTOMATIC)), (FRAMES, []),
                                  (ANIMATIONS, [empty_animation])]), at: index)
   }

   private static func check_size(_ w: Int, _ h: Int) throws
   {
      guard SIZES.contains(where: { $0 == (w, h) }) else
      {
         throw DocumentError("\(w)x\(h) is not a sprite size")
      }
   }

   private static func size(_ sprite: JsonObject) throws -> (w: Int, h: Int)
   {
      guard let w = sprite.integer("width"), let h = sprite.integer("height") else
      {
         throw DocumentError("the sprite has no size")
      }

      return (w, h)
   }

   /// Changes the size. Image frames are put in the middle of the new one; drawn frames keep their places.
   static func resize(_ project: AssetProject, _ key: String, _ w: Int, _ h: Int) throws
   {
      try check_size(w, h)
      let sprite = try project.get(key)
      let frames = sprite.array(FRAMES)?.items ?? []

      guard !frames.contains(where: { $0.object?["indexed"].is_truthy == true }) else
      {
         throw DocumentError("a sprite of indexed sheet frames keeps its size (its sheet's frames are that size)")
      }

      for (i, frame) in frames.enumerated()
      {
         if let path = frame.object?.text("image"), let image = project.image(path)
         {
            let name = path.split(separator: "/", omittingEmptySubsequences: false).last.map(String.init) ?? path
            (sprite["width"], sprite["height"]) = (.int(w), .int(h))
            try replace_image(project, key, frame: i, image.centered(w, h), name: without_ending(name))
         }
      }

      (sprite["width"], sprite["height"]) = (.int(w), .int(h))
   }

   /// A file name without its ending.
   static func without_ending(_ name: String) -> String
   {
      return name.lastIndex(of: ".").map { String(name[..<$0]) } ?? name
   }

   /// Whether only the shown frame is in video memory, so all frames together may be larger than a slot.
   static func set_stream(_ project: AssetProject, _ key: String, _ streams: Bool) throws
   {
      let sprite = try project.get(key)
      sprite[STREAM] = true

      if !streams
      {
         sprite.remove(STREAM)
      }
   }

   /// Sets the walk's step table; nil removes it.
   static func set_step_table(_ project: AssetProject, _ key: String, _ table: [Int]?) throws
   {
      let sprite = try project.get(key)

      guard let table else
      {
         sprite.remove(STEPS)
         return
      }

      let (count, most) = (SpriteCompiler.STEP_ENTRIES, SpriteCompiler.MAX_BYTE)

      guard table.count == count, table.allSatisfy((0...most).contains) else
      {
         throw DocumentError("a step table has \(count) animation entries, 0-\(most)")
      }

      sprite[STEPS] = .integers(table)
   }

   // -- frames -------------------------------------------------------------------------------------------------------

   /// The folder a sprite's pictures go to, named after it: "sprite:HERO WALK" gives "hero_walk".
   private static func slug(_ key: String) -> String
   {
      let name = key.firstIndex(of: ":").map { String(key[key.index(after: $0)...]) } ?? key
      let made = name.trimmed.lowercased().replacing(" ", with: "_")
      return made.isEmpty ? FALLBACK_NAME : made
   }

   /// Adds pictures as new frames, each shown by a new step.
   /// - Parameters:
   ///   - at: The first new step's place, or nil for the end.
   ///   - names: What the pictures' files are named after, or nil.
   /// - Returns: the new steps' places.
   @discardableResult
   static func add_images(_ project: AssetProject, _ key: String, _ images: [PixelImage], animation: Int = 0,
                          at place: Int? = nil, duration: Int = DEFAULT_DURATION,
                          names: [String]? = nil) throws -> Range<Int>
   {
      let sprite = try project.get(key)
      let (w, h) = try size(sprite)
      let slug = slug(key)
      let frames = sprite.array_or_new(FRAMES)
      var steps = frames.items.isEmpty ? [] : try steps(sprite, animation)
      let first = min(max(0, place ?? steps.count), steps.count)
      var added: [SpriteStep] = []

      for (i, image) in images.enumerated()
      {
         guard (image.w, image.h) == (w, h) else
         {
            throw DocumentError("image \(i) is \(image.w)x\(image.h), the sprite is \(w)x\(h)")
         }

         let name = names.map { $0[i] } ?? "\(slug)_\(frames.count)"
         let path = project.unique_image_path("frames/" + slug, name)
         project.document.add_image(path, image)
         added.append(SpriteStep(frame: .int(frames.count), duration: .int(duration)))
         frames.append(["image": .string(path)])
      }

      steps.insert(contentsOf: added, at: first)
      try check_count(steps)
      try store(sprite, animation, steps)
      return first..<first + added.count
   }

   /// Gives a frame another picture, for every step that shows it.
   static func replace_image(_ project: AssetProject, _ key: String, frame: Int, _ image: PixelImage,
                             name: String? = nil) throws
   {
      let sprite = try project.get(key)

      guard try size(sprite) == (image.w, image.h) else
      {
         throw DocumentError("image does not match the sprite size")
      }

      let slug = slug(key)
      let path = project.unique_image_path("frames/" + slug, name ?? "\(slug)_\(frame)")
      project.document.add_image(path, image)

      guard let frames = sprite.array(FRAMES), frames.items.indices.contains(frame) else
      {
         throw DocumentError("the sprite has no frame \(frame)")
      }

      frames[frame] = ["image": .string(path)]
   }

   /// Adds every frame of a palette PNG whose frames have the sprite's size, with its indices as they are. The file is
   /// copied beside the manifest at once, since the compiler reads such frames from their file.
   /// - Returns: the new steps' places.
   @discardableResult
   static func add_sheet(_ project: AssetProject, _ key: String, _ source: String, animation: Int = 0,
                         duration: Int = DEFAULT_DURATION) throws -> Range<Int>
   {
      let sprite = try project.get(key)

      guard sprite.text("palette") != AUTOMATIC else
      {
         throw DocumentError("indexed frames keep their palette indices: give the sprite a palette of its own first")
      }

      let (w, h) = try size(sprite)
      let sheet = try PngFile.read_indices(source)

      guard sheet.w % w == 0, sheet.h % h == 0 else
      {
         throw DocumentError("\(Files.name(of: source)) is \(sheet.w)x\(sheet.h), not a sheet of \(w)x\(h) frames")
      }

      let path = project.unique_image_path("frames/" + slug(key), without_ending(Files.name(of: source)))
      try Files.write(Files.join(project.folder, path), Files.read(source))
      let frames = sprite.array_or_new(FRAMES)
      var steps = frames.items.isEmpty ? [] : try steps(sprite, animation)
      let first = steps.count

      for number in 0..<sheet.w / w * (sheet.h / h)
      {
         steps.append(SpriteStep(frame: .int(frames.count), duration: .int(duration)))
         frames.append(["image": .string(path), "frame": .int(number), "indexed": true])
      }

      try check_count(steps)
      try store(sprite, animation, steps)
      return first..<steps.count
   }

   // -- steps --------------------------------------------------------------------------------------------------------

   private static func check_count(_ steps: [SpriteStep]) throws
   {
      guard steps.count <= MAX_STEPS else
      {
         throw DocumentError("an animation has at most \(MAX_STEPS) steps")
      }
   }

   private static func animation(_ sprite: JsonObject, _ index: Int) throws -> JsonObject
   {
      let animations = sprite.array_or_new(ANIMATIONS)

      if animations.items.isEmpty
      {
         animations.append(empty_animation)
      }

      guard animations.items.indices.contains(index), let found = animations[index].object else
      {
         throw DocumentError("the sprite has no animation \(index)")
      }

      return found
   }

   /// Writes steps back: one period when all are shown equally long, else a duration for each.
   private static func store(_ sprite: JsonObject, _ index: Int, _ steps: [SpriteStep]) throws
   {
      let animation = try animation(sprite, index)
      let durations = steps.map(\.duration)
      animation[FRAMES] = .array(JsonArray(steps.map(\.frame)))
      animation.remove(PERIOD)
      animation.remove(DURATIONS)

      if let first = durations.first, durations.allSatisfy({ $0 == first })
      {
         animation[PERIOD] = first
      }
      else
      {
         animation[DURATIONS] = .array(JsonArray(durations))
      }

      if steps.contains(where: { $0.flips.is_truthy })
      {
         animation[FLIPS] = .array(JsonArray(steps.map(\.flips)))
      }
      else
      {
         animation.remove(FLIPS)
      }
   }

   /// Changes the steps of an animation.
   private static func change(_ project: AssetProject, _ key: String, _ animation: Int, _ rows: [Int],
                              _ change: (inout [SpriteStep], [Int]) throws -> Void) throws
   {
      let sprite = try project.get(key)
      var steps = try steps(sprite, animation)
      let places = Set(rows).sorted()

      guard places.allSatisfy(steps.indices.contains) else
      {
         throw DocumentError("the animation has \(steps.count) steps")
      }

      try change(&steps, places)
      try check_count(steps)
      try store(sprite, animation, steps)
   }

   /// Sets how long some steps are shown.
   static func set_durations(_ project: AssetProject, _ key: String, _ rows: [Int], _ duration: Int,
                             animation: Int = 0) throws
   {
      guard (1...MAX_DURATION).contains(duration) else
      {
         throw DocumentError("duration must be 1-\(MAX_DURATION)")
      }

      try change(project, key, animation, rows) { steps, rows in rows.forEach { steps[$0].duration = .int(duration) } }
   }

   /// Mirrors some steps: 0 not, 1 across, 2 down, 3 both.
   static func set_flips(_ project: AssetProject, _ key: String, _ rows: [Int], _ flips: Int,
                         animation: Int = 0) throws
   {
      guard (0...SpriteCompiler.MAX_FLIP).contains(flips) else
      {
         throw DocumentError("a step's flips are 0-\(SpriteCompiler.MAX_FLIP) (1 horizontal, 2 vertical)")
      }

      try change(project, key, animation, rows) { steps, rows in rows.forEach { steps[$0].flips = .int(flips) } }
   }

   /// Repeats steps after the last of them, without new tiles.
   /// - Returns: the copies' places.
   static func duplicate_steps(_ project: AssetProject, _ key: String, _ rows: [Int],
                               animation: Int = 0) throws -> Range<Int>
   {
      var made = 0..<0

      try change(project, key, animation, rows) { steps, rows in
         let place = (rows.last ?? -1) + 1
         steps.insert(contentsOf: rows.map { steps[$0] }, at: place)
         made = place..<place + rows.count
      }

      return made
   }

   /// Removes steps, and the frames no animation shows any more.
   static func remove_steps(_ project: AssetProject, _ key: String, _ rows: [Int], animation: Int = 0) throws
   {
      let sprite = try project.get(key)
      let removed = Set(rows)
      try store(sprite, animation, steps(sprite, animation).enumerated().filter { !removed.contains($0.offset) }
                                                           .map(\.element))
      drop_unused_frames(sprite)
   }

   /// Moves steps up or down as one block.
   /// - Returns: their new places.
   static func move_steps(_ project: AssetProject, _ key: String, _ rows: [Int], by step: Int,
                          animation: Int = 0) throws -> Range<Int>
   {
      var made = 0..<0

      try change(project, key, animation, rows) { steps, rows in
         let moved = rows.map { steps[$0] }
         var rest = steps.enumerated().filter { !rows.contains($0.offset) }.map(\.element)
         let place = max(0, min(rest.count, (rows.first ?? 0) + step))
         rest.insert(contentsOf: moved, at: place)
         steps = rest
         made = place..<place + moved.count
      }

      return made
   }

   private static func drop_unused_frames(_ sprite: JsonObject)
   {
      let animations = sprite.objects(ANIMATIONS)
      let count = sprite.array(FRAMES)?.count ?? 0
      let used = Set(animations.flatMap { $0.array(FRAMES)?.integers ?? [] }).sorted()

      guard used != Array(0..<count) else
      {
         return
      }

      let numbers = Dictionary(uniqueKeysWithValues: used.enumerated().map { ($0.element, $0.offset) })
      let frames = sprite.array(FRAMES)?.items ?? []
      sprite[FRAMES] = .array(JsonArray(used.filter(frames.indices.contains).map { frames[$0] }))

      for animation in animations
      {
         let kept = (animation.array(FRAMES)?.integers ?? []).compactMap { numbers[$0] }
         animation[FRAMES] = .integers(kept)
      }
   }

   // -- animations ---------------------------------------------------------------------------------------------------

   /// Whether an animation starts over at its end, or holds its last step.
   static func set_loop(_ project: AssetProject, _ key: String, _ loops: Bool, animation index: Int = 0) throws
   {
      let animation = try animation(project.get(key), index)
      animation["loop"] = false

      if loops
      {
         animation.remove("loop")
      }
   }

   /// Adds an animation: a copy of another, or the first frame.
   /// - Returns: its place.
   static func add_animation(_ project: AssetProject, _ key: String, copy_of copied: Int? = nil) throws -> Int
   {
      let sprite = try project.get(key)
      let first: Json = sprite.array(FRAMES)?.items.isEmpty == false ? [0] : []

      if sprite.array(ANIMATIONS)?.items.isEmpty != false
      {
         sprite[ANIMATIONS] = [[FRAMES: first.copy(), PERIOD: 1]]
      }

      let animations = sprite.array_or_new(ANIMATIONS)

      if let copied, animations.items.indices.contains(copied)
      {
         animations.append(animations[copied].copy())
      }
      else
      {
         animations.append([FRAMES: first, PERIOD: .int(DEFAULT_DURATION)])
      }

      return animations.count - 1
   }

   /// Removes an animation and the frames only it shows. A sprite keeps one.
   static func remove_animation(_ project: AssetProject, _ key: String, _ index: Int) throws
   {
      let sprite = try project.get(key)

      guard let animations = sprite.array(ANIMATIONS), animations.count > 1 else
      {
         throw DocumentError("a sprite needs at least one animation")
      }

      guard animations.items.indices.contains(index) else
      {
         throw DocumentError("the sprite has no animation \(index)")
      }

      animations.items.remove(at: index)
      drop_unused_frames(sprite)
   }
}
