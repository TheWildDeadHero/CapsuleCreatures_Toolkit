/// A rule of a way to combine creatures: which result it gives, and when.
public struct CombineRule
{
   public static let RULE_KINDS = ["recipe", "table", "expression"]
   public static let PICK_CHOICES = ["first", "last", "random", "every"]
   public static let EVERY = "every"
   public static let PICK_ELSE = ["none", "first", "last"]
   public static let ORDER_INDEX = "index"
   public static let MATCHER_KINDS = ["species", "field", "type", "any", "when", "item"]
   public static let DEFAULT_OUT_OF = 100
   public static let MAX_OUT_OF = BattleChecks.NONE16
   public static let MAX_WEIGHT = BattleChecks.NONE16
   private static let KEYS: Set = ["recipe", "result", "table", "pick", "expression", "when", "chance", "weight"]
   private static let CHANCE_KEYS: Set = ["value", "out_of"]
   private static let PICK_KEYS: Set = ["where", "order", "choose", "else"]

   /// What an input of a recipe must be.
   public struct Matcher: Equatable
   {
      public let kind: Int
      public var field = BattleChecks.NONE8
      public let value: Int

      init(_ kind: String, _ value: Int, field: Int = BattleChecks.NONE8)
      {
         self.kind = MATCHER_KINDS.firstIndex(of: kind)!
         self.value = value
         self.field = field
      }
   }

   /// How a table's group gives one species.
   public struct Pick
   {
      public let `where`: Int
      public let order: Int
      public let order_name: String
      public let choose: String
      public let `else`: String
   }

   public let kind: String

   /// The expressions of its condition, its result, its chance and its weight.
   public private(set) var when = CombineExpressions.NO_EXPR
   public private(set) var expr = CombineExpressions.NO_EXPR
   public let chance: Int
   public let out_of: Int
   public let weight: Int

   public private(set) var matchers: [Matcher] = []
   public private(set) var result = BattleChecks.NONE16
   public private(set) var result_name: String?
   public private(set) var table: Int?
   public private(set) var table_name: String?
   public private(set) var pick: Pick?

   /// What the rules of a method share.
   struct Context
   {
      let record: CombineRecord
      let scope: CombineScope
      let tables: OrderedMap<String, CombineTable>
      let offers: Bool
   }

   init(_ value: Json, _ context: Context, _ reader: inout CombineMethod.Reader, owner: String,
        _ where_: String) throws
   {
      let entry = try BattleChecks.keys(value, CombineRule.KEYS, where_)
      let kinds = CombineRule.RULE_KINDS.filter(entry.has)

      guard kinds.count == 1 else
      {
         throw ManifestError("\(where_): one of recipe (with result), table (with pick) or expression")
      }

      kind = kinds[0]

      if entry.has("when")
      {
         when = try reader.expressions.add(entry["when"], context.scope, owner: "\(owner) when", "\(where_).when")
      }

      (chance, out_of) = try CombineRule.chance(entry["chance"], context.scope, &reader, "\(owner) chance",
                                                "\(where_).chance")
      let first = CombineRecord.RESULT_CHOOSERS[0]
      let chooser = CombineRecord.RESULT_CHOOSER_KEY

      guard !entry.has("weight") || context.offers else
      {
         throw ManifestError("\(where_).weight: only a method whose \(chooser) is not '\(first)' weighs its results")
      }

      weight = try CombineMethod.number(entry["weight"], CombineRule.MAX_WEIGHT, context.scope, .fee, &reader,
                                        "\(owner) weight", "\(where_).weight")

      switch kind
      {
         case "recipe":
            try read_recipe(entry, context.record, &reader, "\(CombineRecord.COMBINE_KEY):\(owner)", where_)

         case "table":
            guard let name = entry.text("table"), let index = context.tables.keys.firstIndex(of: name) else
            {
               let known = context.tables.is_empty ? "none" : BattleChecks.listed(context.tables.keys)
               throw ManifestError("\(where_).table: one of the method's tables (\(known))")
            }

            let pick = try CombineRule.pick(entry["pick"], context.scope, &reader, "\(owner) pick", "\(where_).pick")

            guard pick.choose != CombineRule.EVERY || context.offers else
            {
               throw ManifestError("\(where_).pick.choose: '\(CombineRule.EVERY)' needs a method whose \(chooser) is " +
                                   "not '\(first)'")
            }

            (table, table_name, self.pick) = (index, name, pick)

         default:
            expr = try reader.expressions.add(entry["expression"], context.scope, owner: "\(owner) expression",
                                              "\(where_).expression")
      }

      guard kind == "recipe" || !entry.has("result") else
      {
         throw ManifestError("\(where_).result: only a recipe names its result")
      }

      guard kind == "table" || !entry.has("pick") else
      {
         throw ManifestError("\(where_).pick: only a table rule picks")
      }
   }

   private mutating func read_recipe(_ entry: JsonObject, _ record: CombineRecord,
                                     _ reader: inout CombineMethod.Reader, _ owner: String, _ where_: String) throws
   {
      guard let recipe = entry.array("recipe"), (record.min...record.max).contains(recipe.count) else
      {
         throw ManifestError("\(where_).recipe: \(record.min) to \(record.max) matchers (one per input)")
      }

      matchers = try recipe.items.enumerated().map {
         try CombineRule.matcher($1, &reader, owner, "\(where_).recipe[\($0)]")
      }

      guard let index = reader.content.species.firstIndex(where: { $0.name == entry.text("result") }) else
      {
         throw ManifestError("\(where_).result: a species")
      }

      result = index
      result_name = entry.text("result")
   }

   private static func matcher(_ value: Json, _ reader: inout CombineMethod.Reader, _ owner: String,
                               _ where_: String) throws -> Matcher
   {
      let content = reader.content
      let any = CombineMethod.ANY_MATCHER

      if let name = value.text
      {
         if let index = content.species.firstIndex(where: { $0.name == name })
         {
            return Matcher("species", index)
         }

         guard name == any else
         {
            throw ManifestError("\(where_): \(JsonText.repr(name)) is not a species")
         }

         return Matcher(any, 0)
      }

      guard let entry = value.object, entry.count == 1 else
      {
         throw ManifestError("\(where_): a species name, '\(any)', {FIELD: VALUE}, {\"type\": TYPE}, {\"item\": " +
                             "ITEM} or {\"when\": EXPR}")
      }

      let (key, wanted) = (entry.keys[0], entry[entry.keys[0]])
      let field = content.fields.firstIndex { $0.name == key }

      if key == "when" && field == nil
      {
         guard let text = wanted.text, !text.is_blank else
         {
            throw ManifestError("\(where_).when: an expression over the input's record")
         }

         return Matcher(key, try reader.condition(wanted, owner: owner, "\(where_).when"))
      }

      if key == CombineRecord.ITEM_KEY && field == nil
      {
         return Matcher(key, try reader.item(wanted, "\(where_).\(key)"))
      }

      if key == CombineTable.TYPE_KEY
      {
         return Matcher(key, try CombineTable.group(wanted, key, content, where_))
      }

      guard let field else
      {
         let known = content.fields.isEmpty ? "none declared" : BattleChecks.listed(content.fields.map(\.name))
         throw ManifestError("\(where_): \(JsonText.repr(key)) is not a species field (\(known))")
      }

      return Matcher("field", try CombineTable.group(wanted, key, content, where_), field: field)
   }

   private static func pick(_ value: Json, _ scope: CombineScope, _ reader: inout CombineMethod.Reader,
                            _ owner: String, _ where_: String) throws -> Pick
   {
      let whole: Json = value.is_null ? .object(JsonObject()) : value.text == nil ? value : ["where": value]
      let given = try BattleChecks.keys(whole, PICK_KEYS, where_)
      let condition = given["where"].is_null ? CombineExpressions.NO_EXPR
                                             : try reader.expressions.add(given["where"], scope, .pick, owner: owner,
                                                                          "\(where_).where")
      let fields = reader.content.fields.map(\.name)

      guard let order = given.get("order", missing: .string(ORDER_INDEX)).text,
            order == ORDER_INDEX || fields.contains(order) else
      {
         throw ManifestError("\(where_).order: '\(ORDER_INDEX)' or a species field " +
                             "(\(fields.isEmpty ? "none" : BattleChecks.listed(fields)))")
      }

      let choice = { (key: String, options: [String]) in
         guard let found = given.get(key, missing: .string(options[0])).text, options.contains(found) else
         {
            throw ManifestError("\(where_).\(key): one of \(BattleChecks.listed(options))")
         }

         return found
      }

      let choose = try choice("choose", PICK_CHOICES)
      let other = try choice("else", PICK_ELSE)
      let number = order == ORDER_INDEX ? BattleChecks.NONE8 : fields.firstIndex(of: order)!
      return Pick(where: condition, order: number, order_name: order, choose: choose, else: other)
   }

   private static func chance(_ value: Json, _ scope: CombineScope, _ reader: inout CombineMethod.Reader,
                              _ owner: String, _ where_: String) throws -> (Int, Int)
   {
      guard !value.is_null else
      {
         return (CombineExpressions.NO_EXPR, 1)
      }

      let given = try BattleChecks.keys(value, CHANCE_KEYS, where_)
      let out_of = try BattleChecks.integer(given.get("out_of", missing: .int(DEFAULT_OUT_OF)), 1, MAX_OUT_OF,
                                            "\(where_).out_of")
      return (try reader.expressions.add(given["value"], scope, owner: owner, "\(where_).value"), out_of)
   }
}
