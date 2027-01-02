/// What an asset became.
enum CompiledAsset
{
   case backgrounds([CompiledBackground])
   case sprite(CompiledSprite)
   case door(CompiledDoor)
   case text_box(CompiledTextBox)
   case font(CompiledFont)
   case tiles(CompiledTiles)
   case tilemap(CompiledTilemap)

   /// A palette's colors as BGR555.
   case palette([Int])

   /// A text's codes.
   case text([Int])

   /// A list's asset keys.
   case list([Int])
}

/// Compiles the assets of a manifest with the engine's rules.
enum AssetCompiler
{
   /// The schema of an asset manifest.
   static let SCHEMA = "capsule.assets/1"

   /// The kinds of assets.
   enum Kind
   {
      static let BACKGROUND = "background"
      static let SPRITE = "sprite"
      static let TEXT = "text"
      static let LIST = "list"
      static let FONT = "font"
      static let DOOR = "door"
      static let TEXT_BOX = "text_box"
      static let TILES = "tiles"
      static let TILEMAP = "tilemap"
      static let PALETTE = "palette"
   }

   private static let MAX_LIST_ITEMS = 0xFFFF

   /// The kinds with the keys each has besides "key" and "kind", in the order messages list them.
   private static let KEYS: [(kind: String, keys: Set<String>)] =
   [
      (Kind.BACKGROUND, ["palette", "affine", "size", "fill", "priority", "shapes"]),
      (Kind.SPRITE, ["palette", "width", "height", "frames", "animations", "stream", "steps", "layout", "grid", "rows",
                     "columns"]),
      (Kind.TEXT, ["text"]),
      (Kind.LIST, ["items"]),
      (Kind.FONT, ["font"]),
      (Kind.DOOR, ["cells", "show", "layers", "sheet", "frame_tiles", "load_at", "entries", "frames", "open", "close",
                   "sounds", "exit"]),
      (Kind.TEXT_BOX, ["font", "fonts", "window", "frame", "menu", "palette"]),
      (Kind.TILES, ["data", "bpp", "shapes", "width", "height", "fill", "block", "columns"]),
      (Kind.TILEMAP, ["data", "cells", "affine", "columns"]),
      (Kind.PALETTE, ["colors"]),
   ]

   /// Compiles one asset.
   /// - Parameters:
   ///   - asset: The asset, without editor-only data.
   ///   - game: How the game writes texts; nil: with the source's code page, braces as characters.
   static func compile(_ asset: JsonObject, _ source: AssetSource, game: GameTexts? = nil,
                       _ where_: String) throws -> CompiledAsset
   {
      guard let kind = asset.text("kind"), let keys = KEYS.first(where: { $0.kind == kind })?.keys else
      {
         throw ManifestError("\(where_): kind must be one of \(KEYS.map(\.kind).joined(separator: ", "))")
      }

      try Manifests.check_keys(.object(asset), keys.union(["key", "kind"]), where_)
      _ = try AssetValues.key(asset["key"], where_)

      switch kind
      {
         case Kind.BACKGROUND:
            return .backgrounds(try BackgroundCompiler.compile(asset, source, where_))

         case Kind.SPRITE:
            return .sprite(try sprite(asset, source, where_))

         case Kind.TEXT:
            return .text(try (game ?? GameTexts(page: source.page)).encode(asset["text"], where_))

         case Kind.LIST:
            return .list(try list(asset, where_))

         case Kind.FONT:
            return .font(try font(asset, source, where_))

         case Kind.DOOR:
            return .door(try DoorCompiler.compile(asset, source, where_))

         case Kind.TEXT_BOX:
            return .text_box(try TextBoxCompiler.compile(asset, source, where_))

         case Kind.TILES:
            return .tiles(try ScreenCompiler.tiles(asset, source, where_))

         case Kind.TILEMAP:
            return .tilemap(try ScreenCompiler.tilemap(asset, source, where_))

         default:
            return .palette(try ScreenCompiler.palette(asset, where_))
      }
   }

   /// Compiles a manifest with its includes and text tables, and measures its authored texts.
   static func check(_ manifest: JsonObject, _ source: AssetSource, _ game: GameTexts,
                     language: String? = nil) throws -> FitReport
   {
      guard manifest.text("schema") == SCHEMA else
      {
         throw ManifestError("schema must be '\(SCHEMA)'")
      }

      let expanded = try AssetIncludes.expand(manifest, in: source.folder)
      let kept = try TableTexts.select(expanded.texts.map { ($0.key, $0.language) }, expanded.manifest,
                                       language: language)
      var seen: [Int: Json] = [:]
      var fit = FitReport()

      func add(_ key: Json, _ where_: String) throws
      {
         let hash = try AssetValues.key(key, where_)

         if let other = seen[hash]
         {
            throw ManifestError("\(where_): key collides with \(JsonText.repr(other))")
         }

         seen[hash] = key
      }

      for (key, _) in try TableTexts.compile(kept.map { expanded.texts[$0] }, game, &fit)
      {
         try add(.string(key), key)
      }

      var full_source = source
      full_source.palettes = expanded.manifest.child("palettes") ?? JsonObject()

      for (n, asset) in (expanded.manifest.array("assets")?.items ?? []).enumerated()
      {
         let where_ = place(n, asset)
         let found = without_extension(asset.object ?? JsonObject())
         _ = try compile(found, full_source, game: game, where_)
         try add(found["key"], where_)
      }

      fit.assets = seen.count
      return fit
   }

   /// What messages call an asset of a manifest.
   static func place(_ index: Int, _ asset: Json) -> String
   {
      return "asset \(index) (\(JsonText.repr(asset.object?["key"] ?? .null)))"
   }

   /// An asset without its plugins' connector block.
   static func without_extension(_ asset: JsonObject) -> JsonObject
   {
      let plain = asset.shallow_copy()
      plain.remove(Manifests.EXTENSION_KEY)
      return plain
   }

   private static func sprite(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledSprite
   {
      if asset.text("layout") == GridCompiler.LAYOUT
      {
         return try GridCompiler.compile(asset, source, where_)
      }

      guard asset["layout"].is_null else
      {
         throw ManifestError("\(where_): layout is '\(GridCompiler.LAYOUT)' (or left out)")
      }

      if let extra = GridCompiler.KEYS.first(where: asset.has)
      {
         throw ManifestError("\(where_): \(extra) belongs to a direction grid (\"layout\": \"\(GridCompiler.LAYOUT)\")")
      }

      return try SpriteCompiler.compile(asset, source, where_)
   }

   private static func font(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledFont
   {
      guard let file = asset.text("font") else
      {
         throw ManifestError("\(where_): a font asset names its \(FontCompiler.SCHEMA) file")
      }

      return try AssetValues.placed(where_) { try FontCompiler.load(Files.join(source.folder, file), source.page) }
   }

   private static func list(_ asset: JsonObject, _ where_: String) throws -> [Int]
   {
      guard let items = asset.array("items")?.items, (1...MAX_LIST_ITEMS).contains(items.count) else
      {
         throw ManifestError("\(where_): a list needs 1-\(MAX_LIST_ITEMS) asset keys")
      }

      return try items.enumerated().map { try AssetValues.key($1, "\(where_) item \($0)") }
   }
}
