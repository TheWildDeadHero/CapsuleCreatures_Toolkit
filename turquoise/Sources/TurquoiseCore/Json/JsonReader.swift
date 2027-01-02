/// Parses JSON text into values that keep their keys' order and their numbers' kind.
struct JsonReader
{
   /// Deepest nesting read (more is refused, so a damaged file cannot exhaust the stack).
   private static let MAX_DEPTH = 256

   /// Digits of a \u escape.
   private static let ESCAPE_DIGITS = 4

   private static let HEX_RADIX = 16

   /// Bits of a character beyond the first 65,536 that each half of a surrogate pair holds.
   private static let SURROGATE_BITS = 10
   private static let HIGH_SURROGATES: ClosedRange<UInt32> = 0xD800...0xDBFF
   private static let LOW_SURROGATES: ClosedRange<UInt32> = 0xDC00...0xDFFF
   private static let FIRST_PAIRED: UInt32 = 0x10000

   private static let QUOTE = UInt8(ascii: "\"")
   private static let BACKSLASH = UInt8(ascii: "\\")
   private static let FIRST_PRINTABLE = UInt8(ascii: " ")

   private static let SPACES = Array(" \t\n\r".utf8)

   private let bytes: [UInt8]
   private var at = 0

   /// Parses a whole text.
   static func parse(_ text: String) throws -> Json
   {
      var reader = JsonReader(bytes: Array(text.utf8))
      let value = try reader.read_value(depth: 0)
      reader.skip_space()

      guard reader.at == reader.bytes.count else
      {
         throw reader.failure("more text after the value")
      }

      return value
   }

   private init(bytes: [UInt8])
   {
      self.bytes = bytes
   }

   private var current: UInt8? { at < bytes.count ? bytes[at] : nil }

   private func failure(_ what: String) -> JsonError
   {
      let line = bytes[..<min(at, bytes.count)].count { $0 == UInt8(ascii: "\n") } + 1
      return JsonError("not valid JSON: \(what) (line \(line))")
   }

   private mutating func skip_space()
   {
      while let byte = current, JsonReader.SPACES.contains(byte)
      {
         at += 1
      }
   }

   private mutating func take(_ character: Unicode.Scalar) -> Bool
   {
      guard current == UInt8(ascii: character) else
      {
         return false
      }

      at += 1
      return true
   }

   private mutating func read_value(depth: Int) throws -> Json
   {
      guard depth <= JsonReader.MAX_DEPTH else
      {
         throw failure("nested too deep")
      }

      skip_space()

      switch current
      {
         case UInt8(ascii: "{"):
            return .object(try read_object(depth: depth))

         case UInt8(ascii: "["):
            return .array(try read_array(depth: depth))

         case JsonReader.QUOTE:
            return .string(try read_string())

         case UInt8(ascii: "t"):
            try expect("true")
            return .bool(true)

         case UInt8(ascii: "f"):
            try expect("false")
            return .bool(false)

         case UInt8(ascii: "n"):
            try expect("null")
            return .null

         default:
            return try read_number()
      }
   }

   private mutating func expect(_ word: String) throws
   {
      guard bytes[at...].starts(with: word.utf8) else
      {
         throw failure("expected a value")
      }

      at += word.utf8.count
   }

   private mutating func read_object(depth: Int) throws -> JsonObject
   {
      let found = JsonObject()
      at += 1
      skip_space()

      if take("}")
      {
         return found
      }

      repeat
      {
         skip_space()

         guard current == JsonReader.QUOTE else
         {
            throw failure("expected a key")
         }

         let key = try read_string()
         skip_space()

         guard take(":") else
         {
            throw failure("expected ':'")
         }

         found[key] = try read_value(depth: depth + 1)
         skip_space()
      }
      while take(",")

      guard take("}") else
      {
         throw failure("expected ',' or '}'")
      }

      return found
   }

   private mutating func read_array(depth: Int) throws -> JsonArray
   {
      var items: [Json] = []
      at += 1
      skip_space()

      if take("]")
      {
         return JsonArray()
      }

      repeat
      {
         items.append(try read_value(depth: depth + 1))
         skip_space()
      }
      while take(",")

      guard take("]") else
      {
         throw failure("expected ',' or ']'")
      }

      return JsonArray(items)
   }

   // -- text ---------------------------------------------------------------------------------------------------------

   private mutating func read_string() throws -> String
   {
      at += 1
      var text: [UInt8] = []

      while let byte = current
      {
         at += 1

         switch byte
         {
            case JsonReader.QUOTE:
               return String(decoding: text, as: UTF8.self)

            case JsonReader.BACKSLASH:
               try read_escape(into: &text)

            case ..<JsonReader.FIRST_PRINTABLE:
               throw failure("a control character in text")

            default:
               text.append(byte)
         }
      }

      throw failure("text without an end")
   }

   private mutating func read_escape(into text: inout [UInt8]) throws
   {
      guard let mark = current else
      {
         throw failure("text without an end")
      }

      at += 1

      switch mark
      {
         case JsonReader.QUOTE, JsonReader.BACKSLASH, UInt8(ascii: "/"):
            text.append(mark)

         case UInt8(ascii: "n"):
            text.append(UInt8(ascii: "\n"))

         case UInt8(ascii: "r"):
            text.append(UInt8(ascii: "\r"))

         case UInt8(ascii: "t"):
            text.append(UInt8(ascii: "\t"))

         case UInt8(ascii: "b"):
            text.append(UInt8(ascii: "\u{8}"))

         case UInt8(ascii: "f"):
            text.append(UInt8(ascii: "\u{C}"))

         case UInt8(ascii: "u"):
            text.append(contentsOf: String(Character(try read_unicode_escape())).utf8)

         default:
            throw failure("an unknown escape in text")
      }
   }

   private mutating func read_unicode_escape() throws -> Unicode.Scalar
   {
      var code = try read_hex()

      // Characters past the first 65,536 are written as two escapes.
      if JsonReader.HIGH_SURROGATES.contains(code), take("\\"), take("u")
      {
         let low = try read_hex()

         guard JsonReader.LOW_SURROGATES.contains(low) else
         {
            throw failure("half a character in text")
         }

         code = JsonReader.FIRST_PAIRED
            + (code - JsonReader.HIGH_SURROGATES.lowerBound) << JsonReader.SURROGATE_BITS
            + (low - JsonReader.LOW_SURROGATES.lowerBound)
      }

      guard let scalar = Unicode.Scalar(code) else
      {
         throw failure("half a character in text")
      }

      return scalar
   }

   private mutating func read_hex() throws -> UInt32
   {
      let end = at + JsonReader.ESCAPE_DIGITS

      guard end <= bytes.count, bytes[at..<end].allSatisfy({ Character(Unicode.Scalar($0)).isHexDigit }),
            let code = UInt32(String(decoding: bytes[at..<end], as: UTF8.self), radix: JsonReader.HEX_RADIX) else
      {
         throw failure("a bad \\u escape")
      }

      at = end
      return code
   }

   // -- numbers ------------------------------------------------------------------------------------------------------

   private mutating func skip_digits() -> Int
   {
      let start = at

      while let byte = current, (UInt8(ascii: "0")...UInt8(ascii: "9")).contains(byte)
      {
         at += 1
      }

      return at - start
   }

   private mutating func read_number() throws -> Json
   {
      let start = at
      _ = take("-")
      let leads_with_zero = current == UInt8(ascii: "0")
      let whole = skip_digits()

      guard whole > 0, !(leads_with_zero && whole > 1) else
      {
         at = start
         throw failure("expected a value")
      }

      // A fraction or an exponent makes a decimal; anything else is a whole number of any size.
      var is_decimal = false

      if take(".")
      {
         is_decimal = true

         guard skip_digits() > 0 else
         {
            throw failure("a number ends in '.'")
         }
      }

      if take("e") || take("E")
      {
         is_decimal = true
         _ = take("+") || take("-")

         guard skip_digits() > 0 else
         {
            throw failure("a number without its exponent")
         }
      }

      let token = String(decoding: bytes[start..<at], as: UTF8.self)

      if is_decimal, let value = Double(token)
      {
         return .double(value)
      }

      return Int(token).map(Json.int) ?? .big(token)
   }
}
