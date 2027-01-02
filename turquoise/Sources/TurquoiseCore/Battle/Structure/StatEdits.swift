/// The stats of the structure: their order is the creature record's. Changes run inside `BattleProject.edit`.
public enum StatEdits
{
   private static let STATS_KEY = "stats"
   private static let EDITOR_KEY = "editor"
   private static let SHORT_KEY = "short"
   private static let TRANSFER_KEY = "transfer"
   private static let STAGE_FLAG = "stage"
   private static let DEFAULT_TARGETS = [BattlePlatform.DEFAULT_PLATFORM]
   private static let TARGETS_KEY = "targets"
   public static let NEW_BASE_STAT = 50

   /// The flags of a stat.
   public static let FLAGS = ["pool", "order", "odds", "stage", "trait"]

   /// Flags exactly one stat has, and flags at most one has.
   private static let ONE_OF_FLAGS = ["pool", "order"]
   private static let AT_MOST_ONE_FLAGS = ["odds"]

   /// What `set` changes.
   public static let PROPERTIES = ["label", "formula", "pool", "order", "odds", "stage", "trait", "transfer", "short"]

   /// A stat with its flags as the engine takes them.
   public struct Row
   {
      public let index: Int
      public let name: String?
      public let label: String?
      public let formula: String?

      /// Whether it is the hit points, decides the turn order, takes part in odds.
      public let pool: Bool
      public let order: Bool
      public let odds: Bool

      /// Whether it has a stage and traits may change it.
      public let stage: Bool
      public let trait: Bool

      /// The name another game finds it by.
      public let transfer: String?

      /// The editor's abbreviation.
      public let short: String?
      public let stage_index: Int?
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func stat(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let found = project.rows(STATS_KEY).first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no stat \(JsonText.repr(name)) (stats: \(BattleEditing.listed(project.stat_names)))")
      }

      return found
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      let staged = StageEdits.rows(project).filter { $0.stat != nil }

      return project.rows(STATS_KEY).enumerated().map { index, stat in
         let name = stat.text("name")
         let pool = stat["pool"].flag == true
         let stage = staged.last { $0.stat == name }

         return Row(index: index, name: name, label: stat.has("label") ? stat.text("label") : name,
                    formula: stat.text("formula"), pool: pool, order: stat["order"].flag == true,
                    odds: stat["odds"].flag == true, stage: stage != nil,
                    trait: stat.has("trait") ? stat["trait"].flag == true : !pool,
                    transfer: stat.has(TRANSFER_KEY) ? stat.text(TRANSFER_KEY) : name,
                    short: stat.child(EDITOR_KEY)?.text(SHORT_KEY), stage_index: stage?.index)
      }
   }

   /// The stat other games find by a key, besides one.
   private static func holder(of key: String, _ project: BattleProject, besides name: String? = nil) -> String?
   {
      return rows(project).first { $0.name != name && $0.transfer == key }?.name
   }

   private static func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a stat name is a lower-case identifier (got \(JsonText.repr(given)))")
      }

      guard name == current || !project.stat_names.contains(name) else
      {
         throw DocumentError("there is already a stat \(JsonText.repr(name))")
      }

      // A new stat's name is its transfer key, which two stats cannot share; a renamed one keeps its key.
      if current == nil, let holder = holder(of: name, project)
      {
         let shown = JsonText.repr(holder)
         throw DocumentError("\(JsonText.repr(name)) is the transfer key of the stat \(shown) (transfers find that " +
                             "stat by it): pick another name, or change \(shown)'s transfer key first")
      }

      return name
   }

   // -- limits -------------------------------------------------------------------------------------------------------

   /// Most stats a creature has on a platform.
   public static func max_stats(_ platform: String) throws -> Int
   {
      do
      {
         return try BattlePlatform.limits(platform).max_stats
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// The platforms the game of a file builds for, from its project manifest.
   public static func project_targets(_ path: String) throws -> [String]
   {
      guard let manifest = ProjectManifest.find(for: path) else
      {
         return DEFAULT_TARGETS
      }

      let given: Json

      do
      {
         given = try JsonText.load(manifest)[TARGETS_KEY]
      }
      catch
      {
         throw DocumentError("cannot read \(manifest): \(words(for: error))")
      }

      guard !given.is_null else
      {
         return DEFAULT_TARGETS
      }

      let known = BattlePlatform.PLATFORMS
      let names = given.array?.texts ?? []

      guard !names.isEmpty, names.count == given.array?.count, names.allSatisfy(known.contains) else
      {
         throw DocumentError("\(manifest): \(TARGETS_KEY) lists platforms (\(BattleChecks.listed(known))), got " +
                             JsonText.repr(given))
      }

      return names.enumerated().filter { !names[..<$0.offset].contains($0.element) }.map(\.element)
   }

   /// Most stats every target takes.
   static func stat_limit(_ targets: [String]?) throws -> Int
   {
      return try chosen(targets).map(max_stats).min() ?? 0
   }

   /// The given platforms, or the usual one without any.
   static func chosen(_ targets: [String]?) -> [String] { targets?.isEmpty == false ? targets! : DEFAULT_TARGETS }

   /// How many stats are used of what each target takes.
   public static func budget(_ project: BattleProject,
                             targets: [String]? = nil) throws -> [(target: String, used: Int, most: Int)]
   {
      let used = project.structure.data.array(STATS_KEY)?.count ?? 0
      return try chosen(targets).map { ($0, used, try max_stats($0)) }
   }

   /// What the stats and stages break on each target.
   public static func limit_problems(_ project: BattleProject, targets: [String]? = nil) throws -> [String]
   {
      let counts = (project.rows(STATS_KEY).count, StageEdits.rows(project).count)

      return try chosen(targets).flatMap { target in
         let limits = [("stats", counts.0, try max_stats(target)),
                       ("stages", counts.1, try StageEdits.max_stages([target]))]

         return limits.filter { $0.1 > $0.2 }
            .map { "\(target): \($0.1) \($0.0), the engine takes at most \($0.2)" }
      }
   }

   // -- references ---------------------------------------------------------------------------------------------------

   /// The places that name a stat; with a new name they follow.
   static func references(_ project: BattleProject, _ name: String, to new: String? = nil) throws -> [String]
   {
      var walk = ReferenceWalk(name, to: new)

      for category in project.rows("categories")
      {
         ["offense", "defense"].forEach { walk.value(category, $0, "category \(category["name"].words)") }
      }

      for trait in project.rows("traits")
      {
         ["up", "down"].forEach { walk.value(trait, $0, "trait \(trait["name"].words)") }
      }

      project.rows("resources").forEach { walk.value($0, "stat", "resource \($0["name"].words)") }

      // Code that names the stage follows only when the stage is named after the stat.
      let stage = StageEdits.stage(project, of: name)
      let lists = stage.map { StageEdits.name(of: $0) == name } == true ? [STATS_KEY, StageEdits.STAGES_KEY]
                                                                        : [STATS_KEY]
      let found = walk.found + FieldReferences.follow_stat(project.merged(), name, to: new)
      return try found + LogicReferences.per_owner(LogicReferences.follow(project, lists, name, to: new))
   }

   // -- editing ------------------------------------------------------------------------------------------------------

   private static func take_flag(_ project: BattleProject, _ flag: String, keep: JsonObject)
   {
      project.rows(STATS_KEY).filter { $0 !== keep }.forEach { $0.remove(flag) }
   }

   /// Every species' base stats, made when missing, and those of the forms that give their own.
   private static func base_lists(_ project: BattleProject) -> [JsonArray]
   {
      return project.rows("species").flatMap { species in
         [species.array_or_new("base")] + species.objects("forms").compactMap { $0.array("base") }
      }
   }

   private static func training_yields(_ project: BattleProject) -> JsonObject?
   {
      return project.section("training")?.child("yields")
   }

   private static func check_formula(_ project: BattleProject, _ formula: String) throws
   {
      let known = RulesetFormulas.stat_formulas(project)

      guard known.isEmpty || known.contains(formula) else
      {
         throw DocumentError("no stat formula \(JsonText.repr(formula)) in the ruleset (stat formulas: " +
                             "\(BattleChecks.listed(known)))")
      }
   }

   /// Adds a stat and says its place; every species gets a base value for it.
   /// - Parameters:
   ///   - formula: the ruleset's stat formula; nil takes the other stats'.
   ///   - base: every species' value.
   ///   - targets: the platforms the game builds for, whose limits hold.
   ///   - flags: the flags it states, by name.
   @discardableResult
   public static func add(_ project: BattleProject, _ given: String, label: String? = nil, formula: String? = nil,
                          at index: Int? = nil, base: Int = NEW_BASE_STAT, targets: [String]? = nil,
                          flags: [(String, Bool)] = []) throws -> Int
   {
      let name = try check_name(project, given)
      let unknown = flags.map(\.0).filter { !FLAGS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("unknown stat flag(s) \(BattleChecks.listed(unknown)) (flags: " +
                             "\(BattleChecks.listed(FLAGS)))")
      }

      let most = try stat_limit(targets)
      let stats = project.structure.data.array_or_new(STATS_KEY)

      guard stats.count < most else
      {
         throw DocumentError("at most \(most) stats on \(BattleChecks.listed(chosen(targets)))")
      }

      if let formula
      {
         try check_formula(project, formula)
      }

      let rows = rows(project)

      guard let formula = formula ?? rows.first(where: { !$0.pool })?.formula ?? rows.first?.formula else
      {
         throw DocumentError("name the stat's formula (a stat formula of the ruleset)")
      }

      let shown = label?.trimmed ?? ""
      let stat = JsonObject([("name", .string(name)), ("label", .string(shown.isEmpty ? name : shown)),
                             ("formula", .string(formula))])

      for (flag, value) in flags where flag != STAGE_FLAG && (value || !AT_MOST_ONE_FLAGS.contains(flag))
      {
         stat[flag] = .bool(value)
      }

      let is_pool = flags.contains { $0.0 == "pool" && $0.1 }
      let is_staged = flags.last { $0.0 == STAGE_FLAG }?.1 ?? !is_pool

      guard !is_staged || !is_pool else
      {
         throw DocumentError("the pool stat has no stage")
      }

      let place = BattleEditing.place(index, in: stats.count)
      stats.items.insert(.object(stat), at: place)

      for flag in ONE_OF_FLAGS + AT_MOST_ONE_FLAGS where stat[flag].flag == true
      {
         take_flag(project, flag, keep: stat)
      }

      base_lists(project).forEach { $0.items.insert(.int(base), at: min(place, $0.count)) }

      if is_staged
      {
         try StageEdits.add(project, StageEdits.STAT_KIND, stat: name, at: StageEdits.stat_stage_index(project),
                            targets: targets)
      }

      return place
   }

   /// Removes a stat with its base values, stage and training yield; traits stop changing it. The pool and order stats
   /// stay, and so does one that categories, resources, effect code or the ruleset need.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let removed = try stat(project, name)

      if let flag = ONE_OF_FLAGS.first(where: { removed[$0].flag == true })
      {
         throw DocumentError("\(name) is the \(flag) stat: make another stat the \(flag) stat first")
      }

      let users = try references(project, name).filter { !$0.hasPrefix("trait ") }

      guard users.isEmpty else
      {
         let shown = Set(users).sorted().prefix(BattleEditing.REFERENCES_SHOWN)
         throw DocumentError("stat \(JsonText.repr(name)) is still used by: \(BattleChecks.listed(shown))")
      }

      let before = RulesetBinding.problem(project)
      let place = project.structure.data.position(in: STATS_KEY, of: removed) ?? 0

      for trait in project.rows("traits")
      {
         ["up", "down"].filter { trait.text($0) == name }.forEach(trait.remove)
      }

      base_lists(project).filter { place < $0.count }.forEach { $0.items.remove(at: place) }
      training_yields(project)?.remove(name)
      StageEdits.drop_stat(project, name)
      RecordEdits.drop_transfer_stat(project, name)
      project.structure.data.array(STATS_KEY)?.items.removeAll { $0.object === removed }
      try RulesetBinding.check_kept(project, "stat \(JsonText.repr(name))", before)
   }

   /// Moves a stat up or down with every species' base value. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let moved = try stat(project, name)

      guard let stats = project.structure.data.array(STATS_KEY),
            let place = project.structure.data.position(in: STATS_KEY, of: moved),
            BattleEditing.move(stats, place, by: delta) else
      {
         return false
      }

      let other = place + delta
      base_lists(project).filter { max(place, other) < $0.count }.forEach { $0.items.swapAt(place, other) }
      return true
   }

   /// Renames a stat with what names it, and says how much did. Its transfer key stays the old name, so other games
   /// still find it.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> Int
   {
      let renamed = try stat(project, old)
      let new = try check_name(project, given, current: old)

      guard new != old else
      {
         return 0
      }

      var count = try references(project, old, to: new).count
      renamed["name"] = .string(new)

      if let yields = training_yields(project), yields.has(old)
      {
         yields.rename_in_place(old, to: new)
         count += 1
      }

      StageEdits.rename_stat(project, old, to: new)
      RecordEdits.rename_transfer_stat(project, old, to: new)

      if !renamed.has(TRANSFER_KEY)
      {
         renamed[TRANSFER_KEY] = .string(old)
      }

      if renamed.text(TRANSFER_KEY) == new
      {
         renamed.remove(TRANSFER_KEY)
      }

      return count
   }

   /// Sets one flag of a stat, or its default without a value. A flag one stat has moves to it from the others.
   private static func set_flag(_ project: BattleProject, _ stat: JsonObject, _ name: String, _ flag: String,
                                _ value: Bool?) throws
   {
      if flag == "pool", value == true, StageEdits.stage(project, of: name) != nil
      {
         throw DocumentError("\(name) has a stage, and the pool stat has none: take its stage off first")
      }

      if ONE_OF_FLAGS.contains(flag), value != true, stat[flag].flag == true
      {
         throw DocumentError("\(name) is the \(flag) stat: set \(flag) on another stat instead")
      }

      let is_default = value == nil || AT_MOST_ONE_FLAGS.contains(flag) && value != true
      stat.set(flag, is_default ? nil : value.map(Json.bool))

      if value == true, (ONE_OF_FLAGS + AT_MOST_ONE_FLAGS).contains(flag)
      {
         take_flag(project, flag, keep: stat)
      }
   }

   /// Gives a stat a stage or takes it off.
   private static func set_stage_flag(_ project: BattleProject, _ stat: JsonObject, _ name: String,
                                      _ value: Bool?) throws
   {
      let is_pool = stat["pool"].flag == true
      let stage = StageEdits.stage(project, of: name)

      if value ?? !is_pool
      {
         guard stage == nil else
         {
            return
         }

         guard !is_pool else
         {
            throw DocumentError("\(name) is the pool stat, which has no stage")
         }

         try StageEdits.add(project, StageEdits.STAT_KIND, stat: name, at: StageEdits.stat_stage_index(project),
                            targets: try project.targets())
      }
      else if let stage
      {
         try StageEdits.remove(project, StageEdits.name(of: stage) ?? "")
      }
   }

   /// Changes one property of a stat; null puts its default back.
   public static func set(_ project: BattleProject, _ name: String, _ key: String, _ value: Json) throws
   {
      let changed = try stat(project, name)

      guard PROPERTIES.contains(key) else
      {
         throw DocumentError("unknown stat property \(JsonText.repr(key)) (properties: " +
                             "\(BattleChecks.listed(PROPERTIES)); the name: rename)")
      }

      if FLAGS.contains(key)
      {
         guard value.is_null || value.flag != nil else
         {
            throw DocumentError("\(key): true or false")
         }

         return try key == STAGE_FLAG ? set_stage_flag(project, changed, name, value.flag)
                                      : set_flag(project, changed, name, key, value.flag)
      }

      let text = value.text?.trimmed

      guard value.is_null || text?.isEmpty == false else
      {
         throw DocumentError("\(key): a non-empty text")
      }

      switch key
      {
         case "formula":
            guard let text else
            {
               throw DocumentError("a stat always names its formula")
            }

            try check_formula(project, text)

         case TRANSFER_KEY:
            if let holder = holder(of: text ?? name, project, besides: name)
            {
               throw DocumentError("the transfer key \(JsonText.repr(text ?? name)) is the stat " +
                                   "\(JsonText.repr(holder))'s already (each stat needs its own key)")
            }

         case SHORT_KEY:
            let own = changed.child(EDITOR_KEY) ?? JsonObject()
            own.set(SHORT_KEY, .optional(text))
            changed.set(EDITOR_KEY, own.count > 0 ? .some(.object(own)) : .none)
            return

         default:
            break
      }

      changed.set(key, .optional(text))
   }
}
