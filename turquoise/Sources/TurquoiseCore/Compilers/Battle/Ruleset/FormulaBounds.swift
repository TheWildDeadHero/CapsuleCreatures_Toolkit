/// Finds the lowest and highest value an expression can reach, and refuses one whose results can leave 32 bits.
struct FormulaBounds
{
   let where_: String
   let ranges: [String: ValueRange]
   let constants: [String: Int]

   /// The formulas and the battle the helpers read.
   var context = FormulaRunner()

   private static let INT32 = RulesetLanguage.INT32

   private func check(_ range: ValueRange, _ what: String) throws -> ValueRange
   {
      guard FormulaBounds.INT32.holds(range) else
      {
         throw RulesetError("\(where_): \(what) can reach \(range.words), outside int32")
      }

      return range
   }

   /// The smallest range with every one of some values.
   private static func span(_ values: [Int]) -> ValueRange { ValueRange(values.min()!, values.max()!) }

   /// An expression's lowest and highest value.
   func range(of node: ExpressionNode) throws -> ValueRange
   {
      switch node
      {
         case .number(let number):
            return try check(ValueRange(number, number), String(number))

         case .huge(let digits):
            throw RulesetError("\(where_): \(digits) can reach [\(digits), \(digits)], outside int32")

         case .variable(let name):
            return ranges[name] ?? ValueRange(0, 0)

         case .constant(let name):
            let value = constants[name] ?? 0
            return try check(ValueRange(value, value), name)

         case .unary(let mark, let operand):
            let a = try range(of: operand)

            switch mark
            {
               case "-":
                  return try check(ValueRange(-a.hi, -a.lo), "negation")

               case "~":
                  return try check(ValueRange(-a.hi - 1, -a.lo - 1), "bitwise not")

               default:
                  return RulesetLanguage.BOOL_RANGE
            }

         case .binary(let mark, let left, let right):
            return try binary(mark, range(of: left), range(of: right))

         case .call(let name, let arguments):
            return try call(name, arguments.map(range))
      }
   }

   // -- operators ----------------------------------------------------------------------------------------------------

   private func binary(_ mark: String, _ a: ValueRange, _ b: ValueRange) throws -> ValueRange
   {
      switch mark
      {
         case "&", "|", "^":
            return try check(FormulaBounds.bits(mark, a, b), "bitwise \(mark)")

         case "<<", ">>":
            return try check(shift(mark, a, b), "shift")

         case "+":
            return try check(ValueRange(a.lo + b.lo, a.hi + b.hi), "sum")

         case "-":
            return try check(ValueRange(a.lo - b.hi, a.hi - b.lo), "difference")

         case "*":
            // With signs, the extremes are among the four corner products.
            return try check(FormulaBounds.span([a.lo * b.lo, a.lo * b.hi, a.hi * b.lo, a.hi * b.hi]), "product")

         case "/", "%":
            return try divide(mark, a, b)

         default:
            return RulesetLanguage.BOOL_RANGE
      }
   }

   private func divide(_ mark: String, _ a: ValueRange, _ b: ValueRange) throws -> ValueRange
   {
      guard b.lo > 0 || b.hi < 0 else
      {
         throw RulesetError("\(where_): divisor range \(b.words) contains 0")
      }

      if mark == "/"
      {
         let corners = [a.lo / b.lo, a.lo / b.hi, a.hi / b.lo, a.hi / b.hi]
         return try check(FormulaBounds.span(corners), "quotient")
      }

      // A remainder is smaller than its divisor and has the dividend's sign.
      let most = max(abs(b.lo), abs(b.hi)) - 1
      return try check(ValueRange(a.lo >= 0 ? 0 : -min(most, -a.lo), a.hi <= 0 ? 0 : min(most, a.hi)), "remainder")
   }

   private static func bit_length(_ value: Int) -> Int { Int.bitWidth - value.leadingZeroBitCount }

   private static func bits(_ mark: String, _ a: ValueRange, _ b: ValueRange) -> ValueRange
   {
      if a.lo >= 0 && b.lo >= 0
      {
         // No result has a bit above the wider operand's highest; & only clears bits, | only sets them.
         let top = (1 << bit_length(max(a.hi, b.hi))) - 1
         return mark == "&" ? ValueRange(0, min(a.hi, b.hi)) : ValueRange(mark == "|" ? max(a.lo, b.lo) : 0, top)
      }

      if mark == "&" && (a.lo >= 0 || b.lo >= 0)
      {
         return ValueRange(0, a.lo >= 0 ? a.hi : b.hi)
      }

      // Both operands fit some bits and a sign, and so does every result.
      let width = [a.lo, a.hi, b.lo, b.hi].map { bit_length($0 >= 0 ? $0 : -$0 - 1) }.max()!
      return ValueRange(-(1 << width), (1 << width) - 1)
   }

   private func shift(_ mark: String, _ a: ValueRange, _ b: ValueRange) throws -> ValueRange
   {
      let allowed = ValueRange(0, RulesetLanguage.SHIFT_MAX)

      guard allowed.holds(b) else
      {
         throw RulesetError("\(where_): shift amount range \(b.words) must lie within \(allowed.words)")
      }

      let corners = [a.lo, a.hi].flatMap { x in [b.lo, b.hi].map { mark == "<<" ? x << $0 : x >> $0 } }
      return FormulaBounds.span(corners)
   }

   // -- calls --------------------------------------------------------------------------------------------------------

   private func call(_ name: String, _ r: [ValueRange]) throws -> ValueRange
   {
      switch name
      {
         case "if":
            return r[1].joined(r[2])

         case "min":
            return ValueRange(min(r[0].lo, r[1].lo), min(r[0].hi, r[1].hi))

         case "max":
            return ValueRange(max(r[0].lo, r[1].lo), max(r[0].hi, r[1].hi))

         case "clamp":
            // Growing any argument never lowers the result: the lows go together, and the highs.
            let (value, low, high) = (r[0], r[1], r[2])
            return ValueRange(max(low.lo, min(high.lo, value.lo)), max(low.hi, min(high.hi, value.hi)))

         case "abs":
            let a = r[0]
            return a.lo >= 0 ? a : try check(a.hi <= 0 ? ValueRange(-a.hi, -a.lo) : ValueRange(0, max(-a.lo, a.hi)),
                                             "abs")

         case "isqrt", "isqrt_ceil":
            guard r[0].lo >= 0 else
            {
               throw RulesetError("\(where_): \(name)() argument can be negative (\(r[0].words))")
            }

            let root = name == "isqrt" ? RulesetArithmetic.isqrt : RulesetArithmetic.isqrt_ceil
            return ValueRange(try root(r[0].lo), try root(r[0].hi))

         default:
            return RulesetLanguage.HELPERS.contains(name) ? try check(helper(name, r), "\(name)()")
                                                          : try formula(name, r)
      }
   }

   /// A named formula's range: each argument must stay inside what the formula declares.
   private func formula(_ name: String, _ r: [ValueRange], _ place: String? = nil) throws -> ValueRange
   {
      let called = context.formulas[name]!
      let shown = place ?? where_

      for (input, have) in zip(called.inputs, r)
      {
         let want = called.ranges[input]!

         guard want.holds(have) else
         {
            throw RulesetError("\(shown): \(name)() argument \(input) can reach \(have.words), outside its declared " +
                               "range \(want.words)")
         }
      }

      let ranges = Dictionary(zip(called.inputs, r)) { $1 }
      let found = try FormulaBounds(where_: shown, ranges: ranges, constants: called.constants)
                         .range(of: called.tree)
      return ValueRange(called.range.clamp(found.lo), called.range.clamp(found.hi))
   }

   private func helper(_ name: String, _ r: [ValueRange]) throws -> ValueRange
   {
      let battle = context.battle

      switch name
      {
         case "stage_scale":
            return try stage(ids: r[0], r[1], r[2], name)

         case "staged", "accuracy_staged":
            let index = try located { try battle.stage(for: name) }
            return try stage(ids: ValueRange(index, index), r[0], r[1], name)

         case "crit_chance", "crit_out_of":
            return try located {
               let range = battle.stages[try battle.stage(for: name)].range
               let odds = try (range.clamp(r[0].lo)...range.clamp(r[0].hi)).map { try battle.crit_odds($0, name) }
               return FormulaBounds.span(odds.map(name == "crit_chance" ? \.n : \.d))
            }

         default:
            break
      }

      for (index, a) in r.enumerated() where a.lo < 0 && !(name == "pow2" && index == 1)
      {
         throw RulesetError("\(where_): \(name)() argument \(index + 1) can be negative (\(a.words))")
      }

      switch name
      {
         case "type_scale":
            return try type_scale(battle.chart, r[0])

         case "mulq8":
            guard r[0].hi * r[1].hi <= FormulaBounds.INT32.hi else
            {
               throw RulesetError("\(where_): mulq8() product can leave int32")
            }

            return ValueRange(RulesetArithmetic.times_q8(r[0].lo, r[1].lo),
                              RulesetArithmetic.times_q8(r[0].hi, r[1].hi))

         default:
            let high = RulesetArithmetic.pow2(r[0].hi, r[1].hi)

            guard high <= FormulaBounds.INT32.hi else
            {
               throw RulesetError("\(where_): pow2() can leave int32")
            }

            return ValueRange(RulesetArithmetic.pow2(r[0].lo, r[1].lo), high)
      }
   }

   /// Adds the location to the errors of battle values, which do not know it.
   private func located<Value>(_ read: () throws -> Value) throws -> Value
   {
      do
      {
         return try read()
      }
      catch let error as RulesetError
      {
         throw RulesetError("\(where_): \(error.message)")
      }
   }

   private func stage(ids: ValueRange, _ value: ValueRange, _ at: ValueRange, _ name: String) throws -> ValueRange
   {
      let stages = context.battle.stages
      let (first, last) = (max(ids.lo, 0), min(ids.hi, stages.count - 1))
      let chosen = first <= last ? Array(first...last) : []

      // A number without a stage leaves the value.
      var found = ids.lo < 0 || ids.hi >= stages.count || chosen.isEmpty ? [value] : []

      for index in chosen
      {
         let stage = stages[index]
         let (low, high) = (stage.range.clamp(at.lo), stage.range.clamp(at.hi))

         if let table = stage.table
         {
            let ratios = table[(low - stage.range.lo)...(high - stage.range.lo)]

            for x in [value.lo, value.hi]
            {
               guard ratios.allSatisfy({ FormulaBounds.INT32.holds(ValueRange(x * $0.n, x * $0.n)) }) else
               {
                  throw RulesetError("\(where_): \(name)() product can leave int32")
               }
            }

            found.append(FormulaBounds.span([value.lo, value.hi].flatMap { x in
               ratios.map { RulesetArithmetic.scale(x, by: $0) }
            }))
         }
         else if let called = stage.formula
         {
            found.append(try formula(called, [value, ValueRange(low, high)],
                                     "\(where_): \(name)() (stage \(index)'s formula)"))
         }
         else
         {
            found.append(value)
         }
      }

      return found.dropFirst().reduce(found[0]) { $0.joined($1) }
   }

   private func type_scale(_ chart: BattleValues.Chart, _ value: ValueRange) throws -> ValueRange
   {
      let leaves = RulesetError("\(where_): type_scale() can leave int32")
      let most = FormulaBounds.INT32.hi

      if chart.combine == "exponent"
      {
         let steps = chart.exponents + [0]
         let high = RulesetArithmetic.pow2(value.hi, chart.types * steps.max()!)

         guard high <= most else
         {
            throw leaves
         }

         return ValueRange(RulesetArithmetic.pow2(value.lo, chart.types * steps.min()!), high)
      }

      let one = RulesetLanguage.Q8_ONE
      let (low_factor, high_factor) = ((chart.factors + [one]).min()!, (chart.factors + [one]).max()!)

      if chart.combine == "sequential"
      {
         var (low, high) = (value.lo, value.hi)

         for _ in 0..<chart.types
         {
            guard high * high_factor <= most else
            {
               throw leaves
            }

            (low, high) = (RulesetArithmetic.times_q8(low, low_factor), RulesetArithmetic.times_q8(high, high_factor))
         }

         return ValueRange(min(low, value.lo), max(high, value.hi))
      }

      let combined = { (factor: Int) in
         (0..<chart.types).reduce(one) { found, _ in
            min(RulesetLanguage.U16_MAX, RulesetArithmetic.times_q8(found, factor))
         }
      }

      let (low, high) = (min(combined(low_factor), one), max(combined(high_factor), one))

      guard value.hi * high <= most else
      {
         throw leaves
      }

      return ValueRange(RulesetArithmetic.times_q8(value.lo, low), RulesetArithmetic.times_q8(value.hi, high))
   }
}
