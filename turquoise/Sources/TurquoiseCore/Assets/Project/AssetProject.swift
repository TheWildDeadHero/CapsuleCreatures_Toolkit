/// An asset manifest being edited, with what its assets are compiled with: the engine and the game's code page.
final class AssetProject
{
   let document: Document

   /// The engine's folder.
   let engine: String

   /// The game's code page, or the engine's own.
   var page: CodePage

   /// Tiles all frames of a sprite may use together.
   let slot_tiles: Int

   private static let SPRITES_HEADER = "capsule/gfx/sprites.h"
   private static let SLOT_CONSTANT = "kTilesPerSlot"

   /// What messages call a single asset while it is compiled; reports drop it, since they name the asset.
   private static let PREFIX = "asset 0 ("
   private static let ASSETS = "assets"
   private static let PALETTES = "palettes"

   init(_ document: Document, engine: String, page: CodePage)
   {
      self.document = document
      self.engine = engine
      self.page = page
      slot_tiles = EngineHeaders.constant(engine, AssetProject.SPRITES_HEADER, AssetProject.SLOT_CONSTANT,
                                          missing: AssetSource.TILES_PER_SLOT)

      if !document.data.has(AssetProject.ASSETS)
      {
         document.data[AssetProject.ASSETS] = []
      }
   }

   /// Opens a manifest of a game.
   /// - Parameter shipped: the engine folder inside the application, or nil.
   static func open(_ path: String, shipped: String? = nil) throws -> AssetProject
   {
      let document = try Document.open(path, schema: AssetCompiler.SCHEMA)
      let engine = try EngineFolder.find(for: document.path, shipped: shipped)
      return AssetProject(document, engine: engine, page: try game_page(for: document.path, engine: engine))
   }

   /// The code page of the game a file belongs to.
   static func game_page(for path: String, engine: String) throws -> CodePage
   {
      if let manifest = ProjectManifest.find(for: path),
         let page = try ProjectManifest.code_page(JsonText.load(manifest), at: manifest)
      {
         return page
      }

      return try EngineFolder.default_page(engine)
   }

   /// The manifest.
   var data: JsonObject { document.data }

   /// The manifest's folder.
   var folder: String { Files.folder(of: document.path) }

   /// What assets are compiled with.
   var source: AssetSource
   {
      return AssetSource(folder: folder, palettes: data.child(AssetProject.PALETTES) ?? JsonObject(),
                         pending: document.pending_images, page: page, slot_tiles: slot_tiles)
   }

   // -- assets -------------------------------------------------------------------------------------------------------

   /// The assets in the manifest's order, all or those of a kind.
   func assets(_ kind: String? = nil) -> [JsonObject]
   {
      return data.objects(AssetProject.ASSETS).filter { kind == nil || $0.text("kind") == kind }
   }

   /// The keys of the assets of a kind.
   func keys(_ kind: String? = nil) -> [String] { assets(kind).compactMap { $0.text("key") } }

   /// An asset by its key, or nil.
   func find(_ key: String) -> JsonObject? { assets().first { $0.text("key") == key } }

   /// An asset by its key, which has to exist.
   func get(_ key: String) throws -> JsonObject
   {
      guard let found = find(key) else
      {
         throw DocumentError("no asset \(JsonText.repr(.string(key)))")
      }

      return found
   }

   /// Refuses a key that is malformed, or the same as another asset's once the engine has read it.
   func check_new_key(_ key: Json, ignoring: JsonObject? = nil) throws
   {
      let hash = try AssetKeys.hash(key)

      for asset in assets() where asset !== ignoring && (try? AssetKeys.hash(asset["key"])) == hash
      {
         throw DocumentError("\(JsonText.repr(key)) is the same key as existing \(JsonText.repr(asset["key"]))")
      }
   }

   /// Adds an asset at a place, or at the end. Call it inside an edit, as all changes below.
   @discardableResult
   func add(_ asset: JsonObject, at index: Int? = nil) throws -> JsonObject
   {
      try check_new_key(asset["key"])
      let list = data.array_or_new(AssetProject.ASSETS)
      list.items.insert(.object(asset), at: min(index ?? list.count, list.count))
      return asset
   }

   /// Removes an asset.
   func remove(_ key: String) throws
   {
      let asset = try get(key)
      data.array(AssetProject.ASSETS)?.items.removeAll { $0.object === asset }
   }

   /// Changes an asset's key, also in the lists that name it.
   func rename(_ old: String, to new: String) throws
   {
      let asset = try get(old)
      try check_new_key(.string(new), ignoring: asset)
      asset["key"] = .string(new)

      for list in assets(AssetCompiler.Kind.LIST)
      {
         list["items"] = .array(JsonArray((list.array("items")?.items
                                           ?? []).map { $0.text == old ? .string(new) : $0 }))
      }
   }

   // -- compiling ----------------------------------------------------------------------------------------------------

   /// Compiles one asset.
   func compile(_ asset: JsonObject) -> AssetReport
   {
      let key = asset["key"]

      if asset.text("kind") == AssetCompiler.Kind.TEXT_BOX
      {
         return compile_style(asset)
      }

      do
      {
         let plain = Manifests.strip(AssetCompiler.without_extension(asset))
         let compiled = try AssetCompiler.compile(plain, source, AssetCompiler.place(0, .object(asset)))
         return checked(AssetReport(key: key, compiled: compiled))
      }
      catch
      {
         return AssetReport(key: key, error: AssetProject.without_place(words(for: error)))
      }
   }

   /// Compiles a text box style; its fonts have to be font assets the manifest reaches.
   private func compile_style(_ style: JsonObject) -> AssetReport
   {
      var report = AssetReport(key: style["key"])

      do
      {
         report.compiled = .text_box(try TextBoxStyles.compile(style, source))
         let have = Set(AssetTables.font_keys(self))
         let named = [style["font"].words] + TextBoxStyles.control_fonts(style).map(\.font)
         let missing = named.filter { !have.contains($0) }
         report.error = missing.isEmpty ? nil
                                        : "names \(missing.joined(separator: ", ")): no font asset of this manifest"
      }
      catch
      {
         report.error = words(for: error)
      }

      return report
   }

   private func checked(_ report: AssetReport) -> AssetReport
   {
      guard let used = report.sprite?.tiles_total, used > slot_tiles else
      {
         return report
      }

      var refused = report
      refused.error = "frames use \(used) tiles; a sprite slot holds \(slot_tiles) (fewer frames, or a smaller size)"
      return refused
   }

   /// A message without what it calls the asset.
   private static func without_place(_ message: String) -> String
   {
      guard message.hasPrefix(PREFIX), let end = message.firstIndex(of: ")") else
      {
         return message
      }

      let rest = message[message.index(after: end)...].drop { " :".contains($0) }
      return rest.isEmpty ? "invalid" : String(rest)
   }

   /// Compiles every asset, and finds keys that stand for the same number.
   /// - Returns: the manifest's own problems, and a report for each asset.
   func validate() -> (problems: [String], reports: [AssetReport])
   {
      var problems: [String] = []
      var seen: [Int: Json] = [:]

      for asset in assets()
      {
         if let hash = try? AssetKeys.hash(asset["key"])
         {
            if let other = seen[hash]
            {
               problems.append("\(JsonText.repr(asset["key"])) has the same key as \(JsonText.repr(other))")
            }

            seen[hash] = asset["key"]
         }
      }

      return (problems, assets().map(compile))
   }

   // -- images -------------------------------------------------------------------------------------------------------

   /// An image the manifest names: the unsaved import, or the file. Nil when it can't be read.
   func image(_ relative: String) -> PixelImage? { DocumentImages.read(document, relative) }

   /// A path for a new image that nothing uses yet.
   func unique_image_path(_ folder: String, _ stem: String) -> String
   {
      return DocumentImages.unique_path(document, folder: folder, stem: stem)
   }
}
