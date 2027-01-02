/// A game's ruleset (capsule.ruleset/2): its formulas, points and pipelines, checked.
public struct Ruleset
{
   private static let KEYS: Set = ["schema", "id", "constants", "inputs", "formulas", "stat_formulas", "points",
                                   "pipelines"]
   private static let POINT_KEYS: Set = ["holder", "sources", "range", "combine"]
   private static let STEP_KEYS: [String: Set<String>] =
      ["let": ["let", "expr", "range"], "point": ["point", "on"], "roll": ["roll", "span"]]

   /// A place in a pipeline where passives, items and conditions change a value.
   public struct Point
   {
      /// Its number.
      public let id: Int

      /// Whom it belongs to: user, target or self.
      public let holder: String

      /// Where its handlers may come from.
      public let sources: [String]

      /// Its range as written; the battle gives constants their values.
      let range_spec: Json
   }

   /// What a step of a pipeline does.
   public enum StepKind: String
   {
      /// Sets a variable to an expression.
      case assign = "let"

      /// Runs the handlers of a point on a variable.
      case point

      /// Draws a random number below an expression.
      case roll
   }

   /// A step of a pipeline.
   public struct Step
   {
      public let kind: StepKind

      /// The variable it sets.
      public let variable: String

      /// The expression as it is written, or empty for a point.
      public let expression: String

      let tree: ExpressionNode?

      /// The point it runs, or nil.
      public let point: String?

      let range_spec: Json?
   }

   /// A pipeline's steps; what they can reach depends on the battle (`BoundRuleset`).
   public struct Pipeline
   {
      public let contract: PipelineContract
      public let steps: [Step]
   }

   public let constants: OrderedMap<String, Int>

   /// The ranges of the formulas' inputs.
   public let inputs: OrderedMap<String, ValueRange>

   /// The slots' formulas, then the named ones.
   public let formulas: OrderedMap<String, RulesetFormula>

   public let stat_formulas: OrderedMap<String, RulesetFormula>
   public let points: OrderedMap<String, Point>
   public let pipelines: OrderedMap<String, Pipeline>

   /// The formulas pipelines may call.
   public var named_formulas: OrderedMap<String, RulesetFormula>
   {
      return OrderedMap(formulas.entries.filter { !RulesetLanguage.FORMULA_SLOTS.contains($0.0) })
   }

   /// A formula or stat formula by name.
   public func formula(_ name: String) -> RulesetFormula? { formulas[name] ?? stat_formulas[name] }

   /// The constants as a plain dictionary.
   var constant_values: [String: Int] { Dictionary(uniqueKeysWithValues: Array(constants.entries)) }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func names(_ names: some Sequence<String>) -> String { names.joined(separator: ", ") }

   /// A section that must be an object; a missing or empty one is an empty object.
   private static func section(_ data: JsonObject, _ key: String, _ message: String) throws -> JsonObject
   {
      guard data[key].is_truthy else
      {
         return JsonObject()
      }

      guard let found = data.child(key) else
      {
         throw RulesetError(message)
      }

      return found
   }

   /// Checks a manifest and all its expressions.
   public init(_ value: Json, _ where_: String = "ruleset") throws
   {
      guard let data = value.object else
      {
         throw RulesetError("\(where_): must be an object")
      }

      let unknown = data.keys.filter { !Ruleset.KEYS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw RulesetError("\(where_): unknown key(s) \(Ruleset.names(unknown))")
      }

      guard data.text("schema") == RulesetLanguage.SCHEMA else
      {
         throw RulesetError("\(where_): schema must be \(RulesetLanguage.SCHEMA)")
      }

      constants = try Ruleset.read_constants(data, where_)
      inputs = try Ruleset.read_inputs(data, where_)
      let numbers = Dictionary(uniqueKeysWithValues: Array(constants.entries))
      let ranges = Dictionary(uniqueKeysWithValues: Array(inputs.entries))
      formulas = try Ruleset.read_formulas(data, numbers, ranges, where_)
      stat_formulas = try Ruleset.read_stat_formulas(data, numbers, ranges, where_)

      // Points and pipelines see the battle's constants too; their values come with the battle.
      let known = numbers.merging(RulesetLanguage.BATTLE_CONSTANTS.map { ($0, 0) }) { $1 }
      points = try Ruleset.read_points(data["points"], known, "\(where_): points")

      let helpers = Array(RulesetLanguage.HELPERS.entries)
      let own = formulas.entries.filter { !RulesetLanguage.FORMULA_SLOTS.contains($0.0) }.map { ($0, $1.inputs.count) }
      let functions = Dictionary(helpers + own) { $1 }
      pipelines = try Ruleset.read_pipelines(data["pipelines"], known, points, functions, "\(where_): pipelines")
   }

   private static func read_constants(_ data: JsonObject, _ where_: String) throws -> OrderedMap<String, Int>
   {
      var found: OrderedMap<String, Int> = OrderedMap()

      for (name, value) in (data.child("constants") ?? JsonObject()).entries
      {
         guard RulesetLanguage.is_constant_name(name) else
         {
            throw RulesetError("\(where_): constant names are upper case (\(JsonText.repr(name)))")
         }

         guard !RulesetLanguage.BATTLE_CONSTANTS.contains(name) else
         {
            throw RulesetError("\(where_): constant \(name) comes from the battle rules")
         }

         guard let number = value.integer, RulesetLanguage.INT32.clamp(number) == number else
         {
            throw RulesetError("\(where_): constant \(name) must be an int32")
         }

         found[name] = number
      }

      return found
   }

   private static func read_inputs(_ data: JsonObject, _ where_: String) throws -> OrderedMap<String, ValueRange>
   {
      var found: OrderedMap<String, ValueRange> = OrderedMap()

      for (name, value) in (data.child("inputs") ?? JsonObject()).entries
      {
         guard RulesetLanguage.is_input_name(name) else
         {
            throw RulesetError("\(where_): input \(JsonText.repr(name)): must be an identifier (letters, digits, _)")
         }

         // The engine reads true and false as 1 and 0 here.
         let ends = value.array?.items.compactMap { $0.integer ?? $0.flag.map { $0 ? 1 : 0 } } ?? []

         guard value.array?.count == RulesetLanguage.RANGE_LENGTH, ends.count == RulesetLanguage.RANGE_LENGTH,
               ends[0] <= ends[1] else
         {
            throw RulesetError("\(where_): input \(name): range must be [lo, hi]")
         }

         found[name] = ValueRange(ends[0], ends[1])
      }

      return found
   }

   private static func read_formulas(_ data: JsonObject, _ constants: [String: Int], _ ranges: [String: ValueRange],
                                     _ where_: String) throws -> OrderedMap<String, RulesetFormula>
   {
      let given = data.child("formulas") ?? JsonObject()
      let slots = RulesetLanguage.FORMULA_SLOTS
      let is_named = { (name: String) in given.child(name)?.has("args") == true }

      if let (_, why) = RulesetLanguage.RETIRED_SLOTS.first(where: { given.has($0.0) && !is_named($0.0) })
      {
         throw RulesetError("\(where_): \(why)")
      }

      let unknown = given.keys.filter { !slots.contains($0) && !is_named($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw RulesetError("\(where_): unknown formula slot(s) \(names(unknown)) (slots: \(names(slots.keys)); a " +
                            "named formula declares \"args\")")
      }

      let missing = slots.keys.filter { !given.has($0) }

      guard missing.isEmpty else
      {
         throw RulesetError("\(where_): missing formula(s) \(names(missing))")
      }

      var found: OrderedMap<String, RulesetFormula> = OrderedMap()

      for (slot, slot_inputs) in slots.entries
      {
         found[slot] = try RulesetFormula(slot, given[slot], inputs: slot_inputs, constants: constants, ranges: ranges,
                                          "\(where_): \(slot)")
      }

      for (name, value) in given.entries
      {
         guard !slots.contains(name) else
         {
            guard !is_named(name) else
            {
               throw RulesetError("\(where_): \(name): a slot's inputs are fixed (no \"args\")")
            }

            continue
         }

         let place = "\(where_): \(name)"

         guard RulesetLanguage.is_formula_name(name), !RulesetLanguage.FUNCTIONS.contains(name),
               !RulesetLanguage.HELPERS.contains(name) else
         {
            throw RulesetError("\(place): a named formula is a lower-case identifier that is not a function name")
         }

         let arguments = value.object?.array("args")

         guard let arguments, arguments.texts.count == arguments.count,
               Set(arguments.texts).count == arguments.count else
         {
            throw RulesetError("\(place): args must be a list of distinct input names")
         }

         found[name] = try RulesetFormula(name, value, inputs: arguments.texts, constants: constants, ranges: ranges,
                                          place)
      }

      return found
   }

   private static func read_stat_formulas(_ data: JsonObject, _ constants: [String: Int],
                                          _ ranges: [String: ValueRange],
                                          _ where_: String) throws -> OrderedMap<String, RulesetFormula>
   {
      let given = try section(data, "stat_formulas",
                              "\(where_): stat_formulas must be an object {name: formula}")
      var found: OrderedMap<String, RulesetFormula> = OrderedMap()

      for (name, value) in given.entries
      {
         guard RulesetLanguage.is_formula_name(name), !RulesetLanguage.FORMULA_SLOTS.contains(name) else
         {
            throw RulesetError("\(where_): stat formula \(JsonText.repr(name)): a lower-case identifier that is not " +
                               "a slot name")
         }

         found[name] = try RulesetFormula(name, value, inputs: RulesetLanguage.STAT_INPUTS, constants: constants,
                                          ranges: ranges, "\(where_): stat_formulas.\(name)")
      }

      return found
   }

   /// A range whose ends are whole numbers or constants' names.
   static func range(_ value: Json, _ constants: [String: Int], _ where_: String, ordered: Bool = true) throws
      -> ValueRange
   {
      guard let ends = value.array, ends.count == RulesetLanguage.RANGE_LENGTH else
      {
         throw RulesetError("\(where_): range must be [lo, hi]")
      }

      let found = try ends.items.map { end in
         guard let number = end.text.flatMap({ constants[$0] }) ?? end.integer else
         {
            if case .big = end
            {
               throw RulesetError("\(where_): range outside int32")
            }

            throw RulesetError("\(where_): range bounds are integers or constant names (\(JsonText.repr(end)))")
         }

         return number
      }

      guard !ordered || found[0] <= found[1] else
      {
         throw RulesetError("\(where_): range must be [lo, hi] with lo <= hi")
      }

      guard found[0] >= RulesetLanguage.INT32.lo, found[1] <= RulesetLanguage.INT32.hi else
      {
         throw RulesetError("\(where_): range outside int32")
      }

      return ValueRange(found[0], found[1])
   }

   // -- points -------------------------------------------------------------------------------------------------------

   /// A point's source with its battler: "passive" is the holder's.
   public static func point_source(_ value: Json, holder: String, _ where_: String) throws -> String
   {
      let sources = RulesetLanguage.POINT_SOURCES
      let own = RulesetLanguage.HOLDER_SOURCES
      let name = value.text.map { own.contains($0) ? "\(holder == "target" ? "target" : "user").\($0)" : $0 }

      guard let name, sources.contains(name) else
      {
         throw RulesetError("\(where_): unknown source \(name.map { JsonText.repr($0) } ?? JsonText.repr(value)) " +
                            "(sources: \(names(sources)); \(names(own)) mean the holder's)")
      }

      return name
   }

   private static func read_points(_ value: Json, _ constants: [String: Int],
                                   _ where_: String) throws -> OrderedMap<String, Point>
   {
      guard value.is_truthy else
      {
         return OrderedMap()
      }

      guard let given = value.object else
      {
         throw RulesetError("\(where_): points must be an object {name: point}")
      }

      guard given.count <= RulesetLanguage.MAX_POINTS else
      {
         throw RulesetError("\(where_): at most \(RulesetLanguage.MAX_POINTS) points")
      }

      var found: OrderedMap<String, Point> = OrderedMap()

      for (name, value) in given.entries
      {
         found[name] = try read_point(name, value, id: found.count, constants, "\(where_).\(name)")
      }

      return found
   }

   private static func read_point(_ name: String, _ value: Json, id: Int, _ constants: [String: Int],
                                  _ where_: String) throws -> Point
   {
      guard RulesetLanguage.is_formula_name(name) else
      {
         throw RulesetError("\(where_): a point name is a lower-case identifier")
      }

      guard let point = value.object, point.keys.allSatisfy(POINT_KEYS.contains), point.has("range") else
      {
         throw RulesetError("\(where_): a point is {\"holder\", \"sources\": [...], \"range\": [lo, hi]}")
      }

      guard !point.has("combine") else
      {
         throw RulesetError("\(where_): \"combine\" is reserved (points combine sequentially)")
      }

      guard let holder = point.get("holder", missing: "user").text, RulesetLanguage.HOLDERS.contains(holder) else
      {
         throw RulesetError("\(where_): holder must be one of \(names(RulesetLanguage.HOLDERS))")
      }

      guard let sources = point.get("sources", missing: []).array,
            sources.count <= RulesetLanguage.MAX_POINT_SOURCES else
      {
         throw RulesetError("\(where_): sources must be a list of at most \(RulesetLanguage.MAX_POINT_SOURCES)")
      }

      let resolved = try sources.items.map { try point_source($0, holder: holder, "\(where_).sources") }

      guard Set(resolved).count == resolved.count else
      {
         throw RulesetError("\(where_): a source is listed twice")
      }

      _ = try range(point["range"], constants, "\(where_).range", ordered: false)
      return Point(id: id, holder: holder, sources: resolved, range_spec: point["range"])
   }

   // -- pipelines ----------------------------------------------------------------------------------------------------

   private static func read_pipelines(_ value: Json, _ constants: [String: Int], _ points: OrderedMap<String, Point>,
                                      _ functions: [String: Int],
                                      _ where_: String) throws -> OrderedMap<String, Pipeline>
   {
      guard let given = value.is_truthy ? value.object : JsonObject() else
      {
         throw RulesetError("\(where_): pipelines must be an object {name: [steps]}")
      }

      let contracts = RulesetLanguage.PIPELINES
      let unknown = given.keys.filter { RulesetLanguage.contract($0) == nil }.sorted()

      guard unknown.isEmpty else
      {
         throw RulesetError("\(where_): unknown pipeline(s) \(names(unknown)) (pipelines: " +
                            "\(names(contracts.map(\.name))))")
      }

      let missing = contracts.filter { !given.has($0.name) && $0.default_steps == nil }.map(\.name)

      guard missing.isEmpty else
      {
         throw RulesetError("\(where_): missing pipeline(s) \(names(missing))")
      }

      return OrderedMap(try contracts.map { contract in
         let place = "\(where_).\(contract.name)"

         guard let steps = given.get(contract.name, missing: contract.default_steps ?? .null).array else
         {
            throw RulesetError("\(place): a pipeline is a list of steps")
         }

         var known = contract.inputs
         var found: [Step] = []

         for (index, step) in steps.items.enumerated()
         {
            let read = try read_step(step, contract, known, constants, points, functions, "\(place)[\(index)]")
            found.append(read)

            if !known.contains(read.variable)
            {
               known.append(read.variable)
            }
         }

         if let unset = contract.outputs.keys.first(where: { !known.contains($0) || contract.inputs.contains($0) })
         {
            throw RulesetError("\(place): needs a step that sets the output \(JsonText.repr(unset))")
         }

         return (contract.name, Pipeline(contract: contract, steps: found))
      })
   }

   private static func read_step(_ value: Json, _ contract: PipelineContract, _ known: [String],
                                 _ constants: [String: Int], _ points: OrderedMap<String, Point>,
                                 _ functions: [String: Int], _ where_: String) throws -> Step
   {
      let kinds = ["let", "point", "roll"].filter { value.object?.has($0) == true }

      guard let step = value.object, kinds.count == 1, let kind = StepKind(rawValue: kinds[0]) else
      {
         throw RulesetError("\(where_): a step is {\"let\", \"expr\", \"range\"}, {\"point\", \"on\"} or " +
                            "{\"roll\", \"span\"}")
      }

      let unknown = step.keys.filter { !STEP_KEYS[kind.rawValue]!.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw RulesetError("\(where_): unknown key(s) \(names(unknown))")
      }

      guard kind != .point else
      {
         return try read_point_step(step, contract, known, points, where_)
      }

      guard let variable = step.text(kind.rawValue), RulesetLanguage.is_formula_name(variable) else
      {
         throw RulesetError("\(where_): a variable name is a lower-case identifier")
      }

      guard !contract.inputs.contains(variable) else
      {
         throw RulesetError("\(where_): \(JsonText.repr(variable)) is an input of the pipeline")
      }

      let expression = step[kind == .assign ? "expr" : "span"]
      let tree = try ExpressionParser.parse(expression, known, { constants[$0] != nil }, where_, functions: functions)
      let range_spec: Json? = kind == .assign && step.has("range") ? step["range"] : nil as Json?

      if let range_spec
      {
         _ = try range(range_spec, constants, "\(where_).range", ordered: false)
      }

      return Step(kind: kind, variable: variable, expression: expression.text ?? "", tree: tree, point: nil,
                  range_spec: range_spec)
   }

   private static func read_point_step(_ step: JsonObject, _ contract: PipelineContract, _ known: [String],
                                       _ points: OrderedMap<String, Point>, _ where_: String) throws -> Step
   {
      guard !contract.no_points else
      {
         throw RulesetError("\(where_): \(contract.name) runs out of battle (on the lead): it has no point steps")
      }

      guard let point = step.text("point"), points.contains(point) else
      {
         throw RulesetError("\(where_): unknown point \(JsonText.repr(step["point"]))")
      }

      guard let variable = step.text("on"), known.contains(variable), !contract.inputs.contains(variable) else
      {
         throw RulesetError("\(where_): \"on\" names a variable set by an earlier let or roll (not an input)")
      }

      return Step(kind: .point, variable: variable, expression: "", tree: nil, point: point, range_spec: nil)
   }

   // -- growth -------------------------------------------------------------------------------------------------------

   /// The experience for levels 0 to `levels`: an expression in n, moved inside a range and never falling.
   public static func growth_table(_ expression: Json, _ constants: [String: Int], levels: Int, _ where_: String,
                                   range: ValueRange = ValueRange(0, RulesetLanguage.INT32.hi)) throws -> [Int]
   {
      let tree = try ExpressionParser.parse(expression, RulesetLanguage.GROWTH_INPUTS, { constants[$0] != nil }, where_)
      _ = try FormulaBounds(where_: where_, ranges: ["n": ValueRange(1, levels)], constants: constants).range(of: tree)
      var table = [0, 0]

      for level in RulesetLanguage.FIRST_GROWN_LEVEL..<max(RulesetLanguage.FIRST_GROWN_LEVEL, levels + 1)
      {
         let value = range.clamp(try FormulaRunner().run(tree, ["n": level], constants))
         table.append(max(value, table.last!))
      }

      return table
   }
}
