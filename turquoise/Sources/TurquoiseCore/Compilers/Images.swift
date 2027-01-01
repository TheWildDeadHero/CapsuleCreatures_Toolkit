/// An image of 8-bit RGBA pixels.
public struct PixelImage: Equatable
{
   /// Bytes per pixel.
   public static let RGBA_BYTES = 4

   /// Offset of green in a pixel.
   public static let GREEN = 1

   /// Offset of blue in a pixel.
   public static let BLUE = 2

   /// Offset of alpha in a pixel.
   public static let ALPHA = 3

   /// Alpha of a pixel that hides what is behind it.
   public static let OPAQUE: UInt8 = 255

   /// Alpha from which a pixel counts as opaque.
   private static let OPAQUE_FROM = 128

   /// Width, pixels.
   public let w: Int

   /// Height, pixels.
   public let h: Int

   /// Four bytes per pixel, rows first.
   public var rgba: [UInt8]

   /// An image of given pixels.
   public init(w: Int, h: Int, rgba: [UInt8])
   {
      self.w = w
      self.h = h
      self.rgba = rgba
   }

   /// A see-through image.
   public init(w: Int, h: Int)
   {
      self.init(w: w, h: h, rgba: Array(repeating: 0, count: w * h * PixelImage.RGBA_BYTES))
   }

   /// Pixels.
   public var count: Int { w * h }

   /// A pixel's 5-bit color, or nil when it is transparent.
   public func color(at pixel: Int) -> Color5?
   {
      let at = pixel * PixelImage.RGBA_BYTES
      return rgba[at + PixelImage.ALPHA] < PixelImage.OPAQUE_FROM ? nil : Color5(stored(at))
   }

   private func stored(_ at: Int) -> Color8
   {
      return Color8(rgba[at], rgba[at + PixelImage.GREEN], rgba[at + PixelImage.BLUE])
   }

   /// Sets a pixel to an opaque color.
   public mutating func set(_ pixel: Int, _ color: Color8)
   {
      let at = pixel * PixelImage.RGBA_BYTES
      rgba[at] = color.r
      rgba[at + PixelImage.GREEN] = color.g
      rgba[at + PixelImage.BLUE] = color.b
      rgba[at + PixelImage.ALPHA] = PixelImage.OPAQUE
   }

   /// A copy with every pixel of one color made transparent.
   public func keyed_out(_ key: Color8) -> PixelImage
   {
      var copy = self

      for at in stride(from: 0, to: rgba.count, by: PixelImage.RGBA_BYTES) where stored(at) == key
      {
         copy.rgba[at + PixelImage.ALPHA] = 0
      }

      return copy
   }
}

/// An image of palette indices.
public struct IndexedImage
{
   /// Width, pixels.
   public let w: Int

   /// Height, pixels.
   public let h: Int

   /// One byte per pixel, rows first (0 is transparent).
   public var indices: [UInt8]

   public init(w: Int, h: Int, indices: [UInt8])
   {
      self.w = w
      self.h = h
      self.indices = indices
   }
}
