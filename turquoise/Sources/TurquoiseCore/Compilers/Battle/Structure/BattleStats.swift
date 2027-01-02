/// A battle's stats, stages, move categories and traits (the engine's tools/battlec/stats.py).
public enum BattleStats
{
   /// What a stage scales, in the engine's order.
   public static let STAGE_KINDS = ["stat", "accuracy", "evasion", "crit"]

   /// The kinds a battle has at most one stage of.
   public static let SINGLE_STAGE_KINDS = ["accuracy", "evasion", "crit"]

   public static let MAX_CATEGORIES = 4

   /// Largest change of a stage by one effect.
   public static let MAX_STAGE_DELTA = 12

   private static let DAMAGING_FLAG = 1
   private static let TRAIT_FLAG = 1

   /// Inputs of a stage's formula: the value and the stage's value.
   private static let STAGE_FORMULA_ARGS = 2

   public static let CATEGORY_BY_TYPE_KEY = "category_by_type"
   public static let HIT_CATEGORY_KEY = "hit_category_by_type"

   private static let STAT_KEYS: Set = ["name", "label", "formula", "pool", "order", "odds", "trait", "transfer"]
   private static let STAGE_KEYS: Set = ["name", "kind", "stat", "label", "range", "table", "formula"]
   private static let CATEGORY_KEYS: Set = ["name", "offense", "defense"]
   private static let TRAIT_KEYS: Set = ["name", "up", "down", "pct"]

   /// A stat.
   public struct Stat
   {
      public let name: String
      public let label: [Int]
      public let formula: String

      /// Whether it is the hit points, decides the turn order, or takes part in odds.
      public let pool: Bool
      public let order: Bool
      public let odds: Bool

      /// Whether traits may change it.
      public let trait: Bool

      /// The number of its stage, or `BattleChecks.NONE8`.
      public internal(set) var stage = BattleChecks.NONE8

      /// The name another game finds it by.
      public let transfer: String

      public internal(set) var flags = 0

      /// What it can reach with this battle's data.
      public internal(set) var bounds: ValueRange?
   }

   /// A stage effects raise and lower.
   public struct Stage
   {
      public let name: String
      public let label: [Int]
      public let kind: String
      public let kind_id: Int

      /// The number of its stat, or `BattleChecks.NONE8`.
      public let stat: Int

      public let range: ValueRange
      public let table: [BattleValues.Ratio]?
      public let odds: [BattleValues.Ratio]?
      public let formula: String?
      public let formula_id: Int
   }

   /// A move category; one without stats does no damage.
   public struct Category
   {
      public let offense: Int
      public let defense: Int
      public let flags: Int

      /// Whether its moves do damage by the formula.
      public var is_damaging: Bool { flags & DAMAGING_FLAG != 0 }
   }

   /// A trait: a percentage per stat.
   public struct Trait
   {
      public let name: [Int]
      public let pct: [Int]
   }

   // -- stats --------------------------------------------------------------------------------------------------------

   /// Reads the stats.
   static func stats(_ value: Json, _ ruleset: Ruleset, _ ruleset_name: String, _ max_stats: Int, _ where_: String,
                     _ texts: BattleTexts) throws -> [Stat]
   {
      guard let entries = value.array, entries.count > 0 else
      {
         throw ManifestError("\(where_): stats must list at least one stat")
      }

      guard entries.count <= max_stats else
      {
         throw ManifestError("\(where_): at most \(max_stats) stats on this platform, got \(entries.count)")
      }

      _ = try BattleNames("stat", entries.items, "\(where_): stats")
      var found: [Stat] = []

      for (index, entry) in entries.items.enumerated()
      {
         let name = entry.object?.text("name") ?? ""
         let stat = try self.stat(entry, name, ruleset, ruleset_name, "\(where_): stats[\(index)] (\(name))", texts,
                                  used: Set(found.map(\.transfer)))
         found.append(stat)
      }

      for (key, is_chosen) in [("pool", \Stat.pool), ("order", \Stat.order)]
      {
         let chosen = found.filter { $0[keyPath: is_chosen] }.map(\.name)

         guard chosen.count == 1 else
         {
            throw ManifestError("\(where_): exactly one stat is the \(key) stat, got \(chosen.count)" +
                                (chosen.isEmpty ? "" : " (\(BattleChecks.listed(chosen)))"))
         }
      }

      let odds = found.filter(\.odds).map(\.name)

      guard odds.count <= 1 else
      {
         throw ManifestError("\(where_): at most one stat is the odds stat, got \(odds.count) " +
                             "(\(BattleChecks.listed(odds)))")
      }

      return found
   }

   private static func stat(_ value: Json, _ name: String, _ ruleset: Ruleset, _ ruleset_name: String,
                            _ where_: String, _ texts: BattleTexts, used: Set<String>) throws -> Stat
   {
      guard value.object?.has("stage") != true else
      {
         throw ManifestError("\(where_).stage is gone: a stat has a stage when \"stages\" lists one for it " +
                             "({\"stat\": \"\(name)\", \"range\": [lo, hi], \"table\": [...]})")
      }

      let entry = try BattleChecks.keys(value, STAT_KEYS, where_)

      guard BattleChecks.is_lower_name(name) else
      {
         throw ManifestError("\(where_): a stat name is a lower-case identifier")
      }

      let known = ruleset.stat_formulas.keys

      guard let formula = entry.text("formula"), known.contains(formula) else
      {
         throw ManifestError("\(where_).formula: names a stat formula of \(ruleset_name) (" +
                             "\(known.isEmpty ? "it has none" : BattleChecks.listed(known))), got " +
                             JsonText.repr(entry["formula"]))
      }

      let pool = try BattleChecks.flag(entry, "pool", false, where_)

      guard let transfer = entry.get("transfer", missing: .string(name)).text, !transfer.isEmpty,
            !used.contains(transfer) else
      {
         throw ManifestError("\(where_).transfer: a key no other stat uses")
      }

      let label = try texts.text(entry.get("label", missing: .string(name)), "\(where_).label")
      let order = try BattleChecks.flag(entry, "order", false, where_)
      let odds = try BattleChecks.flag(entry, "odds", false, where_)
      let trait = try BattleChecks.flag(entry, "trait", !pool, where_)
      return Stat(name: name, label: label, formula: formula, pool: pool, order: order, odds: odds, trait: trait,
                  transfer: transfer, flags: trait ? TRAIT_FLAG : 0)
   }

   // -- stages -------------------------------------------------------------------------------------------------------

   private static func stage_table(_ value: Json, is_crit: Bool, _ count: Int,
                                   _ where_: String) throws -> [BattleValues.Ratio]
   {
      let wrong = ManifestError("\(where_): \(count) \(is_crit ? "odds" : "[num, den] pairs"), one per stage of the " +
                                "range (lowest first)")

      guard let entries = value.array, entries.count == count else
      {
         throw wrong
      }

      guard !is_crit else
      {
         return try entries.items.map { try BattleChecks.odds($0, where_) }
      }

      let pairs = entries.items.compactMap(\.array).filter { $0.count == BattleChecks.PAIR }

      guard pairs.count == count else
      {
         throw wrong
      }

      return try pairs.map { pair in
         BattleValues.Ratio(try BattleChecks.integer(pair[0], 1, BattleChecks.U8_MAX, where_),
                            try BattleChecks.integer(pair[1], 1, BattleChecks.U8_MAX, where_))
      }
   }

   private static func stage_range(_ value: Json, _ where_: String) throws -> ValueRange
   {
      guard let ends = value.array, ends.count == BattleChecks.PAIR else
      {
         throw ManifestError("\(where_): [lo, hi] with lo <= 0 <= hi")
      }

      let limit = RulesetLanguage.STAGE_LIMIT
      return ValueRange(try BattleChecks.integer(ends[0], -limit, 0, where_),
                        try BattleChecks.integer(ends[1], 0, limit, where_))
   }

   /// Reads the stages, and gives each stat with one its number.
   static func stages(_ value: Json, _ stats: inout [Stat], _ ruleset: Ruleset, _ ruleset_name: String,
                      _ max_stats: Int, _ where_: String, _ texts: BattleTexts) throws -> [Stage]
   {
      guard let entries = value.is_null ? JsonArray() : value.array else
      {
         throw ManifestError("\(where_): stages must be a list")
      }

      let most = SINGLE_STAGE_KINDS.count + max_stats - 1

      guard entries.count <= most else
      {
         throw ManifestError("\(where_): at most \(most) stages on this platform")
      }

      var formula_ids: [String: Int] = [:]
      var found: [Stage] = []

      for (index, entry) in entries.items.enumerated()
      {
         let stage = try self.stage(entry, stats, found, ruleset, ruleset_name, "\(where_): stages[\(index)]", texts,
                                    &formula_ids)
         found.append(stage)

         if stage.stat != BattleChecks.NONE8
         {
            stats[stage.stat].stage = index
         }
      }

      return found
   }

   private static func stage_stat(_ entry: JsonObject, _ kind: String, _ stats: [Stat], _ before: [Stage],
                                  _ where_: String) throws -> Int
   {
      guard kind == STAGE_KINDS[0] else
      {
         guard !entry.has("stat") else
         {
            throw ManifestError("\(where_).stat: only a stage of kind stat names a stat")
         }

         guard !before.contains(where: { $0.kind == kind }) else
         {
            throw ManifestError("\(where_): a second \(kind) stage (at most one)")
         }

         return BattleChecks.NONE8
      }

      guard let name = entry.text("stat"), let index = index(of: name, in: stats), !stats[index].pool else
      {
         throw ManifestError("\(where_).stat: one of \(BattleChecks.listed(usable(stats))) (a stat other than the " +
                             "pool stat)")
      }

      guard stats[index].stage == BattleChecks.NONE8 else
      {
         throw ManifestError("\(where_).stat: \(name) already has a stage")
      }

      return index
   }

   private static func stage(_ value: Json, _ stats: [Stat], _ before: [Stage], _ ruleset: Ruleset,
                             _ ruleset_name: String, _ where_: String, _ texts: BattleTexts,
                             _ formula_ids: inout [String: Int]) throws -> Stage
   {
      let entry = try BattleChecks.keys(value, STAGE_KEYS, where_)
      let missing: Json = entry.has("stat") ? .string(STAGE_KINDS[0]) : .null

      guard let kind = entry.get("kind", missing: missing).text, let kind_id = STAGE_KINDS.firstIndex(of: kind) else
      {
         throw ManifestError("\(where_).kind: one of \(BattleChecks.listed(STAGE_KINDS)) (\"stat\" with \"stat\": a " +
                             "stat name)")
      }

      let stat = try stage_stat(entry, kind, stats, before, where_)
      let own_stat = stats.indices.contains(stat) ? stats[stat] : nil

      guard let name = entry.get("name", missing: .optional(own_stat?.name)).text, BattleChecks.is_lower_name(name),
            !before.contains(where: { $0.name == name }) else
      {
         throw ManifestError("\(where_).name: a lower-case identifier no other stage uses (a stat's stage defaults " +
                             "to the stat's name)")
      }

      let range = try stage_range(entry["range"], "\(where_).range (\(name))")
      let formula = entry["formula"]

      guard !entry.has("table") || formula.is_null else
      {
         throw ManifestError("\(where_) (\(name)): a table or a formula, not both")
      }

      let is_crit = kind == "crit"
      let table = entry.has("table") ? try stage_table(entry["table"], is_crit: is_crit, range.hi - range.lo + 1,
                                                       "\(where_).table (\(name))") : nil

      if !formula.is_null
      {
         guard !is_crit, let called = formula.text.flatMap({ ruleset.named_formulas[$0] }),
               called.inputs.count == STAGE_FORMULA_ARGS else
         {
            throw ManifestError("\(where_).formula (\(name)): a named formula of \(ruleset_name) with two args (the " +
                                "value and the stage value); the crit stage takes odds instead")
         }

         formula_ids[called.name] = formula_ids[called.name] ?? formula_ids.count
      }

      let label = entry.has("label") ? try texts.text(entry["label"], "\(where_).label")
                                     : try own_stat?.label ?? texts.text(.string(name), "\(where_).name")
      return Stage(name: name, label: label, kind: kind, kind_id: kind_id, stat: stat, range: range,
                   table: is_crit ? nil : table, odds: is_crit ? table : nil, formula: formula.text,
                   formula_id: formula.text.flatMap { formula_ids[$0] } ?? BattleChecks.NONE8)
   }

   /// The number of the stage of a kind, or nil.
   static func stage(of_kind kind: String, _ stages: [Stage]) -> Int? { stages.firstIndex { $0.kind == kind } }

   /// The first stat stage, when all stat stages scale alike.
   static func shared_stat_stage(_ stages: [Stage]) -> Int?
   {
      let staged = stages.filter { $0.kind == STAGE_KINDS[0] }

      guard let first = staged.first, staged.allSatisfy({ $0.range == first.range && $0.table == first.table &&
                                                          $0.formula == first.formula }) else
      {
         return nil
      }

      return stage(of_kind: STAGE_KINDS[0], stages)
   }

   /// What the pipelines read of a battle.
   static func battle_values(_ stages: [Stage], _ chart: TypeChart, stat_cap: Int, level_max: Int) -> BattleValues
   {
      let crit = stage(of_kind: "crit", stages)
      return BattleValues(stat_cap: stat_cap, level_max: level_max, stages: stages.map {
                             BattleValues.Stage(kind: $0.kind, range: $0.range, table: $0.table, odds: $0.odds,
                                                formula: $0.formula)
                          },
                          stat_stage: shared_stat_stage(stages), accuracy_stage: stage(of_kind: "accuracy", stages),
                          evasion_stage: stage(of_kind: "evasion", stages),
                          crit_stage: crit.flatMap { stages[$0].odds == nil ? nil : $0 }, chart: chart.battle_values)
   }

   /// A stat's number by name, or nil.
   static func index(of name: String, in stats: [Stat]) -> Int? { stats.firstIndex { $0.name == name } }

   /// The stats other than the hit points.
   static func usable(_ stats: [Stat]) -> [String] { stats.filter { !$0.pool }.map(\.name) }

   // -- categories ---------------------------------------------------------------------------------------------------

   /// Reads the move categories.
   static func categories(_ entries: [Json], _ stats: [Stat], _ where_: String) throws -> [Category]
   {
      return try entries.enumerated().map { index, value in
         let shown = value.object.map { $0["name"].words } ?? ""
         let place = "\(where_): categories[\(index)] (\(shown))"
         let entry = try BattleChecks.keys(value, CATEGORY_KEYS, place)

         guard entry.has("offense") == entry.has("defense") else
         {
            throw ManifestError("\(place): a damaging category names both offense and defense (neither: " +
                                "non-damaging)")
         }

         let numbers = try ["offense", "defense"].map { key in
            guard entry.has(key) else
            {
               return BattleChecks.NONE8
            }

            guard let name = entry.text(key), usable(stats).contains(name) else
            {
               throw ManifestError("\(place).\(key): one of \(BattleChecks.listed(usable(stats))) (a stat other than " +
                                   "the pool stat)")
            }

            return self.index(of: name, in: stats)!
         }

         return Category(offense: numbers[0], defense: numbers[1], flags: entry.has("offense") ? DAMAGING_FLAG : 0)
      }
   }

   /// The category each type gives its moves, or nil when moves choose their own.
   static func category_by_type(_ value: Json, _ types: [String], _ category_names: [String],
                                _ categories: [Category], _ where_: String,
                                key: String = CATEGORY_BY_TYPE_KEY) throws -> [Int]?
   {
      guard !value.is_null else
      {
         return nil
      }

      let place = "\(where_): \(key)"

      guard let given = value.object else
      {
         throw ManifestError("\(place): an object of type name -> damaging category name")
      }

      let unknown = given.keys.filter { !types.contains($0) }

      guard unknown.isEmpty else
      {
         throw ManifestError("\(place): unknown type(s) \(BattleChecks.listed(unknown)) (types: " +
                             "\(BattleChecks.listed(types)))")
      }

      let missing = types.filter { !given.has($0) }

      guard missing.isEmpty else
      {
         throw ManifestError("\(place): every type names its category; missing \(BattleChecks.listed(missing))")
      }

      return try types.map { type in
         guard let name = given.text(type), let index = category_names.firstIndex(of: name) else
         {
            throw ManifestError("\(place).\(type): one of \(BattleChecks.listed(category_names))")
         }

         guard categories[index].is_damaging else
         {
            throw ManifestError("\(place).\(type): \(name) is not a damaging category (one with offense and defense)")
         }

         return index
      }
   }

   /// The category a hit of each type has when it is not the move's own type.
   static func hit_category_by_type(_ value: Json, _ types: [String], _ category_names: [String],
                                    _ categories: [Category], by_type: [Int]?, _ where_: String) throws -> [Int]?
   {
      guard !value.is_null else
      {
         return by_type
      }

      guard by_type == nil else
      {
         throw ManifestError("\(where_): \(HIT_CATEGORY_KEY): the structure's \(CATEGORY_BY_TYPE_KEY) already " +
                             "decides the category of every type (hit types too); leave one out")
      }

      return try category_by_type(value, types, category_names, categories, where_, key: HIT_CATEGORY_KEY)
   }

   // -- traits -------------------------------------------------------------------------------------------------------

   /// Reads the traits, and checks that the ruleset takes their percentages.
   static func traits(_ entries: [Json], _ stats: [Stat], _ ruleset: Ruleset, _ ruleset_name: String,
                      _ where_: String, _ texts: BattleTexts) throws -> [Trait]
   {
      let plain = BattleChecks.PERCENT
      let changeable = stats.filter(\.trait).map(\.name)

      let traits = try entries.enumerated().map { index, value in
         let place = "\(where_): traits[\(index)]"
         let entry = try BattleChecks.keys(value, TRAIT_KEYS, place)
         let (up, down) = (entry["up"], entry["down"])
         var percents: [Json] = [.int(plain), .int(plain)]

         if !up.is_null || !down.is_null
         {
            guard let given = entry.array("pct"), given.count == percents.count else
            {
               throw ManifestError("\(place).pct: [raised %, lowered %] (a trait with \"up\" or \"down\" states its " +
                                   "percentages)")
            }

            percents = given.items
         }

         var pct = stats.map { _ in plain }

         for (key, value, percent) in [("up", up, percents[0]), ("down", down, percents[1])] where !value.is_null
         {
            guard let name = value.text, changeable.contains(name) else
            {
               throw ManifestError("\(place).\(key): one of \(BattleChecks.listed(changeable)) (a stat with the " +
                                   "trait flag)")
            }

            pct[self.index(of: name, in: stats)!] = try BattleChecks.integer(percent, 1, BattleChecks.U8_MAX,
                                                                             "\(place).pct")
         }

         if let name = up.text, up == down
         {
            pct[self.index(of: name, in: stats)!] = plain
         }

         return Trait(name: try texts.text(entry["name"], "\(place).name"), pct: pct)
      }

      let range = ruleset.inputs["trait_pct"] ?? ValueRange(plain, plain)

      if let outside = traits.flatMap({ $0.pct + [plain] }).first(where: { range.clamp($0) != $0 })
      {
         throw ManifestError("\(ruleset_name): input trait_pct range \(range.words) must include \(outside)")
      }

      return traits
   }
}
