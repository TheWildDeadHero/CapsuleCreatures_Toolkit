/// The expressions of the ways to combine creatures, of the nurseries and of the calls, in one list.
public struct CombineExpressions
{
   /// Stands for a missing expression.
   public static let NO_EXPR = BattleChecks.NONE16
   private static let MAX_EXPRESSIONS = BattleChecks.NONE16 - 1

   /// An expression.
   public struct Expression
   {
      public let tree: ExpressionNode
      public let expr: String
      public let used: [String]
      public let range: ValueRange

      /// What it belongs to, for messages.
      public let owner: String

      let constants: [String: Int]
   }

   public private(set) var all: [Expression] = []

   /// Reads an expression.
   mutating func add(_ value: Json, _ scope: CombineScope, _ use: CombineScope.Use = .base, owner: String,
                     _ where_: String) throws -> Int
   {
      guard let text = value.text, !text.is_blank else
      {
         throw ManifestError("\(where_): an expression (the ruleset language)")
      }

      let ranges = scope.view(use, text)

      let made = try BattleProgression.refusing_ruleset_errors {
         let tree = try ExpressionParser.parse(value, ranges.keys, { scope.constants[$0] != nil }, where_)
         let range = try FormulaBounds(where_: where_, ranges: ranges, constants: scope.constants).range(of: tree)
         return Expression(tree: tree, expr: text, used: tree.used_inputs.sorted(), range: range, owner: owner,
                           constants: scope.constants)
      }

      all.append(made)

      guard all.count <= CombineExpressions.MAX_EXPRESSIONS else
      {
         throw ManifestError("\(where_): more than \(CombineExpressions.MAX_EXPRESSIONS) combination expressions")
      }

      return all.count - 1
   }

   /// An expression's value.
   func value(_ index: Int, _ values: [String: Int]) throws -> Int
   {
      return try FormulaRunner().run(all[index].tree, values, all[index].constants)
   }
}
