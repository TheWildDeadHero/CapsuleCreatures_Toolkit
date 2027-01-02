/// The ways to combine creatures (Structure > Combination): the methods and what each one has once. Changes run inside
/// `BattleProject.edit`; the engine's words refuse one that leaves the battle data broken.
public enum CombineEdits
{
   static let KEY = CombineRecord.COMBINE_KEY
   private static let RENAME_LABEL = "Rename combination method"
   private static let RESULTS_KEY = "results"
   private static let VALUE_KEY = "value"
   private static let IN_SCRIPTS = GameScripts.Statement(word: "combine", kinds: ["open", "run", "preview", "status",
                                                                                  "fee", "options", "option"])

   /// The subject of the inputs in effect code, and the effect compiler's list of the item slots.
   private static let INPUT_SUBJECT = "input."
   private static let ITEM_ROLES = "combine_items"

   /// What a new method's inputs are called; more are in2, in3 and so on.
   private static let FIRST_ROLES = ["first", "second"]
   private static let ROLE_PREFIX = "in"

   public static let DEFAULT_COUNT = CombineRecord.DEFAULT_COUNT
   public static let KINDS = CombineRecord.KINDS
   public static let DELIVERIES = CombineMethod.DELIVERIES
   public static let AFTERWARDS = CombineRecord.AFTERWARDS
   public static let HELD_ITEMS = CombineMethod.HELD_ITEMS
   public static let RESULT_CHOOSERS = CombineRecord.RESULT_CHOOSERS
   public static let MOMENTS = CombineMethod.MOMENTS

   static let RECORDS = NamedRecords(key: KEY, singular: "combination method", known_as: "methods",
                                     most: CombineRecord.MAX_METHODS) { _ in }

   /// The most of everything.
   public struct Limits
   {
      public let methods = CombineRecord.MAX_METHODS
      public let rules = CombineMethod.MAX_RULES
      public let tables = CombineTable.MAX_TABLES
      public let cells = CombineTable.MAX_CELLS
      public let sources = CombineMoves.MAX_SOURCES
      public let candidates = CombineMoves.MAX_CANDIDATES
      public let label = CombineRecord.MAX_LABEL_CHARS

      /// The most creatures of the console, and the fewest.
      public let inputs: Int
      public let min_inputs = CombineRecord.MIN_INPUTS
      public let combine_moves = CombineMoves.MAX_COMBINE_MOVES
      public let options = CombinePreview.MAX_OPTIONS
      public let weight = CombineRule.MAX_WEIGHT
      public let lists = CombineList.MAX_LISTS
   }

   /// A method with the engine's values for what it leaves out.
   public struct Row
   {
      public let index: Int
      public let name: String
      public let label: String
      public let kind: String

      /// Fewest and most inputs.
      public let min: Int
      public let max: Int

      /// What the slots are called.
      public let roles: [String]

      /// Where the result goes, and what happens to the inputs and to what they hold.
      public let delivery: String
      public let afterwards: String
      public let held_items: String

      /// How many result rules it has, and its tables' names.
      public let rules: Int
      public let tables: [String]

      /// The effect code that names it.
      public let users: [String]
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// - Parameter platform: the console; the engine's own without it.
   public static func limits(platform: String? = nil) throws -> Limits
   {
      return Limits(inputs: try RecordEdits.limits(platform ?? BattlePlatform.DEFAULT_PLATFORM).max_combine_inputs)
   }

   public static func methods(_ project: BattleProject) -> [JsonObject] { RECORDS.records(project) }
   public static func names(_ project: BattleProject) -> [String] { RECORDS.names(project) }
   public static func method(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      return try RECORDS.record(project, name)
   }

   /// The fewest and the most inputs a method takes.
   public static func count(of method: JsonObject) -> (min: Int, max: Int)
   {
      let given = method.child("inputs")?["count"]

      if let count = given?.integer
      {
         return (count, count)
      }

      guard let ends = given?.array?.integers, ends.count == BattleChecks.PAIR, given?.array?.count == ends.count else
      {
         return (DEFAULT_COUNT, DEFAULT_COUNT)
      }

      return (ends[0], ends[1])
   }

   public static func slots(of method: JsonObject) -> [JsonObject] { ExpressionPlaces.slots(of: method) }
   public static func roles(of method: JsonObject) -> [String] { ExpressionPlaces.roles(of: method) }

   /// The names of the slots that take a creature.
   public static func record_roles(of method: JsonObject) -> [String]
   {
      return slots(of: method).filter { !CombineSlotEdits.is_item($0) }.map { $0.get("role", missing: "").words }
   }

   /// The names of the slots of a method; what follows them needs the record itself.
   static func rules(of method: JsonObject) -> [JsonObject] { method.objects(RESULTS_KEY) }

   /// Who picks among a method's results.
   public static func result_chooser(of method: JsonObject) -> String
   {
      return method.get(CombineRecord.RESULT_CHOOSER_KEY, missing: .string(RESULT_CHOOSERS[0])).words
   }

   /// Whether a method offers every result whose rule matches; else the first one gives the result.
   public static func offers_results(_ method: JsonObject) -> Bool { result_chooser(of: method) != RESULT_CHOOSERS[0] }

   /// Whether inputs may come out of the storage boxes.
   public static func takes_from_boxes(_ method: JsonObject) -> Bool
   {
      return method[CombineRecord.FROM_BOXES_KEY].flag == true
   }

   public static func rows(_ project: BattleProject) throws -> [Row]
   {
      return try methods(project).enumerated().map { index, method in
         let name = method.text(NamedRecords.NAME_KEY)!
         let count = count(of: method)
         let text = { (key: String, own: String) in method.get(key, missing: .string(own)).words }

         return Row(index: index, name: name, label: text("label", name), kind: text("kind", CombineRecord.IMMEDIATE),
                    min: count.min, max: count.max, roles: roles(of: method),
                    delivery: text("delivery", DELIVERIES[0]), afterwards: text("afterwards", AFTERWARDS[0]),
                    held_items: text(CombineMethod.HELD_KEY, HELD_ITEMS[0]), rules: rules(of: method).count,
                    tables: CombineTableEdits.tables(of: method).map(\.name), users: try RECORDS.users(project, name))
      }
   }

   /// The game's scripts that name a method.
   public static func script_users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      return try GameScripts.users(project, IN_SCRIPTS, name)
   }

   // -- the methods --------------------------------------------------------------------------------------------------

   static func new_roles(_ count: Int) -> [String]
   {
      return (0..<count).map { FIRST_ROLES.indices.contains($0) ? FIRST_ROLES[$0] : "\(ROLE_PREFIX)\($0)" }
   }

   /// A slot's name nothing has yet, for a method of some inputs.
   static func free_role(_ taken: [String], count: Int) -> String
   {
      let first = new_roles(count).first { !taken.contains($0) }
      return first ?? (1...).lazy.map { "\(ROLE_PREFIX)\($0)" }.first { !taken.contains($0) }!
   }

   static func check_count(_ least: Int, _ most: Int) throws
   {
      let limits = try limits()

      guard limits.min_inputs <= least, least <= most, most <= limits.inputs else
      {
         throw DocumentError("inputs: \(limits.min_inputs) <= min <= max <= \(limits.inputs) (got \(least), \(most))")
      }
   }

   /// Adds a method that gives the first input's species at once, to edit from.
   public static func add(_ project: BattleProject, _ given: String, count: Int = DEFAULT_COUNT,
                          at index: Int? = nil) throws
   {
      let name = try RECORDS.check_name(project, given)
      try RECORDS.check_room(project)
      let limits = try limits()

      guard (limits.min_inputs...limits.inputs).contains(count) else
      {
         throw DocumentError("inputs: \(limits.min_inputs) to \(limits.inputs) (got \(count))")
      }

      let roles = new_roles(count)
      let slots = roles.map { Json.object(JsonObject([("role", .string($0))])) }
      let inputs = JsonObject([("count", .int(count)), ("slots", .array(JsonArray(slots)))])
      let rule = JsonObject([("expression", .string("\(roles[0]).species"))])
      try RECORDS.insert(project, JsonObject([(NamedRecords.NAME_KEY, .string(name)),
                                              ("kind", .string(CombineRecord.IMMEDIATE)), ("inputs", .object(inputs)),
                                              (RESULTS_KEY, .array(JsonArray([.object(rule)])))]), at: index)
   }

   /// The effect code that reads a method's slots with its name before them.
   private static func input_users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      let found = try roles(of: method(project, name)).flatMap { role in
         try LogicReferences.follow_subject(project, "\(INPUT_SUBJECT)\(name).\(role)", to: nil) +
         LogicReferences.per_owner(try LogicReferences.follow(project, [ITEM_ROLES], "\(name).\(role)", to: nil))
      }

      return Set(found).sorted()
   }

   /// Removes a method that nothing names.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      _ = try method(project, name)
      var users = try RECORDS.users(project, name) + script_users(project, name) +
                  EggReferences.follow_method(project.merged(), name, to: nil)
      users += try input_users(project, name).filter { !users.contains($0) }
      try RECORDS.remove(project, name, users: users)
   }

   /// Renames a slot where effect code reads it, as an input or as an item.
   static func follow_role(_ project: BattleProject, _ old: String, to new: String) throws -> [String]
   {
      return try LogicReferences.follow_subject(project, INPUT_SUBJECT + old, to: INPUT_SUBJECT + new, RENAME_LABEL) +
             LogicReferences.follow(project, [ITEM_ROLES], old, to: new, RENAME_LABEL)
   }

   /// Renames a method; the effect code, the nurseries and the game's scripts follow.
   /// - Returns: the places that followed.
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> [String]
   {
      let new = try RECORDS.check_name(project, given, current: old)
      let method = try method(project, old)

      let places = try project.guarded {
         method[NamedRecords.NAME_KEY] = .string(new)
         let nurseries = EggReferences.follow_method(project.merged(), old, to: new)
         let qualified = try roles(of: method).flatMap { try follow_role(project, "\(old).\($0)", to: "\(new).\($0)") }

         return try LogicReferences.follow(project, [KEY], old, to: new, RENAME_LABEL) + Set(qualified).sorted() +
                nurseries.map { "structure: \($0)" }
      }

      return places + (try GameScripts.follow(project, IN_SCRIPTS, old, to: new, label: RENAME_LABEL))
   }

   /// Moves a method up or down; the engine's numbers follow the order.
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws
   {
      try RECORDS.move(project, name, by: delta)
   }

   // -- a method's own values ----------------------------------------------------------------------------------------

   static func check_choice(_ given: String, _ choices: [String], _ what: String) throws
   {
      guard choices.contains(given) else
      {
         throw DocumentError("\(what): one of \(BattleChecks.listed(choices)) (got \(JsonText.repr(given)))")
      }
   }

   private static func set(_ project: BattleProject, _ name: String, _ key: String, _ given: String,
                           _ choices: [String], _ what: String, own: String?) throws
   {
      try check_choice(given, choices, what)
      try RECORDS.set(project, name, key, given == own ? .none : .some(.string(given)))
   }

   /// Writes what menus show; the name, or nothing, is the engine's own.
   public static func set_label(_ project: BattleProject, _ name: String, _ label: String) throws
   {
      try RECORDS.set_label(project, name, label)
   }

   /// Writes where a method runs: at once, or in a nursery.
   public static func set_kind(_ project: BattleProject, _ name: String, _ kind: String) throws
   {
      try set(project, name, "kind", kind, KINDS, "kind", own: nil)
   }

   /// Writes how the result arrives.
   public static func set_delivery(_ project: BattleProject, _ name: String, _ delivery: String) throws
   {
      try set(project, name, "delivery", delivery, DELIVERIES, "delivery", own: DELIVERIES[0])
   }

   /// Writes what happens to the inputs.
   public static func set_afterwards(_ project: BattleProject, _ name: String, _ afterwards: String) throws
   {
      try set(project, name, "afterwards", afterwards, AFTERWARDS, "afterwards", own: AFTERWARDS[0])
   }

   /// Writes where the items go that consumed creatures hold.
   public static func set_held_items(_ project: BattleProject, _ name: String, _ place: String) throws
   {
      try set(project, name, CombineMethod.HELD_KEY, place, HELD_ITEMS, "held items", own: HELD_ITEMS[0])
   }

   /// Writes who picks among the results; with the first choice the first rule that matches gives the result.
   public static func set_result_chooser(_ project: BattleProject, _ name: String, _ chooser: String) throws
   {
      try set(project, name, CombineRecord.RESULT_CHOOSER_KEY, chooser, RESULT_CHOOSERS, "result chooser",
              own: RESULT_CHOOSERS[0])
   }

   public static func set_allow_eggs(_ project: BattleProject, _ name: String, _ is_on: Bool) throws
   {
      try RECORDS.set_flag(project, name, "allow_eggs", is_on, own: false)
   }

   public static func set_from_boxes(_ project: BattleProject, _ name: String, _ is_on: Bool) throws
   {
      try RECORDS.set_flag(project, name, CombineRecord.FROM_BOXES_KEY, is_on, own: false)
   }

   /// Writes the expression of the result's level; nothing is the engine's own.
   public static func set_level(_ project: BattleProject, _ name: String, _ given: String) throws
   {
      let text = given.trimmed
      try RECORDS.set(project, name, "level",
                      text.isEmpty || text == CombineMethod.DEFAULT_LEVEL ? .none : .some(.string(text)))
   }

   /// A value of a method that is an expression, or not there.
   public enum Value: String
   {
      case odds
      case fee
   }

   public static func set_value(_ project: BattleProject, _ name: String, _ value: Value, _ given: String?) throws
   {
      let text = given?.trimmed ?? ""
      try RECORDS.set(project, name, value.rawValue,
                      text.isEmpty ? .none : .some(.object(JsonObject([(VALUE_KEY, .string(text))]))))
   }

   /// Writes the battle message of a moment; without one nothing is shown.
   public static func set_message(_ project: BattleProject, _ name: String, _ moment: String, _ key: String?) throws
   {
      try check_choice(moment, MOMENTS, "moment")
      let key = key?.isEmpty == true ? nil : key

      if let key, !StepEffectEdits.message_choices(project).contains(key)
      {
         throw DocumentError("\(JsonText.repr(key)) is not one of the battle's messages")
      }

      let method = try method(project, name)

      try project.guarded {
         let messages = method.child("messages")?.shallow_copy() ?? JsonObject()
         messages.set(moment, key.map(Json.string))
         let ordered = JsonObject(MOMENTS.filter(messages.has).map { ($0, messages[$0]) })
         method.set("messages", messages.count == 0 ? .none : .some(.object(ordered)))
      }
   }
}
