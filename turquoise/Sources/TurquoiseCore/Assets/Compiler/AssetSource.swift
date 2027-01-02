/// What an asset's compiler reads besides the asset: its manifest's palettes, folder and images.
struct AssetSource
{
   /// The manifest's folder, which paths start from.
   let folder: String

   /// The manifest's named palettes.
   var palettes = JsonObject()

   /// Images imported but not written yet, by path.
   var pending: [String: PixelImage] = [:]

   /// The game's code page.
   let page: CodePage

   /// Tiles all frames of a sprite may use together.
   var slot_tiles = AssetSource.TILES_PER_SLOT

   /// The usual number of tiles of a sprite's slot.
   static let TILES_PER_SLOT = 64

   /// An image frame, which has to be exactly the sprite's size.
   func image(_ path: Json, _ w: Int, _ h: Int, _ where_: String) throws -> PixelImage
   {
      guard let name = path.text, !name.isEmpty else
      {
         throw ManifestError("\(where_): image must be a file path")
      }

      let file = try AssetValues.file(path, in: folder, where_)
      let found: PixelImage

      if let image = pending[name]
      {
         found = image
      }
      else
      {
         found = try AssetValues.placed(where_) { try PngFile.read(file) }
      }

      guard (found.w, found.h) == (w, h) else
      {
         throw ManifestError("\(where_): \(name) is \(found.w)x\(found.h), the sprite is \(w)x\(h)")
      }

      return found
   }

   /// A palette PNG's indices.
   func indices(_ path: Json, _ where_: String) throws -> IndexedImage
   {
      let file = try AssetValues.file(path, in: folder, where_)
      return try AssetValues.placed(where_) { try PngFile.read_indices(file) }
   }
}
