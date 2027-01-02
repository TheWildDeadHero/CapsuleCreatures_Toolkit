/// Adds, renames, moves and removes the entries of the battle data's lists: types, moves, species, parties and the
/// others the content editor shows. Every function that changes something runs inside `BattleProject.edit`.
public enum BattleEntries
{
   /// The editable lists, in the order editors show them.
   public static let KINDS = ["types", "categories", "moves", "species", "parties", "presenters", "passives", "items",
                              "statuses", "weathers", "traits", "formats"]

   /// One entry of each list, for messages.
   static let SINGULAR = ["types": "type", "categories": "category", "moves": "move", "species": "species",
                          "parties": "party", "presenters": "presenter", "passives": "passive", "items": "item",
                          "statuses": "status", "weathers": "weather", "traits": "trait", "formats": "format"]

   static let BY_TYPE_KEY = BattleStats.CATEGORY_BY_TYPE_KEY

   /// The tables that name every type with a category.
   static let TYPE_TABLES = [BY_TYPE_KEY, BattleStats.HIT_CATEGORY_KEY]

   /// A species' lists of the moves `teach` may give it and of the moves a combination may.
   static let TEACHABLE_KEY = "teachable"
   static let COMBINE_MOVES_KEY = "combine_moves"

   /// What a new move states for each move resource; the engine has no default.
   static let NEW_RESOURCE_BASE = 10

   /// Every base stat of a new species.
   private static let NEW_BASE_STAT = 50

   /// The number a second entry of a name takes ("base 2").
   private static let FIRST_COPY_NUMBER = 2

   /// The fields of a new entry besides those taken from the data (its type, category, growth and base stats).
   static func new_entry(_ kind: String) -> JsonObject
   {
      let entry: Json

      switch kind
      {
         case "types":
            entry = ["color": 0]

         case "moves":
            entry = ["type": nil, "category": nil, "power": .int(NEW_POWER)]

         case "species":
            entry = ["types": [nil], "base": nil, "passives": [], "growth": nil, "exp_yield": 50, "learnset": []]

         case "parties":
            entry = ["presenters": [], "reward": 0, "members": []]

         case "presenters":
            entry = ["intro": "{party} challenges you!"]

         case "statuses":
            entry = ["texts": ["inflicted": "{user} was afflicted!", "cured": "{user} recovered.",
                               "already": "{user} is already afflicted!"]]

         case "weathers":
            entry = ["turns": 5, "texts": ["started": "The weather changed!", "continues": "The weather continues.",
                                           "ended": "The weather cleared."]]

         case "formats":
            entry = ["sides": [[0], [1]], "range": "all", "layout": [[64, 92], [176, 52]]]

         default:
            entry = .object(JsonObject())
      }

      return entry.object ?? JsonObject()
   }

   static let NEW_POWER = 50

   // -- reading ------------------------------------------------------------------------------------------------------

   static func singular(_ kind: String) -> String { SINGULAR[kind] ?? kind }

   private static func check_kind(_ kind: String) throws
   {
      guard KINDS.contains(kind) else
      {
         throw DocumentError("unknown kind \(JsonText.repr(kind)) (kinds: \(BattleChecks.listed(KINDS)))")
      }
   }

   /// A list of the battle data, made when missing.
   static func list(_ project: BattleProject, _ kind: String) throws -> JsonArray
   {
      try check_kind(kind)
      return project.data_of(kind).array_or_new(kind)
   }

   /// The names of a list's entries, in order.
   public static func names(_ project: BattleProject, _ kind: String) -> [String]
   {
      return project.rows(kind).map { $0.get("name", missing: "?").words }
   }

   /// An entry by name.
   public static func entry(_ project: BattleProject, _ kind: String, _ name: String) throws -> JsonObject
   {
      try check_kind(kind)

      guard let found = project.rows(kind).first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no \(singular(kind)) \(JsonText.repr(name))")
      }

      return found
   }

   /// A name no entry of a list has: the wished one, or it with a number.
   public static func unique_name(_ project: BattleProject, _ kind: String, _ base: String) throws -> String
   {
      try check_kind(kind)
      let taken = Set(project.names_of(kind))
      var number = FIRST_COPY_NUMBER
      var name = base

      while taken.contains(name)
      {
         name = "\(base) \(number)"
         number += 1
      }

      return name
   }

   /// The fields of a move that give its base of each move resource.
   static func move_base_fields(_ project: BattleProject) -> [String]
   {
      return project.rows("resources").filter { $0.text("scope") == "move" }.compactMap { $0.text("base") }
   }

   // -- editing ------------------------------------------------------------------------------------------------------

   private static func fill(_ entry: JsonObject, _ project: BattleProject, _ kind: String)
   {
      let first_type = project.rows("types").first?["name"] ?? "Plain"

      switch kind
      {
         case "moves":
            entry["type"] = first_type
            entry["category"] = project.rows("categories").first?["name"] ?? "physical"

            // A new move takes the category of its type where types have one.
            if project.section(BY_TYPE_KEY) != nil
            {
               entry.remove("category")
            }

            move_base_fields(project).forEach { entry[$0] = .int(NEW_RESOURCE_BASE) }

         case "species":
            entry["types"] = [first_type]
            entry["growth"] = .string(project.growth_names.first ?? "standard")
            entry["base"] = .integers(project.stat_names.map { _ in NEW_BASE_STAT })

         case "parties":
            // The computer player's profile of the first party, the game's usual choice.
            entry.set("ai", project.rows("parties").first?.text("ai").map(Json.string))

         default:
            break
      }
   }

   /// Adds an entry and says its name.
   /// - Parameters:
   ///   - copied: the entry it starts as a copy of, or nil for a new one.
   ///   - unique: whether a taken name gets a number instead of a refusal.
   @discardableResult
   public static func add(_ project: BattleProject, _ kind: String, _ given: String, copy_of copied: String? = nil,
                          unique: Bool = false) throws -> String
   {
      var name = try BattleEditing.name(given)

      if unique
      {
         name = try unique_name(project, kind, name)
      }
      else if try list(project, kind).objects.contains(where: { $0.text("name") == name })
      {
         throw DocumentError("there is already a \(singular(kind)) \(JsonText.repr(name))")
      }

      let made: JsonObject

      if let copied
      {
         made = try entry(project, kind, copied).copy()
      }
      else
      {
         made = new_entry(kind)
         fill(made, project, kind)
      }

      made["name"] = .string(name)
      try list(project, kind).append(.object(made))

      if kind == "types"
      {
         try CategoryEdits.type_added(project, name)
      }

      return name
   }

   /// Renames an entry and every reference to it: in the manifests, the effect logic, the bench scenarios and what the
   /// rename hooks follow.
   /// - Returns: how many references followed.
   @discardableResult
   public static func rename(_ project: BattleProject, _ kind: String, _ old: String, to given: String) throws -> Int
   {
      let new = try BattleEditing.name(given)

      guard new != old else
      {
         return 0
      }

      guard try !list(project, kind).objects.contains(where: { $0.text("name") == new }) else
      {
         throw DocumentError("there is already a \(singular(kind)) \(JsonText.repr(new))")
      }

      let renamed = try entry(project, kind, old)
      var count = try BattleReferences.follow(project, kind, old, to: new).count

      // The scenarios of the other lists follow with the effect logic.
      if !BattleReferences.LOGIC_LISTS.contains(kind)
      {
         count += try BenchFollow.rename(project, kind, old, to: new, "Rename \(singular(kind))").count
      }

      renamed["name"] = .string(new)
      return count
   }

   /// Removes an entry nothing refers to and the ruleset does not need.
   public static func remove(_ project: BattleProject, _ kind: String, _ name: String) throws
   {
      let removed = try entry(project, kind, name)

      // A type's own cells of the chart and the category tables go with it.
      let own = ["chart"] + TYPE_TABLES
      let users = try BattleReferences.users(project, kind, name).filter { kind != "types" || !own.contains($0) }

      guard users.isEmpty else
      {
         let shown = Set(users).sorted { $0.unicodeScalars.lexicographicallyPrecedes($1.unicodeScalars) }
            .prefix(BattleEditing.REFERENCES_SHOWN)
         throw DocumentError("\(singular(kind)) \(JsonText.repr(name)) is still used by: \(BattleChecks.listed(shown))")
      }

      let before = RulesetBinding.problem(project)

      if kind == "types"
      {
         ChartEdits.drop_type(project, name)
         TYPE_TABLES.forEach { project.section($0)?.remove(name) }
      }

      try list(project, kind).items.removeAll { $0.object === removed }
      try RulesetBinding.check_kept(project, "\(singular(kind)) \(JsonText.repr(name))", before)
   }

   /// Moves an entry up or down its list, whose order is the engine's numbering. Says whether there was room. When the
   /// first category changes, every move keeps its category.
   @discardableResult
   public static func move(_ project: BattleProject, _ kind: String, _ name: String, by delta: Int) throws -> Bool
   {
      let entries = try list(project, kind)
      let moved = try entry(project, kind, name)
      let first = entries.items.first?.object?.text("name")

      guard let index = entries.items.firstIndex(where: { $0.object === moved }),
            BattleEditing.move(entries, index, by: delta) else
      {
         return false
      }

      if kind == "categories"
      {
         CategoryEdits.keep_default(project, first)
      }

      return true
   }

   /// Sets one field of an entry; without a value the field goes. The compiler checks values, editors show its message.
   /// - Parameter keep_null: whether null is a value of the field.
   public static func set_field(_ project: BattleProject, _ kind: String, _ name: String, _ key: String, _ value: Json,
                                keep_null: Bool = false) throws
   {
      guard key != "name" else
      {
         throw DocumentError("use rename to change a name")
      }

      let changed = try entry(project, kind, name)

      if value.is_null && !keep_null
      {
         changed.remove(key)
      }
      else
      {
         changed[key] = value.copy()
      }

      if kind == "traits"
      {
         complete_trait(changed)
      }
   }

   private static let TRAIT_STAT_KEYS = ["up", "down"]
   private static let TRAIT_PERCENT_KEY = "pct"

   /// Gives a trait that raises or lowers a stat its percentages when it has none: unchanged ones, for the game to set.
   public static func complete_trait(_ trait: JsonObject)
   {
      if TRAIT_STAT_KEYS.contains(where: trait.has), !trait.has(TRAIT_PERCENT_KEY)
      {
         trait[TRAIT_PERCENT_KEY] = .integers(TRAIT_STAT_KEYS.map { _ in BattleChecks.PERCENT })
      }
   }
}
