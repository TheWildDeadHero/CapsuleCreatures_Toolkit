/// A way to combine creatures: what it takes, what it gives, and what comes along (parts of the engine's
/// tools/battlec/combine.py).
public struct CombineMethod
{
   public static let DELIVERIES = ["immediate", "egg"]
   public static let HELD_KEY = "held_items"
   public static let HELD_ITEMS = ["lost", "bag", "result"]
   static let HELD_ROLE = "held_item"
   public static let MAX_QUANTITY = BattleChecks.NONE16
   public static let MAX_SLOT_ITEMS = 32
   public static let ANY_MATCHER = "any"
   public static let MOMENTS = ["unfit", "incompatible", "refused", "no_room", "combined", "not_enough"]
   public static let DEFAULT_LEVEL = "1"
   public static let MAX_RULES = 32
   public static let DEFAULT_CYCLE_STEPS = 256
   public static let MAX_CYCLE_STEPS = BattleChecks.U16_MAX
   private static let FLAGS = (fill: 1, allow_eggs: 2, push: 4, from_boxes: 8)
   private static let VALUE_KEYS: Set = ["value"]

   /// What a slot takes and what happens to it.
   public struct Take
   {
      public let kind: String
      public internal(set) var items: [Int] = []
      public internal(set) var any = false
      public let afterwards: String
      public internal(set) var quantity = CombineExpressions.NO_EXPR

      var is_item: Bool { kind == CombineRecord.ITEM_KEY }
   }

   public let name: String
   public let label: String
   public let label_text: [Int]
   public let kind: String
   public let min: Int
   public let max: Int
   public let roles: [String]
   public let records: [Int?]

   /// The condition of each slot, by number and text.
   public let slots: [Int]
   public let requires: [String?]

   public let takes: [Take]
   public let held_items: String
   public let odds: Int
   public let fee: Int
   public let level: Int
   public let tables: OrderedMap<String, CombineTable>
   public let rules: [CombineRule]
   public let afterwards: String
   public let result_chooser: String
   public let delivery: String
   public let allow_eggs: Bool
   public let from_boxes: Bool
   public let moves: CombineMoves
   public let lists: [CombineList]
   public let flags: Int
   public let cycle_steps: Int
   public let messages: [Int]
   public let message_keys: OrderedMap<String, String>

   /// A table by the number a rule has for it.
   func table(_ index: Int) -> CombineTable { tables.values[index] }

   /// Whether it gathers results to choose from.
   public var offers: Bool { result_chooser != CombineRecord.RESULT_CHOOSERS[0] }

   /// What reading a method changes and uses.
   struct Reader
   {
      let content: CombineScope.Content
      let layout: RecordLayout
      let stats: [BattleStats.Stat]
      let messages: [String?]
      let texts: BattleTexts

      /// What a growth condition reads, and a condition over one creature.
      let when: WhenScope
      let record: WhenScope

      var growth: BattleGrowth
      var expressions = CombineExpressions()

      /// Reads a condition over one creature; it joins the growth conditions.
      mutating func condition(_ text: Json, owner: String, _ where_: String) throws -> Int
      {
         var rule = try GrowthRules.rule(text, on: [.string(FieldRules.LEAD_TRIGGER)], record, where_)
         rule.owner = owner
         growth.rules.append(rule)

         guard growth.rules.count <= GrowthRules.MAX_RULES else
         {
            throw ManifestError("\(where_): more than \(GrowthRules.MAX_RULES) conditions in all")
         }

         return growth.rules.count - 1
      }

      /// An item's number, from 1 on.
      func item(_ value: Json, _ where_: String) throws -> Int
      {
         guard let index = value.text.flatMap(content.items.firstIndex) else
         {
            throw ManifestError("\(where_): \(JsonText.repr(value)) is not an item")
         }

         return index + 1
      }
   }

   private static func choice(_ given: JsonObject, _ key: String, _ options: [String],
                              _ where_: String) throws -> String
   {
      guard let found = given.get(key, missing: .string(options[0])).text, options.contains(found) else
      {
         throw ManifestError("\(where_).\(key): one of \(BattleChecks.listed(options))")
      }

      return found
   }

   init(_ record: CombineRecord, _ reader: inout Reader, _ where_: String) throws
   {
      let source = record.source
      var scope = try CombineScope(roles: record.roles, records: record.records, fewest: record.min, reader.when,
                                   record: reader.record, reader.content, where_)
      let after = try CombineMethod.choice(source, "afterwards", CombineRecord.AFTERWARDS, where_)
      var takes = try record.slots.enumerated().map {
         try CombineMethod.take($1, after, reader, "\(where_).inputs.slots[\($0)]")
      }

      slots = try record.slots.enumerated().map { index, slot in
         guard !slot["requires"].is_null else
         {
            return CombineExpressions.NO_EXPR
         }

         let owner = "\(CombineRecord.COMBINE_KEY):\(record.name).\(record.roles[index])"
         return try reader.condition(slot["requires"], owner: owner, "\(where_).inputs.slots[\(index)].requires")
      }

      for (index, slot) in record.slots.enumerated()
      {
         let owner = "\(record.name) \(record.roles[index]) quantity"
         let place = "\(where_).inputs.slots[\(index)].\(CombineRecord.QUANTITY_KEY)"
         let is_one = slot.integer(CombineRecord.QUANTITY_KEY) == 1
         takes[index].quantity = try CombineMethod.number(is_one ? .null : slot[CombineRecord.QUANTITY_KEY],
                                                          CombineMethod.MAX_QUANTITY, scope, .base, &reader, owner,
                                                          place)
      }

      held_items = try CombineMethod.held(source, record.kind, reader.layout, "\(where_).\(CombineMethod.HELD_KEY)")
      odds = try CombineMethod.value(source["odds"], scope, .base, &reader, "\(record.name) odds", "\(where_).odds")
      fee = try CombineMethod.value(source["fee"], scope, .fee, &reader, "\(record.name) fee", "\(where_).fee")
      level = try reader.expressions.add(source.get("level", missing: .string(CombineMethod.DEFAULT_LEVEL)), scope,
                                         .level, owner: "\(record.name) level", "\(where_).level")
      tables = try CombineTable.tables(source["tables"], record, reader.content, "\(where_).tables")

      guard let results = source.get("results", missing: []).array,
            (1...CombineMethod.MAX_RULES).contains(results.count) else
      {
         throw ManifestError("\(where_).results: 1 to \(CombineMethod.MAX_RULES) result rules")
      }

      result_chooser = try CombineMethod.choice(source, CombineRecord.RESULT_CHOOSER_KEY,
                                                CombineRecord.RESULT_CHOOSERS, where_)
      let context = CombineRule.Context(record: record, scope: scope, tables: tables,
                                        offers: result_chooser != CombineRecord.RESULT_CHOOSERS[0])
      rules = try results.items.enumerated().map {
         try CombineRule($1, context, &reader, owner: "\(record.name) rule \($0)", "\(where_).results[\($0)]")
      }

      delivery = try CombineMethod.choice(source, "delivery", CombineMethod.DELIVERIES, where_)
      allow_eggs = try BattleChecks.flag(source, "allow_eggs", false, where_)

      guard !source.has("cycle_steps") || delivery == "egg" else
      {
         throw ManifestError("\(where_).cycle_steps: only a method delivering eggs counts egg cycles")
      }

      let cycle = try BattleChecks.integer(source.get("cycle_steps", missing: .int(CombineMethod.DEFAULT_CYCLE_STEPS)),
                                           1, CombineMethod.MAX_CYCLE_STEPS, "\(where_).cycle_steps")
      cycle_steps = delivery == "egg" ? cycle : 0
      moves = try CombineMoves(source["moves"], record, move_slots: reader.layout.move_slots, "\(where_).moves")
      lists = try CombineList.lists(source["lists"], record, &scope, &reader, "\(where_).lists")
      from_boxes = try BattleChecks.flag(source, CombineRecord.FROM_BOXES_KEY, false, where_)

      guard !from_boxes || record.kind == CombineRecord.IMMEDIATE else
      {
         throw ManifestError("\(where_).\(CombineRecord.FROM_BOXES_KEY): a nursery method takes the records left in " +
                             "its nursery")
      }

      let bits = CombineMethod.FLAGS
      flags = (moves.fill ? bits.fill : 0) | (allow_eggs ? bits.allow_eggs : 0) | (moves.push ? bits.push : 0) |
              (from_boxes ? bits.from_boxes : 0)
      label_text = try reader.texts.text(.string(record.label), "\(where_).label")

      let named = try BattleChecks.keys(source["messages"].is_null ? .object(JsonObject()) : source["messages"],
                                        Set(CombineMethod.MOMENTS), "\(where_).messages")
      messages = try CombineMethod.MOMENTS.map {
         try FieldRules.message(named[$0], reader.messages, "\(where_).messages.\($0)")
      }
      message_keys = OrderedMap(named.entries.compactMap { key, value in value.text.map { (key, $0) } })

      (name, label, kind, min, max) = (record.name, record.label, record.kind, record.min, record.max)
      (roles, records) = (record.roles, record.records)
      requires = record.slots.map { $0.text("requires") }
      self.takes = takes
      afterwards = after
   }

   private static func take(_ slot: JsonObject, _ after: String, _ reader: Reader, _ where_: String) throws -> Take
   {
      let is_item = slot.has(CombineRecord.ITEM_KEY)
      var made = Take(kind: is_item ? CombineRecord.ITEM_KEY : "record", afterwards: slot.text("afterwards") ?? after)

      guard is_item else
      {
         return made
      }

      let given = slot[CombineRecord.ITEM_KEY]

      guard given.text != ANY_MATCHER || reader.content.items.contains(ANY_MATCHER) else
      {
         made.any = true
         return made
      }

      let names = given.array?.items ?? [given]

      guard (1...MAX_SLOT_ITEMS).contains(names.count), Set(names.map(\.words)).count == names.count else
      {
         throw ManifestError("\(where_).\(CombineRecord.ITEM_KEY): an item, a list of 1 to \(MAX_SLOT_ITEMS) " +
                             "different items or '\(ANY_MATCHER)'")
      }

      made.items = try names.map { try reader.item($0, "\(where_).\(CombineRecord.ITEM_KEY)") }
      return made
   }

   /// An expression, or a plain number that stands for itself; null is none.
   static func number(_ value: Json, _ most: Int, _ scope: CombineScope, _ use: CombineScope.Use,
                      _ reader: inout Reader, _ owner: String, _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return CombineExpressions.NO_EXPR
      }

      let text = value.text == nil ? .string(String(try BattleChecks.integer(value, 1, most, where_))) : value
      return try reader.expressions.add(text, scope, use, owner: owner, where_)
   }

   private static func value(_ value: Json, _ scope: CombineScope, _ use: CombineScope.Use, _ reader: inout Reader,
                             _ owner: String, _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return CombineExpressions.NO_EXPR
      }

      let given = try BattleChecks.keys(value, VALUE_KEYS, where_)
      return try reader.expressions.add(given["value"], scope, use, owner: owner, "\(where_).value")
   }

   private static func held(_ source: JsonObject, _ kind: String, _ layout: RecordLayout,
                            _ where_: String) throws -> String
   {
      guard let held = source.get(HELD_KEY, missing: .string(HELD_ITEMS[0])).text, HELD_ITEMS.contains(held) else
      {
         throw ManifestError("\(where_): one of \(BattleChecks.listed(HELD_ITEMS))")
      }

      guard held == HELD_ITEMS[0] || kind == CombineRecord.IMMEDIATE else
      {
         throw ManifestError("\(where_): a nursery has no bag at hand; only '\(HELD_ITEMS[0])'")
      }

      guard held == HELD_ITEMS[0] || layout.roles.contains(HELD_ROLE) else
      {
         throw ManifestError("\(where_): the monster layout has no \(HELD_ROLE) role")
      }

      return held
   }
}
