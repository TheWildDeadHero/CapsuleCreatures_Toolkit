import Foundation

/// A fraction in lowest terms, as manifests give rates and multipliers ("1/8", "12.5%", 0.5).
public struct Fraction: Equatable
{
   private static let PERCENT = 100
   private static let DECIMAL = 10

   /// Most binary digits a decimal number keeps after its point; more could not change the closest fraction.
   private static let MAX_BINARY_DIGITS = 62

   /// The number above the line.
   public let n: Int

   /// The number below it, above 0.
   public let d: Int

   /// A fraction, reduced.
   public init(_ n: Int, _ d: Int)
   {
      let divisor = max(1, Fraction.common_divisor(abs(n), d))
      self.n = n / divisor
      self.d = d / divisor
   }

   /// The closest fraction to a decimal number with a denominator of at most `limit`.
   public init?(_ number: Double, limit: Int)
   {
      guard number.isFinite, abs(number) < Double(Int32.max) else
      {
         return nil
      }

      // The number as it is stored: a whole number over a power of two.
      var (scaled, denominator) = (abs(number), 1)

      for _ in 0..<Fraction.MAX_BINARY_DIGITS where scaled != scaled.rounded() && scaled < Double(Int.max / 4)
      {
         scaled *= 2
         denominator *= 2
      }

      let found = Fraction(Int(scaled.rounded(.down)), denominator).limited(to: limit)
      self.init(number < 0 ? -found.n : found.n, found.d)
   }

   /// Reads "n/m" or "p%", or nil when the text is neither.
   public init?(_ text: String)
   {
      let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)

      if trimmed.hasSuffix("%")
      {
         let number = trimmed.dropLast().trimmingCharacters(in: .whitespacesAndNewlines)
         let parts = number.split(separator: ".", omittingEmptySubsequences: false)

         guard (1...2).contains(parts.count), parts.allSatisfy(Fraction.is_digits), let n = Int(parts.joined()) else
         {
            return nil
         }

         var d = Fraction.PERCENT

         for _ in parts.dropFirst().joined()
         {
            let (product, overflow) = d.multipliedReportingOverflow(by: Fraction.DECIMAL)

            guard !overflow else
            {
               return nil
            }

            d = product
         }

         self.init(n, d)
         return
      }

      let parts = trimmed.split(separator: "/", omittingEmptySubsequences: false)
                         .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }

      guard parts.count == 2, parts.allSatisfy({ Fraction.is_digits(Substring($0)) }), let n = Int(parts[0]),
            let d = Int(parts[1]), d > 0 else
      {
         return nil
      }

      self.init(n, d)
   }

   private static func is_digits(_ text: Substring) -> Bool
   {
      return !text.isEmpty && text.utf8.allSatisfy { (UInt8(ascii: "0")...UInt8(ascii: "9")).contains($0) }
   }

   private static func common_divisor(_ a: Int, _ b: Int) -> Int
   {
      return b == 0 ? a : common_divisor(b, a % b)
   }

   /// The closest fraction with a denominator of at most `limit`, by continued fractions.
   public func limited(to limit: Int) -> Fraction
   {
      guard d > limit else
      {
         return self
      }

      var (before, last) = ((n: 0, d: 1), (n: 1, d: 0))
      var (a, b) = (n, d)

      while true
      {
         let whole = a / b
         let next_d = before.d + whole * last.d

         guard next_d <= limit else
         {
            break
         }

         (before, last) = (last, (before.n + whole * last.n, next_d))
         (a, b) = (b, a - whole * b)
      }

      // The answer is one of two neighbours; the one reached last wins a tie.
      let steps = (limit - before.d) / last.d
      let other = Fraction(before.n + steps * last.n, before.d + steps * last.d)
      let reached = Fraction(last.n, last.d)
      return is_as_close(reached, as: other) ? reached : other
   }

   private func is_as_close(_ a: Fraction, as b: Fraction) -> Bool
   {
      // |a - self| * common <= |b - self| * common, in 128 bits by hand.
      let distance = { (other: Fraction) -> (high: Int, low: UInt) in
         let left = other.n.multipliedFullWidth(by: d)
         let right = n.multipliedFullWidth(by: other.d)
         let is_less = (left.high, left.low) < (right.high, right.low)
         let (more, less) = is_less ? (right, left) : (left, right)
         let (low, borrow) = more.low.subtractingReportingOverflow(less.low)
         return (more.high - less.high - (borrow ? 1 : 0), low)
      }

      // Both distances are over `d`; the other denominators are small, so the products fit after the shift by it.
      let (near, far) = (distance(a), distance(b))
      return Double(near.high) * Double(b.d) + Double(near.low) / Fraction.WORD * Double(b.d) <=
             Double(far.high) * Double(a.d) + Double(far.low) / Fraction.WORD * Double(a.d)
   }

   /// 2 to the 64th.
   private static let WORD = 18446744073709551616.0
}
