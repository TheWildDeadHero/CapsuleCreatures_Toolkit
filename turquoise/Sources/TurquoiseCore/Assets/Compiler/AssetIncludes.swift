/// An asset manifest with the manifests it includes merged in.
struct ExpandedManifest
{
   /// The manifest's own keys, its palettes and assets with those of its includes.
   let manifest: JsonObject

   /// The texts of every text table.
   let texts: [TableText]
}

/// Merges the asset manifests a manifest includes.
enum AssetIncludes
{
   private static let KEYS: Set = ["schema", "id", "palettes", "assets", "includes", "text_tables", "language",
                                   "fallback_language"]
   private static let MERGED: Set = ["includes", "text_tables"]
   private static let DATA_KINDS: Set = ["tiles", "tilemap"]
   private static let IMAGE = "image"
   private static let FONT = "font"
   private static let DATA = "data"

   /// The manifest with its includes and tables read.
   static func expand(_ manifest: JsonObject, in folder: String) throws -> ExpandedManifest
   {
      var seen: Set<String> = []
      return try expand(manifest, in: folder, &seen)
   }

   private static func expand(_ given: JsonObject, in folder: String,
                              _ seen: inout Set<String>) throws -> ExpandedManifest
   {
      let manifest = Manifests.strip(given)
      try Manifests.check_keys(.object(manifest), KEYS, "manifest")
      let palettes = manifest.child("palettes")?.shallow_copy() ?? JsonObject()
      var assets = manifest.array("assets")?.items ?? []
      var texts: [TableText] = []

      for relative in manifest.array("includes")?.items ?? []
      {
         let name = relative.words
         let path = Files.join(folder, name)

         guard seen.insert(path).inserted else
         {
            throw ManifestError("includes: \(name) is included twice (or includes itself)")
         }

         let inner_folder = Files.folder(of: path)
         let inner = try expand(read(path, name), in: inner_folder, &seen)

         for (name_of_palette, palette) in inner.manifest.child("palettes")?.entries ?? JsonObject().entries
         {
            guard !palettes.has(name_of_palette) else
            {
               throw ManifestError("includes: \(name): palette \(JsonText.repr(.string(name_of_palette))) is defined " +
                                   "twice")
            }

            palettes[name_of_palette] = palette
         }

         assets += (inner.manifest.array("assets")?.items ?? []).map { rebased($0, from: inner_folder, to: folder) }
         texts += inner.texts
      }

      for relative in manifest.array("text_tables")?.items ?? []
      {
         texts += try TableTexts.load(Files.join(folder, relative.words))
      }

      let merged = JsonObject(manifest.entries.filter { !MERGED.contains($0.0) }.map { ($0, $1) })
      merged["palettes"] = .object(palettes)
      merged["assets"] = .array(JsonArray(assets))
      return ExpandedManifest(manifest: merged, texts: texts)
   }

   private static func read(_ path: String, _ name: String) throws -> JsonObject
   {
      do
      {
         return try JsonText.load(path)
      }
      catch
      {
         throw ManifestError("includes: cannot read \(name) (\(words(for: error)))")
      }
   }

   /// A copy of an included manifest's assets whose file paths are written from another folder.
   private static func rebased(_ value: Json, from folder: String, to top: String) -> Json
   {
      switch value
      {
         case .array(let list):
            return .array(JsonArray(list.items.map { rebased($0, from: folder, to: top) }))

         case .object(let object):
            let keys = path_keys(object)
            return .object(JsonObject(object.entries.map { key, value in
               guard keys.contains(key), let path = value.text else
               {
                  return (key, rebased(value, from: folder, to: top))
               }

               return (key, .string(Files.relative(Files.join(folder, path), to: top)))
            }))

         default:
            return value
      }
   }

   /// The keys of an asset's object that name files. A text box style's "font" names an asset.
   private static func path_keys(_ object: JsonObject) -> [String]
   {
      let kind = object.text("kind") ?? ""
      return DATA_KINDS.contains(kind) ? [IMAGE, DATA] : kind == AssetCompiler.Kind.TEXT_BOX ? [IMAGE] : [IMAGE, FONT]
   }
}
