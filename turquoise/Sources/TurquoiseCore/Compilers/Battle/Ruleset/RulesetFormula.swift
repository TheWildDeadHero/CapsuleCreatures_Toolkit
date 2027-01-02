/// A checked formula: an expression over named inputs whose result is moved into a range.
public struct RulesetFormula
{
   private static let KEYS: Set = ["expr", "range", "args"]

   public let name: String

   /// Its inputs, in call order.
   public let inputs: [String]

   public let tree: ExpressionNode

   /// The expression as it is written.
   public let expression: String

   /// The range results are moved into.
   public let range: ValueRange

   /// What the expression alone can reach.
   public let bounds: ValueRange

   /// The range of each input.
   public let ranges: [String: ValueRange]

   let constants: [String: Int]

   /// Whether a result can lie outside the declared range.
   public var clamp_active: Bool { !range.holds(bounds) }

   /// Checks a formula's object: {"expr": text, "range": [lo, hi]}.
   init(_ name: String, _ value: Json, inputs: [String], constants: [String: Int], ranges: [String: ValueRange],
        _ where_: String) throws
   {
      guard let given = value.object, given.keys.allSatisfy(RulesetFormula.KEYS.contains), given.has("expr"),
            given.has("range") else
      {
         throw RulesetError("\(where_): a formula is {\"expr\": text, \"range\": [lo, hi]}")
      }

      range = try Ruleset.range(given["range"], [:], where_)

      if let unknown = inputs.first(where: { ranges[$0] == nil })
      {
         throw RulesetError("\(where_): input \(JsonText.repr(unknown)) needs a range in \"inputs\"")
      }

      tree = try ExpressionParser.parse(given["expr"], inputs, { constants[$0] != nil }, where_)
      bounds = try FormulaBounds(where_: where_, ranges: ranges, constants: constants).range(of: tree)
      expression = given.text("expr") ?? ""
      self.name = name
      self.inputs = inputs
      self.ranges = ranges.filter { inputs.contains($0.key) }
      self.constants = constants
   }

   /// The result for the inputs in call order.
   func run(_ values: [Int], _ runner: FormulaRunner = FormulaRunner()) throws -> Int
   {
      return range.clamp(try runner.run(tree, Dictionary(zip(inputs, values)) { $1 }, constants))
   }

   /// The result for inputs given by name.
   public func run(_ values: [String: Int]) throws -> Int
   {
      return range.clamp(try FormulaRunner().run(tree, values, constants))
   }
}
