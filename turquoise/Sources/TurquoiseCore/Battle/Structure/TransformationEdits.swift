/// How creatures change into other species and forms (Structure > Transformation), and the values from the game their
/// rules read. Changes run inside `BattleProject.edit`.
public enum TransformationEdits
{
   static let SECTION_KEY = "transformation"
   static let CONTEXTS_KEY = "context_values"
   static let CANCEL_KEY = "cancel"
   static let BLOCKED_KEY = "blocked"
   static let LEARN_KEY = "learn"
   static let FORM_ROLE_KEY = "form_role"
   private static let FIELDS = [CANCEL_KEY, BLOCKED_KEY, LEARN_KEY, FORM_ROLE_KEY]

   static let NAME_KEY = "name"
   static let VALUES_KEY = "values"
   static let RANGE_KEY = "range"
   static let DEFAULT_KEY = "default"
   private static let CONTEXT_FIELDS = [VALUES_KEY, RANGE_KEY, DEFAULT_KEY]

   public static let TRIGGERS = GrowthRules.TRIGGERS

   /// The triggers whose change a player may stop.
   public static let CANCELLABLE = TRIGGERS.filter { !GrowthRules.UNCANCELLABLE.contains($0) }

   /// The value the game's clock answers, and where values come from.
   public static let CLOCK_VALUE = GrowthContext.TIME_OF_DAY
   public static let SOURCES = GrowthContext.CONTEXT_SOURCES

   public static let MAX_CONTEXTS = GrowthContext.MAX_CONTEXT_VALUES

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func given(_ project: BattleProject) -> JsonObject { project.section(SECTION_KEY) ?? JsonObject() }

   /// The section with the engine's values for what it leaves out.
   public static func section(_ project: BattleProject) -> JsonObject
   {
      let given = given(project)

      return JsonObject([
         (CONTEXTS_KEY, given.get(CONTEXTS_KEY, missing: []).copy()), (CANCEL_KEY, given.get(CANCEL_KEY, missing: [])),
         (BLOCKED_KEY, given[BLOCKED_KEY]), (LEARN_KEY, given.get(LEARN_KEY, missing: .bool(true))),
         (FORM_ROLE_KEY, given[FORM_ROLE_KEY])])
   }

   private static func check(_ project: BattleProject) throws -> Transformation
   {
      let layout = try project.compiled_layout()
      return try Transformation(Manifests.strip(project.section(SECTION_KEY).map(Json.object) ?? .null), layout,
                                BattleProject.STRUCTURE_PLACE)
   }

   /// What is wrong with the section, or nil.
   public static func problem(_ project: BattleProject) -> String?
   {
      do
      {
         _ = try check(project)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// A value from the game as the page shows it.
   public struct Context
   {
      public let index: Int
      public let name: String

      /// The names of its values, from 0 on, or none for a plain range.
      public let values: [String]
      public let range: ValueRange
      public let `default`: Int

      /// Where it comes from, and the rules that read it.
      public let source: String
      public let readers: [String]
   }

   /// What reads each value: growth rules, and the expressions of the combination methods.
   private static func readers(_ project: BattleProject) -> [(owner: String, used: [String])]
   {
      guard let battle = try? project.compiled() else
      {
         return []
      }

      return battle.transform.rules.map { ($0.owner, $0.used) } +
             battle.combine.exprs.all.map { ("combine_methods: \($0.owner)", $0.used) }
   }

   private static func range(_ entry: JsonObject, _ values: [String]) -> ValueRange
   {
      guard let ends = entry.array(RANGE_KEY), ends.count == BattleChecks.PAIR, ends.integers.count == ends.count else
      {
         return ValueRange(0, max(0, values.count - 1))
      }

      return ValueRange(ends.integers[0], ends.integers[1])
   }

   /// The values from the game, in the engine's order.
   public static func contexts(_ project: BattleProject) -> [Context]
   {
      let readers = readers(project)

      return (given(project).array(CONTEXTS_KEY)?.items ?? []).enumerated().compactMap { index, value in
         guard let entry = value.object, let name = entry.text(NAME_KEY) else
         {
            return nil
         }

         let values = entry.array(VALUES_KEY)?.texts ?? []
         let range = range(entry, values)
         let own = entry[DEFAULT_KEY]
         let start = own.text.map { values.firstIndex(of: $0) } ?? own.integer
         return Context(index: index, name: name, values: values, range: range, default: start ?? range.lo,
                        source: SOURCES[name == CLOCK_VALUE ? 1 : 0],
                        readers: readers.filter { $0.used.contains(name) }.map(\.owner))
      }
   }

   public static func context_names(_ project: BattleProject) -> [String]
   {
      return given(project).objects(CONTEXTS_KEY).compactMap { $0.text(NAME_KEY) }
   }

   /// The record's roles that may hold the form: the game's own ones of one number.
   public static func form_role_choices(_ project: BattleProject) -> [String]
   {
      return RecordEdits.rows(project).filter { $0.kind == .custom && $0.count == 1 }.compactMap(\.name)
   }

   /// A growth rule as the engine compiled it.
   public struct RuleRow
   {
      public let id: Int
      public let owner: String
      public let when: String
      public let on: [String]
      public let reads: [String]
   }

   /// Every growth rule of the species and their forms, and the one that forbids changes.
   public static func rules(_ project: BattleProject) -> [RuleRow]
   {
      return ((try? project.compiled())?.transform.rules ?? []).enumerated().map {
         RuleRow(id: $0, owner: $1.owner, when: $1.expr, on: $1.on, reads: $1.used)
      }
   }

   // -- the section --------------------------------------------------------------------------------------------------

   /// Changes the section; an empty one goes.
   private static func change<Value>(_ project: BattleProject, _ work: (JsonObject) throws -> Value) throws -> Value
   {
      return try project.guarded(by: { try check(project) }) {
         let data = project.data_of(SECTION_KEY)
         let made = try work(data.child_or_new(SECTION_KEY))

         if data.child(SECTION_KEY)?.count == 0
         {
            data.remove(SECTION_KEY)
         }

         return made
      }
   }

   /// Sets one field of the section; null leaves it to the engine.
   public static func set(_ project: BattleProject, _ field: String, _ given: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("a transformation field is one of \(BattleChecks.listed(FIELDS)) " +
                             "(got \(JsonText.repr(field)))")
      }

      var value = given.present

      switch field
      {
         case CANCEL_KEY:
            let triggers = given.array?.items ?? []
            value = triggers.isEmpty ? .none : .some(given)

            if let odd = triggers.first(where: { !CANCELLABLE.contains($0.text ?? "") })
            {
               throw DocumentError("cancel: triggers among \(BattleChecks.listed(CANCELLABLE)) " +
                                   "(got \(JsonText.repr(odd)); an item's own logic transforms or fails)")
            }

         case BLOCKED_KEY:
            if let text = given.text
            {
               value = text.trimmed.isEmpty ? .none : .some(.string(text.trimmed))
            }

         case FORM_ROLE_KEY:
            let choices = form_role_choices(project)

            guard given.is_null || choices.contains(given.text ?? "") else
            {
               throw DocumentError("form_role: a custom role of one element (\(BattleEditing.listed(choices)))")
            }

         default:
            guard given.is_null || given.flag != nil else
            {
               throw DocumentError("learn: true or false")
            }
      }

      try change(project) { $0.set(field, value) }
   }

   // -- values from the game -----------------------------------------------------------------------------------------

   private static func place(_ project: BattleProject, _ name: String) throws -> Int
   {
      let entries = given(project).array(CONTEXTS_KEY)?.items ?? []

      guard let place = entries.firstIndex(where: { $0.object?.text(NAME_KEY) == name }) else
      {
         throw DocumentError("no context value \(JsonText.repr(name)) " +
                             "(context values: \(BattleEditing.listed(context_names(project))))")
      }

      return place
   }

   /// Adds a value from the game, with named values or a range; the clock's takes the clock's names without either.
   /// Answers its place.
   @discardableResult
   public static func add_context(_ project: BattleProject, _ name: String, values: [String]? = nil,
                                  range: [Int]? = nil, default: Json? = nil) throws -> Int
   {
      guard given(project).array(CONTEXTS_KEY)?.count ?? 0 < MAX_CONTEXTS else
      {
         throw DocumentError("at most \(MAX_CONTEXTS) context values (the engine's limit)")
      }

      let entry = JsonObject([(NAME_KEY, .string(name.trimmed))])

      if let values, !values.isEmpty
      {
         entry[VALUES_KEY] = .strings(values)
      }

      entry.set(RANGE_KEY, range.map(Json.integers))
      entry.set(DEFAULT_KEY, `default`?.present)

      return try change(project) { section in
         let list = section.array_or_new(CONTEXTS_KEY)
         list.items.append(.object(entry))
         return list.count - 1
      }
   }

   /// Removes a value no rule reads.
   public static func remove_context(_ project: BattleProject, _ name: String) throws
   {
      let place = try place(project, name)
      let readers = contexts(project).first { $0.name == name }?.readers ?? []

      guard readers.isEmpty else
      {
         throw DocumentError("\(JsonText.repr(name)) is read by \(BattleChecks.listed(readers)): " +
                             "change those rules first")
      }

      try change(project) { section in
         section.array(CONTEXTS_KEY)?.items.remove(at: place)

         if section.array(CONTEXTS_KEY)?.count == 0
         {
            section.remove(CONTEXTS_KEY)
         }
      }
   }

   /// Sets a value's names, its range or its default; null leaves it out.
   public static func set_context(_ project: BattleProject, _ name: String, _ field: String, _ value: Json) throws
   {
      let place = try place(project, name)

      guard CONTEXT_FIELDS.contains(field) else
      {
         throw DocumentError("a context value's field is one of \(BattleChecks.listed(CONTEXT_FIELDS)) " +
                             "(got \(JsonText.repr(field)))")
      }

      if field == RANGE_KEY, !value.is_null
      {
         guard let ends = value.array, ends.integers.count == ends.count else
         {
            throw DocumentError("range: two whole numbers lo,hi (got \(JsonText.repr(value)))")
         }
      }

      let is_empty = value.is_null || value.array?.count == 0

      try change(project) {
         $0.array(CONTEXTS_KEY)?.items[place].object?.set(field, is_empty ? .none : .some(value))
      }
   }

   /// What new names do to a value's numbers, or nil when each keeps its own. A value is its place in the list, which
   /// the game's code and its saved variables know.
   public static func order_warning(_ project: BattleProject, _ name: String, _ values: [String]) -> String?
   {
      guard let old = contexts(project).first(where: { $0.name == name })?.values else
      {
         return nil
      }

      let moved = old.enumerated().compactMap { index, value in
         values.firstIndex(of: value).flatMap { $0 == index ? nil : "\(JsonText.repr(value)) \(index) -> \($0)" }
      }

      let gone = old.filter { !values.contains($0) }.map { JsonText.repr($0) }

      guard !moved.isEmpty || !gone.isEmpty else
      {
         return nil
      }

      let parts = [("moved: ", moved), ("gone: ", gone)].filter { !$0.1.isEmpty }
      let shown = parts.map { $0.0 + BattleChecks.listed($0.1) }.joined(separator: "; ")
      return "\(name)'s values are numbered by position, and the game's port answers with numbers: \(shown) " +
             "(the game's code and saved variables keep the old numbers)"
   }

   // -- following ----------------------------------------------------------------------------------------------------

   /// Follows a record role's rename into the role that holds the form.
   static func follow_role(_ data: JsonObject, _ old: String, to new: String?)
   {
      var walk = ReferenceWalk(old, to: new)
      walk.value(data.child(SECTION_KEY), FORM_ROLE_KEY, FORM_ROLE_KEY)
   }
}
