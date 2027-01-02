/// How opponents choose what to do: profiles of scoring rules (the engine's tools/battlec/ai.py).
public enum BattleAi
{
   /// Scoring, switching and item rules in the engine's order; their numbers continue each other.
   public static let RULES = ["noise", "damage", "avoid_useless", "status", "status_move", "save_resources", "pipeline",
                              "hook"]
   public static let SWITCH_RULES = ["below", "hook"]
   public static let ITEM_RULES = ["below_hp", "hook"]

   /// The key of an item rule's item.
   public static let ITEM_KEY = "item"

   public static let MAX_AI_PROFILES = 32
   public static let MAX_AI_RULES = 16

   /// The pipeline a pipeline rule runs.
   public static let AI_PIPELINE = "ai_score"

   private static let I16_MIN = -BattleChecks.I16_MAX - 1

   /// A pipeline rule without a veto.
   public static let NO_VETO = I16_MIN

   /// A number of a rule.
   public struct Argument
   {
      public let name: String

      /// Whether the engine keeps it as the rule's second number.
      let is_second: Bool

      public let range: ValueRange

      /// Its value when it is left out; nil means it has none.
      public let missing: Int?
   }

   private static func argument(_ name: String, _ lowest: Int, _ highest: Int, _ missing: Int?,
                                is_second: Bool = false) -> Argument
   {
      return Argument(name: name, is_second: is_second, range: ValueRange(lowest, highest), missing: missing)
   }

   /// The numbers of each rule.
   public static let RULE_ARGS: [String: [Argument]] =
      ["noise": [argument("max", 1, BattleChecks.I16_MAX, 16)],
       "damage": [argument("weight", 0, BattleChecks.U8_MAX, 4),
                  argument("ko_bonus", 0, BattleChecks.I16_MAX, 40, is_second: true)],
       "avoid_useless": [],
       "status": [argument("score", I16_MIN, BattleChecks.I16_MAX, 60)],
       "status_move": [argument("score", I16_MIN, BattleChecks.I16_MAX, 8)],
       "save_resources": [argument("whole_pool", 0, BattleChecks.I16_MAX, 40)],
       "pipeline": [argument("veto_below", I16_MIN + 1, BattleChecks.I16_MAX, nil)],
       "hook": []]

   public static let SWITCH_ARGS: [String: [Argument]] =
      ["below": [argument("score", I16_MIN, BattleChecks.I16_MAX, 0)], "hook": []]

   public static let ITEM_ARGS: [String: [Argument]] =
      ["below_hp": [argument("percent", 1, BattleChecks.PERCENT, 25)],
       "hook": [argument("margin", I16_MIN, BattleChecks.I16_MAX, 0)]]

   /// The former flags of a party and the rules each stood for.
   public static let FLAG_RULES: OrderedMap<String, [String]> =
      OrderedMap([("damage", ["damage"]), ("avoid_useless", ["avoid_useless"]), ("status", ["status"]),
                  ("save_resources", ["save_resources"])])
   private static let ALWAYS_RULES = ["noise", "status_move"]
   private static let FLAG_ORDER = ["noise", "damage", "avoid_useless", "status", "status_move", "save_resources"]
   private static let MIGRATION = "party AI flags are a profile now: run tools/battle_ai.py BATTLE.json"

   private static let PROFILE_KEYS: Set = ["name", "default", "rules", "switching", "items"]
   private static let RULE_KEYS: Set = ["rule", "max", "weight", "ko_bonus", "score", "whole_pool", "veto_below",
                                        "percent", "margin", "item"]

   /// The profile of a game that names none.
   static let DEFAULT_PROFILE: Json = ["name": "default",
                                               "rules": [["rule": "noise"], ["rule": "status_move"]]]

   /// A rule as the engine keeps it.
   public struct Rule: Equatable
   {
      public let kind: Int
      public var arg = 0
      public var arg2 = 0
   }

   /// A profile.
   public struct Profile
   {
      public let name: String
      public let rules: [Rule]
      public let switching: [Rule]
      public let items: [Rule]
   }

   /// The profiles of a battle.
   public struct Profiles
   {
      public let profiles: [Profile]
      public let names: [String]

      /// The number of the one a party gets that names none.
      public let `default`: Int

      /// Whether the game has its own.
      public let given: Bool
   }

   /// Which list a rule stands in.
   private struct Kind
   {
      let key: String
      let rules: [String]
      let arguments: [String: [Argument]]
      let first: Int

      var is_items: Bool { key == "items" }

      static let ALL = [Kind(key: "rules", rules: RULES, arguments: RULE_ARGS, first: 0),
                        Kind(key: "switching", rules: SWITCH_RULES, arguments: SWITCH_ARGS, first: RULES.count),
                        Kind(key: "items", rules: ITEM_RULES, arguments: ITEM_ARGS,
                             first: RULES.count + SWITCH_RULES.count)]
   }

   /// The scoring rules a former list of flags stood for.
   public static func flag_rules(_ flags: [Json]) throws -> [Json]
   {
      var wanted = Set(ALWAYS_RULES)

      for flag in flags
      {
         guard let rules = flag.text.flatMap({ FLAG_RULES[$0] }) else
         {
            throw ManifestError("unknown AI flag \(JsonText.repr(flag)) (flags: " +
                                "\(BattleChecks.listed(FLAG_RULES.keys)))")
         }

         wanted.formUnion(rules)
      }

      return FLAG_ORDER.filter(wanted.contains).map { ["rule": .string($0)] }
   }

   private static func rule(_ value: Json, _ kind: Kind, _ items: [String], _ where_: String) throws -> Rule
   {
      let given = try BattleChecks.keys(value, RULE_KEYS, where_)

      guard let name = given.text("rule"), let index = kind.rules.firstIndex(of: name) else
      {
         throw ManifestError("\(where_).rule: one of \(BattleChecks.listed(kind.rules))")
      }

      guard !given.has(ITEM_KEY) || kind.is_items else
      {
         throw ManifestError("\(where_): only an item-use rule names an '\(ITEM_KEY)'")
      }

      let arguments = kind.arguments[name]!

      if let unknown = given.keys.sorted().first(where: { key in
         key != "rule" && key != ITEM_KEY && !arguments.contains { $0.name == key }
      })
      {
         let known = arguments.isEmpty ? "no numbers" : BattleChecks.listed(arguments.map(\.name))
         throw ManifestError("\(where_): a \(name) rule takes \(known) (not \(JsonText.repr(unknown)))")
      }

      var made = Rule(kind: kind.first + index)

      for argument in arguments
      {
         let value = given.has(argument.name)
                     ? try BattleChecks.integer(given[argument.name], argument.range.lo, argument.range.hi,
                                                "\(where_).\(argument.name)")
                     : argument.missing ?? NO_VETO

         if argument.is_second
         {
            made.arg2 = value
         }
         else
         {
            made.arg = value
         }
      }

      guard kind.is_items else
      {
         return made
      }

      guard let item = given.text(ITEM_KEY).flatMap(items.firstIndex) else
      {
         throw ManifestError("\(where_).\(ITEM_KEY): an item of the battle " +
                             "(\(items.isEmpty ? "none" : BattleChecks.listed(items))), got " +
                             JsonText.repr(given[ITEM_KEY]))
      }

      made.arg2 = item + 1
      return made
   }

   /// Reads the profiles.
   /// - Parameter pipelines: names of the ruleset's pipelines.
   static func profiles(_ value: Json, _ where_: String, pipelines: [String],
                        items: [String] = []) throws -> Profiles
   {
      guard let entries = value.is_null ? JsonArray([DEFAULT_PROFILE]) : value.array,
            (1...MAX_AI_PROFILES).contains(entries.count) else
      {
         throw ManifestError("\(where_): ai_profiles must be a list of 1 to \(MAX_AI_PROFILES) profiles")
      }

      var found: [Profile] = []
      var chosen: Int?

      for (index, value) in entries.items.enumerated()
      {
         let place = "\(where_): ai_profiles[\(index)]"
         let entry = try BattleChecks.keys(value, PROFILE_KEYS, place)

         guard let name = entry.text("name"), !name.isEmpty, !found.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(place): needs a name of its own")
         }

         let is_default = try BattleChecks.flag(entry, "default", false, "\(place)")

         if is_default
         {
            if let chosen
            {
               let other = JsonText.repr(entries[chosen].object!["name"])
               throw ManifestError("\(place).default: only one profile is the default (\(other) is)")
            }

            chosen = index
         }

         let lists = try Kind.ALL.map { try rules(entry, $0, items, pipelines, place) }
         found.append(Profile(name: name, rules: lists[0], switching: lists[1], items: lists[BattleChecks.PAIR]))
      }

      return Profiles(profiles: found, names: found.map(\.name), default: chosen ?? 0, given: !value.is_null)
   }

   private static func rules(_ entry: JsonObject, _ kind: Kind, _ items: [String], _ pipelines: [String],
                             _ where_: String) throws -> [Rule]
   {
      let place = "\(where_).\(kind.key)"

      guard let given = entry.get(kind.key, missing: []).array, given.count <= MAX_AI_RULES else
      {
         throw ManifestError("\(place): a list of at most \(MAX_AI_RULES) rules")
      }

      let found = try given.items.enumerated().map { try rule($1, kind, items, "\(place)[\($0)]") }

      guard kind.key != "rules" || pipelines.contains(AI_PIPELINE) ||
            !given.objects.contains(where: { $0.text("rule") == "pipeline" }) else
      {
         throw ManifestError("\(where_).rules: a pipeline rule runs the ruleset's \(AI_PIPELINE) pipeline; the " +
                             "ruleset has none")
      }

      return found
   }

   /// The number of the profile a party names; null is the default one.
   static func party_profile(_ value: Json, _ profiles: Profiles, _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return profiles.default
      }

      guard value.array == nil else
      {
         throw ManifestError("\(where_).ai: \(MIGRATION)")
      }

      guard let index = value.text.flatMap(profiles.names.firstIndex) else
      {
         throw ManifestError("\(where_).ai: unknown AI profile \(JsonText.repr(value)) (ai_profiles: " +
                             "\(BattleChecks.listed(profiles.names)))")
      }

      return index
   }

   /// Checks that the items the rules name can be used in battle, and that a hook rule's item scores itself.
   /// - Parameter hooks: the events each item's code handles.
   static func check_items(_ profiles: Profiles, _ items: [BattleInventory.ItemFields], hooks: [Set<String>],
                           names: [String], _ where_: String) throws
   {
      let hook_kind = RULES.count + SWITCH_RULES.count + ITEM_RULES.firstIndex(of: "hook")!

      for profile in profiles.profiles
      {
         for (index, rule) in profile.items.enumerated()
         {
            let place = "\(where_): ai_profiles \(JsonText.repr(profile.name)) items[\(index)]"
            let item = rule.arg2 - 1
            let shown = JsonText.repr(names[item])

            guard items[item].runs_in_battle else
            {
               throw ManifestError("\(place): \(shown) is not used in battle (its use is battle or both)")
            }

            guard rule.kind != hook_kind || hooks[item].contains(AI_PIPELINE) else
            {
               throw ManifestError("\(place): a hook rule runs \(shown)'s own ai_score handler; it has none")
            }
         }
      }
   }
}
