/// The image files a manifest names: an asset manifest's frames, grids and doors, a tileset's sheets.
enum DocumentImages
{
   private static let ASSETS_SCHEMA = "capsule.assets/1"
   private static let FALLBACK_NAME = "frame"

   /// The image paths the manifest names, each once, in order.
   static func paths(_ document: Document) -> [String]
   {
      let sources: [JsonObject]

      switch document.schema
      {
         case ASSETS_SCHEMA:
            sources = asset_sources(document.data)

         case MapFormat.TILESET_SCHEMA:
            sources = document.data.objects("sheets")

         default:
            sources = []
      }

      return sources.compactMap { $0.text("image") }.distinct()
   }

   private static func asset_sources(_ data: JsonObject) -> [JsonObject]
   {
      let assets = data.objects("assets")
      let sprites = assets.filter { $0.text("kind") == "sprite" }
      let grids = sprites.compactMap { $0.array("grid") }.flatMap(\.arrays).flatMap(\.objects)
      return sprites.flatMap { $0.objects("frames") } + sprites.compactMap { $0.child("grid") } +
         assets.filter { $0.text("kind") == "door" }.compactMap { $0.child("sheet") } + grids
   }

   /// An image the manifest names: the unsaved import, or the file. Nil when it can't be read.
   static func read(_ document: Document, _ relative: String) -> PixelImage?
   {
      return document.pending_images[relative] ??
         (try? PngFile.read(Files.join(Files.folder(of: document.path), relative)))
   }

   /// A path for a new image that nothing uses yet: "folder/stem.png", numbered when needed.
   static func unique_path(_ document: Document, folder: String, stem: String) -> String
   {
      let kept = String(stem.lowercased().map { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" ? $0 : "_" })
      let trimmed = kept.drop { $0 == "_" }
      let safe = String(trimmed.reversed().drop { $0 == "_" }.reversed())
      let start = "\(folder)/\(safe.isEmpty ? FALLBACK_NAME : safe)"
      let used = Set(paths(document))
      let base = Files.folder(of: document.path)
      var name = "\(start).png"
      var number = 0

      while document.pending_images[name] != nil || used.contains(name) || Files.exists(Files.join(base, name))
      {
         number += 1
         name = "\(start)_\(number).png"
      }

      return name
   }
}
