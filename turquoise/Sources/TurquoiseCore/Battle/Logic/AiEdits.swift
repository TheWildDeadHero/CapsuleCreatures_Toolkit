/// The profiles of the battle's computer players: rules that score moves, decide on switching and use items. Changes
/// run inside `BattleProject.edit`.
public enum AiEdits
{
   private static let PROFILES_KEY = "ai_profiles"
   private static let PARTY_KEY = "ai"
   private static let NAME_KEY = "name"
   private static let DEFAULT_KEY = "default"
   private static let RULE_KEY = "rule"
   private static let ITEM_KEY = BattleAi.ITEM_KEY
   private static let BATTLE_USES = ["battle", "both"]
   private static let RENAME_LABEL = "Rename AI profile"
   private static let HOOK = BattleAi.AI_PIPELINE

   /// The profile of the parties that had no flags, and what joins flags into a profile's name.
   private static let BASIC_NAME = "basic"
   private static let NAME_JOIN = "_"

   public static let MAX_PROFILES = BattleAi.MAX_AI_PROFILES

   /// The most rules of each list of a profile.
   public static let MAX_RULES = BattleAi.MAX_AI_RULES

   /// A profile's lists of rules.
   public enum List: String, CaseIterable
   {
      case scoring = "rules"
      case switching
      case items

      var word: String
      {
         switch self
         {
            case .scoring: "scoring"
            case .switching: "switching"
            case .items: "item-use"
         }
      }

      /// The rules a list may have.
      public var rules: [String]
      {
         switch self
         {
            case .scoring: BattleAi.RULES
            case .switching: BattleAi.SWITCH_RULES
            case .items: BattleAi.ITEM_RULES
         }
      }

      fileprivate var arguments: [String: [BattleAi.Argument]]
      {
         switch self
         {
            case .scoring: BattleAi.RULE_ARGS
            case .switching: BattleAi.SWITCH_ARGS
            case .items: BattleAi.ITEM_ARGS
         }
      }
   }

   /// The effect hook a rule may ask, as the engine's catalog describes it.
   public static var hook: EffectHook { EffectHooks.hook(HOOK)! }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The numbers of a rule with their limits and what they are without being given.
   public static func arguments(_ list: List, _ rule: String) throws -> [BattleAi.Argument]
   {
      guard let found = list.arguments[rule] else
      {
         throw DocumentError("no \(list.word) rule \(JsonText.repr(rule)) (rules: \(BattleChecks.listed(list.rules)))")
      }

      return found
   }

   /// The profiles; one the engine makes when the battle states none.
   private static func profiles(_ project: BattleProject) -> [JsonObject]
   {
      guard let given = project.data_of(PROFILES_KEY).array(PROFILES_KEY) else
      {
         return [BattleAi.DEFAULT_PROFILE.copy().object!]
      }

      return given.objects.filter { $0.text(NAME_KEY) != nil }
   }

   public static func names(_ project: BattleProject) -> [String]
   {
      return profiles(project).compactMap { $0.text(NAME_KEY) }
   }

   /// The profile of the parties that name none: the marked one, or the first.
   public static func default_name(_ project: BattleProject) -> String?
   {
      let profiles = profiles(project)
      return (profiles.first { $0[DEFAULT_KEY].flag == true } ?? profiles.first)?.text(NAME_KEY)
   }

   private static func parties(_ project: BattleProject) -> [JsonObject] { project.rows("parties") }

   /// The parties that still give a list of flags; `migrate_flags` makes profiles of them.
   public static func flag_parties(_ project: BattleProject) -> [String]
   {
      return parties(project).filter { $0.array(PARTY_KEY) != nil }.map { $0[NAME_KEY].words }
   }

   /// The parties that use a profile.
   public static func users(_ project: BattleProject, _ name: String) -> [String]
   {
      let is_default = default_name(project) == name

      return parties(project).filter { $0.text(PARTY_KEY) == name || (is_default && !$0.has(PARTY_KEY)) }.map {
         "party \($0[NAME_KEY].words)"
      }
   }

   private static func profile(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let found = profiles(project).first(where: { $0.text(NAME_KEY) == name }) else
      {
         throw DocumentError("no AI profile \(JsonText.repr(name)) (profiles: \(BattleEditing.listed(names(project))))")
      }

      return found
   }

   /// A rule.
   public struct Row
   {
      public let index: Int
      public let rule: String

      /// Its numbers, those left out as the engine has them.
      public let args: OrderedMap<String, Json>

      /// The numbers the rule states itself.
      public let stated: [String]

      /// The item an item-use rule uses.
      public let item: String?
   }

   /// A profile's rules of one list, in the order the engine runs them.
   public static func rules(_ project: BattleProject, _ name: String, _ list: List = .scoring) throws -> [Row]
   {
      return (try profile(project, name).array(list.rawValue)?.items ?? []).enumerated().map { index, value in
         let given = value.object
         let known = given?.text(RULE_KEY).flatMap { list.arguments[$0] } ?? []

         let numbers = known.map { argument in
            (argument.name, given!.has(argument.name) ? given![argument.name] : .optional(argument.missing))
         }

         return Row(index: index, rule: given?[RULE_KEY].words ?? "None", args: OrderedMap(numbers),
                    stated: known.map(\.name).filter { given!.has($0) },
                    item: list == .items ? given?[ITEM_KEY].present?.words : nil)
      }
   }

   /// The items an item-use rule may name: those used in battle.
   public static func item_choices(_ project: BattleProject) -> [String]
   {
      return project.rows("items").filter { $0.text("use").map(BATTLE_USES.contains) == true }
                    .map { $0[NAME_KEY].words }
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func compile(_ project: BattleProject) throws
   {
      let compiled = try BattleAi.profiles(
         Manifests.strip(project.data_of(PROFILES_KEY)[PROFILES_KEY]), BattleProject.PLACE,
         pipelines: project.ruleset.data.child("pipelines")?.keys ?? [],
         items: project.rows("items").map { $0[NAME_KEY].words })

      for party in parties(project)
      {
         _ = try BattleAi.party_profile(party[PARTY_KEY], compiled,
                                        "\(BattleProject.PLACE): party \(JsonText.repr(party[NAME_KEY]))")
      }
   }

   private static func guarded(_ project: BattleProject, _ change: () throws -> Void) throws
   {
      try project.guarded(by: { try compile(project) }, change)
   }

   /// The list to change; the engine's own profile is written first when the battle states none.
   private static func list(_ project: BattleProject) -> JsonArray
   {
      let data = project.data_of(PROFILES_KEY)

      if data.array(PROFILES_KEY) == nil
      {
         data[PROFILES_KEY] = [BattleAi.DEFAULT_PROFILE.copy()]
      }

      return data.array_or_new(PROFILES_KEY)
   }

   private static func check(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = try BattleEditing.name(given, "an AI profile needs a name")

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already an AI profile \(JsonText.repr(name))")
      }

      return name
   }

   /// Adds a profile with the rules of another, or of the engine's own.
   public static func add(_ project: BattleProject, _ given: String, like other: String? = nil,
                          at index: Int? = nil) throws
   {
      let name = try check(project, given)

      guard names(project).count < MAX_PROFILES else
      {
         throw DocumentError("at most \(MAX_PROFILES) AI profiles")
      }

      let source = try other.map { try profile(project, $0) } ?? BattleAi.DEFAULT_PROFILE.object!
      let made = JsonObject([(NAME_KEY, .string(name))])

      for (key, value) in source.entries where key != NAME_KEY && key != DEFAULT_KEY
      {
         made[key] = value.copy()
      }

      try guarded(project)
      {
         let list = list(project)
         list.items.insert(.object(made), at: BattleEditing.place(index, in: list.count))
      }
   }

   /// Removes a profile no party names.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let users = parties(project).filter { $0.text(PARTY_KEY) == name }.map { "party \($0[NAME_KEY].words)" }

      guard users.isEmpty else
      {
         throw DocumentError("AI profile \(JsonText.repr(name)) is used by \(BattleChecks.listed(users))")
      }

      guard names(project).count > 1 else
      {
         throw DocumentError("a battle keeps at least one AI profile")
      }

      _ = try profile(project, name)
      try guarded(project) { list(project).items.removeAll { $0.object?.text(NAME_KEY) == name } }
   }

   /// Renames a profile; the parties and the bench scenarios that name it follow. Returns the scenarios' places.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> [String]
   {
      let new = try check(project, given, current: old)
      _ = try profile(project, old)

      try guarded(project)
      {
         _ = list(project)
         try profile(project, old)[NAME_KEY] = .string(new)
         parties(project).filter { $0.text(PARTY_KEY) == old }.forEach { $0[PARTY_KEY] = .string(new) }
      }

      return try BenchFollow.rename(project, PROFILES_KEY, old, to: new, RENAME_LABEL)
   }

   /// Moves a profile up or down.
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws
   {
      let names = names(project)

      guard let index = names.firstIndex(of: name) else
      {
         throw DocumentError("no AI profile \(JsonText.repr(name))")
      }

      guard names.indices.contains(index + delta) else
      {
         return
      }

      try guarded(project)
      {
         let list = list(project)
         let profiles = profiles(project)
         let places = [index, index + delta].map { place in
            list.items.firstIndex { $0.object === profiles[place] }!
         }
         list.items.swapAt(places[0], places[1])
      }
   }

   /// Makes a profile the one of the parties that name none.
   public static func set_default(_ project: BattleProject, _ name: String) throws
   {
      _ = try profile(project, name)

      try guarded(project)
      {
         for profile in list(project).objects
         {
            profile.set(DEFAULT_KEY, profile.text(NAME_KEY) == name ? .some(true) : .none)
         }
      }
   }

   // -- rules --------------------------------------------------------------------------------------------------------

   private static func rule(_ project: BattleProject, _ name: String, _ index: Int, _ list: List) throws -> JsonObject
   {
      let rules = try profile(project, name).array(list.rawValue)?.items ?? []

      guard rules.indices.contains(index), let rule = rules[index].object else
      {
         throw DocumentError("AI profile \(JsonText.repr(name)) has no \(list.word) rule \(index) (\(rules.count) " +
                             "rules)")
      }

      return rule
   }

   /// A profile's list to change.
   private static func rules_list(_ project: BattleProject, _ name: String, _ list: List) throws -> JsonArray
   {
      _ = AiEdits.list(project)
      return try profile(project, name).array_or_new(list.rawValue)
   }

   private static func unknown(_ argument: String, _ list: List, _ rule: String) throws -> DocumentError
   {
      let known = try arguments(list, rule).map(\.name)
      return DocumentError("a \(rule) rule takes \(known.isEmpty ? "no numbers" : BattleChecks.listed(known)) (not " +
                           "\(JsonText.repr(argument)))")
   }

   private static func check_number(_ list: List, _ rule: String, _ argument: String, _ value: Int) throws
   {
      guard let known = try arguments(list, rule).first(where: { $0.name == argument }) else
      {
         throw try unknown(argument, list, rule)
      }

      guard (known.range.lo...known.range.hi).contains(value) else
      {
         throw DocumentError("\(rule).\(argument): \(known.range.lo) to \(known.range.hi) (got \(value))")
      }
   }

   private static func check_item(_ project: BattleProject, _ item: String?) throws -> String
   {
      let choices = item_choices(project)

      guard let item, choices.contains(item) else
      {
         let got = item.map { JsonText.repr($0) } ?? "None"
         throw DocumentError("an item-use rule names an item used in battle (\(BattleEditing.listed(choices))), got " +
                             got)
      }

      return item
   }

   /// Adds a rule to a profile's list.
   /// - Parameters:
   ///   - numbers: those it states itself.
   ///   - item: what an item-use rule uses; the first item used in battle without one.
   public static func add_rule(_ project: BattleProject, _ name: String, _ rule: String, _ list: List = .scoring,
                               at index: Int? = nil, numbers: [(String, Int)] = [], item: String? = nil) throws
   {
      _ = try arguments(list, rule)
      let made = JsonObject([(RULE_KEY, .string(rule))])

      if list == .items
      {
         made[ITEM_KEY] = .string(try check_item(project, item ?? item_choices(project).first))
      }
      else if item != nil
      {
         throw DocumentError("only an item-use rule names an \(JsonText.repr(ITEM_KEY))")
      }

      for (argument, value) in numbers
      {
         try check_number(list, rule, argument, value)
         made[argument] = .int(value)
      }

      guard try (profile(project, name).array(list.rawValue)?.count ?? 0) < MAX_RULES else
      {
         throw DocumentError("at most \(MAX_RULES) \(list.word) rules per profile")
      }

      try guarded(project)
      {
         let rules = try rules_list(project, name, list)
         rules.items.insert(.object(made), at: BattleEditing.place(index, in: rules.count))
      }
   }

   public static func remove_rule(_ project: BattleProject, _ name: String, _ index: Int,
                                  _ list: List = .scoring) throws
   {
      _ = try rule(project, name, index, list)
      try guarded(project) { try rules_list(project, name, list).items.remove(at: index) }
   }

   /// Moves a rule up or down its list.
   public static func move_rule(_ project: BattleProject, _ name: String, _ index: Int, by delta: Int,
                                _ list: List = .scoring) throws
   {
      _ = try rule(project, name, index, list)

      guard try profile(project, name).array(list.rawValue)?.items.indices.contains(index + delta) == true else
      {
         return
      }

      try guarded(project) { try rules_list(project, name, list).items.swapAt(index, index + delta) }
   }

   /// Sets a number of a rule; nil leaves it to the engine.
   public static func set_number(_ project: BattleProject, _ name: String, _ index: Int, _ argument: String,
                                 _ value: Int?, _ list: List = .scoring) throws
   {
      let kind = try rule(project, name, index, list)[RULE_KEY].words

      if let value
      {
         try check_number(list, kind, argument, value)
      }
      else if try !arguments(list, kind).contains(where: { $0.name == argument })
      {
         throw try unknown(argument, list, kind)
      }

      try guarded(project)
      {
         try rules_list(project, name, list)[index].object?.set(argument, value.map(Json.int))
      }
   }

   /// Sets the item an item-use rule uses.
   public static func set_item(_ project: BattleProject, _ name: String, _ index: Int, _ item: String) throws
   {
      _ = try rule(project, name, index, .items)
      _ = try check_item(project, item)
      try guarded(project) { try rules_list(project, name, .items)[index].object?.set(ITEM_KEY, .string(item)) }
   }

   // -- older data and renames ---------------------------------------------------------------------------------------

   /// Makes profiles of the parties' flags, one for each set of them; nothing when the battle states profiles. Returns
   /// what changed.
   @discardableResult
   public static func migrate_flags(_ project: BattleProject) throws -> [String]
   {
      let data = project.data_of("parties")

      guard !data.has(PROFILES_KEY) else
      {
         return []
      }

      var made = OrderedMap([(BASIC_NAME, try BattleAi.flag_rules([]))])
      var notes: [String] = []
      var profiles: [(JsonObject, String?)] = []

      for (index, party) in (data.array("parties")?.objects ?? []).enumerated()
      {
         guard let flags = party.get(PARTY_KEY, missing: []).array else
         {
            continue
         }

         let given = flags.texts
         let ordered = BattleAi.FLAG_RULES.keys.filter(given.contains)
         let name = ordered.isEmpty ? BASIC_NAME : ordered.joined(separator: NAME_JOIN)

         do
         {
            made[name] = try BattleAi.flag_rules(flags.items)
         }
         catch
         {
            throw ManifestError("parties[\(index)].ai: \(words(for: error))")
         }

         profiles.append((party, flags.count == 0 ? nil : name))
         let party_name = party.get(NAME_KEY, missing: .int(index))
         notes.append("party \(JsonText.repr(party_name)): ai \(JsonText.repr(.array(flags))) -> profile " +
                      JsonText.repr(name))
      }

      try guarded(project)
      {
         profiles.forEach { $0.set(PARTY_KEY, $1.map(Json.string)) }

         data[PROFILES_KEY] = .array(JsonArray(made.entries.map { name, rules in
            let profile = JsonObject([(NAME_KEY, .string(name))])
            profile.set(DEFAULT_KEY, name == BASIC_NAME ? .some(true) : .none)
            profile["rules"] = .array(JsonArray(rules))
            return .object(profile)
         }))
      }

      return notes + ["ai_profiles: \(BattleChecks.listed(made.keys))"]
   }

   /// Finds the item-use rules that name an item.
   static func follow_item(_ data: JsonObject, _ walk: inout ReferenceWalk)
   {
      for profile in data.objects(PROFILES_KEY)
      {
         for (index, rule) in (profile.array("items")?.items ?? []).enumerated()
         {
            if let rule = rule.object
            {
               walk.value(rule, ITEM_KEY, "AI profile \(profile[NAME_KEY].words) item rule \(index)")
            }
         }
      }
   }
}
