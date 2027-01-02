import Foundation

/// Reads numbers from the engine's headers, so the editor's limits follow the engine's.
enum EngineHeaders
{
   private static let NUMBER = "\\s*=\\s*(0[xX][0-9a-fA-F']+|0[bB][01']+|[0-9][0-9']*)[uUlLzZ]*"
   private static let BASES: [(start: String, base: Int)] = [("0x", 16), ("0b", 2), ("0", 8)]
   private static let DECIMAL = 10

   /// A constant of a header.
   /// - Parameters:
   ///   - header: Its path below include/, such as "capsule/gfx/sprites.h".
   ///   - missing: The number when the header or the constant can't be read.
   static func constant(_ engine: String, _ header: String, _ name: String, missing: Int) -> Int
   {
      guard let content = try? Files.read(Files.join(engine, "include/" + header)) else
      {
         return missing
      }

      return constant(in: String(decoding: content, as: UTF8.self), name) ?? missing
   }

   /// The first number a source text gives a name.
   static func constant(in source: String, _ name: String) -> Int?
   {
      let pattern = "\\b" + NSRegularExpression.escapedPattern(for: name) + NUMBER

      guard let expression = try? NSRegularExpression(pattern: pattern),
            let match = expression.firstMatch(in: source, range: NSRange(source.startIndex..., in: source)),
            let range = Range(match.range(at: 1), in: source) else
      {
         return nil
      }

      return number(String(source[range]))
   }

   /// The value of a C++ whole number without its suffix.
   private static func number(_ literal: String) -> Int?
   {
      let digits = literal.lowercased().filter { $0 != "'" }

      for (start, base) in BASES where digits.hasPrefix(start) && digits.count > start.count
      {
         return Int(digits.dropFirst(start.count), radix: base)
      }

      return Int(digits, radix: DECIMAL)
   }
}
