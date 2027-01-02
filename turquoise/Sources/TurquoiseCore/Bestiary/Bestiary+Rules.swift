/// Changes of the reveal rules, the research tasks and the research levels.
extension Bestiary
{
   private static let RULES = "rules"
   private static let TASKS = "tasks"
   private static let LEVELS = "levels"

   // -- names that other changes rename or remove --------------------------------------------------------------------

   /// Every research task of a manifest.
   static func tasks(of data: JsonObject) -> [JsonObject] { functions(data, .research).flatMap { $0.objects(TASKS) } }

   private static func functions(_ data: JsonObject, _ kind: BestiaryFormat.FunctionKind) -> [JsonObject]
   {
      return data.objects("functions").filter { $0.text("kind") == kind.rawValue }
   }

   /// A renamed parameter or function follows into the rules that show or count it, and into the tasks' counters.
   static func rename_subject(_ data: JsonObject, _ old: String, to new: String)
   {
      for rule in functions(data, .reveal).flatMap({ $0.objects(RULES) })
      {
         if let shown = rule.array("params")
         {
            shown.items = shown.items.map { $0.text == old ? .string(new) : $0 }
         }

         for condition in rule.array("when")?.objects ?? [rule["when"].object].compactMap({ $0 })
         {
            if condition.text("param") == old
            {
               condition["param"] = .string(new)
            }

            if condition.has(BestiaryFormat.RESEARCH_LEVEL), condition.text("research") == old
            {
               condition["research"] = .string(new)
            }
         }
      }

      for task in tasks(of: data) where task.text("counter") == old
      {
         task["counter"] = .string(new)
      }
   }

   /// A removed parameter or function leaves the rules that show it; a rule that shows nothing then goes. One that
   /// counts it stays, so the compiler refuses the removal.
   static func drop_subject(_ data: JsonObject, _ name: String)
   {
      for function in functions(data, .reveal)
      {
         function.array(RULES)?.items.removeAll { rule in
            guard let shown = rule.object?.array("params"), shown.texts.contains(name) else
            {
               return false
            }

            shown.items.removeAll { $0.text == name }
            return shown.count == 0
         }
      }
   }

   // -- reveal rules -------------------------------------------------------------------------------------------------

   public var reveal_rules: [JsonObject] { function(.reveal)?.objects(Bestiary.RULES) ?? [] }

   private func need_reveal() throws
   {
      guard function(.reveal) != nil else
      {
         throw DocumentError("the bestiary declares no reveal function (`bestiary PROJECT function add reveal --kind " +
                             "reveal`)")
      }
   }

   private func change_rules<Value>(_ label: String, _ work: (JsonArray) throws -> Value) throws -> Value
   {
      return try change(label) { _ in try work(function(.reveal)?.array_or_new(Bestiary.RULES) ?? JsonArray()) }
   }

   private func check_shown(_ names: [String]) throws
   {
      let known = subjects

      if let unknown = names.first(where: { !known.contains($0) })
      {
         let listed = known.isEmpty ? "none" : known.joined(separator: ", ")
         throw DocumentError("no parameter or function \(JsonText.repr(unknown)) (a rule shows: \(listed))")
      }

      guard !names.isEmpty else
      {
         throw DocumentError("a rule shows at least one parameter or function")
      }
   }

   private func check_rule(_ place: Int) throws
   {
      let count = reveal_rules.count

      guard (0..<count).contains(place) else
      {
         throw DocumentError("no reveal rule \(place + 1) (the reveal has \(count))")
      }
   }

   /// Adds a rule: its parameters and functions show when its condition holds.
   /// - Returns: its place.
   @discardableResult
   public func add_rule(_ shown: [String], when: Json, at place: Int? = nil) throws -> Int
   {
      try need_reveal()
      try check_shown(shown)
      return try change_rules("Add reveal rule") {
         Bestiary.insert(["params": .strings(shown), "when": when.copy()], $0, at: place)
      }
   }

   public func remove_rule(_ place: Int) throws
   {
      try need_reveal()
      try check_rule(place)
      _ = try change_rules("Remove reveal rule") { $0.items.remove(at: place) }
   }

   /// Changes what a rule shows, or when; nil and null keep it.
   public func set_rule(_ place: Int, _ shown: [String]? = nil, when: Json = .null) throws
   {
      try need_reveal()
      try check_rule(place)
      try shown.map(check_shown)
      try change_rules("Reveal rule") { rules in
         let rule = rules.objects[place]
         shown.map { rule["params"] = .strings($0) }

         if !when.is_null
         {
            rule["when"] = when.copy()
         }
      }
   }

   /// Moves a rule up or down.
   @discardableResult
   public func move_rule(_ place: Int, by delta: Int) throws -> Int
   {
      try need_reveal()
      try check_rule(place)
      let to = max(0, min(place + delta, reveal_rules.count - 1))

      if to != place
      {
         try change_rules("Move reveal rule") { $0.items.insert($0.items.remove(at: place), at: to) }
      }

      return to
   }

   // -- research -----------------------------------------------------------------------------------------------------

   public var research_tasks: [JsonObject] { function(.research)?.objects(Bestiary.TASKS) ?? [] }
   public var task_names: [String] { Bestiary.names(research_tasks) }

   /// The points each research level needs, as the manifest gives them.
   public var research_levels: Json { function(.research)?[Bestiary.LEVELS] ?? .null }

   public func task(_ name: String) throws -> JsonObject
   {
      guard let found = research_tasks.first(where: { $0.text("name") == name }) else
      {
         let known = task_names.isEmpty ? "none" : task_names.joined(separator: ", ")
         throw DocumentError("no research task \(JsonText.repr(name)) (tasks: \(known))")
      }

      return found
   }

   private func need_research() throws
   {
      guard function(.research) != nil else
      {
         throw DocumentError("the bestiary declares no research function (`bestiary PROJECT function add research " +
                             "--kind research`)")
      }
   }

   private func change_tasks<Value>(_ label: String, _ work: (JsonArray) throws -> Value) throws -> Value
   {
      return try change(label) { _ in try work(function(.research)?.array_or_new(Bestiary.TASKS) ?? JsonArray()) }
   }

   private func refuse_known_task(_ name: String) throws
   {
      if task_names.contains(name)
      {
         throw DocumentError("there is a research task \(JsonText.repr(name)) already")
      }
   }

   /// Changes of a research task; what is nil or null stays.
   public struct TaskChange
   {
      public var name: String?
      public var event: String?
      public var counter: String?

      /// The counter's values, rising.
      public var steps: [Int]?

      /// One number for every step, or a list with one each.
      public var points: Json = .null

      /// The move a move task counts; empty: any.
      public var move: String?

      /// The entries it is for; empty: every entry.
      public var entries: [String]?

      public init() {}

      fileprivate func apply(to task: JsonObject)
      {
         for (key, value) in [("name", name), ("event", event), ("counter", counter)]
         {
            value.map { task[key] = .string($0) }
         }

         steps.map { task["steps"] = .integers($0) }

         if !points.is_null
         {
            task["points"] = points.copy()
         }

         // Left out, they mean any move and every entry.
         move.map { task["move"] = .string($0) }
         entries.map { task["entries"] = .strings($0) }

         for key in ["move", "entries"] where task.has(key) && !task[key].is_truthy
         {
            task.remove(key)
         }
      }
   }

   /// Adds a research task: an event raises the entry's counter, each step reached gives its points.
   /// - Returns: its place.
   @discardableResult
   public func add_task(_ name: String, _ content: TaskChange, at place: Int? = nil) throws -> Int
   {
      try need_research()
      let name = try Bestiary.clean(name, "task")
      try refuse_known_task(name)
      var content = content
      content.name = name
      let task = JsonObject()
      content.apply(to: task)
      return try change_tasks("Add research task \(name)") { Bestiary.insert(.object(task), $0, at: place) }
   }

   /// Removes a research task. Its counter stays: it is a parameter of its own.
   public func remove_task(_ name: String) throws
   {
      try need_research()
      _ = try task(name)
      try change_tasks("Remove research task \(name)") { $0.items.removeAll { $0.object?.text("name") == name } }
   }

   public func set_task(_ name: String, _ changes: TaskChange) throws
   {
      _ = try task(name)
      var changes = changes
      changes.name = try changes.name.map { try Bestiary.clean($0, "task") }

      if let new_name = changes.name, new_name != name
      {
         try refuse_known_task(new_name)
      }

      try change("Research task \(name)") { _ in changes.apply(to: try task(name)) }
   }

   /// Moves a research task up or down: its id follows the order.
   @discardableResult
   public func move_task(_ name: String, by delta: Int) throws -> Int
   {
      try need_research()
      _ = try task(name)
      let from = task_names.firstIndex(of: name) ?? 0
      let to = max(0, min(from + delta, task_names.count - 1))

      if to != from
      {
         try change_tasks("Move research task \(name)") { $0.items.insert($0.items.remove(at: from), at: to) }
      }

      return to
   }

   /// Sets the points each research level needs, rising.
   public func set_levels(_ levels: [Int]) throws
   {
      try need_research()
      try change("Research levels") { _ in function(.research)?[Bestiary.LEVELS] = .integers(levels) }
   }
}
