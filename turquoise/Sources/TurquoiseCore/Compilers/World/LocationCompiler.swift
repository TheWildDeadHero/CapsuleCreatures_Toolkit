/// The look of the banner that shows a location's name.
public struct BannerStyle
{
   public let name: String

   /// The frame's nine tiles as palette indices, or nil for a plain box.
   public let tiles: [[Int]]?

   /// Its fifteen colors.
   public let palette: [Int]

   /// Frames it stays.
   public let frames: Int

   /// Pixels a frame it slides.
   public let slide: Int
}

/// A place maps belong to.
public struct Location: Equatable
{
   public let name: String

   /// Its shown name's codes.
   public let codes: [Int]

   /// Its banner style's index, or `LocationCompiler.NO_BANNER`.
   public let banner: Int

   /// Whether its preview shows on the first visit only.
   public let first_visit_only: Bool

   /// Its previews in the world's list.
   public let first_preview: Int
   public let preview_count: Int
}

/// Compiles the world's locations, banners and previews (the engine's tools/location_compiler.py).
public struct LocationCompiler
{
   /// No banner.
   public static let NO_BANNER = 0xFF

   private static let MAX_NAME = 28
   private static let MAX_LOCATIONS = 255
   private static let MAX_STYLES = 254
   private static let MAX_FRAMES = 65535
   private static let MAX_SLIDE = 64
   private static let DEFAULT_FRAMES = 120
   private static let DEFAULT_SLIDE = 8
   private static let MAX_PREVIEWS = 8
   private static let TILE = 8
   private static let FRAME_TILES = 3
   private static let FRAME_SIZE = TILE * FRAME_TILES
   private static let COLORS = 15
   private static let DEFAULT_TRANSITION = "fade"

   private static let STYLE_KEYS: Set = ["frame", "ink", "shadow", "fill", "border", "frames", "slide"]
   private static let LOCATION_KEYS: Set = ["name", "banner", "preview"]
   private static let PREVIEW_KEYS: Set = ["show", "sequences"]
   private static let VARIANT_KEYS: Set = ["when", "sequence"]
   private static let STYLE_COLORS: [(String, Json)] =
      [("ink", "#f8f8f8"), ("shadow", "#303030"), ("fill", "#284878"), ("border", "#f8f8f8")]

   public private(set) var styles: [BannerStyle] = []
   public private(set) var locations: [Location] = []

   /// Per preview, a bit per encounter condition that must hold.
   public private(set) var previews: [Int] = []

   /// The locations' index by map.
   public private(set) var location_of: [String: Int] = [:]

   /// The transition of warps that name none.
   public private(set) var transition = 0

   private let folder: String
   private let conditions: [String]
   private let page: CodePage
   private let field: FieldText?
   private let sources: ManifestSources

   /// Compiles a world's locations.
   /// - Parameters:
   ///   - world: the stripped world manifest.
   ///   - folder: the folder its paths start from.
   ///   - maps: the maps' stripped manifests.
   ///   - conditions: the encounter conditions' names.
   ///   - page: the game's code page.
   ///   - field: how the game writes field texts, or nil when its scripts declare no placeholders.
   public init(_ world: JsonObject, folder: String, maps: [(name: String, map: JsonObject)], conditions: [String],
               page: CodePage, field: FieldText?, _ sources: ManifestSources) throws
   {
      self.folder = folder
      self.conditions = conditions
      self.page = page
      self.field = field
      self.sources = sources
      let transitions = WorldTree.TRANSITIONS

      guard let index = world.get("transition", missing: .string(LocationCompiler.DEFAULT_TRANSITION)).text
                             .flatMap(transitions.firstIndex) else
      {
         throw ManifestError("world transition: one of \(transitions.joined(separator: ", "))")
      }

      transition = index
      let no_entries = Json.object(JsonObject())

      guard let given_styles = world.get("banner_styles", missing: no_entries).object,
            given_styles.count <= LocationCompiler.MAX_STYLES else
      {
         throw ManifestError("world banner_styles: an object of up to \(LocationCompiler.MAX_STYLES) styles")
      }

      for (name, value) in given_styles.entries
      {
         styles.append(try style(name, value))
      }

      guard let given = world.get("locations", missing: no_entries).object,
            given.count <= LocationCompiler.MAX_LOCATIONS else
      {
         throw ManifestError("world locations: an object of up to \(LocationCompiler.MAX_LOCATIONS) locations")
      }

      for (name, value) in given.entries
      {
         locations.append(try location(name, value))
      }

      let shown = given.entries.map { (owner: "location \(JsonText.repr($0))", text: $1.object?.text("name") ?? "") }

      if let problem = DisplayNames.repeated(shown, world)
      {
         throw ManifestError(problem)
      }

      for (name, map) in maps where map.has("location")
      {
         guard let index = map.text("location").flatMap({ wanted in locations.firstIndex { $0.name == wanted } }) else
         {
            throw ManifestError("map \(JsonText.repr(name)): unknown location \(JsonText.repr(map["location"]))")
         }

         location_of[name] = index
      }
   }

   // -- banners ------------------------------------------------------------------------------------------------------

   private func style(_ name: String, _ value: Json) throws -> BannerStyle
   {
      let where_ = "banner style \(JsonText.repr(name))"
      let fields = try Manifests.check_keys(value, LocationCompiler.STYLE_KEYS, where_)

      let colors = try LocationCompiler.STYLE_COLORS.map { key, missing in
         let given = fields.get(key, missing: missing)

         guard let color = try? Color5(manifest: given, where_) else
         {
            throw ManifestError("\(where_) \(key): expected a #rrggbb color, got \(JsonText.repr(given))")
         }

         return color.bgr555
      }

      let frames = try Manifests.integer(fields.get("frames", missing: .int(LocationCompiler.DEFAULT_FRAMES)), 1,
                                         LocationCompiler.MAX_FRAMES, "\(where_) frames")
      let slide = try Manifests.integer(fields.get("slide", missing: .int(LocationCompiler.DEFAULT_SLIDE)), 1,
                                        LocationCompiler.MAX_SLIDE, "\(where_) slide")

      // Without a frame image the banner is a box in the four colors.
      let (tiles, palette) = fields.has("frame")
         ? try frame(Files.join(folder, SequenceValue.shown(fields["frame"])), Array(colors.dropLast()), where_)
         : (nil, colors)
      let unused = Array(repeating: 0, count: LocationCompiler.COLORS - palette.count)
      return BannerStyle(name: name, tiles: tiles, palette: palette + unused, frames: frames, slide: slide)
   }

   /// Cuts a frame image into nine tiles. Its colors follow the ink, shadow and fill.
   private func frame(_ path: String, _ first_colors: [Int], _ where_: String) throws -> ([[Int]]?, [Int])
   {
      let image: PixelImage

      do
      {
         image = try PngFile.read(path)
      }
      catch
      {
         throw ManifestError("\(where_): cannot read frame \(path): \(words(for: error))")
      }

      let (size, tile) = (LocationCompiler.FRAME_SIZE, LocationCompiler.TILE)

      guard image.w == size, image.h == size else
      {
         throw ManifestError("\(where_): a banner frame is 24x24 (3x3 tiles), not \(image.w)x\(image.h)")
      }

      var palette = first_colors

      let pixels = try (0..<size * size).map { at -> Int in
         guard let color = image.color(at: at)?.bgr555 else
         {
            return 0
         }

         // Two equal colors of the style share the later one's place, as in the engine's tool.
         if let known = palette.lastIndex(of: color)
         {
            return known + 1
         }

         guard palette.count < LocationCompiler.COLORS else
         {
            throw ManifestError("\(where_): frame \(path) has more than \(LocationCompiler.COLORS) colors (ink, shadow " +
                                "and fill included)")
         }

         palette.append(color)
         return palette.count
      }

      let tiles = (0..<LocationCompiler.FRAME_TILES * LocationCompiler.FRAME_TILES).map { number in
         let (left, top) = (number % LocationCompiler.FRAME_TILES * tile, number / LocationCompiler.FRAME_TILES * tile)
         return (0..<tile * tile).map { pixels[(top + $0 / tile) * size + left + $0 % tile] }
      }

      return (tiles, palette)
   }

   // -- locations ----------------------------------------------------------------------------------------------------

   private mutating func location(_ name: String, _ value: Json) throws -> Location
   {
      let where_ = "location \(JsonText.repr(name))"
      let fields = try Manifests.check_keys(value, LocationCompiler.LOCATION_KEYS, where_)

      guard let shown = fields.text("name"), !shown.is_blank else
      {
         throw ManifestError("\(where_): needs a name")
      }

      let codes = try field?.encode(.string(shown), where_) ?? page.encode(.string(shown), where_, nil)
      let cells = field?.cells(codes) ?? codes.count - 1

      guard cells <= LocationCompiler.MAX_NAME else
      {
         throw ManifestError("\(where_): name \(JsonText.repr(shown)) is \(cells) characters; a banner fits " +
                             "\(LocationCompiler.MAX_NAME)")
      }

      var banner = LocationCompiler.NO_BANNER

      if fields.has("banner")
      {
         guard let index = fields.text("banner").flatMap({ wanted in styles.firstIndex { $0.name == wanted } }) else
         {
            throw ManifestError("\(where_): unknown banner style \(JsonText.repr(fields["banner"]))")
         }

         banner = index
      }

      let first = previews.count
      let first_visit_only = fields.has("preview") ? try read_preview(fields["preview"], "\(where_) preview") : false
      return Location(name: name, codes: codes, banner: banner, first_visit_only: first_visit_only,
                      first_preview: first, preview_count: previews.count - first)
   }

   /// Adds a location's previews.
   /// - Returns: whether they show on the first visit only.
   private mutating func read_preview(_ value: Json, _ where_: String) throws -> Bool
   {
      let fields = try Manifests.check_keys(value, LocationCompiler.PREVIEW_KEYS, where_)

      guard let show = fields.get("show", missing: "always").text, ["always", "first"].contains(show) else
      {
         throw ManifestError("\(where_): show is always or first")
      }

      guard let listed = fields.array("sequences"), (1...LocationCompiler.MAX_PREVIEWS).contains(listed.count) else
      {
         throw ManifestError("\(where_): sequences must list 1-\(LocationCompiler.MAX_PREVIEWS) entries")
      }

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(where_) \(i + 1)"
         let variant = try Manifests.check_keys(value, LocationCompiler.VARIANT_KEYS, at)
         let given = variant.get("when", missing: [])
         let names = given.text == nil ? given.array?.items ?? [] : [given]

         previews.append(try names.reduce(0) { mask, name in
            guard let bit = name.text.flatMap(conditions.firstIndex) else
            {
               throw ManifestError("\(at): unknown condition \(JsonText.repr(name)) (world encounter_conditions)")
            }

            return mask | 1 << bit
         })

         let path = Files.join(folder, SequenceValue.shown(variant.get("sequence", missing: "")))
         let sequence = try sources.load(path, at)

         do
         {
            _ = try SequenceCompiler(sequence, page: page)
         }
         catch let error as ManifestError
         {
            throw ManifestError("\(at): \(Files.name(of: path)) does not compile: \(error.message)")
         }
      }

      return show == "first"
   }
}
