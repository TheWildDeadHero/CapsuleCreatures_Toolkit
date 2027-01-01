/// Whole numbers written the way Python's int(text, 0) reads them, as the manifests' markup and hex codes use.
public enum PythonNumber
{
   private static let DECIMAL = 10
   private static let BASES: [Character: Int] = ["x": 16, "o": 8, "b": 2]

   /// Large numbers are kept in parts of this size, which have nine digits.
   private static let PART = 1_000_000_000
   private static let PART_DIGITS = 9

   /// The number a text holds, or nil when it is none or too large. The prefixes 0x, 0o and 0b choose the base.
   public static func parse(_ text: String) -> Int? { digits(text).flatMap { Int($0) } }

   /// The number a text holds, however large, as its decimal digits; nil when it is none.
   public static func digits(_ text: String) -> String?
   {
      var digits = Substring(text)
      digits = digits.drop(while: \.isWhitespace)

      while digits.last?.isWhitespace == true
      {
         digits.removeLast()
      }

      let is_negative = digits.first == "-"

      if is_negative || digits.first == "+"
      {
         digits.removeFirst()
      }

      var base = DECIMAL

      if digits.first == "0", let mark = digits.dropFirst().first, let found = BASES[Character(mark.lowercased())]
      {
         base = found
         digits = digits.dropFirst(2)

         // One underscore may follow the prefix.
         digits = digits.first == "_" ? digits.dropFirst() : digits
      }
      else if digits.first == "0" && digits.contains(where: { $0 != "0" && $0 != "_" })
      {
         // Python refuses a decimal number that starts with 0.
         return nil
      }

      // Underscores may only stand between digits.
      let groups = digits.split(separator: "_", omittingEmptySubsequences: false)

      guard groups.allSatisfy({ !$0.isEmpty && $0.first != "+" && $0.first != "-" }) else
      {
         return nil
      }

      return decimal(groups.joined(), base: base).map { is_negative && $0 != "0" ? "-" + $0 : $0 }
   }

   private static func decimal(_ digits: String, base: Int) -> String?
   {
      // Parts of the number, the lowest first.
      var parts = [0]

      for digit in digits
      {
         guard digit.isASCII, var carry = digit.hexDigitValue, carry < base else
         {
            return nil
         }

         for index in parts.indices
         {
            carry += parts[index] * base
            parts[index] = carry % PART
            carry /= PART
         }

         if carry > 0
         {
            parts.append(carry)
         }
      }

      let rest = parts.dropLast().reversed().map(String.init).map {
         String(repeating: "0", count: PART_DIGITS - $0.count) + $0
      }
      return String(parts[parts.count - 1]) + rest.joined()
   }
}
