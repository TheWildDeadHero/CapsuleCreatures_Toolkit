/// The engine's whole-number arithmetic. Results wrap instead of stopping the program: the checks keep a sound
/// ruleset's values far inside 64 bits.
enum RulesetArithmetic
{
   /// Division that rounds toward zero; the divisor is not 0.
   static func divide(_ a: Int, _ b: Int) -> Int { a.dividedReportingOverflow(by: b).partialValue }

   /// The square root, rounded down.
   static func isqrt(_ value: Int) throws -> Int
   {
      guard value >= 0 else
      {
         throw RulesetError("isqrt of a negative value")
      }

      var root = Int(Double(value).squareRoot())

      while root * root > value
      {
         root -= 1
      }

      while (root + 1) * (root + 1) <= value
      {
         root += 1
      }

      return root
   }

   /// The square root, rounded up.
   static func isqrt_ceil(_ value: Int) throws -> Int
   {
      let root = try isqrt(value)
      return root * root == value ? root : root + 1
   }

   /// A value scaled by a multiplier; a denominator of 0 leaves it.
   static func scale(_ value: Int, by ratio: BattleValues.Ratio) -> Int
   {
      return ratio.d == 0 ? value : divide(value &* ratio.n, ratio.d)
   }

   /// A value times two to an exponent, as far as the engine goes.
   static func pow2(_ value: Int, _ exponent: Int) -> Int
   {
      return exponent >= 0 ? value << min(exponent, RulesetLanguage.POW2_MAX_UP)
                           : value >> min(-exponent, RulesetLanguage.POW2_MAX_DOWN)
   }

   /// A value times an 8-bit fixed point factor.
   static func times_q8(_ value: Int, _ factor: Int) -> Int { (value &* factor) >> RulesetLanguage.Q8_SHIFT }

   /// Two operators' results, for the operators that always have one. The comparisons give 1 or 0.
   static func apply(_ mark: String, _ a: Int, _ b: Int) throws -> Int
   {
      switch mark
      {
         case "&":
            return a & b

         case "|":
            return a | b

         case "^":
            return a ^ b

         case "<<", ">>":
            guard (0...RulesetLanguage.SHIFT_MAX).contains(b) else
            {
               throw RulesetError("shift amount \(b) outside [0, \(RulesetLanguage.SHIFT_MAX)]")
            }

            return mark == "<<" ? a << b : a >> b

         case "+":
            return a &+ b

         case "-":
            return a &- b

         case "*":
            return a &* b

         case "/":
            guard b != 0 else
            {
               throw RulesetError("division by zero")
            }

            return divide(a, b)

         case "%":
            guard b != 0 else
            {
               throw RulesetError("remainder by zero")
            }

            return a &- divide(a, b) &* b

         case "<":
            return a < b ? 1 : 0

         case "<=":
            return a <= b ? 1 : 0

         case ">":
            return a > b ? 1 : 0

         case ">=":
            return a >= b ? 1 : 0

         case "==":
            return a == b ? 1 : 0

         default:
            return a != b ? 1 : 0
      }
   }
}
