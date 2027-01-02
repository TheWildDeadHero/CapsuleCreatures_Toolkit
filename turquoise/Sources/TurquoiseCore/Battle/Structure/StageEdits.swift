import Foundation

/// The stages of the structure, which effects raise and lower: a stat's, accuracy, evasion and critical hits. Changes
/// run inside `BattleProject.edit`.
public enum StageEdits
{
   static let STAGES_KEY = "stages"
   static let STAT_KIND = BattleStats.STAGE_KINDS[0]
   static let CRIT_KIND = BattleStats.STAGE_KINDS[3]

   /// How a stage scales a value.
   public enum Mode: String, CaseIterable
   {
      case table, formula, none
   }

   /// What `set` changes.
   public static let PROPERTIES = ["label", "stat", "range", "table", "formula"]

   /// The range a new stage starts with; the engine takes wider ones.
   private static let NEW_RANGE = ValueRange(-6, 6)
   private static let NEW_CRIT_RANGE = ValueRange(0, 4)

   private static let NEVER = "0/1"
   public static let PREVIEW_VALUE = 100

   /// A stage with its defaults as the engine takes them.
   public struct Row
   {
      public let index: Int
      public let name: String?

      /// Whether it states its own name and label.
      public let named: Bool
      public let kind: String?
      public let stat: String?
      public let label: String?
      public let labelled: Bool

      /// Its lowest and highest value.
      public let range: [Int]?
      public let mode: Mode
      public let table: Json
      public let formula: String?
   }

   /// One value of a stage in `preview`.
   public struct Step
   {
      public let value: Int
      public let how: String
      public let result: String
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func listed(_ project: BattleProject) -> [JsonObject] { project.rows(STAGES_KEY) }

   /// A stage's kind; one that names a stat is the stat's.
   static func kind(of stage: JsonObject) -> String?
   {
      return stage.has("kind") ? stage.text("kind") : stage.has("stat") ? STAT_KIND : nil
   }

   /// A stage's name; a stat's stage is named after it by default.
   static func name(of stage: JsonObject) -> String?
   {
      return stage.has("name") ? stage.text("name") : kind(of: stage) == STAT_KIND ? stage.text("stat") : nil
   }

   /// The names of the stages, in the engine's order.
   public static func names(_ project: BattleProject) -> [String] { listed(project).compactMap(name) }

   private static func stage(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let found = listed(project).first(where: { self.name(of: $0) == name }) else
      {
         throw DocumentError("no stage \(JsonText.repr(name)) (stages: \(BattleEditing.listed(names(project))))")
      }

      return found
   }

   /// A stat's stage.
   static func stage(_ project: BattleProject, of stat: String) -> JsonObject?
   {
      return listed(project).first { kind(of: $0) == STAT_KIND && $0.text("stat") == stat }
   }

   /// Most stages every target takes: one of each kind a battle has once, and one for each stat but the pool.
   public static func max_stages(_ targets: [String]?) throws -> Int
   {
      return BattleStats.SINGLE_STAGE_KINDS.count + (try StatEdits.stat_limit(targets)) - 1
   }

   /// The highest critical stage a move may add.
   public static func crit_max(_ project: BattleProject) -> Int
   {
      let range = listed(project).first { kind(of: $0) == CRIT_KIND }?.array("range")
      return range?.count == BattleChecks.PAIR ? range?.items[1].integer ?? 0 : 0
   }

   private static func mode(of stage: JsonObject) -> Mode
   {
      return stage.has("table") ? .table : stage["formula"].is_null ? .none : .formula
   }

   private static func stat_label(_ project: BattleProject, _ name: String?) -> String?
   {
      return project.rows("stats").first { $0.text("name") == name }.map { $0.text("label") ?? name ?? "" }
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      return listed(project).enumerated().map { index, stage in
         let kind = kind(of: stage)
         let name = name(of: stage)
         let stat = kind == STAT_KIND ? stage.text("stat") : nil
         let range = stage.array("range")

         return Row(index: index, name: name, named: stage.has("name"), kind: kind, stat: stat,
                    label: stage.text("label") ?? (kind == STAT_KIND ? stat_label(project, stat) : nil) ?? name,
                    labelled: stage.has("label"), range: range?.count == BattleChecks.PAIR ? range?.integers : nil,
                    mode: mode(of: stage), table: stage["table"].copy(), formula: stage.text("formula"))
      }
   }

   /// The ruleset's formulas a stage may scale by: those of two arguments, the value and the stage.
   public static func formula_choices(_ project: BattleProject) -> [String]
   {
      return RulesetFormulas.named(project).filter
      {
         RulesetFormulas.formula(project, $0).array("args")?.count == BattleChecks.PAIR
      }
   }

   // -- values -------------------------------------------------------------------------------------------------------

   private static func pair(_ value: Json) -> (Int, Int)?
   {
      if let text = value.text
      {
         let parts = text.split(separator: "/", omittingEmptySubsequences: false).map { String($0).trimmed }
         let numbers = parts.filter { !$0.isEmpty && $0.allSatisfy(\.isNumber) }.compactMap(PythonNumber.parse)
         return parts.count == BattleChecks.PAIR && numbers.count == BattleChecks.PAIR ? (numbers[0], numbers[1]) : nil
      }

      guard let numbers = value.array?.integers, numbers.count == BattleChecks.PAIR,
            value.array?.count == BattleChecks.PAIR else
      {
         return nil
      }

      return (numbers[0], numbers[1])
   }

   /// A table's entry as the manifest has it: [n, d], or "n/m" for the critical stage's odds. Text reads as "n/d".
   static func entry(_ value: Json, kind: String?) throws -> Json
   {
      let pair = pair(value)

      if kind == CRIT_KIND
      {
         guard let pair, pair.1 >= 1, pair.0 <= pair.1 else
         {
            throw DocumentError("crit odds are n/m with 0 <= n <= m and m >= 1 (got \(JsonText.repr(value)))")
         }

         return .string("\(pair.0)/\(pair.1)")
      }

      guard let pair, pair.0 >= 1, pair.1 >= 1 else
      {
         throw DocumentError("a stage multiplier is num/den with both at least 1 (got \(JsonText.repr(value)))")
      }

      return [.int(pair.0), .int(pair.1)]
   }

   private static func blank(_ kind: String?) -> Json { kind == CRIT_KIND ? .string(NEVER) : [1, 1] }

   private static func check_range(_ value: Json) throws -> ValueRange
   {
      let limit = RulesetLanguage.STAGE_LIMIT
      let ends = value.array?.integers ?? []

      guard ends.count == BattleChecks.PAIR, value.array?.count == BattleChecks.PAIR, (-limit...0).contains(ends[0]),
            (0...limit).contains(ends[1]) else
      {
         throw DocumentError("a stage range is [lo, hi] with -\(limit) <= lo <= 0 <= hi <= \(limit) (got " +
                             "\(JsonText.repr(value)))")
      }

      return ValueRange(ends[0], ends[1])
   }

   private static func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a stage name is a lower-case identifier (got \(JsonText.repr(given)))")
      }

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a stage \(JsonText.repr(name))")
      }

      return name
   }

   private static func check_stat(_ project: BattleProject, _ stat: Json, current: JsonObject? = nil) throws -> String
   {
      let allowed = project.rows("stats").filter { $0["pool"].flag != true }.map { $0["name"].words }

      guard let name = stat.text, allowed.contains(name) else
      {
         throw DocumentError("a stat's stage names a stat other than the pool stat (\(BattleChecks.listed(allowed)); " +
                             "got \(JsonText.repr(stat)))")
      }

      if let held = stage(project, of: name), held !== current
      {
         throw DocumentError("\(name) already has a stage (\(self.name(of: held) ?? "None"))")
      }

      return name
   }

   // -- editing ------------------------------------------------------------------------------------------------------

   /// The stat stages' own scaling when all have the same: a new stat stage takes it.
   private static func shared_scaling(_ rows: [Row]) -> Row?
   {
      let shared = rows.filter { $0.kind == STAT_KIND }

      return shared.first.flatMap { first in
         let is_same = shared.allSatisfy {
            $0.range == first.range && $0.table == first.table && $0.formula == first.formula
         }
         return is_same ? first : nil
      }
   }

   /// Adds a stage and says its place. A new one changes nothing until it gets a table or formula; a critical one's
   /// odds are never.
   @discardableResult
   public static func add(_ project: BattleProject, _ kind: String, name: String? = nil, stat: String? = nil,
                          range: [Int]? = nil, at index: Int? = nil, label: String? = nil,
                          targets: [String]? = nil) throws -> Int
   {
      guard BattleStats.STAGE_KINDS.contains(kind) else
      {
         throw DocumentError("a stage kind is one of \(BattleChecks.listed(BattleStats.STAGE_KINDS)) (got " +
                             "\(JsonText.repr(kind)))")
      }

      let rows = rows(project)
      let most = try max_stages(targets)

      guard rows.count < most else
      {
         throw DocumentError("at most \(most) stages on " +
                             BattleEditing.listed(targets ?? [], none: "the default targets"))
      }

      let entry = JsonObject()
      let wanted: String
      let template = kind == STAT_KIND ? shared_scaling(rows) : nil

      if kind == STAT_KIND
      {
         let stat = try check_stat(project, .optional(stat))
         wanted = try check_name(project, name ?? stat)
         entry.set("name", wanted == stat ? nil : .string(wanted))
         entry["stat"] = .string(stat)
      }
      else
      {
         guard stat == nil else
         {
            throw DocumentError("only a stage of kind stat names a stat")
         }

         guard !rows.contains(where: { $0.kind == kind }) else
         {
            throw DocumentError("there is already a stage of kind \(kind) (at most one)")
         }

         wanted = try check_name(project, name ?? kind)
         entry["name"] = .string(wanted)
         entry["kind"] = .string(kind)
      }

      if let label
      {
         entry["label"] = .string(try BattleEditing.name(label, "a stage label can't be empty"))
      }

      let new_range = kind == CRIT_KIND ? NEW_CRIT_RANGE : NEW_RANGE
      let ends = try range.map { try check_range(.integers($0)) } ??
                 template?.range.map { ValueRange($0[0], $0[1]) } ?? new_range
      entry["range"] = .integers([ends.lo, ends.hi])

      if let template, !template.table.is_null, range == nil
      {
         entry["table"] = template.table.copy()
      }
      else if let formula = template?.formula
      {
         entry["formula"] = .string(formula)
      }
      else if kind == CRIT_KIND
      {
         entry["table"] = .array(JsonArray((ends.lo...ends.hi).map { _ in blank(kind) }))
      }

      let stages = project.structure.data.array_or_new(STAGES_KEY)
      let place = BattleEditing.place(index, in: stages.count)
      stages.items.insert(.object(entry), at: place)
      return place
   }

   /// Removes a stage that neither effect code nor the ruleset names.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let removed = try stage(project, name)
      let users = LogicReferences.per_owner(try LogicReferences.follow(project, [STAGES_KEY], name, to: nil))

      guard users.isEmpty else
      {
         let shown = Set(users).sorted().prefix(BattleEditing.REFERENCES_SHOWN)
         throw DocumentError("stage \(JsonText.repr(name)) is still used by: \(BattleChecks.listed(shown))")
      }

      let before = RulesetBinding.problem(project)
      project.structure.data.array(STAGES_KEY)?.items.removeAll { $0.object === removed }
      try RulesetBinding.check_kept(project, "stage \(JsonText.repr(name))", before)
   }

   /// Moves a stage up or down. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let moved = try stage(project, name)

      guard let stages = project.structure.data.array(STAGES_KEY),
            let place = project.structure.data.position(in: STAGES_KEY, of: moved) else
      {
         return false
      }

      return BattleEditing.move(stages, place, by: delta)
   }

   /// Renames a stage with the effect code that names it, and says how many pieces of code did.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> Int
   {
      let renamed = try stage(project, old)
      let new = try check_name(project, given, current: old)

      guard new != old else
      {
         return 0
      }

      let found = try LogicReferences.follow(project, [STAGES_KEY], old, to: new)
      put_name(renamed, new)
      return LogicReferences.per_owner(found).count
   }

   /// Writes a stage's name first, or leaves it out when it is its stat's.
   private static func put_name(_ stage: JsonObject, _ name: String)
   {
      let is_default = kind(of: stage) == STAT_KIND && stage.text("stat") == name
      let rest = stage.entries.filter { $0.0 != "name" }
      stage.keys.forEach(stage.remove)
      stage.set("name", is_default ? nil : .string(name))
      rest.forEach { stage[$0.0] = $0.1 }
   }

   /// Fits a stage's table to a new range: entries of values in both stay.
   private static func resize(_ stage: JsonObject, _ range: ValueRange)
   {
      let old = stage.array("table")?.items ?? []
      let first = stage.array("range")?.items.first?.integer ?? range.lo
      let kind = kind(of: stage)

      stage["table"] = .array(JsonArray((range.lo...range.hi).map { value in
         old.indices.contains(value - first) ? old[value - first].copy() : blank(kind)
      }))
   }

   /// Changes one property of a stage; null puts its default back where it has one.
   public static func set(_ project: BattleProject, _ name: String, _ key: String, _ value: Json) throws
   {
      let changed = try stage(project, name)

      switch key
      {
         case "label":
            guard value.is_null || value.text?.trimmed.isEmpty == false else
            {
               throw DocumentError("a stage label can't be empty (None puts the default back)")
            }

            changed.set("label", .optional(value.text?.trimmed))

         case "stat":
            guard kind(of: changed) == STAT_KIND else
            {
               throw DocumentError("only a stage of kind stat names a stat")
            }

            let is_named = changed.has("name")
            changed["stat"] = .string(try check_stat(project, value, current: changed))

            // It keeps the name effect code knows it by.
            if !is_named
            {
               put_name(changed, name)
            }

         case "range":
            let range = try check_range(value)

            if changed.has("table")
            {
               resize(changed, range)
            }

            changed["range"] = .integers([range.lo, range.hi])

         case "table":
            try set_table(changed, name, value)

         case "formula":
            try set_mode(project, name, value.is_null ? .none : .formula, formula: value.text)

         default:
            throw DocumentError("unknown stage property \(JsonText.repr(key)) (properties: " +
                                "\(BattleChecks.listed(PROPERTIES)); the name: rename; the kind: remove the stage " +
                                "and add one)")
      }
   }

   private static func set_table(_ stage: JsonObject, _ name: String, _ value: Json) throws
   {
      guard !value.is_null else
      {
         stage.remove("table")
         return
      }

      let range = try check_range(stage["range"])
      let count = range.hi - range.lo + 1

      guard let entries = value.array, entries.count == count else
      {
         throw DocumentError("\(name)'s table has \(count) entries, one per stage from \(range.lo) to \(range.hi)")
      }

      stage["table"] = .array(JsonArray(try entries.items.map { try entry($0, kind: kind(of: stage)) }))
      stage.remove("formula")
   }

   /// Chooses how a stage scales: by a table, by a named formula of the ruleset, or not at all.
   /// - Parameter choices: the formulas to refuse others than, or nil.
   public static func set_mode(_ project: BattleProject, _ name: String, _ mode: Mode, formula: String? = nil,
                               choices: [String]? = nil) throws
   {
      let changed = try stage(project, name)
      let kind = kind(of: changed)

      switch mode
      {
         case .table:
            if !changed.has("table")
            {
               let range = try check_range(changed["range"])
               changed["table"] = .array(JsonArray((range.lo...range.hi).map { _ in blank(kind) }))
            }

            changed.remove("formula")

         case .formula:
            guard kind != CRIT_KIND else
            {
               throw DocumentError("the crit stage takes odds (a table), not a formula")
            }

            let text = try BattleEditing.name(formula ?? "", "name the formula (a named ruleset formula of two " +
                                                             "arguments)")

            guard choices?.contains(text) != false else
            {
               throw DocumentError("\(JsonText.repr(formula ?? "")) is not a named formula of two arguments (" +
                                   "\(BattleEditing.listed(choices ?? [])))")
            }

            changed.remove("table")
            changed["formula"] = .string(text)

         case .none:
            changed.remove("table")
            changed.remove("formula")
      }
   }

   /// Sets the table's entry of one stage value; a stage without a table gets one.
   public static func set_entry(_ project: BattleProject, _ name: String, _ value: Int, _ given: Json) throws
   {
      let changed = try stage(project, name)
      let range = try check_range(changed["range"])

      guard (range.lo...range.hi).contains(value) else
      {
         throw DocumentError("\(name)'s stages run from \(range.lo) to \(range.hi) (got \(value))")
      }

      let made = try entry(given, kind: kind(of: changed))
      try set_mode(project, name, .table)
      changed.array("table")?.items[value - range.lo] = made
   }

   // -- the stats' side ----------------------------------------------------------------------------------------------

   /// After a stat's rename: its stage names it again, and keeps its default name.
   static func rename_stat(_ project: BattleProject, _ old: String, to new: String)
   {
      guard let stage = stage(project, of: old) else
      {
         return
      }

      let follows = name(of: stage) == old
      stage["stat"] = .string(new)

      if follows
      {
         stage.remove("name")
      }
   }

   static func drop_stat(_ project: BattleProject, _ stat: String)
   {
      if let stage = stage(project, of: stat)
      {
         project.structure.data.array(STAGES_KEY)?.items.removeAll { $0.object === stage }
      }
   }

   /// The effect code that names a stat's stage.
   public static func users(_ project: BattleProject, of stat: String) throws -> [String]
   {
      guard let name = stage(project, of: stat).flatMap(name) else
      {
         return []
      }

      return LogicReferences.per_owner(try LogicReferences.follow(project, [STAGES_KEY], name, to: nil))
   }

   /// Where a stat's new stage goes: after the last stat stage, else at the end.
   static func stat_stage_index(_ project: BattleProject) -> Int
   {
      let rows = rows(project)
      return rows.last { $0.kind == STAT_KIND }.map { $0.index + 1 } ?? rows.count
   }

   // -- preview ------------------------------------------------------------------------------------------------------

   /// What a stage makes of a value at each of its steps, computed as the engine does it; the critical stage's odds.
   public static func preview(_ project: BattleProject, _ name: String, value: Int = PREVIEW_VALUE) throws -> [Step]
   {
      let compiled = try project.compiled()

      guard let index = compiled.stages.firstIndex(where: { $0.name == name }) else
      {
         throw DocumentError("no stage \(JsonText.repr(name))")
      }

      let stage = compiled.stages[index]
      let runner = compiled.pipelines.runner

      return try (stage.range.lo...stage.range.hi).map { step in
         if let odds = stage.odds?[step - stage.range.lo]
         {
            let percent = String(format: "%.2f", Double(odds.n * BattleChecks.PERCENT) / Double(odds.d))
            return Step(value: step, how: "\(odds.n)/\(odds.d)", result: "\(percent) %")
         }

         let scaled = "\(try runner.stage_value(index, value, step))"

         if let ratio = stage.table?[step - stage.range.lo]
         {
            let factor = String(format: "%.2f", Double(ratio.n) / Double(ratio.d))
            return Step(value: step, how: "x\(factor) (\(ratio.n)/\(ratio.d))", result: scaled)
         }

         return Step(value: step, how: stage.formula.map { "formula \($0)" } ?? "x1", result: scaled)
      }
   }
}
