import Foundation

/// Reads numbers from the engine's C++ headers, so limits shown here follow the engine.
enum HeaderNumbers
{
   private static let OCTAL = 8

   /// A whole number in C++ after "=": its digits with the prefix, without the suffix.
   private static let LITERAL = #"(0[xX][0-9a-fA-F']+|0[bB][01']+|\d[\d']*)[uUlL]*\b"#

   /// The value of a number as C++ writes it, or nil.
   static func number(_ literal: String) -> Int?
   {
      let digits = literal.replacingOccurrences(of: "'", with: "")

      // A 0 in front makes it octal.
      if digits.count > 1, digits.hasPrefix("0"), digits.allSatisfy(\.isNumber)
      {
         return Int(digits, radix: OCTAL)
      }

      return PythonNumber.parse(digits)
   }

   /// A constant of a header (its path below the engine's include folder), or a default when it is not found.
   static func constant(_ engine: String?, _ header: String, _ name: String, missing: Int) -> Int
   {
      guard let engine, let text = try? Files.text(Files.join(engine, "include/\(header)")),
            let found = Pattern(#"\b"# + name + #"\s*=\s*"# + LITERAL).first(in: text)?[1] else
      {
         return missing
      }

      return number(found) ?? missing
   }
}
