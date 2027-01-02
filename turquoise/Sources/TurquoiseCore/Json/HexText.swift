/// Numbers in hexadecimal, as the engine's tools write them.
enum HexText
{
   private static let RADIX = 16

   /// Digits of an operation's number and of an address.
   static let BYTE = 2
   static let WORD = 4

   /// A number like "0x04", with at least so many digits; a sign counts as one.
   static func of(_ number: Int, digits: Int = WORD) -> String
   {
      let text = String(number.magnitude, radix: RADIX)
      let sign = number < 0 ? "-" : ""
      return "0x" + sign + String(repeating: "0", count: max(0, digits - text.count - sign.count)) + text
   }

   /// Reads digits without a prefix.
   static func read(_ digits: String) -> Int? { Int(digits, radix: RADIX) }
}
