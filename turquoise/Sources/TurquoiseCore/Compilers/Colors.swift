/// A color with 8 bits per channel, as image files hold it.
public struct Color8: Hashable, Sendable
{
   /// Bits of the red and green positions in a "#rrggbb" number.
   private static let RED_SHIFT = 16
   private static let GREEN_SHIFT = 8

   private static let HEX_RADIX = 16
   private static let HEX_DIGITS = 6

   /// Red, 0-255.
   public let r: UInt8

   /// Green, 0-255.
   public let g: UInt8

   /// Blue, 0-255.
   public let b: UInt8

   public init(_ r: UInt8, _ g: UInt8, _ b: UInt8)
   {
      self.r = r
      self.g = g
      self.b = b
   }

   /// A manifest color ("#rrggbb"), or nil when the value is something else.
   public init?(manifest value: Json)
   {
      guard let text = value.text, text.hasPrefix("#") else
      {
         return nil
      }

      let digits = text.dropFirst()

      guard digits.count == Color8.HEX_DIGITS, digits.allSatisfy({ $0.isASCII && $0.isHexDigit }),
            let rgb = Int(digits, radix: Color8.HEX_RADIX) else
      {
         return nil
      }

      self.init(UInt8(truncatingIfNeeded: rgb >> Color8.RED_SHIFT),
                UInt8(truncatingIfNeeded: rgb >> Color8.GREEN_SHIFT), UInt8(truncatingIfNeeded: rgb))
   }

   /// The color as a manifest writes it.
   public var manifest_text: String
   {
      return "#" + [r, g, b].map { channel in
         let digits = String(channel, radix: Color8.HEX_RADIX)
         return digits.count == 1 ? "0" + digits : digits
      }.joined()
   }
}

/// A color with 5 bits per channel, as the GBA shows it.
public struct Color5: Hashable, Comparable, Sendable
{
   /// Bits an 8-bit channel loses.
   private static let DROPPED_BITS = 3

   /// Shift that repeats a channel's top bits below it when it is made 8 bits wide.
   private static let REPEAT_SHIFT = 2

   /// Position of green in a BGR555 number.
   private static let GREEN_SHIFT = 5

   /// Position of blue in a BGR555 number.
   private static let BLUE_SHIFT = 10

   /// The highest value of a channel.
   private static let CHANNEL_MAX = 31

   /// Length of a "#rrggbb" text.
   private static let HEX_LENGTH = 7

   /// Black, which also fills unused palette entries.
   public static let BLACK = Color5(0, 0, 0)

   /// The color a palette bank the map lacks is drawn in (magenta).
   public static let MISSING = Color5(CHANNEL_MAX, 0, CHANNEL_MAX)

   /// Red, 0-31.
   public let r: Int

   /// Green, 0-31.
   public let g: Int

   /// Blue, 0-31.
   public let b: Int

   public init(_ r: Int, _ g: Int, _ b: Int)
   {
      self.r = r
      self.g = g
      self.b = b
   }

   /// The closest color below an 8-bit one.
   public init(_ color: Color8)
   {
      self.init(Int(color.r) >> Color5.DROPPED_BITS, Int(color.g) >> Color5.DROPPED_BITS,
                Int(color.b) >> Color5.DROPPED_BITS)
   }

   /// A manifest color, checked.
   public init(manifest value: Json, _ where_: String) throws
   {
      guard let text = value.text, text.unicodeScalars.count == Color5.HEX_LENGTH, text.hasPrefix("#") else
      {
         throw ManifestError("\(where_): colors are strings like '#336699', got \(JsonText.repr(value))")
      }

      guard let color = Color8(manifest: value) else
      {
         throw ManifestError("\(where_): bad color \(JsonText.repr(value))")
      }

      self.init(color)
   }

   /// The color as one BGR555 number.
   public var bgr555: Int { r | g << Color5.GREEN_SHIFT | b << Color5.BLUE_SHIFT }

   /// The channels, red first.
   var channels: [Int] { [r, g, b] }

   /// The color with 8-bit channels, as the GBA's screen shows it.
   public var expanded: Color8
   {
      func widen(_ channel: Int) -> UInt8
      {
         return UInt8(channel << Color5.DROPPED_BITS | channel >> Color5.REPEAT_SHIFT)
      }

      return Color8(widen(r), widen(g), widen(b))
   }

   /// Squared distance to another color.
   public func distance(to other: Color5) -> Int
   {
      let (dr, dg, db) = (r - other.r, g - other.g, b - other.b)
      return dr * dr + dg * dg + db * db
   }

   /// Orders colors by red, green, then blue.
   public static func < (a: Color5, b: Color5) -> Bool { (a.r, a.g, a.b) < (b.r, b.g, b.b) }
}
