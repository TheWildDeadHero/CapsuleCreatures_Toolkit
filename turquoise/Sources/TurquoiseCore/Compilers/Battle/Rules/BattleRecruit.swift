/// How a battler is recruited (the engine's tools/battlec/recruit.py).
public struct BattleRecruit
{
   public static let MAX_CHECKS = 8
   public static let MAX_BREAK_FREE = MAX_CHECKS

   /// The moments of a try; the message of the third depends on the checks passed.
   public static let MOMENTS = ["check", "recruited", "broke_free", "refused", "blocked", "no_room", "to_party",
                                "to_storage"]
   public static let BREAK_FREE_MOMENT = "broke_free"
   public static let MESSAGE_MOMENTS = MOMENTS.filter { $0 != BREAK_FREE_MOMENT }

   /// What a recruit may keep of the battle.
   public static let KEEPS = ["hp", "status", "resources"]
   public static let OWNED = ["refuse", "allow"]

   /// The refusals that may use up the item, with the bit of each.
   private static let REFUSAL_BITS = [("refused", 1), ("blocked", 2), ("no_room", 3)]
   public static let REFUSALS = REFUSAL_BITS.map(\.0)

   public static let NO_STATUS = "none"
   public static let DEFAULT_STATUS_BONUS = 0
   public static let MAX_STATUS_BONUS = BattleChecks.U8_MAX
   public static let MAX_BONUS = BattleChecks.U8_MAX
   public static let RECRUIT_PIPELINE = "recruit_odds"
   public static let RECRUIT_KEY = "recruit"
   private static let VALUE_PLACEHOLDER = "value"
   private static let KEYS: Set = ["checks", "rate", "status_bonus", "owned", "refusal_consumes", "keep", "item_role",
                                   "messages", "break_free", "allow_eggs"]

   public let checks: Int

   /// The species field with the rate.
   public private(set) var rate_field = BattleChecks.NONE8
   public private(set) var rate_name: String?
   public private(set) var rate_range = ValueRange(0, 0)

   /// The bonus without a status, then of each.
   public let status_bonus: [Int]
   public var bonus_range: ValueRange { ValueRange(status_bonus.min()!, status_bonus.max()!) }

   public let flags: Int
   public let owned: String
   public let refusal_consumes: [String]
   public let keep: Int
   public let keep_names: [String]
   public private(set) var item_role = BattleChecks.NONE8
   public private(set) var item_role_name: String?

   /// The message of each moment, by number and by key.
   public let messages: [Int]
   public let message_keys: [String: String]
   public let break_free: [Int]
   public let break_free_keys: [String]

   private static func message(_ value: Json, _ messages: [String?], _ where_: String) throws -> Int
   {
      guard let key = value.text, let index = messages.firstIndex(of: key) else
      {
         throw ManifestError("\(where_): \(JsonText.repr(value)) is not one of the battle's messages")
      }

      return index
   }

   /// Reads a list whose entries are each one of some words, once.
   private static func choices(_ given: JsonObject, _ key: String, _ missing: [String], _ options: [String],
                               _ where_: String) throws -> [String]
   {
      guard let entries = given.get(key, missing: .strings(missing)).array, entries.texts.count == entries.count,
            entries.texts.allSatisfy(options.contains), Set(entries.texts).count == entries.count else
      {
         throw ManifestError("\(where_).\(key): a list of \(BattleChecks.listed(options)) (each once)")
      }

      return entries.texts
   }

   private static func bonuses(_ value: Json, _ statuses: [String], _ where_: String) throws -> [Int]
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_).status_bonus: an object of status name -> bonus")
      }

      if let unknown = given.keys.first(where: { $0 != NO_STATUS && !statuses.contains($0) })
      {
         throw ManifestError("\(where_).status_bonus: \(JsonText.repr(unknown)) is not a status (or '\(NO_STATUS)')")
      }

      let none = try BattleChecks.integer(given.get(NO_STATUS, missing: .int(DEFAULT_STATUS_BONUS)), 0,
                                          MAX_STATUS_BONUS, "\(where_).status_bonus.none")

      return [none] + (try statuses.map {
         try BattleChecks.integer(given.get($0, missing: .int(none)), 0, MAX_STATUS_BONUS,
                                  "\(where_).status_bonus.\($0)")
      })
   }

   /// What the section's checks read.
   struct Context
   {
      let statuses: [String]
      let fields: [SpeciesFields.Field]
      let layout: RecordLayout

      /// Items, with "no item".
      let item_count: Int

      let messages: [String?]
      let pipelines: [String]
   }

   /// Reads the section.
   init(_ value: Json, _ context: Context, _ where_: String) throws
   {
      let place = "\(where_): \(BattleRecruit.RECRUIT_KEY)"
      let given = try BattleChecks.keys(value, BattleRecruit.KEYS, place)

      guard context.pipelines.contains(BattleRecruit.RECRUIT_PIPELINE) else
      {
         throw ManifestError("\(place): the checks draw against the ruleset's \(BattleRecruit.RECRUIT_PIPELINE) " +
                             "pipeline; the ruleset has none")
      }

      checks = try BattleChecks.integer(given["checks"], 1, BattleRecruit.MAX_CHECKS, "\(place).checks")

      if !given["rate"].is_null
      {
         guard let index = context.fields.firstIndex(where: { $0.name == given.text("rate") }) else
         {
            let known = context.fields.isEmpty ? "none" : BattleChecks.listed(context.fields.map(\.name))
            throw ManifestError("\(place).rate: \(JsonText.repr(given["rate"])) is not a species field " +
                                "(species_fields: \(known))")
         }

         rate_name = given.text("rate")
         rate_field = index
         rate_range = ValueRange(0, context.fields[index].max)
      }

      status_bonus = try BattleRecruit.bonuses(given.get("status_bonus", missing: .object(JsonObject())),
                                               context.statuses, place)

      guard let owned = given.get("owned", missing: .string(BattleRecruit.OWNED[0])).text,
            let owned_flag = BattleRecruit.OWNED.firstIndex(of: owned) else
      {
         throw ManifestError("\(place).owned: one of \(BattleChecks.listed(BattleRecruit.OWNED))")
      }

      let consumes = try BattleRecruit.choices(given, "refusal_consumes", [], BattleRecruit.REFUSALS, place)
      let keeps = try BattleRecruit.choices(given, "keep", BattleRecruit.KEEPS, BattleRecruit.KEEPS, place)
      self.owned = owned
      refusal_consumes = consumes
      flags = BattleRecruit.REFUSAL_BITS.reduce(owned_flag) { $0 | (consumes.contains($1.0) ? 1 << $1.1 : 0) }
      keep_names = keeps
      keep = keeps.reduce(0) { $0 | 1 << BattleRecruit.KEEPS.firstIndex(of: $1)! }

      if !given["item_role"].is_null
      {
         item_role = try BattleRecruit.item_role(given["item_role"], context, place)
         item_role_name = given.text("item_role")
      }

      let named = try BattleChecks.keys(given.get("messages", missing: .object(JsonObject())),
                                        Set(BattleRecruit.MESSAGE_MOMENTS), "\(place).messages")
      messages = try BattleRecruit.MOMENTS.map { moment in
         guard named.has(moment) else
         {
            return BattleChecks.NONE8
         }

         return try BattleRecruit.message(named[moment], context.messages, "\(place).messages.\(moment)")
      }
      message_keys = Dictionary(uniqueKeysWithValues: named.entries.map { ($0, $1.text!) })

      let free = given.get("break_free", missing: [])

      guard let entries = free.text == nil ? free.array : JsonArray([free]),
            entries.count <= BattleRecruit.MAX_BREAK_FREE else
      {
         throw ManifestError("\(place).break_free: a message key or a list of at most \(BattleRecruit.MAX_BREAK_FREE)")
      }

      break_free = try entries.items.enumerated().map {
         try BattleRecruit.message($1, context.messages, "\(place).break_free[\($0)]")
      }
      break_free_keys = entries.texts
   }

   private static func item_role(_ value: Json, _ context: Context, _ where_: String) throws -> Int
   {
      let shown = JsonText.repr(value)

      guard let name = value.text, let shape = context.layout.role_info(name) else
      {
         throw ManifestError("\(where_).item_role: \(shown) is not a role the layout stores")
      }

      let top = context.layout.role_max_value(name)

      guard top >= context.item_count - 1 else
      {
         throw ManifestError("\(where_).item_role: \(shown) holds values up to \(top); the items need " +
                             "\(context.item_count - 1)")
      }

      return shape.id
   }

   /// The placeholders its messages may use besides the battlers' names, by message.
   var message_args: [String: Set<String>]
   {
      return Dictionary((Array(message_keys.values) + break_free_keys).map {
         ($0, [BattleRecruit.VALUE_PLACEHOLDER])
      }) { $1 }
   }
}
