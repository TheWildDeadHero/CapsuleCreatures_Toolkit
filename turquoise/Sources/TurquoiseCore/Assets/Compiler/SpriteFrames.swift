/// A sprite's frames while they are compiled.
struct SpriteFrames
{
   /// Where a frame's pixels come from.
   private enum Frame
   {
      case image(PixelImage)
      case indexed(IndexedImage)
      case shapes([Json])
   }

   private static let KEYS: Set = ["shapes", "image", "frame", "indexed"]
   private static let AUTOMATIC = "auto"

   private let w: Int
   private let h: Int
   private let source: AssetSource
   private let place: String
   private var frames: [Frame] = []

   /// Sheets read so far, by path.
   private var sheets: [String: IndexedImage] = [:]

   /// Reads the frames.
   init(_ given: [Json], _ w: Int, _ h: Int, _ source: AssetSource, _ where_: String) throws
   {
      (self.w, self.h, self.source, place) = (w, h, source, where_)

      for (i, frame) in given.enumerated()
      {
         let at = "\(where_) frame \(i)"
         frames.append(try read(Manifests.check_keys(frame, SpriteFrames.KEYS, at), at))
      }
   }

   private mutating func read(_ frame: JsonObject, _ where_: String) throws -> Frame
   {
      guard frame.has("image") else
      {
         return .shapes(try AssetValues.list(frame, "shapes", where_))
      }

      guard !frame.has("shapes") else
      {
         throw ManifestError("\(where_): a frame has shapes or an image, not both")
      }

      if frame["indexed"].flag == true
      {
         return .indexed(try sheet_frame(frame, where_))
      }

      guard !frame.has("frame"), !frame.has("indexed") else
      {
         throw ManifestError("\(where_): frame (a sheet's frame) needs indexed: true")
      }

      return .image(try source.image(frame["image"], w, h, where_))
   }

   /// One frame of a palette PNG, with the indices as they are.
   private mutating func sheet_frame(_ frame: JsonObject, _ where_: String) throws -> IndexedImage
   {
      let path = frame["image"].words
      let sheet = try sheets[path] ?? source.indices(frame["image"], where_)
      sheets[path] = sheet

      guard sheet.w % w == 0, sheet.h % h == 0 else
      {
         throw ManifestError("\(where_): \(path) is \(sheet.w)x\(sheet.h), not a sheet of \(w)x\(h) frames")
      }

      let across = sheet.w / w
      let last = across * (sheet.h / h) - 1

      guard let number = frame.get("frame", missing: 0).integer, number >= 0, number <= last else
      {
         throw ManifestError("\(where_): frame must be 0-\(last) of \(path)")
      }

      let picture = sheet.part(number % across * w, number / across * h, w, h)

      guard picture.has_16_colors else
      {
         throw ManifestError("\(where_): \(path) uses palette indices past 15 (a 4bpp sprite has 16)")
      }

      return picture
   }

   /// The sprite's palette: its own, or one chosen from its images.
   func palette(_ value: Json) throws -> [Int]
   {
      guard value.text == SpriteFrames.AUTOMATIC else
      {
         return try AssetValues.palette(value, source.palettes, place)
      }

      let images = frames.compactMap { if case .image(let image) = $0 { return image } else { return nil } }

      guard images.count == frames.count else
      {
         throw ManifestError("\(place): palette 'auto' needs every frame to be an image")
      }

      return AssetValues.palette_entries(Quantizer.make_palette(images))
   }

   /// The frames' pictures in the colors of a palette's entries 1 to 15.
   func draw(_ colors: [Color5]) throws -> [IndexedImage]
   {
      return try frames.enumerated().map { i, frame in
         switch frame
         {
            case .image(let image):
               return Quantizer.index_image(image, colors)

            case .indexed(let picture):
               return picture

            case .shapes(let shapes):
               return try AssetValues.draw(w, h, shapes, color_count: Quantizer.MAX_COLORS, "\(place) frame \(i)")
         }
      }
   }
}
