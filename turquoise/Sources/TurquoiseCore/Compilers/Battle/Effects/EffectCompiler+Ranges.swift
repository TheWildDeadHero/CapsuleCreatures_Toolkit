/// What the values of effect code can be.
extension EffectCompiler
{
   /// Literals beyond this count as this, so that sums of them stay computable.
   private static let LITERALS = ValueRange(-(1 << 40), 1 << 40)

   private typealias Language = EffectLanguage

   /// The range of an expression, or nil when it isn't known. Warns where a result would leave 32 bits.
   func range(of given: Json) -> ValueRange?
   {
      if let number = EffectCompiler.number(given)
      {
         let kept = EffectCompiler.LITERALS.clamp(number)
         return ValueRange(kept, kept)
      }

      guard let node = given.object else
      {
         return nil
      }

      if let decimal = node.text("dec")
      {
         let number = Language.decimal_q8(decimal)
         return ValueRange(number, number)
      }

      if node.has("subject")
      {
         return ValueRange(0, Language.MAX_BATTLERS - 1)
      }

      if let name = node.text("name")
      {
         if let local = locals.find(name)
         {
            return local.range
         }

         return ValueRange(0, name == Language.NONE_WORD ? BattleChecks.U16_MAX : Language.MAX_ID16)
      }

      if let reference = node.text("ref")
      {
         return range(ofReference: reference)
      }

      return node.has("call") ? range(ofCall: node) : range(ofOperation: node)
   }

   private func range(ofReference reference: String) -> ValueRange?
   {
      let (head, field) = split(reference)

      if let field
      {
         return EffectReferences.table(head)[field]?.range
      }

      guard reference == "value" else
      {
         return EffectReferences.GLOBAL[reference]?.range
      }

      return context.is_point ? catalog.points[context.hook] : context.spec?.value
   }

   /// Moves a range into 32 bits and warns when that changes it.
   private func saturated(_ node: JsonObject, _ range: ValueRange, _ what: String) -> ValueRange
   {
      if !Language.INT32.holds(range)
      {
         warn("saturation", node, ["what": .string(what), "lo": .int(range.lo), "hi": .int(range.hi)])
      }

      return ValueRange(Language.saturated(range.lo), Language.saturated(range.hi))
   }

   private static func corners(_ a: ValueRange, _ b: ValueRange, _ combine: (Int, Int) -> Int) -> ValueRange
   {
      let values = [combine(a.lo, b.lo), combine(a.lo, b.hi), combine(a.hi, b.lo), combine(a.hi, b.hi)]
      return ValueRange(values.min()!, values.max()!)
   }

   private func range(ofOperation node: JsonObject) -> ValueRange?
   {
      let word = node.text("op") ?? ""

      if ["and", "or", "not"].contains(word) || Language.COMPARISONS.contains(word)
      {
         return Language.BOOL_RANGE
      }

      let known = EffectCompiler.arguments(node).map { range(of: $0) }
      let ranges = known.compactMap { $0 }

      guard ranges.count == known.count, let a = ranges.first else
      {
         return nil
      }

      if word == "neg"
      {
         return saturated(node, ValueRange(-a.hi, -a.lo), "negation")
      }

      let b = ranges[1]

      switch word
      {
         case "/", "%":
            return saturated(node, EffectCompiler.quotients(word, a, b), word == "/" ? "quotient" : "remainder")

         case "<<", ">>":
            let counts = ValueRange(0, Language.MAX_SHIFT)
            let shifts = ValueRange(counts.clamp(b.lo), counts.clamp(b.hi))
            let found = EffectCompiler.corners(a, shifts) { word == "<<" ? Language.product($0, 1 << $1) : $0 >> $1 }
            return saturated(node, found, "shift")

         case "+":
            return saturated(node, EffectCompiler.corners(a, b, +), "sum")

         case "-":
            return saturated(node, EffectCompiler.corners(a, b, -), "difference")

         default:
            return saturated(node, EffectCompiler.corners(a, b, Language.product), "product")
      }
   }

   /// The range of a division, which gives 0 for a divisor of 0.
   private static func quotients(_ word: String, _ a: ValueRange, _ b: ValueRange) -> ValueRange
   {
      var found = b.lo <= 0 && b.hi >= 0 ? [ValueRange(0, 0)] : []

      for divisor in [(b.lo, min(b.hi, -1)), (max(b.lo, 1), b.hi)] where divisor.0 <= divisor.1
      {
         if word == "/"
         {
            found.append(corners(a, ValueRange(divisor.0, divisor.1), /))
         }
         else
         {
            // A remainder is smaller than its divisor and has the sign of what is divided.
            let most = max(abs(divisor.0), abs(divisor.1)) - 1
            found.append(ValueRange(a.lo >= 0 ? 0 : -min(most, -a.lo), a.hi <= 0 ? 0 : min(most, a.hi)))
         }
      }

      return found.dropFirst().reduce(found[0]) { $0.joined($1) }
   }

   private func range(ofCall node: JsonObject) -> ValueRange?
   {
      let name = node.text("call")!

      if ["chance", "is_foe", "is_ally", "odds"].contains(name)
      {
         return Language.BOOL_RANGE
      }

      guard let count = Language.FUNCTIONS[name] else
      {
         return nil
      }

      let known = EffectCompiler.arguments(node).map { range(of: $0) }
      let ranges = known.compactMap { $0 }

      guard ranges.count == known.count, let a = ranges.first else
      {
         return nil
      }

      if name == "pick"
      {
         return ranges.dropFirst(2).reduce(ranges.count > 1 ? ranges[1] : nil) { $0?.joined($1) }
      }

      if name == "rand"
      {
         return ValueRange(0, max(0, a.hi - 1))
      }

      guard ranges.count == count.lowerBound else
      {
         return nil
      }

      switch name
      {
         case "between":
            return ValueRange(a.lo, max(a.lo, ranges[1].hi))

         case "scale":
            return saturated(node,
                             EffectCompiler.corners(a, ranges[1]) { Language.product($0, $1) >> Language.Q8_SHIFT },
                             "scale")

         case "min":
            return ValueRange(min(a.lo, ranges[1].lo), min(a.hi, ranges[1].hi))

         case "max":
            return ValueRange(max(a.lo, ranges[1].lo), max(a.hi, ranges[1].hi))

         case "clamp":
            let (low, high) = (ranges[1], ranges[2])
            return ValueRange(max(low.lo, min(high.lo, a.lo)), max(low.hi, min(high.hi, a.hi)))

         default:
            let found = a.lo >= 0 ? a : a.hi <= 0 ? ValueRange(-a.hi, -a.lo) : ValueRange(0, max(-a.lo, a.hi))
            return Language.INT32.holds(found) || a.lo >= 0
                   ? found : saturated(node, ValueRange(-a.hi, max(-a.lo, a.hi)), "abs")
      }
   }
}
