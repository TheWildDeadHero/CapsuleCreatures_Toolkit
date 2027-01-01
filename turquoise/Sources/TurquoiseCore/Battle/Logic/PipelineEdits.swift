/// The ruleset's pipelines (the steps the engine computes a hit, odds and rewards with) and its points (where handlers
/// change a value). Changes run inside `BattleProject.edit_ruleset`.
public enum PipelineEdits
{
   private static let PIPELINES_KEY = "pipelines"
   private static let POINTS_KEY = "points"
   private static let SOURCES_KEY = "sources"

   /// The kinds of steps, and the keys each has.
   public static let STEP_KINDS = ["let", "point", "roll"]
   private static let STEP_KEYS = ["let": ["let", "expr", "range"], "point": ["point", "on"], "roll": ["roll", "span"]]
   private static let STEP_NEEDS = ["let": "an expression", "point": "a point", "roll": "a span"]

   /// What `set_point` changes.
   public static let POINT_KEYS = ["holder", "sources", "range"]
   public static let DEFAULT_HOLDER = "user"

   private static let DEFAULT_NOTES = ["effect_odds": "plain odds", "ai_score": "adds nothing"]

   /// The points the engine itself runs, with what it does with them.
   public static let RESERVED_POINTS = [
      RulesetLanguage.MOVE_TYPE_POINT:
         "reserved name: the engine runs this point on a move's type before each hit's chart and same-type checks " +
         "(move.type then reads the hit's type); a value that names no type keeps the move's own. Its handlers are " +
         "typically the move's own (source move)."]

   // -- pipelines ----------------------------------------------------------------------------------------------------

   /// The pipelines the engine runs, in its order.
   public static let NAMES = RulesetLanguage.PIPELINES.map(\.name)

   private static func contract(_ name: String) throws -> PipelineContract
   {
      guard let contract = RulesetLanguage.PIPELINES.first(where: { $0.name == name }) else
      {
         throw DocumentError("unknown pipeline \(JsonText.repr(name)) (pipelines: \(BattleChecks.listed(NAMES)))")
      }

      return contract
   }

   /// The inputs the engine passes a pipeline.
   public static func inputs(_ name: String) throws -> [String] { try contract(name).inputs }

   /// The variables a pipeline must set; the first is its result.
   public static func outputs(_ name: String) throws -> [String] { try contract(name).outputs.keys }

   /// Whether the ruleset leaves a pipeline to the engine's own steps.
   public static func is_engine_default(_ project: BattleProject, _ name: String) throws -> Bool
   {
      let is_optional = try contract(name).default_steps != nil
      return is_optional && project.ruleset.data.child(PIPELINES_KEY)?.has(name) != true
   }

   /// How an engine default is shown.
   public static func default_note(_ name: String) -> String
   {
      return "engine default (\(DEFAULT_NOTES[name] ?? "the engine's steps"))"
   }

   /// The steps the engine runs for a pipeline: the ruleset's, or the engine's own.
   public static func shown_steps(_ project: BattleProject, _ name: String) throws -> [Json]
   {
      let own = try contract(name).default_steps?.array?.items ?? []
      return project.ruleset.data.child(PIPELINES_KEY)?.array(name)?.items ?? own
   }

   /// Gives a pipeline back to the engine. Says whether the ruleset had one.
   @discardableResult
   public static func reset(_ project: BattleProject, _ name: String) throws -> Bool
   {
      guard try contract(name).default_steps != nil else
      {
         throw DocumentError("\(name) has no engine default: every ruleset lists it")
      }

      guard let pipelines = project.ruleset.data.child(PIPELINES_KEY), pipelines.has(name) else
      {
         return false
      }

      pipelines.remove(name)
      return true
   }

   /// A pipeline's steps for a change; an engine default is written out first.
   private static func steps(_ project: BattleProject, _ name: String) throws -> JsonArray
   {
      let contract = try contract(name)
      let pipelines = project.ruleset.data.child_or_new(PIPELINES_KEY)

      if pipelines.array(name) == nil
      {
         pipelines[name] = contract.default_steps?.copy() ?? []
      }

      return pipelines.array_or_new(name)
   }

   // -- steps --------------------------------------------------------------------------------------------------------

   /// Which kind a step is.
   public static func kind(of step: Json) throws -> String
   {
      let kinds = STEP_KINDS.filter { step.object?.has($0) == true }

      guard kinds.count == 1 else
      {
         throw DocumentError("a step is {\"let\", \"expr\", \"range\"}, {\"point\", \"on\"} or {\"roll\", \"span\"}")
      }

      return kinds[0]
   }

   /// A step in words.
   public static func text(of step: Json) throws -> String
   {
      let kind = try kind(of: step)
      let value = { (key: String) in step.object?[key].words ?? "" }

      switch kind
      {
         case "point":
            return "point \(value(kind)) on \(value("on"))"

         case "roll":
            return "roll \(value(kind)) in [0, \(value("span")))"

         default:
            let range = step.object?.array("range").map { " [\($0.items[0].words), \($0.items[1].words)]" } ?? ""
            return "let \(value(kind)) = \(value("expr"))\(range)"
      }
   }

   private static func range(_ value: Json) throws -> Json
   {
      guard let ends = value.array?.items, ends.count == RulesetLanguage.RANGE_LENGTH,
            ends.allSatisfy({ $0.integer != nil || $0.text != nil }) else
      {
         throw DocumentError("a range is [lo, hi] (integers or constant names)")
      }

      return value.copy()
   }

   /// A new step.
   /// - Parameters:
   ///   - variable: What it sets or changes.
   ///   - text: The expression, the point's name or the roll's span.
   ///   - limits: A let step's [lowest, highest], numbers or constant names.
   public static func new_step(_ kind: String, _ variable: String, _ text: String?,
                               limits: Json = nil) throws -> Json
   {
      guard let needs = STEP_NEEDS[kind] else
      {
         throw DocumentError("a step kind is one of \(BattleChecks.listed(STEP_KINDS))")
      }

      let (variable, text) = (variable.trimmed, text?.trimmed ?? "")

      guard !variable.isEmpty, !text.isEmpty else
      {
         throw DocumentError("a \(kind) step needs a variable and \(needs)")
      }

      switch kind
      {
         case "point":
            return ["point": .string(text), "on": .string(variable)]

         case "roll":
            return ["roll": .string(variable), "span": .string(text)]

         default:
            let step = JsonObject([("let", .string(variable)), ("expr", .string(text))])
            step.set("range", limits.is_null ? nil : try range(limits))
            return .object(step)
      }
   }

   private static func check(_ index: Int, _ list: JsonArray, _ pipeline: String) throws -> Int
   {
      guard list.items.indices.contains(index) else
      {
         throw DocumentError(list.count == 0 ? "pipeline \(pipeline) is empty"
                             : "pipeline \(pipeline) has no step \(index) (steps 0 to \(list.count - 1))")
      }

      return index
   }

   /// Inserts a step and says its place.
   @discardableResult
   public static func add_step(_ project: BattleProject, _ pipeline: String, _ step: Json,
                               at index: Int? = nil) throws -> Int
   {
      _ = try kind(of: step)
      let list = try steps(project, pipeline)
      let place = BattleEditing.place(index, in: list.count)
      list.items.insert(step.copy(), at: place)
      return place
   }

   /// Removes a step and gives it back.
   @discardableResult
   public static func remove_step(_ project: BattleProject, _ pipeline: String, _ index: Int) throws -> Json
   {
      let list = try steps(project, pipeline)
      return list.items.remove(at: try check(index, list, pipeline))
   }

   /// Moves a step up or down: the engine runs and draws in their order. Says whether there was room.
   @discardableResult
   public static func move_step(_ project: BattleProject, _ pipeline: String, _ index: Int,
                                by delta: Int) throws -> Bool
   {
      let list = try steps(project, pipeline)
      return BattleEditing.move(list, try check(index, list, pipeline), by: delta)
   }

   /// Changes one key of a step; null removes a let step's range.
   public static func set_step(_ project: BattleProject, _ pipeline: String, _ index: Int, _ key: String,
                               _ value: Json) throws
   {
      let list = try steps(project, pipeline)
      let step = list.items[try check(index, list, pipeline)]
      let kind = try kind(of: step)

      guard STEP_KEYS[kind]!.contains(key) else
      {
         throw DocumentError("a \(kind) step has \(BattleChecks.listed(STEP_KEYS[kind]!)), not \(JsonText.repr(key))")
      }

      guard key != "range" else
      {
         step.object?.set(key, value.is_null ? nil : try range(value))
         return
      }

      guard let text = value.text?.trimmed, !text.isEmpty else
      {
         throw DocumentError("\(key): a non-empty text")
      }

      step.object?[key] = .string(text)
   }

   // -- points -------------------------------------------------------------------------------------------------------

   /// Every source a point may list.
   public static let POINT_SOURCES = RulesetLanguage.POINT_SOURCES + RulesetLanguage.HOLDER_SOURCES

   /// The ruleset's points, in the order of their numbers.
   public static func point_names(_ project: BattleProject) -> [String]
   {
      return project.ruleset.data.child(POINTS_KEY)?.keys ?? []
   }

   /// A point by name.
   public static func point(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let point = project.ruleset.data.child(POINTS_KEY)?.child(name) else
      {
         throw DocumentError("no point \(JsonText.repr(name)) (points: \(BattleEditing.listed(point_names(project))))")
      }

      return point
   }

   private static func sources(_ value: Json) throws -> Json
   {
      let names = value.array?.texts ?? []

      guard let given = value.array, names.count == given.count, names.allSatisfy(POINT_SOURCES.contains) else
      {
         throw DocumentError("sources are a list of \(BattleChecks.listed(POINT_SOURCES))")
      }

      guard Set(names).count == names.count else
      {
         throw DocumentError("a source is listed twice")
      }

      return .strings(names)
   }

   private static func check_holder(_ holder: String?) throws -> Json
   {
      guard let holder, RulesetLanguage.HOLDERS.contains(holder) else
      {
         throw DocumentError("holder: one of \(BattleChecks.listed(RulesetLanguage.HOLDERS))")
      }

      return .string(holder)
   }

   /// Adds a point at the end.
   public static func add_point(_ project: BattleProject, _ name: String, holder: String = DEFAULT_HOLDER,
                                sources given: [String] = [], limits: Json = nil) throws
   {
      guard RulesetLanguage.is_formula_name(name) else
      {
         throw DocumentError("a point name is a lower-case identifier (got \(JsonText.repr(name)))")
      }

      let names = point_names(project)

      guard !names.contains(name) else
      {
         throw DocumentError("there is already a point \(JsonText.repr(name))")
      }

      guard names.count < RulesetLanguage.MAX_POINTS else
      {
         throw DocumentError("at most \(RulesetLanguage.MAX_POINTS) points")
      }

      let made = JsonObject([("holder", try check_holder(holder)), (SOURCES_KEY, try sources(.strings(given)))])
      made["range"] = try range(limits.is_null ? RulesetLanguage.POINT_VALUE_RANGE.json : limits)
      project.ruleset.data.child_or_new(POINTS_KEY)[name] = .object(made)
   }

   /// What uses a point: the steps that run it, and the owners with a handler for it.
   public static func point_users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      var found: [String] = []

      for (pipeline, steps) in project.ruleset.data.child(PIPELINES_KEY).map({ Array($0.entries) }) ?? []
      {
         for (index, step) in (steps.array?.items ?? []).enumerated()
            where step.object?.text("point") == name && step.object?.has("on") == true
         {
            found.append("pipeline \(pipeline) step \(index)")
         }
      }

      return found + LogicReferences.owners(project, of: name)
   }

   /// Removes a point nothing uses.
   public static func remove_point(_ project: BattleProject, _ name: String) throws
   {
      _ = try point(project, name)
      let users = try point_users(project, name)

      guard users.isEmpty else
      {
         let shown = users.prefix(BattleEditing.REFERENCES_SHOWN)
         throw DocumentError("point \(JsonText.repr(name)) is still used by: \(BattleChecks.listed(shown))")
      }

      project.ruleset.data.child(POINTS_KEY)?.remove(name)
   }

   /// Changes a point's holder, whole list of sources, or range.
   public static func set_point(_ project: BattleProject, _ name: String, _ key: String, _ value: Json) throws
   {
      let changed = try point(project, name)

      switch key
      {
         case "holder":
            changed[key] = try check_holder(value.text)

         case SOURCES_KEY:
            changed[key] = try sources(value)

         case "range":
            changed[key] = try range(value)

         default:
            throw DocumentError("a point has \(BattleChecks.listed(POINT_KEYS)), not \(JsonText.repr(key))")
      }
   }

   /// Adds a source to a point; handlers run in the sources' order.
   public static func add_source(_ project: BattleProject, _ name: String, _ source: String,
                                 at index: Int? = nil) throws
   {
      let changed = try point(project, name)
      var list = changed.array(SOURCES_KEY)?.items ?? []
      list.insert(.string(source), at: BattleEditing.place(index, in: list.count))
      changed[SOURCES_KEY] = try sources(.array(JsonArray(list)))
   }

   private static func place(of source: String, in point: JsonObject, _ name: String) throws -> Int
   {
      guard let place = point.array(SOURCES_KEY)?.items.firstIndex(of: .string(source)) else
      {
         throw DocumentError("point \(name) has no source \(JsonText.repr(source))")
      }

      return place
   }

   public static func remove_source(_ project: BattleProject, _ name: String, _ source: String) throws
   {
      let changed = try point(project, name)
      let place = try place(of: source, in: changed, name)
      changed.array(SOURCES_KEY)?.items.remove(at: place)
   }

   /// Moves a source earlier or later. Says whether there was room.
   @discardableResult
   public static func move_source(_ project: BattleProject, _ name: String, _ source: String,
                                  by delta: Int) throws -> Bool
   {
      let changed = try point(project, name)
      let place = try place(of: source, in: changed, name)
      return BattleEditing.move(changed.array_or_new(SOURCES_KEY), place, by: delta)
   }
}
