/// The names, inputs and kinds of the ways to combine creatures, before their rules are read (parts of the engine's
/// tools/battlec/combine.py).
public struct CombineRecord
{
   public static let COMBINE_KEY = "combine_methods"
   public static let KINDS = ["nursery", "immediate"]
   public static let IMMEDIATE = "immediate"

   /// What happens to the inputs; a slot has one choice more.
   public static let AFTERWARDS = ["kept", "consumed"]
   public static let SLOT_AFTERWARDS = AFTERWARDS + ["changed"]
   public static let ITEM_KEY = "item"
   public static let QUANTITY_KEY = "quantity"
   public static let RESULT_CHOOSER_KEY = "result_chooser"
   public static let RESULT_CHOOSERS = ["first", "player", "random", "best"]
   public static let FROM_BOXES_KEY = "from_boxes"
   public static let MAX_METHODS = RulesetLanguage.MAX_COMBINE_METHODS
   public static let MIN_INPUTS = 1
   public static let DEFAULT_COUNT = 2
   public static let MAX_LABEL_CHARS = 16

   /// Names no slot may take.
   public static let RESERVED_ROLES = Set(CombineScope.AGGREGATES + FieldActions.GAME_REF_KINDS +
                                          [CombineScope.COUNT_INPUT, CombineScope.CANDIDATE, CombineScope.RESULT, "sp",
                                           "type"])

   private static let KEYS: Set = ["name", "label", "kind", "inputs", "odds", "fee", "tables", "results", "level",
                                   "moves", "afterwards", "held_items", "delivery", "allow_eggs", "from_boxes",
                                   "messages", "cycle_steps", "result_chooser", "lists"]
   private static let INPUT_KEYS: Set = ["count", "slots"]
   private static let SLOT_KEYS: Set = ["role", "requires", "item", "quantity", "afterwards"]

   public let name: String
   public let label: String
   public let kind: String

   /// Fewest and most inputs.
   public let min: Int
   public let max: Int

   /// The slots' names.
   public let roles: [String]

   /// Each slot's place among the creatures; nil is an item's slot.
   public let records: [Int?]

   /// Whether the player chooses among the results.
   public let offers: Bool
   public let from_boxes: Bool

   /// The slots and the method as the manifest gives them.
   let slots: [JsonObject]
   let source: JsonObject

   /// The places of the creatures by the slots' names.
   var places: OrderedMap<String, Int>
   {
      return OrderedMap(zip(roles, records).compactMap { role, place in place.map { (role, $0) } })
   }

   /// Reads the methods.
   static func records(_ value: Json, max_inputs: Int, _ where_: String) throws -> [CombineRecord]
   {
      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= MAX_METHODS else
      {
         throw ManifestError("\(where_): \(COMBINE_KEY) must be a list of at most \(MAX_METHODS) methods")
      }

      var found: [CombineRecord] = []

      for (index, value) in entries.items.enumerated()
      {
         found.append(try CombineRecord(value, found.map(\.name), max_inputs, "\(where_): \(COMBINE_KEY)[\(index)]"))
      }

      return found
   }

   private init(_ value: Json, _ before: [String], _ max_inputs: Int, _ where_: String) throws
   {
      let entry = try BattleChecks.keys(value, CombineRecord.KEYS, where_)
      name = try FieldRules.own_name(entry, before, where_)
      label = try FieldRules.label(entry, name, where_)

      guard let kind = entry.get("kind", missing: .string(CombineRecord.IMMEDIATE)).text,
            CombineRecord.KINDS.contains(kind) else
      {
         throw ManifestError("\(where_).kind: one of \(BattleChecks.listed(CombineRecord.KINDS))")
      }

      let inputs = try BattleChecks.keys(entry["inputs"], CombineRecord.INPUT_KEYS, "\(where_).inputs")
      let count = inputs.get("count", missing: .int(CombineRecord.DEFAULT_COUNT))
      let ends = count.integer.map { [$0, $0] } ??
                 count.array.flatMap { $0.integers.count == $0.count ? $0.integers : nil }

      guard let ends, ends.count == BattleChecks.PAIR, CombineRecord.MIN_INPUTS <= ends[0], ends[0] <= ends[1],
            ends[1] <= max_inputs else
      {
         throw ManifestError("\(where_).inputs.count: N or [min, max], \(CombineRecord.MIN_INPUTS) to \(max_inputs) " +
                             "(the platform's max_combine_inputs)")
      }

      guard let slots = inputs.array("slots"), slots.count == ends[1] else
      {
         throw ManifestError("\(where_).inputs.slots: one slot per input (\(ends[1]))")
      }

      var roles: [String] = []
      var records: [Int?] = []

      for (index, value) in slots.items.enumerated()
      {
         let slot = try CombineRecord.slot(value, roles, kind, "\(where_).inputs.slots[\(index)]")
         roles.append(slot.text("role")!)
         records.append(slot.has(CombineRecord.ITEM_KEY) ? nil : records.count { $0 != nil })
      }

      self.kind = kind
      (min, max) = (ends[0], ends[1])
      self.roles = roles
      self.records = records
      offers = entry.text(CombineRecord.RESULT_CHOOSER_KEY) == "player"
      from_boxes = entry[CombineRecord.FROM_BOXES_KEY].flag ?? false
      self.slots = slots.objects
      source = entry
   }

   private static func slot(_ value: Json, _ before: [String], _ kind: String, _ where_: String) throws -> JsonObject
   {
      let slot = try BattleChecks.keys(value, SLOT_KEYS, where_)

      guard let role = slot.text("role"), BattleChecks.is_lower_name(role), !before.contains(role),
            !RESERVED_ROLES.contains(role) else
      {
         throw ManifestError("\(where_).role: a name of its own (a lower-case identifier; not " +
                             "\(BattleChecks.listed(RESERVED_ROLES.sorted())))")
      }

      guard slot["requires"].is_null || slot.text("requires")?.is_blank == false else
      {
         throw ManifestError("\(where_).requires: an expression over the input's record (or leave it out)")
      }

      let is_item = slot.has(ITEM_KEY)
      let choices = is_item ? AFTERWARDS : SLOT_AFTERWARDS

      guard choices.contains(slot.get("afterwards", missing: .string(AFTERWARDS[0])).text ?? "") else
      {
         throw ManifestError("\(where_).afterwards: one of \(BattleChecks.listed(choices))")
      }

      guard is_item || !slot.has(QUANTITY_KEY) else
      {
         throw ManifestError("\(where_).\(QUANTITY_KEY): only an item slot takes a quantity")
      }

      guard !is_item || slot["requires"].is_null else
      {
         throw ManifestError("\(where_).requires: an item has no record (a slot's \(ITEM_KEY) says which items it " +
                             "takes)")
      }

      guard !is_item || kind == IMMEDIATE else
      {
         throw ManifestError("\(where_).\(ITEM_KEY): a nursery holds records only")
      }

      return slot
   }

   /// The words an item slot's messages may use, by message.
   static func message_args(_ methods: [CombineRecord]) -> [String: Set<String>]
   {
      let keys = methods.filter { $0.records.contains(nil) }
                        .flatMap { $0.source.child("messages")?.entries.map(\.1) ?? [] }
      return Dictionary(keys.compactMap(\.text).map { ($0, [ITEM_KEY]) }) { $1 }
   }

   /// The fewest creatures a combination of these methods is given.
   static func fewest_records(_ methods: [CombineRecord]) -> Int
   {
      return Swift.max(1, methods.map { method in method.records.prefix(method.min).count { $0 != nil } }
                          .min().map { Swift.min(DEFAULT_COUNT, $0) } ?? DEFAULT_COUNT)
   }

   /// Every expression of the methods in a fixed order; the flags and variables they read are numbered by it.
   static func expression_texts(_ value: Json) -> [String]
   {
      return (value.array?.items ?? []).flatMap(expressions).compactMap(\.text)
   }

   private static func expressions(_ value: Json) -> [Json]
   {
      guard let method = value.object else
      {
         return []
      }

      let slots = method.child("inputs")?.objects("slots") ?? []
      let own = [method.child("odds")?["value"], method.child("fee")?["value"], method["level"]].compactMap { $0 }
      let rules = method.objects("results").flatMap { rule -> [Json] in
         let recipe = rule.objects("recipe").map { $0["when"] }
         let pick = rule.text("pick") == nil ? rule.child("pick")?["where"] ?? .null : rule["pick"]
         return [rule["when"], rule.child("chance")?["value"] ?? .null, rule["weight"]] + recipe +
                [pick, rule["expression"]]
      }

      return slots.flatMap { [$0["requires"], $0[QUANTITY_KEY]] } + own + rules +
             method.objects("lists").map { $0["amount"] }
   }

   /// The slots' names the effect code may use for a creature; nil when two methods give one name different places.
   static func slot_roles(_ methods: [CombineRecord]) -> OrderedMap<String, Int?>
   {
      return slot_roles(places: methods.map(\.places))
   }

   static func slot_roles(places: [OrderedMap<String, Int>]) -> OrderedMap<String, Int?>
   {
      return shared(places.flatMap { Array($0.entries) })
   }

   /// The slots' names with their method's before them.
   static func qualified_roles(_ methods: [CombineRecord]) -> OrderedMap<String, Int>
   {
      return OrderedMap(methods.flatMap { method in method.places.entries.map { ("\(method.name).\($0)", $1) } })
   }

   /// The item slots' names the effect code may use, alone and with their method's name.
   static func item_roles(_ methods: [CombineRecord]) -> OrderedMap<String, Int?>
   {
      return item_roles(slots: methods.flatMap { method in
         method.roles.enumerated().filter { method.records[$0.offset] == nil }.map { (method.name, $1, $0) }
      })
   }

   /// - Parameter slots: The items' slots: their method, name and place.
   static func item_roles(slots: [(String, String, Int)]) -> OrderedMap<String, Int?>
   {
      var found = shared(slots.map { ($1, $2) })

      for (method, role, index) in slots
      {
         found["\(method).\(role)"] = .some(index)
      }

      return found
   }

   private static func shared(_ entries: [(String, Int)]) -> OrderedMap<String, Int?>
   {
      var found: OrderedMap<String, Int?> = OrderedMap()

      for (role, place) in entries
      {
         let known = found[role]
         found[role] = .some(known == nil || known! == place ? place : nil)
      }

      return found
   }
}
