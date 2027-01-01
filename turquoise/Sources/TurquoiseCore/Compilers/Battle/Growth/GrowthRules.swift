/// The conditions under which a creature changes (parts of the engine's tools/battlec/growth.py).
public enum GrowthRules
{
   /// What may start a change, in the engine's order.
   public static let TRIGGERS = ["level_up", "item_use", "trade", "after_battle", "script"]

   /// The triggers that come with an item.
   public static let ITEM_TRIGGERS: Set = ["item_use", "trade"]

   /// The triggers the player may never stop.
   public static let UNCANCELLABLE: Set = ["item_use"]

   public static let MAX_RULES = BattleChecks.NONE16 - 1

   private static let COMPARISONS: Set = ["<", "<=", ">", ">=", "==", "!="]

   /// A condition with its triggers.
   public struct Rule
   {
      public let tree: ExpressionNode
      public let expr: String

      /// The inputs it reads, sorted.
      public let used: [String]

      /// A bit for each trigger it can hold on.
      public let triggers: Int

      /// The words it may use.
      let words: [String: Int]

      /// What the condition belongs to, for messages.
      public internal(set) var owner = ""

      /// The names of the triggers it can hold on.
      public var on: [String] { TRIGGERS.enumerated().filter { triggers >> $0.offset & 1 == 1 }.map(\.element) }

      /// Whether it holds for the inputs' values.
      func holds(_ values: [String: Int]) throws -> Bool { try FormulaRunner().run(tree, values, words) != 0 }
   }

   /// Which results an expression can have.
   private struct Truth
   {
      var can_hold: Bool
      var can_fail: Bool
   }

   /// Which results an expression can have over its inputs' ranges; comparisons of ranges that cannot meet are
   /// decided.
   private static func truth(_ node: ExpressionNode, _ bounds: FormulaBounds) throws -> Truth
   {
      switch node
      {
         case .unary("!", let operand):
            let found = try truth(operand, bounds)
            return Truth(can_hold: found.can_fail, can_fail: found.can_hold)

         case .binary("&&", let left, let right):
            let (a, b) = (try truth(left, bounds), try truth(right, bounds))
            return Truth(can_hold: a.can_hold && b.can_hold, can_fail: a.can_fail || b.can_fail)

         case .binary("||", let left, let right):
            let (a, b) = (try truth(left, bounds), try truth(right, bounds))
            return Truth(can_hold: a.can_hold || b.can_hold, can_fail: a.can_fail && b.can_fail)

         case .binary(let mark, let left, let right) where COMPARISONS.contains(mark):
            return comparison(mark, try bounds.range(of: left), try bounds.range(of: right))

         default:
            let range = try bounds.range(of: node)
            return Truth(can_hold: range.lo != 0 || range.hi != 0, can_fail: range.lo <= 0 && range.hi >= 0)
      }
   }

   private static func comparison(_ mark: String, _ a: ValueRange, _ b: ValueRange) -> Truth
   {
      let are_apart = a.hi < b.lo || b.hi < a.lo
      let are_same = a.lo == a.hi && b.lo == b.hi && a.lo == b.lo
      let (is_sure, is_never): (Bool, Bool)

      switch mark
      {
         case "<":
            (is_sure, is_never) = (a.hi < b.lo, a.lo >= b.hi)

         case "<=":
            (is_sure, is_never) = (a.hi <= b.lo, a.lo > b.hi)

         case ">":
            (is_sure, is_never) = (a.lo > b.hi, a.hi <= b.lo)

         case ">=":
            (is_sure, is_never) = (a.lo >= b.hi, a.hi < b.lo)

         case "==":
            (is_sure, is_never) = (are_same, are_apart)

         default:
            (is_sure, is_never) = (are_apart, are_same)
      }

      return Truth(can_hold: !is_never, can_fail: !is_sure)
   }

   /// Reads a condition.
   /// - Parameter on: the triggers it is asked for; null is all.
   static func rule(_ text: Json, on: Json, _ scope: WhenScope, _ where_: String) throws -> Rule
   {
      var wanted = TRIGGERS

      if !on.is_null
      {
         guard let given = on.array, given.count > 0, given.items.allSatisfy({ TRIGGERS.contains($0.text ?? "") }) else
         {
            throw ManifestError("\(where_).on: a list of triggers (\(BattleChecks.listed(TRIGGERS)))")
         }

         wanted = TRIGGERS.filter(given.texts.contains)
      }

      let place = "\(where_).when"
      let ranges = Dictionary(uniqueKeysWithValues: Array(scope.ranges.entries))
      var mask = 0

      let tree = try BattleProgression.refusing_ruleset_errors {
         let tree = try ExpressionParser.parse(text, scope.ranges.keys, { scope.constants[$0] != nil }, place)
         _ = try FormulaBounds(where_: place, ranges: ranges, constants: scope.constants).range(of: tree)

         for trigger in wanted
         {
            let number = TRIGGERS.firstIndex(of: trigger)!
            var own = ranges
            own[WhenScope.TRIGGER_INPUT] = ValueRange(number, number)

            if !ITEM_TRIGGERS.contains(trigger)
            {
               own[WhenScope.ITEM_INPUT] = ValueRange(0, 0)
            }

            let bounds = FormulaBounds(where_: place, ranges: own, constants: scope.constants)
            mask |= try truth(tree, bounds).can_hold ? 1 << number : 0
         }

         return tree
      }

      guard mask != 0 else
      {
         throw ManifestError("\(place): \(JsonText.repr(text)) can never hold on \(BattleChecks.listed(wanted))")
      }

      return Rule(tree: tree, expr: text.text ?? "", used: tree.used_inputs.sorted(), triggers: mask,
                  words: scope.constants)
   }
}
