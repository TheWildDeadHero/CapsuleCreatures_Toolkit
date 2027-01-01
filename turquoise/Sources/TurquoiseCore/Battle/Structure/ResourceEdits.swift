/// The pools a battle keeps, such as hit points and move points. Changes run inside `BattleProject.edit`.
public enum ResourceEdits
{
   static let RESOURCES_KEY = BattleResources.RESOURCES_KEY
   public static let BATTLER = BattleResources.SCOPES[0]
   public static let MOVE = BattleResources.SCOPES[1]
   private static let FAINT = "faint"
   private static let NOTHING = "none"

   /// The base a move gets of a new move resource.
   static let NEW_BASE = 10

   /// What `set` changes.
   public static let PROPERTIES = ["label", "stat", "base", "max", "raises", "persist", "empty", "regen"]
   private static let BATTLER_KEYS = ["stat"]
   private static let MOVE_KEYS = ["base", "max", "raises"]
   private static let KEY_ORDER = ["name", "label", "scope"] + PROPERTIES.dropFirst()

   /// The numbers a regeneration may be.
   public static let REGEN_RANGE = -0x8000...0x7FFF
   private static let REGEN_RUN = "regen"

   /// Roles that hold a creature's form belong to the transformation.
   private static let FORM_SECTION = "transformation"
   private static let FORM_ROLE = "form_role"

   /// A resource with its keys as the engine takes them.
   public struct Row
   {
      public let index: Int
      public let name: String?
      public let label: String?
      public let scope: String?
      public let stat: String?
      public let base: String?
      public let max: String?
      public let raises: String?
      public let persist: String?
      public let empty: String?

      /// A number or the name of a formula.
      public let regen: Json

      /// How many moves pay it.
      public let payers: Int
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func listed(_ project: BattleProject) -> [JsonObject] { project.rows(RESOURCES_KEY) }

   private static func shown(_ names: [String], none: String = "none") -> String
   {
      return BattleEditing.listed(names, none: none)
   }

   /// The names of the resources, or of those of one scope.
   public static func names(_ project: BattleProject, scope: String? = nil) -> [String]
   {
      return listed(project).filter { scope == nil || $0.text("scope") == scope }.compactMap { $0.text("name") }
   }

   static func resource(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let found = listed(project).first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no resource \(JsonText.repr(name)) (resources: \(shown(names(project))))")
      }

      return found
   }

   /// The roles the resources are kept in: the engine fills them with full pools.
   public static func persist_roles(_ project: BattleProject) -> [String]
   {
      return listed(project).compactMap { $0.text("persist") }
   }

   /// What of the resources names a role.
   static func users(_ project: BattleProject, of_role role: String) -> [String]
   {
      return listed(project).flatMap { entry in
         ["persist", "raises"].filter { entry.text($0) == role }.map { "resource \(entry["name"].words) \($0)" }
      }
   }

   /// Follows a role's rename.
   static func rename_role(_ project: BattleProject, _ old: String, to new: String)
   {
      var walk = ReferenceWalk(old, to: new)
      listed(project).forEach { entry in ["persist", "raises"].forEach { walk.value(entry, $0, "") } }
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      return listed(project).enumerated().map { index, entry in
         let name = entry.text("name")
         return Row(index: index, name: name, label: entry.has("label") ? entry.text("label") : name,
                    scope: entry.text("scope"), stat: entry.text("stat"), base: entry.text("base"),
                    max: entry.text("max"), raises: entry.text("raises"), persist: entry.text("persist"),
                    empty: entry.has("empty") ? entry.text("empty") : NOTHING, regen: entry["regen"],
                    payers: name.map { MoveCosts.payers(project, $0) } ?? 0)
      }
   }

   // -- limits -------------------------------------------------------------------------------------------------------

   /// Most resources of a scope every platform's engine holds.
   public static func most(_ scope: String, targets: [String]? = nil) throws -> Int
   {
      do
      {
         return try StatEdits.chosen(targets).map { target in
            let limits = try BattlePlatform.limits(target)
            return scope == MOVE ? limits.max_move_resources : limits.max_battler_resources
         }.min() ?? 0
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// The resources used of what a platform holds.
   public struct Budget
   {
      public let target: String
      public let battler: Int
      public let most_battler: Int
      public let move: Int
      public let most_move: Int
   }

   public static func budget(_ project: BattleProject, targets: [String]? = nil) throws -> [Budget]
   {
      return try StatEdits.chosen(targets).map { target in
         Budget(target: target, battler: names(project, scope: BATTLER).count,
                most_battler: try most(BATTLER, targets: [target]),
                move: names(project, scope: MOVE).count, most_move: try most(MOVE, targets: [target]))
      }
   }

   /// What is wrong with the resources, or nil.
   public static func problem(_ project: BattleProject, targets: [String]? = nil) -> String?
   {
      do
      {
         _ = try project.compiled_resources(for: StatEdits.chosen(targets))
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// How many formulas the resources and the moves' costs name; the engine numbers at most `BattleChecks.NONE8`.
   public static func formula_count(_ project: BattleProject) -> Int
   {
      let own = listed(project).flatMap { [$0.text("max"), $0.text("regen")] }.compactMap { $0 }
      return Set(own + MoveCosts.formulas(project)).count
   }

   /// The highest value each resource's pool holds.
   public static func pool_caps(_ project: BattleProject) -> OrderedMap<String, Int>
   {
      if let whole = try? project.compiled()
      {
         let context = BattleResources.Context(ruleset: whole.ruleset, ruleset_name: whole.ruleset_name,
                                               layout: whole.layout)
         return caps(whole.resources, context, whole.stats, whole.rules.stat_cap)
      }

      guard let part = try? project.compiled_resources(for: [BattlePlatform.DEFAULT_PLATFORM]) else
      {
         return OrderedMap()
      }

      return caps(part.resources, part.context, part.stats, project.stat_cap)
   }

   private static func caps(_ resources: [BattleResources.Resource], _ context: BattleResources.Context,
                            _ stats: [BattleStats.Stat], _ stat_cap: Int) -> OrderedMap<String, Int>
   {
      let checks = ResourceChecks(resources: resources, moves: [], context: context, stats: stats, stat_cap: stat_cap)
      return OrderedMap(resources.map { ($0.name, checks.pool_cap($0)) })
   }

   // -- choices ------------------------------------------------------------------------------------------------------

   /// The ruleset's named formulas of two arguments, which a maximum, a regeneration and a cost take.
   public static func formula_choices(_ project: BattleProject) -> [String]
   {
      let formulas = project.ruleset.data.child("formulas").map { Array($0.entries) } ?? []
      return formulas.filter { $0.1.object?.array("args")?.count == BattleChecks.PAIR }.map(\.0)
   }

   /// The stat of the hit points.
   public static func pool_stat(_ project: BattleProject) -> String?
   {
      return project.rows("stats").first { $0["pool"].flag == true }?.text("name")
   }

   /// The roles a resource may be kept in or read its raises from: of its shape, and no other resource's.
   public static func role_choices(_ project: BattleProject, _ scope: String, current: String? = nil) -> [String]
   {
      let wanted = scope == MOVE ? RecordEdits.move_slots(project) : 1
      let others = listed(project).filter { $0.text("name") != current }
      let taken = Set(others.flatMap { [$0.text("persist"), $0.text("raises")] } +
                      [project.section(FORM_SECTION)?.text(FORM_ROLE)])
      let bits = BattleResources.STORAGE_ROLE_BITS[scope] ?? 0

      return RecordEdits.rows(project).filter { row in
         let is_right = row.kind == .custom ||
                        row.kind == .engine && BattleResources.ENGINE_STORAGE_ROLES[row.name ?? ""] == scope
         return is_right && row.count == wanted && row.width.map { $0 <= bits } == true && !taken.contains(row.name)
      }.compactMap(\.name)
   }

   // -- checks -------------------------------------------------------------------------------------------------------

   private static func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a resource name is a lower-case identifier (got \(JsonText.repr(name)))")
      }

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a resource \(JsonText.repr(name))")
      }

      return name
   }

   private static func check_base(_ project: BattleProject, _ given: Json, current: String? = nil) throws -> String
   {
      let taken = BattleResources.MOVE_FIELDS

      guard let field = given.text?.trimmed, BattleChecks.is_lower_name(field), !taken.contains(field) else
      {
         let value = given.text.map { Json.string($0.trimmed) } ?? given
         throw DocumentError("a base is a move field: a lower-case identifier that is none of the move's own fields " +
                             "(\(BattleChecks.listed(taken.subtracting(["editor"]).sorted()))); got " +
                             JsonText.repr(value))
      }

      if let other = listed(project).first(where: { $0.text("base") == field && $0.text("name") != current })
      {
         throw DocumentError("the resource \(JsonText.repr(other["name"])) reads the move field " +
                             "\(JsonText.repr(field)) already")
      }

      return field
   }

   private static func arguments(_ use: String) -> String
   {
      return BattleChecks.listed(BattleResources.FORMULA_ARGS[use] ?? [])
   }

   private static func check_formula(_ project: BattleProject, _ name: Json, _ use: String) throws -> Json
   {
      let choices = formula_choices(project)

      guard name.text.map(choices.contains) == true else
      {
         throw DocumentError("a \(use) formula is a named formula of the ruleset with \"args\" (\(arguments(use))); " +
                             "named formulas of two args: \(shown(choices))")
      }

      return name
   }

   /// An amount: a whole number in a range, or a named formula.
   static func check_amount(_ project: BattleProject, _ given: Json, _ use: String,
                            _ range: ClosedRange<Int>) throws -> Json
   {
      let text = given.text?.trimmed
      let number = text.map { Int($0) } ?? given.integer

      if let text, number == nil
      {
         return try check_formula(project, .string(text), use)
      }

      guard let number, range.contains(number) else
      {
         throw DocumentError("a \(use) amount is a whole number from \(range.lowerBound) to \(range.upperBound) or a " +
                             "named formula (got \(JsonText.repr(number.map(Json.int) ?? given)))")
      }

      return .int(number)
   }

   private static func check_scope(_ scope: String) throws
   {
      guard BattleResources.SCOPES.contains(scope) else
      {
         throw DocumentError("a resource's scope is one of \(BattleChecks.listed(BattleResources.SCOPES)) (got " +
                             "\(JsonText.repr(scope)))")
      }
   }

   private static func check_role(_ project: BattleProject, _ entry: JsonObject, _ key: String,
                                  _ value: Json) throws -> Json
   {
      guard !value.is_null else
      {
         return value
      }

      guard key != "raises" || !entry["max"].is_null else
      {
         throw DocumentError("raises only change a max formula of (\(arguments("max"))): give " +
                             "\(entry["name"].words) a max formula first")
      }

      let scope = entry.text("scope") ?? ""
      let choices = role_choices(project, scope, current: entry.text("name"))

      guard let role = value.text, choices.contains(role) else
      {
         throw DocumentError("\(key): a record role of the layout fitting a \(scope) pool and no other resource's " +
                             "(\(shown(choices, none: "none: add one on the Record page")))")
      }

      guard key != "persist" || ProgressionEdits.fillers(project, role).isEmpty else
      {
         throw DocumentError("the generation list sets \(JsonText.repr(role)); a persisted pool's role is filled by " +
                             "the engine (remove those entries on the Progression page first)")
      }

      return value
   }

   private static func check_empty(_ project: BattleProject, _ entry: JsonObject, _ given: Json) throws -> Json
   {
      let value: Json = given.is_null ? .string(NOTHING) : given
      let rules = BattleResources.EMPTY_RULES
      let pool = pool_stat(project)

      guard let rule = value.text, rules.contains(rule) else
      {
         throw DocumentError("empty: one of \(BattleChecks.listed(rules))")
      }

      guard rule != FAINT || entry.text("scope") == BATTLER && entry.text("stat") == pool else
      {
         throw DocumentError("only a battler resource on the pool stat (\(pool ?? "None")) faints its battler")
      }

      guard rule == FAINT || entry.text("empty") != FAINT else
      {
         throw DocumentError("\(entry["name"].words) is the faint resource: make another resource the faint one " +
                    "instead")
      }

      return value
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Makes a change; refuses it with the engine's words when the resources or the whole data break by it.
   static func keeping<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      let targets = try project.targets()
      return try project.guarded { try project.keeping({ try project.compiled_resources(for: targets) }, change) }
   }

   private static func free_stat(_ project: BattleProject) -> String?
   {
      let used = listed(project).map { $0.text("stat") } + [pool_stat(project)]
      return project.stat_names.first { !used.contains($0) }
   }

   private static func put_in_order(_ entry: JsonObject)
   {
      let entries = Array(entry.entries)
      let ordered = KEY_ORDER.compactMap { key in entries.first { $0.0 == key } } +
                    entries.filter { !KEY_ORDER.contains($0.0) }
      entry.keys.forEach { entry.remove($0) }
      ordered.forEach { entry[$0.0] = $0.1 }
   }

   /// Adds a resource and says its place. A battler resource takes its highest value from a stat; a move resource reads
   /// its base from a move field, which every move gets.
   @discardableResult
   public static func add(_ project: BattleProject, _ given: String, _ scope: String, label: String? = nil,
                          stat: String? = nil, base: String? = nil, at index: Int? = nil,
                          targets chosen: [String]? = nil) throws -> Int
   {
      let name = try check_name(project, given)
      try check_scope(scope)
      let targets = try chosen?.isEmpty == false ? chosen! : project.targets()
      let most = try most(scope, targets: targets)

      guard names(project, scope: scope).count < most else
      {
         throw DocumentError("at most \(most) \(scope) resources on \(BattleChecks.listed(targets))")
      }

      let title = label?.trimmed ?? ""
      let entry = JsonObject([("name", .string(name)), ("label", .string(title.isEmpty ? name : title)),
                              ("scope", .string(scope))])

      if scope == BATTLER
      {
         let chosen = stat ?? free_stat(project)

         guard let chosen, project.stat_names.contains(chosen) else
         {
            throw DocumentError("a battler resource's maximum is a stat " +
                                "(\(BattleChecks.listed(project.stat_names))); got " +
                                "\(JsonText.repr(Json.optional(chosen))) (add the stat on the Stats page first)")
         }

         entry["stat"] = .string(chosen)
      }
      else
      {
         entry["base"] = .string(try check_base(project, .string(base ?? name)))
      }

      return try keeping(project) {
         let list = project.data_of(RESOURCES_KEY).array_or_new(RESOURCES_KEY)
         let place = BattleEditing.place(index, in: list.count)
         list.items.insert(.object(entry), at: place)

         if let field = entry.text("base")
         {
            MoveCosts.add_base(project, field)
         }

         return place
      }
   }

   /// Removes a resource nothing names, and a move resource's field from every move.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let entry = try resource(project, name)

      guard entry.text("empty") != FAINT else
      {
         throw DocumentError("\(name) is the faint resource (hit points): every battle needs it")
      }

      let users = MoveCosts.users(project, name) +
                  LogicReferences.per_owner(try LogicReferences.follow(project, [RESOURCES_KEY], name, to: nil))

      guard users.isEmpty else
      {
         throw DocumentError("resource \(JsonText.repr(name)) is still used by: " +
                             BattleChecks.listed(users.prefix(BattleEditing.REFERENCES_SHOWN)))
      }

      let before = RulesetBinding.problem(project)

      try keeping(project) {
         if entry.text("scope") == MOVE, let field = entry.text("base")
         {
            MoveCosts.remove_base(project, field)
         }

         let data = project.data_of(RESOURCES_KEY)
         data.position(in: RESOURCES_KEY, of: entry).map { _ = data.array(RESOURCES_KEY)?.items.remove(at: $0) }
      }

      try RulesetBinding.check_kept(project, "resource \(JsonText.repr(name))", before)
   }

   /// Moves a resource up or down: costs are paid in the list's order.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let entry = try resource(project, name)
      let data = project.data_of(RESOURCES_KEY)

      guard let list = data.array(RESOURCES_KEY), let from = data.position(in: RESOURCES_KEY, of: entry),
            list.items.indices.contains(from + delta) else
      {
         return false
      }

      try keeping(project) { list.items.swapAt(from, from + delta) }
      return true
   }

   /// Renames a resource; the moves' costs, a move field of the same name and the effect logic follow. Says how many
   /// places did.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> Int
   {
      let entry = try resource(project, old)
      let new = try check_name(project, given, current: old)

      guard new != old else
      {
         return 0
      }

      let has_base = entry.text("scope") == MOVE && entry.text("base") == old

      if has_base
      {
         _ = try check_base(project, .string(new), current: old)
      }

      let count = try keeping(project) {
         entry["name"] = .string(new)
         let costs = MoveCosts.rename(project, old, to: new)

         if has_base
         {
            entry["base"] = .string(new)
            MoveCosts.rename_base(project, old, to: new)
         }

         let found = try LogicReferences.follow(project, [RESOURCES_KEY], old, to: new, "Rename resource")
         return costs + LogicReferences.per_owner(found).count
      }

      return count + (has_base ? project.rows("moves").count { $0.has(new) } : 0)
   }

   /// Changes whose pool a resource is, the battler's or each move's. What only the other kind has goes.
   @discardableResult
   public static func set_scope(_ project: BattleProject, _ name: String, _ scope: String) throws -> Bool
   {
      let entry = try resource(project, name)
      try check_scope(scope)

      guard entry.text("scope") != scope else
      {
         return false
      }

      guard entry.text("empty") != FAINT else
      {
         throw DocumentError("\(name) is the faint resource: it is a battler resource")
      }

      let most = try most(scope)

      guard names(project, scope: scope).count < most else
      {
         throw DocumentError("at most \(most) \(scope) resources")
      }

      let stat = scope == BATTLER ? free_stat(project) : nil

      guard scope != BATTLER || stat != nil else
      {
         throw DocumentError("every stat is another resource's maximum (or the pool stat): add a stat first")
      }

      let base = try scope == MOVE ? check_base(project, .string(name), current: name) : nil

      try keeping(project) {
         let old_base = entry.text("base")
         (BATTLER_KEYS + MOVE_KEYS + ["persist"]).forEach { entry.remove($0) }
         entry["scope"] = .string(scope)
         entry.set("stat", stat.map(Json.string))
         entry.set("base", base.map(Json.string))

         if let base
         {
            MoveCosts.add_base(project, base)
         }
         else if let old_base
         {
            MoveCosts.remove_base(project, old_base)
         }

         put_in_order(entry)
      }

      return true
   }

   /// Sets one property of a resource; null puts the engine's own in place.
   public static func set(_ project: BattleProject, _ name: String, _ key: String, _ given: Json) throws
   {
      let entry = try resource(project, name)

      guard PROPERTIES.contains(key) else
      {
         throw DocumentError("unknown resource key \(JsonText.repr(key)) (keys: \(BattleChecks.listed(PROPERTIES)); " +
                             "the name: rename, the scope: scope)")
      }

      let is_battler_key = BATTLER_KEYS.contains(key)
      let owner = is_battler_key ? BATTLER : MOVE

      guard given.is_null || !(is_battler_key || MOVE_KEYS.contains(key)) || entry.text("scope") == owner else
      {
         throw DocumentError("only a \(owner) resource has a \(key)")
      }

      let value = try checked(project, entry, name, key, given)
      let (old_base, other) = (entry.text("base"), listed(project).first { $0.text("empty") == FAINT })

      try keeping(project) {
         let is_default = key == "empty" && value.text == NOTHING || key == "label" && value.text == name
         entry.set(key, value.is_null || is_default ? nil : value)
         put_in_order(entry)

         switch key
         {
            case "base":
               old_base.map { MoveCosts.rename_base(project, $0, to: value.words) }
               MoveCosts.add_base(project, value.words)

            case "empty" where value.text == FAINT && other !== entry:
               other?.remove("empty")

            case "regen" where !value.is_null:
               try add_regen_phase(project)

            default:
               break
         }
      }
   }

   private static func checked(_ project: BattleProject, _ entry: JsonObject, _ name: String, _ key: String,
                               _ given: Json) throws -> Json
   {
      switch key
      {
         case "label":
            guard given.is_null || given.text?.trimmed.isEmpty == false else
            {
               throw DocumentError("label: a non-empty text")
            }

            return .string(given.text?.trimmed ?? name)

         case "stat":
            let pool = pool_stat(project)

            guard let stat = given.text, project.stat_names.contains(stat) else
            {
               throw DocumentError("stat: one of \(BattleChecks.listed(project.stat_names))")
            }

            guard entry.text("empty") != FAINT || stat == pool else
            {
               throw DocumentError("\(name) is the faint resource: its maximum is the pool stat (\(pool ?? "None"))")
            }

            return given

         case "base":
            guard !given.is_null else
            {
               throw DocumentError("a move resource always reads a base field")
            }

            return .string(try check_base(project, given, current: name))

         case "max":
            guard !given.is_null else
            {
               guard entry["raises"].is_null else
               {
                  throw DocumentError("\(name)'s raises change its max formula: take the raises off first")
               }

               return given
            }

            return try check_formula(project, given, key)

         case "raises", "persist":
            return try check_role(project, entry, key, given)

         case "empty":
            return try check_empty(project, entry, given)

         default:
            return try given.is_null ? given : check_amount(project, given, key, REGEN_RANGE)
      }
   }

   /// A regeneration needs its phase at the end of the turn.
   private static func add_regen_phase(_ project: BattleProject) throws
   {
      if !TurnEdits.phases(project).contains(where: { $0.run == REGEN_RUN })
      {
         try TurnEdits.add_phase(project, REGEN_RUN)
      }
   }
}
