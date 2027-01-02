/// What a battle's structure says about the field: timed effects, step effects, the leading member and field actions
/// (the engine's tools/battlec/field.py).
public enum FieldRules
{
   public static let LEAD_KEY = "lead"
   public static let HOOK_WHEN_KEY = "hook_when"
   public static let FIELD_EFFECTS_KEY = "field_effects"
   public static let STEP_EFFECTS_KEY = "step_effects"
   public static let UNITS = ["steps", "minutes"]
   public static let STACKS = ["refresh", "add", "refuse"]
   public static let MAX_FIELD_EFFECTS = 32
   public static let MAX_LABEL_CHARS = 16
   public static let MAX_EXPIRY_CHARS = 200
   public static let MAX_AMOUNT = 0xFFFF

   /// The names of what an effect adds to the scripts.
   public static let VAR_PREFIX = "field_effect_"
   public static let END_SCRIPT_PREFIX = "field_effect_end_"
   public static let STEP_VAR_PREFIX = "step_effect_"

   public static let MAX_STEP_EFFECTS = 16
   public static let MAX_EVERY = 0xFFFF
   public static let DAMAGE_RULES = ["faint", "survive"]
   public static let STEP_MOMENTS = ["hurt", "survived", "fainted"]
   public static let RESERVED_STEP_NAMES: Set = ["member", "outcome"]

   /// The trigger lead rules are read for: one that nothing starts.
   static let LEAD_TRIGGER = "script"

   /// Stands for a missing rule.
   public static let NO_LEAD_RULE = BattleChecks.NONE16

   private static let PERSISTS_FLAG = 1
   private static let EFFECT_KEYS: Set = ["name", "label", "unit", "stack", "expiry", "persists"]
   private static let LEAD_KEYS: Set = ["when", "hook_when", "allow_eggs"]
   private static let STEP_KEYS: Set = ["name", "label", "every", "damage", "messages", "script", "allow_eggs"]

   /// A timed effect.
   public struct FieldEffect
   {
      public let name: String
      public let label: String
      public let unit: String
      public let stack: String
      public let expiry: String?
      public let persists: Bool
      public let unit_id: Int
      public let stack_id: Int
      public let flags: Int
   }

   /// Something that happens every few steps.
   public struct StepEffect
   {
      public let name: String
      public let label: String
      public let every: Int
      public let damage: String

      /// The message of each moment.
      public let messages: OrderedMap<String, String>
      public let script: String?
      public let damage_id: Int
      public let message_ids: [Int]
   }

   /// A name of its own in lower case.
   static func own_name(_ entry: JsonObject, _ before: [String], _ where_: String) throws -> String
   {
      guard let name = entry.text("name"), BattleChecks.is_lower_name(name), !before.contains(name) else
      {
         throw ManifestError("\(where_): needs a name of its own (a lower-case identifier)")
      }

      return name
   }

   static func label(_ entry: JsonObject, _ name: String, _ where_: String) throws -> String
   {
      guard let label = entry.short_text("label", missing: .string(name), MAX_LABEL_CHARS) else
      {
         throw ManifestError("\(where_).label: 1 to \(MAX_LABEL_CHARS) letters")
      }

      return label
   }

   private static func choice(_ entry: JsonObject, _ key: String, _ missing: Json, _ options: [String],
                              _ where_: String) throws -> Int
   {
      guard let index = entry.get(key, missing: missing).text.flatMap(options.firstIndex) else
      {
         throw ManifestError("\(where_).\(key): one of \(BattleChecks.listed(options))")
      }

      return index
   }

   static func entries(_ value: Json, _ key: String, _ most: Int, _ where_: String) throws -> [Json]
   {
      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= most else
      {
         throw ManifestError("\(where_): \(key) must be a list of at most \(most) records")
      }

      return entries.items
   }

   /// Reads the timed effects.
   static func field_effects(_ value: Json, _ where_: String) throws -> [FieldEffect]
   {
      var found: [FieldEffect] = []

      for (index, value) in try entries(value, FIELD_EFFECTS_KEY, MAX_FIELD_EFFECTS, where_).enumerated()
      {
         let place = "\(where_): \(FIELD_EFFECTS_KEY)[\(index)]"
         let entry = try BattleChecks.keys(value, EFFECT_KEYS, place)
         let name = try own_name(entry, found.map(\.name), place)
         let label = try label(entry, name, place)
         let unit = try choice(entry, "unit", nil, UNITS, place)
         let stack = try choice(entry, "stack", .string(STACKS[0]), STACKS, place)

         guard entry["expiry"].is_null || entry.short_text("expiry", MAX_EXPIRY_CHARS) != nil else
         {
            throw ManifestError("\(place).expiry: a message of 1 to \(MAX_EXPIRY_CHARS) letters")
         }

         let persists = try BattleChecks.flag(entry, "persists", true, place)
         found.append(FieldEffect(name: name, label: label, unit: UNITS[unit], stack: STACKS[stack],
                                  expiry: entry.text("expiry"), persists: persists, unit_id: unit, stack_id: stack,
                                  flags: persists ? PERSISTS_FLAG : 0))
      }

      return found
   }

   /// Reads the step effects.
   static func step_effects(_ value: Json, _ messages: [String?], _ where_: String) throws -> [StepEffect]
   {
      var found: [StepEffect] = []

      for (index, value) in try entries(value, STEP_EFFECTS_KEY, MAX_STEP_EFFECTS, where_).enumerated()
      {
         found.append(try step_effect(value, found.map(\.name), messages, "\(where_): \(STEP_EFFECTS_KEY)[\(index)]"))
      }

      return found
   }

   private static func step_effect(_ value: Json, _ before: [String], _ messages: [String?],
                                   _ where_: String) throws -> StepEffect
   {
      let entry = try BattleChecks.keys(value, STEP_KEYS, where_)
      let name = try own_name(entry, before, where_)

      guard !RESERVED_STEP_NAMES.contains(name) else
      {
         throw ManifestError("\(where_): \(JsonText.repr(name)) is taken (the implicit variable " +
                             "\(STEP_VAR_PREFIX)\(name) is the step effects' own)")
      }

      let label = try label(entry, name, where_)

      guard let every = entry.integer("every"), (1...MAX_EVERY).contains(every) else
      {
         throw ManifestError("\(where_).every: the steps between two runs, 1 to \(MAX_EVERY)")
      }

      let damage = try choice(entry, "damage", .string(DAMAGE_RULES[0]), DAMAGE_RULES, where_)
      let named = try BattleChecks.keys(entry.get("messages", missing: .object(JsonObject())), Set(STEP_MOMENTS),
                                        "\(where_).messages")
      let ids = try STEP_MOMENTS.map { try message(named[$0], messages, "\(where_).messages.\($0)") }

      guard entry["script"].is_null || entry.text("script")?.isEmpty == false else
      {
         throw ManifestError("\(where_).script: the name of a game script (or leave it out)")
      }

      return StepEffect(name: name, label: label, every: every, damage: DAMAGE_RULES[damage],
                        messages: OrderedMap(named.entries.compactMap { key, value in value.text.map { (key, $0) } }),
                        script: entry.text("script"), damage_id: damage, message_ids: ids)
   }

   /// A message's number; null is none.
   static func message(_ value: Json, _ messages: [String?], _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return BattleChecks.NONE8
      }

      guard let key = value.text, let index = messages.firstIndex(of: key) else
      {
         throw ManifestError("\(where_): \(JsonText.repr(value)) is not one of the battle's messages")
      }

      return index
   }

   // -- the leading member -------------------------------------------------------------------------------------------

   private static func lead_rule(_ value: Json, _ growth: inout BattleGrowth, _ where_: String,
                                 _ problem: String) throws -> Int
   {
      guard let text = value.text, !text.is_blank else
      {
         throw ManifestError(problem)
      }

      var rule = try GrowthRules.rule(value, on: [.string(LEAD_TRIGGER)], growth.scope, where_)
      rule.owner = LEAD_KEY
      growth.rules.append(rule)
      return growth.rules.count - 1
   }

   /// Reads the condition that finds the leading member.
   static func lead(_ value: Json, _ growth: inout BattleGrowth, _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return NO_LEAD_RULE
      }

      let place = "\(where_): \(LEAD_KEY)"
      let given = try BattleChecks.keys(value, LEAD_KEYS, place)

      // Only the hooks' member or the eggs' flag may be stated; the leading member stays the first one able to battle.
      guard !given["when"].is_null || given[HOOK_WHEN_KEY].is_null && !given.has("allow_eggs") else
      {
         return NO_LEAD_RULE
      }

      return try lead_rule(given["when"], &growth, place,
                           "\(place).when: an expression over a party member (the first one it holds for leads)")
   }

   /// Reads the condition that finds the member whose passive and item meet encounters.
   static func hook_lead(_ value: Json, _ growth: inout BattleGrowth, _ where_: String) throws -> Int
   {
      guard let text = value.object?[HOOK_WHEN_KEY], !text.is_null else
      {
         return NO_LEAD_RULE
      }

      let place = "\(where_): \(LEAD_KEY).\(HOOK_WHEN_KEY)"
      return try lead_rule(text, &growth, place,
                           "\(place): an expression over a party member (the first one it holds for runs the " +
                           "encounter hooks of its passive and held item)")
   }
}
