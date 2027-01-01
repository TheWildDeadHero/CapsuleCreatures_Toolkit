import CZlib
import Foundation

/// Reads and writes the PNG files the tools use. Pixels are read exactly as stored (no color management), and palette
/// images can be read as their indices, which the system's own decoders do not offer.
public enum PngFile
{
   /// How a pixel's color is stored: the file's color type.
   private enum ColorType: Int
   {
      case gray = 0
      case rgb = 2
      case palette = 3
      case gray_alpha = 4
      case rgba = 6

      /// Samples per pixel.
      var channels: Int
      {
         switch self
         {
            case .gray, .palette: return 1
            case .gray_alpha: return 2
            case .rgb: return 3
            case .rgba: return 4
         }
      }
   }

   /// How a row's bytes are stored: as the difference to a guess from their neighbours.
   private enum Filter: UInt8
   {
      case none = 0
      case left = 1
      case up = 2
      case average = 3
      case paeth = 4
   }

   private static let BITS_PER_BYTE = 8
   private static let WIDE_DEPTH = 16
   private static let PACKED_DEPTHS = [1, 2, 4]
   private static let CHANNEL_MAX = 255
   private static let BYTE_MASK = 0xFF

   /// Bytes of a palette entry.
   private static let RGB_BYTES = 3

   /// Bytes of a sample of the transparent color.
   private static let KEY_BYTES = 2

   /// Bytes of a chunk's length, its type and its checksum, each.
   private static let WORD = 4

   /// Bytes of the header chunk's body, and where its fields are.
   private static let HEADER_BYTES = 13
   private static let DEPTH_AT = 8
   private static let COLOR_AT = 9
   private static let INTERLACE_AT = 12

   private static let SIGNATURE: [UInt8] = [0x89] + Array("PNG\r\n".utf8) + [0x1A] + Array("\n".utf8)

   /// A PNG file's parts, its pixel rows unfiltered.
   private struct Contents
   {
      let w: Int
      let h: Int
      let depth: Int
      let color: ColorType
      let palette: [UInt8]
      let transparency: [UInt8]
      let rows: [UInt8]
      let row_bytes: Int
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Reads a PNG file as RGBA pixels.
   public static func read(_ path: String) throws -> PixelImage
   {
      let png = try read_contents(path)
      var image = PixelImage(w: png.w, h: png.h)
      var at = 0

      for y in 0..<png.h
      {
         for x in 0..<png.w
         {
            let (color, alpha) = try pixel(png, x, y, path)
            image.rgba[at] = color.r
            image.rgba[at + PixelImage.GREEN] = color.g
            image.rgba[at + PixelImage.BLUE] = color.b
            image.rgba[at + PixelImage.ALPHA] = alpha
            at += PixelImage.RGBA_BYTES
         }
      }

      return image
   }

   /// Reads a palette PNG as its indices: no color is matched, so imported graphics stay exact.
   public static func read_indices(_ path: String) throws -> IndexedImage
   {
      let png = try read_contents(path)

      guard png.color == .palette else
      {
         throw ManifestError("\(path): an indexed sheet needs a palette PNG " +
                             "(color type \(ColorType.palette.rawValue))")
      }

      let indices = (0..<png.w * png.h).map { UInt8(sample(png, $0 % png.w, $0 / png.w, 0)) }
      return IndexedImage(w: png.w, h: png.h, indices: indices)
   }

   /// A palette PNG's own colors: the bodies of its palette chunk and of its transparency chunk, empty for none.
   static func read_palette(_ path: String) throws -> (colors: [UInt8], transparency: [UInt8])
   {
      let png = try read_contents(path)

      guard !png.palette.isEmpty else
      {
         throw ManifestError("\(Files.name(of: path)): not a palette PNG (no PLTE)")
      }

      return (png.palette, png.transparency)
   }

   private static func word(_ bytes: [UInt8], at: Int) -> Int
   {
      return bytes[at..<at + WORD].reduce(0) { $0 << BITS_PER_BYTE | Int($1) }
   }

   private static func read_contents(_ path: String) throws -> Contents
   {
      let file: [UInt8]

      do
      {
         file = try Files.read(path)
      }
      catch
      {
         throw ManifestError("\(path): " + (Files.exists(path) ? error.localizedDescription
                                                               : "No such file or directory"))
      }

      guard file.starts(with: SIGNATURE) else
      {
         throw ManifestError("\(path): not a PNG file")
      }

      var chunks: [String: [UInt8]] = [:]
      var at = SIGNATURE.count
      var type = ""

      // Each chunk is a length, a type, a body and a checksum (which is not checked).
      while at + WORD + WORD <= file.count && type != "IEND"
      {
         let length = word(file, at: at)
         type = String(decoding: file[at + WORD..<at + WORD + WORD], as: UTF8.self)
         at += WORD + WORD

         guard length <= file.count - at else
         {
            throw ManifestError("\(path): image data is truncated")
         }

         let body = file[at..<at + length]
         at += length + WORD

         // The pixels may be split over several chunks.
         if type == "IDAT"
         {
            chunks[type, default: []] += body
         }
         else
         {
            chunks[type] = Array(body)
         }
      }

      return try unpack(path, chunks)
   }

   private static func unpack(_ path: String, _ chunks: [String: [UInt8]]) throws -> Contents
   {
      guard let header = chunks["IHDR"], header.count == HEADER_BYTES else
      {
         throw ManifestError("\(path): missing IHDR")
      }

      let (w, h, depth) = (word(header, at: 0), word(header, at: WORD), Int(header[DEPTH_AT]))

      guard header[INTERLACE_AT] == 0 else
      {
         throw ManifestError("\(path): interlaced PNGs are not supported; save without interlacing")
      }

      guard let color = ColorType(rawValue: Int(header[COLOR_AT])) else
      {
         throw ManifestError("\(path): unknown PNG color type \(header[COLOR_AT])")
      }

      guard depth != WIDE_DEPTH else
      {
         throw ManifestError("\(path): 16-bit PNGs are not supported; save as 8-bit")
      }

      let can_pack = color == .gray || color == .palette

      guard depth == BITS_PER_BYTE || can_pack && PACKED_DEPTHS.contains(depth) else
      {
         throw ManifestError("\(path): unsupported bit depth \(depth) for color type \(color.rawValue)")
      }

      if color == .palette && chunks["PLTE"] == nil
      {
         throw ManifestError("\(path): palette image without a palette")
      }

      let row_bytes = (w * color.channels * depth + BITS_PER_BYTE - 1) / BITS_PER_BYTE
      let data = try inflated(chunks["IDAT"] ?? [], size: (row_bytes + 1) * h, path)
      let rows = try unfiltered(data, h: h, row_bytes: row_bytes,
                                pixel_bytes: max(1, color.channels * depth / BITS_PER_BYTE))
      return Contents(w: w, h: h, depth: depth, color: color, palette: chunks["PLTE"] ?? [],
                      transparency: chunks["tRNS"] ?? [], rows: rows, row_bytes: row_bytes)
   }

   /// Unpacks compressed data whose size is known.
   private static func inflated(_ packed: [UInt8], size: Int, _ path: String) throws -> [UInt8]
   {
      var data = [UInt8](repeating: 0, count: size)
      var written = uLongf(size)
      let status = uncompress(&data, &written, packed, uLong(packed.count))

      // Data past the last row is ignored, as the engine's tools do.
      switch status
      {
         case Z_OK where written == size, Z_BUF_ERROR where written == size:
            return data

         case Z_OK, Z_BUF_ERROR:
            throw ManifestError("image data is truncated")

         default:
            throw ManifestError("\(path): damaged image data")
      }
   }

   /// Undoes the filter each row was stored with.
   private static func unfiltered(_ data: [UInt8], h: Int, row_bytes: Int, pixel_bytes: Int) throws -> [UInt8]
   {
      var rows = [UInt8](repeating: 0, count: row_bytes * h)

      for y in 0..<h
      {
         let from = y * (row_bytes + 1)
         let start = y * row_bytes

         guard let filter = Filter(rawValue: data[from]) else
         {
            throw ManifestError("unknown PNG filter \(data[from])")
         }

         for i in 0..<row_bytes
         {
            let left = i >= pixel_bytes ? Int(rows[start + i - pixel_bytes]) : 0
            let up = y > 0 ? Int(rows[start + i - row_bytes]) : 0
            let corner = y > 0 && i >= pixel_bytes ? Int(rows[start + i - row_bytes - pixel_bytes]) : 0
            let guess: Int

            switch filter
            {
               case .none: guess = 0
               case .left: guess = left
               case .up: guess = up
               case .average: guess = (left + up) >> 1
               case .paeth: guess = paeth(left, up, corner)
            }

            rows[start + i] = data[from + 1 + i] &+ UInt8(guess)
         }
      }

      return rows
   }

   private static func paeth(_ left: Int, _ up: Int, _ corner: Int) -> Int
   {
      let guess = left + up - corner
      let (from_left, from_up, from_corner) = (abs(guess - left), abs(guess - up), abs(guess - corner))

      if from_left <= from_up && from_left <= from_corner
      {
         return left
      }

      return from_up <= from_corner ? up : corner
   }

   /// One stored sample of a pixel; small depths are packed, high bits first.
   private static func sample(_ png: Contents, _ x: Int, _ y: Int, _ channel: Int) -> Int
   {
      let row = y * png.row_bytes

      if png.depth == BITS_PER_BYTE
      {
         return Int(png.rows[row + x * png.color.channels + channel])
      }

      let per_byte = BITS_PER_BYTE / png.depth
      let shift = BITS_PER_BYTE - png.depth * (x % per_byte + 1)
      return Int(png.rows[row + x / per_byte]) >> shift & (1 << png.depth - 1)
   }

   private static func pixel(_ png: Contents, _ x: Int, _ y: Int, _ path: String) throws -> (Color8, UInt8)
   {
      let first = sample(png, x, y, 0)

      switch png.color
      {
         case .palette:
            let at = first * RGB_BYTES

            guard at + RGB_BYTES <= png.palette.count else
            {
               throw ManifestError("\(path): palette index \(first) out of range")
            }

            let alpha = first < png.transparency.count ? png.transparency[first] : PixelImage.OPAQUE
            return (Color8(png.palette[at], png.palette[at + PixelImage.GREEN], png.palette[at + PixelImage.BLUE]),
                    alpha)

         case .gray:
            let level = UInt8(first * CHANNEL_MAX / (1 << png.depth - 1))
            return (Color8(level, level, level), key_alpha(png, [first]))

         case .gray_alpha:
            let level = UInt8(first)
            return (Color8(level, level, level), UInt8(sample(png, x, y, 1)))

         case .rgb, .rgba:
            let green = sample(png, x, y, PixelImage.GREEN)
            let blue = sample(png, x, y, PixelImage.BLUE)
            let alpha = png.color == .rgba ? UInt8(sample(png, x, y, PixelImage.ALPHA))
                                           : key_alpha(png, [first, green, blue])
            return (Color8(UInt8(first), UInt8(green), UInt8(blue)), alpha)
      }
   }

   /// Gray and RGB images name one transparent color (16-bit samples).
   private static func key_alpha(_ png: Contents, _ samples: [Int]) -> UInt8
   {
      let key = png.transparency

      guard key.count >= samples.count * KEY_BYTES else
      {
         return PixelImage.OPAQUE
      }

      let is_key = samples.enumerated().allSatisfy { i, sample in
         Int(key[i * KEY_BYTES]) << BITS_PER_BYTE | Int(key[i * KEY_BYTES + 1]) == sample
      }

      return is_key ? 0 : PixelImage.OPAQUE
   }

   // -- writing ------------------------------------------------------------------------------------------------------

   /// Writes an RGBA image as a PNG file. The same pixels always give the same bytes.
   public static func write(_ path: String, _ image: PixelImage) throws
   {
      let header = big_endian(image.w) + big_endian(image.h)
         + [UInt8(BITS_PER_BYTE), UInt8(ColorType.rgba.rawValue), 0, 0, 0]
      let row_bytes = image.w * PixelImage.RGBA_BYTES
      var data: [UInt8] = []
      data.reserveCapacity((row_bytes + 1) * image.h)

      for y in 0..<image.h
      {
         data.append(Filter.none.rawValue)
         data += image.rgba[y * row_bytes..<(y + 1) * row_bytes]
      }

      try Files.write(path, SIGNATURE + chunk("IHDR", header) + chunk("IDAT", try deflated(data)) + chunk("IEND", []))
   }

   /// Writes a palette PNG of indices.
   /// - Parameter palette: The palette of another file, from `read_palette`.
   static func write_indices(_ path: String, _ image: IndexedImage,
                             _ palette: (colors: [UInt8], transparency: [UInt8])) throws
   {
      guard (image.indices.max() ?? 0) < palette.colors.count / RGB_BYTES else
      {
         throw ManifestError("an index past the palette")
      }

      let header = big_endian(image.w) + big_endian(image.h)
         + [UInt8(BITS_PER_BYTE), UInt8(ColorType.palette.rawValue), 0, 0, 0]
      let rows = (0..<image.h).flatMap { [Filter.none.rawValue] + image.indices[$0 * image.w..<($0 + 1) * image.w] }
      let transparency = palette.transparency.isEmpty ? [] : chunk("tRNS", palette.transparency)
      let packed = try deflated(rows, level: Z_DEFAULT_COMPRESSION)
      try Files.write(path, SIGNATURE + chunk("IHDR", header) + chunk("PLTE", palette.colors) + transparency +
                            chunk("IDAT", packed) + chunk("IEND", []))
   }

   private static func deflated(_ data: [UInt8], level: Int32 = Z_BEST_COMPRESSION) throws -> [UInt8]
   {
      var size = compressBound(uLong(data.count))
      var packed = [UInt8](repeating: 0, count: Int(size))

      guard compress2(&packed, &size, data, uLong(data.count), level) == Z_OK else
      {
         throw ManifestError("the image cannot be compressed")
      }

      return Array(packed[..<Int(size)])
   }

   private static func big_endian(_ value: Int) -> [UInt8]
   {
      return (0..<WORD).reversed().map { UInt8(value >> ($0 * BITS_PER_BYTE) & BYTE_MASK) }
   }

   private static func chunk(_ type: String, _ body: [UInt8]) -> [UInt8]
   {
      let content = Array(type.utf8) + body
      return big_endian(body.count) + content + big_endian(Int(crc32(0, content, uInt(content.count))))
   }
}
