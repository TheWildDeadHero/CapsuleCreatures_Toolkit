/// How creatures learn moves, share experience and get a new record's values. Changes run inside `BattleProject.edit`.
public enum ProgressionEdits
{
   public static let LEARN_KEY = "learn"
   public static let POLICY_KEY = "exp_policy"
   static let GENERATION_KEY = "generation"

   /// The words of each setting, by "part.key".
   public static let CHOICES: OrderedMap<String, [String]> = OrderedMap([
      ("learn.on_full", BattleProgression.LEARN_ON_FULL), ("learn.default_moves", BattleProgression.DEFAULT_MOVE_RULES),
      ("exp_policy.share", BattleProgression.EXP_SHARES), ("exp_policy.receivers", BattleProgression.EXP_RECEIVERS),
      ("exp_policy.outsider", BattleProgression.EXP_OUTSIDERS)])

   /// The settings the engine has no value for: the game states them.
   public static let REQUIRED: Set = ["learn.default_moves", "exp_policy.share"]

   private static let DEFAULTS = [LEARN_KEY: BattleProgression.DEFAULT_LEARN,
                                  POLICY_KEY: BattleProgression.DEFAULT_EXP_POLICY]
   private static let NO_LAYOUT = "the record layout does not compile (see the Record page)"

   private static func parts(_ setting: String) -> (part: String, key: String)
   {
      let parts = setting.split(separator: ".", maxSplits: 1).map(String.init)
      return (parts[0], parts.count > 1 ? parts[1] : "")
   }

   // -- learning and experience --------------------------------------------------------------------------------------

   /// The value of a setting; nil for one the game must state and does not.
   public struct Setting
   {
      public let name: String
      public let value: Json

      /// Whether the engine's own value counts, for want of one.
      public let is_default: Bool
   }

   /// The settings of learning or of experience.
   public static func policy(_ project: BattleProject, _ part: String) -> [Setting]
   {
      let given = project.section(part) ?? JsonObject()

      return CHOICES.keys.map(parts).filter { $0.part == part }.map { _, key in
         let own = DEFAULTS[part]?[key]
         return Setting(name: key, value: given.get(key, missing: .optional(own)),
                        is_default: !given.has(key) && own != nil)
      }
   }

   /// What new battle data states: the engine's values, and the first word where the engine has none.
   public static func new_policy(_ part: String) -> JsonObject
   {
      let own = DEFAULTS[part] ?? [:]
      let keys = CHOICES.keys.map(parts).filter { $0.part == part }.map(\.key)
      let ordered = keys.filter { own[$0] != nil } + keys.filter { own[$0] == nil }
      return JsonObject(ordered.map { ($0, .string(own[$0] ?? CHOICES["\(part).\($0)"]![0])) })
   }

   /// What is wrong with each part, or nil.
   public static func problems(_ project: BattleProject) -> OrderedMap<String, String?>
   {
      return OrderedMap([LEARN_KEY, POLICY_KEY, GENERATION_KEY].map { part in
         do
         {
            try check(project, part)
            return (part, nil)
         }
         catch
         {
            return (part, words(for: error))
         }
      })
   }

   /// Compiles one part.
   static func check(_ project: BattleProject, _ part: String) throws
   {
      guard part != LEARN_KEY else
      {
         _ = try project.compiled_learning()
         return
      }

      guard let layout = try? project.compiled_layout() else
      {
         throw DocumentError(NO_LAYOUT)
      }

      if part == POLICY_KEY
      {
         _ = try project.compiled_experience_policy(layout)
      }
      else
      {
         _ = try project.compiled_generation(project.data_of(part)[part], layout)
      }
   }

   /// Sets one setting; nil gives it back to the engine.
   public static func set_policy(_ project: BattleProject, _ setting: String, _ value: String?) throws
   {
      guard let choices = CHOICES[setting] else
      {
         throw DocumentError("no progression setting \(JsonText.repr(setting)) (\(BattleChecks.listed(CHOICES.keys)))")
      }

      let shown = BattleChecks.listed(choices)

      if let value, !choices.contains(value)
      {
         throw DocumentError("\(setting): one of \(shown), got \(JsonText.repr(value))")
      }

      guard value != nil || !REQUIRED.contains(setting) else
      {
         throw DocumentError("\(setting) has no engine default: the game states it (\(shown))")
      }

      let (part, key) = parts(setting)

      try project.keeping({ try check(project, part) }) {
         let data = project.data_of(part)
         let policy = data.child(part) ?? JsonObject()
         data[part] = .object(policy)
         policy.set(key, value.map(Json.string))

         if policy.count == 0
         {
            data.remove(part)
         }
      }
   }

   // -- the generation's entries -------------------------------------------------------------------------------------

   /// How an entry fills its role.
   public enum Way: String, CaseIterable
   {
      case random = "random_range"
      case constant = "constant"
      case derived = "derived"

      static func of(_ entry: JsonObject) -> Way?
      {
         let ways = allCases.filter { entry.has($0.rawValue) }
         return ways.count == 1 ? ways[0] : nil
      }
   }

   private static let ROLE_KEY = "role"
   private static let RANGE_KEY = "range"
   private static let ORDER_KEY = "order"
   private static let ENTRY_WORDS = BattleChecks.listed(Way.allCases.map(\.rawValue))

   /// The random numbers each kind of entry draws for one element.
   private static let DRAWS = ["random": 1, "wide": 2, "passive_slot": 1, "wide_low_first": 2]

   /// An entry of the generation with the random numbers it draws.
   public struct Row
   {
      public let index: Int
      public let role: String?
      public let way: String?

      /// A random range's ends: numbers, "max" or "last".
      public let lo: Json
      public let hi: Json

      /// Which half of a wide range is drawn first.
      public let order: String?

      /// Whether the range takes two draws, so that it has an order.
      public let wide: Bool

      /// A constant, and an expression with the range it states.
      public let value: Json
      public let expr: String?
      public let range: JsonArray?
      public let kind: String?
      public let elements: Int
      public let draws: Int

      /// Whether it draws only for a species with a second passive.
      public let species: Bool

      /// The number of its first draw, from 1.
      public let first: Int?
      public let error: String?

      var source: String
      {
         switch way.flatMap(Way.init)
         {
            case .random:
               return "random [\(lo.words), \(hi.words)]" + (order.map { " \($0)" } ?? "")

            case .constant:
               return "constant \(value.words)"

            case .derived:
               return "derived \(expr ?? Json.null.words)" + (range.map { " in \(Json.array($0).words)" } ?? "")

            case nil:
               return "?"
         }
      }

      var drawn: String
      {
         guard draws > 0, let first else
         {
            return "no draw"
         }

         let last = first + draws - 1
         return (last == first ? "draw \(first)" : "draws \(first)-\(last)") +
                (species ? " (when the species has two passives)" : "")
      }

      /// The entry in words: what fills the role, and which random numbers it takes.
      public var text: String
      {
         return "\(index) \(role ?? Json.null.words): \(source); \(drawn)" + (error.map { "; error: \($0)" } ?? "")
      }
   }

   /// The data's entries; without any the engine draws nothing.
   static func entries(_ project: BattleProject) -> [Json]
   {
      return project.data_of(GENERATION_KEY).array(GENERATION_KEY)?.items ?? []
   }

   /// Whether the data leaves the list to the engine.
   public static func is_default(_ project: BattleProject) -> Bool
   {
      return project.data_of(GENERATION_KEY).array(GENERATION_KEY) == nil
   }

   /// Compiles one entry alone; nil when it draws nothing. Other roles computed on reading need entries of their own,
   /// so they are left out.
   private static func compiled(_ project: BattleProject, _ entry: Json,
                                _ layout: RecordLayout?) throws -> BattleProgression.GenerationEntry?
   {
      guard var layout else
      {
         throw DocumentError(NO_LAYOUT)
      }

      let role = entry.object?.text(ROLE_KEY)
      layout.unstored.removeAll { $0.name != role }

      do
      {
         return try project.compiled_generation([entry], layout).first
      }
      catch
      {
         throw DocumentError(words(for: error).replacing("\(GENERATION_KEY)[0]", with: GENERATION_KEY))
      }
   }

   private static func draws(_ entry: BattleProgression.GenerationEntry?) -> Int
   {
      guard let entry, entry.kind_name != "random" || entry.span > 1 else
      {
         return 0
      }

      return (DRAWS[entry.kind_name] ?? 0) * max(entry.count, 1)
   }

   /// The entries in the order of their draws.
   public static func rows(_ project: BattleProject) -> [Row]
   {
      let layout = try? project.compiled_layout()
      var next = 1

      return entries(project).enumerated().map { index, value in
         let given = value.object ?? JsonObject()
         let result = Result { try compiled(project, value, layout) }
         let entry = (try? result.get()) ?? nil
         let kind = entry?.kind_name
         let draws = draws(entry)
         let ends = given.array(Way.random.rawValue)?.items ?? []
         let is_range = ends.count == BattleChecks.PAIR
         defer { next += draws }

         var problem: String?

         if case .failure(let error) = result
         {
            problem = words(for: error)
         }

         return Row(index: index, role: given.text(ROLE_KEY), way: Way.of(given)?.rawValue,
                    lo: is_range ? ends[0] : .null,
                    hi: is_range ? ends[1] : .null, order: given.text(ORDER_KEY),
                    wide: kind.map(BattleProgression.WIDE_ORDERS.values.contains) == true,
                    value: given[Way.constant.rawValue], expr: given.text(Way.derived.rawValue),
                    range: given.array(RANGE_KEY), kind: kind, elements: entry?.count ?? 0, draws: draws,
                    species: kind == "passive_slot", first: draws > 0 ? next : nil, error: problem)
      }
   }

   private static func listed(_ project: BattleProject) -> JsonArray
   {
      return project.data_of(GENERATION_KEY).array_or_new(GENERATION_KEY)
   }

   private static func entry(_ project: BattleProject, _ index: Int) throws -> JsonObject
   {
      let list = listed(project)

      guard list.items.indices.contains(index), let entry = list.items[index].object else
      {
         throw DocumentError("no generation entry \(index) (0-\(list.count - 1))")
      }

      return entry
   }

   /// The roles an entry may fill: the engine's, in the layout or not, and the game's own; not those the engine fills.
   public static func role_choices(_ project: BattleProject) -> [String]
   {
      let layout = try? project.compiled_layout()
      let own = layout.map { ($0.custom + $0.unstored).map(\.name) } ?? []
      let filled = Set(BattleProgression.GENERATED_BY_ENGINE + ResourceEdits.persist_roles(project))
      let engine = RecordRoleTable.ROLE_NAMES.filter { !RecordRoleTable.RETIRED_ROLES.contains($0) }
      return (engine + own).filter { !filled.contains($0) }
   }

   private static func check_role(_ project: BattleProject, _ role: String) throws
   {
      let choices = role_choices(project)

      guard choices.contains(role) else
      {
         throw DocumentError("no role \(JsonText.repr(role)) a generation entry may fill " +
                             "(\(BattleChecks.listed(choices)))")
      }
   }

   private static func way(_ name: String) throws -> Way
   {
      guard let way = Way(rawValue: name) else
      {
         throw DocumentError("an entry fills its role by \(ENTRY_WORDS), got \(JsonText.repr(name))")
      }

      return way
   }

   private static func new_entry(_ role: String, _ way: Way) -> JsonObject
   {
      let last = BattleProgression.LAST_ROLES.contains(role) ? BattleProgression.BOUND_LAST
                                                             : BattleProgression.BOUND_MAX
      let value: Json = way == .random ? [0, .string(last)] : way == .constant ? 0 : "0"
      return JsonObject([(ROLE_KEY, .string(role)), (way.rawValue, value)])
   }

   private static func keeping<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      return try project.keeping({ try check(project, GENERATION_KEY) }, change)
   }

   /// Adds an entry and says its place.
   @discardableResult
   public static func add(_ project: BattleProject, _ role: String, _ way_name: String = Way.random.rawValue,
                          at index: Int? = nil) throws -> Int
   {
      let way = try way(way_name)
      try check_role(project, role)

      guard entries(project).count < BattleProgression.MAX_GENERATION else
      {
         throw DocumentError("at most \(BattleProgression.MAX_GENERATION) generation entries (the engine's limit)")
      }

      return try keeping(project) {
         let list = listed(project)
         let place = BattleEditing.place(index, in: list.count)
         list.items.insert(.object(new_entry(role, way)), at: place)
         return place
      }
   }

   /// Removes an entry: the role then starts as the engine makes it.
   public static func remove(_ project: BattleProject, _ index: Int) throws
   {
      _ = try entry(project, index)
      try keeping(project) { _ = listed(project).items.remove(at: index) }
   }

   /// Moves an entry to another place in the order of the draws.
   @discardableResult
   public static func move(_ project: BattleProject, _ index: Int, to place: Int) throws -> Bool
   {
      _ = try entry(project, index)
      let list = listed(project)

      guard list.items.indices.contains(place), place != index else
      {
         return false
      }

      try keeping(project) { list.items.insert(list.items.remove(at: index), at: place) }
      return true
   }

   private static func change(_ project: BattleProject, _ index: Int, _ fill: (JsonObject) throws -> Void) throws
   {
      _ = try entry(project, index)
      try keeping(project) { try fill(entry(project, index)) }
   }

   public static func set_role(_ project: BattleProject, _ index: Int, _ role: String) throws
   {
      try check_role(project, role)
      try change(project, index) { $0[ROLE_KEY] = .string(role) }
   }

   /// Changes how an entry fills its role; its value starts anew.
   public static func set_way(_ project: BattleProject, _ index: Int, _ name: String) throws
   {
      let way = try way(name)

      try change(project, index) { entry in
         if Way.of(entry) != way
         {
            let fresh = new_entry(entry[ROLE_KEY].words, way)
            entry.keys.forEach { entry.remove($0) }
            fresh.entries.forEach { entry[$0] = $1 }
         }
      }
   }

   private static func bound(_ value: Json) throws -> Json
   {
      let (top, last) = (BattleProgression.BOUND_MAX, BattleProgression.BOUND_LAST)

      if let text = value.text, let number = Int(text.trimmed)
      {
         return .int(number)
      }

      guard value.integer != nil || [top, last].contains(value.text) else
      {
         throw DocumentError("a bound is a number, \(JsonText.repr(top)) or \(JsonText.repr(last)), got " +
                             JsonText.repr(value))
      }

      return value
   }

   private static func check_random(_ entry: JsonObject, _ index: Int) throws
   {
      guard Way.of(entry) == .random else
      {
         throw DocumentError("entry \(index) is not a random range")
      }
   }

   /// Sets a random entry's range: numbers, "max", or "last" for the species' last choice.
   public static func set_random(_ project: BattleProject, _ index: Int, _ lowest: Json, _ highest: Json) throws
   {
      let range: Json = [try bound(lowest), try bound(highest)]

      try change(project, index) { entry in
         try check_random(entry, index)
         entry[Way.random.rawValue] = range
      }
   }

   /// Sets which half of a wide random range is drawn first; nil takes the engine's order.
   public static func set_order(_ project: BattleProject, _ index: Int, _ order: String?) throws
   {
      let orders = BattleProgression.WIDE_ORDERS

      if let order, !orders.contains(order)
      {
         throw DocumentError("a draw order is one of \(BattleChecks.listed(orders.keys)), got \(JsonText.repr(order))")
      }

      try change(project, index) { entry in
         try check_random(entry, index)
         entry.set(ORDER_KEY, order.map(Json.string))
      }

      let made = try compiled(project, .object(entry(project, index)), try? project.compiled_layout())

      guard order == nil || made.map({ orders.values.contains($0.kind_name) }) == true else
      {
         throw DocumentError("entry \(index): only a wide random range (two draws) has a draw order")
      }
   }

   public static func set_constant(_ project: BattleProject, _ index: Int, _ value: Json) throws
   {
      guard value.integer != nil else
      {
         throw DocumentError("a constant is a whole number, got \(JsonText.repr(value))")
      }

      try change(project, index) { entry in
         guard Way.of(entry) == .constant else
         {
            throw DocumentError("entry \(index) is not a constant")
         }

         entry[Way.constant.rawValue] = value
      }
   }

   /// Sets a derived entry's expression, and the range it states or nil for the role's own.
   public static func set_derived(_ project: BattleProject, _ index: Int, _ expression: String,
                                  range: Json? = nil) throws
   {
      guard !expression.trimmed.isEmpty else
      {
         throw DocumentError("a derived entry needs an expression")
      }

      try change(project, index) { entry in
         guard Way.of(entry) == .derived else
         {
            throw DocumentError("entry \(index) is not derived")
         }

         entry[Way.derived.rawValue] = .string(expression.trimmed)
         entry.set(RANGE_KEY, range)
      }

      // The expression has to compile alone too: a list that did not compile before is not checked as a whole.
      _ = try compiled(project, .object(entry(project, index)), try? project.compiled_layout())
   }

   /// Gives the list back to the engine; says whether there was one.
   @discardableResult
   public static func reset(_ project: BattleProject) -> Bool
   {
      let data = project.data_of(GENERATION_KEY)
      let had = !data[GENERATION_KEY].is_null
      data.remove(GENERATION_KEY)
      return had
   }

   // -- derived expressions ------------------------------------------------------------------------------------------

   static let ELEMENT = BattleProgression.DERIVED_ELEMENT

   static func input_names(_ project: BattleProject) -> [String]
   {
      guard let layout = try? project.compiled_layout() else
      {
         return []
      }

      let fields = (try? project.compiled_species_fields()) ?? []
      return BattleProgression.expression_inputs(layout, fields).map(\.0)
   }

   /// What a derived expression may name.
   public static func expression_names(_ project: BattleProject) -> ExpressionNames
   {
      let inputs = input_names(project)
      let role = role_choices(project).first
      let entry = role.flatMap { role in
         try? compiled(project, ["role": .string(role), "derived": "0"], try? project.compiled_layout())
      }
      return ExpressionNames(inputs: inputs.isEmpty ? [] : inputs + [ELEMENT],
                             constants: (entry?.formula?.constants.keys).map { $0.sorted() } ?? [],
                             functions: RulesetLanguage.FUNCTIONS)
   }

   /// A species' field values as a derived expression reads them.
   public static func species_values(_ project: BattleProject, _ species: String?) -> [String: Int]
   {
      let given = project.rows("species").last { $0.text("name") == species }?.child("fields")
      let compiled = (try? project.compiled())?.species.first { $0.name == species }?.fields

      return Dictionary(((try? project.compiled_species_fields()) ?? []).map { field in
         (BattleProgression.SPECIES_PREFIX + field.name,
          compiled?[field.name] ?? given?.integer(field.name) ?? field.default)
      }) { $1 }
   }

   /// The value a derived entry gives for some inputs; those not given are 0, or the species' own.
   public static func preview(_ project: BattleProject, _ index: Int, _ values: [String: Int] = [:],
                              element: Int = 0, species: String? = nil) throws -> Int
   {
      let list = entries(project)

      guard list.indices.contains(index), list[index].object.flatMap(Way.of) == .derived else
      {
         throw DocumentError("entry \(index) is not a derived entry")
      }

      guard let formula = try compiled(project, list[index], try? project.compiled_layout())?.formula else
      {
         throw DocumentError("the entry draws nothing")
      }

      let zeros = Dictionary(uniqueKeysWithValues: input_names(project).map { ($0, 0) })
      let inputs = zeros.merging(species_values(project, species)) { $1 }.merging(values) { $1 }

      do
      {
         return try formula.run(inputs, element: element)
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   // -- following renames --------------------------------------------------------------------------------------------

   /// The names of an expression: a word, or two with a dot between them.
   private static func reads(_ value: Json, _ names: Set<String>) -> Bool
   {
      guard let entry = value.object, Way.of(entry) == .derived, let text = entry.text(Way.derived.rawValue) else
      {
         return false
      }

      return ExpressionWords.words(in: text).contains(where: names.contains)
   }

   private static func readers(_ project: BattleProject, _ names: Set<String>) -> [String]
   {
      return entries(project).enumerated().filter { reads($0.element, names) }.map { index, entry in
         "\(GENERATION_KEY)[\(index)] (\(entry.object?[ROLE_KEY].words ?? ""))"
      }
   }

   /// The names a role has in derived expressions.
   private static func names(of role: String, _ layout: RecordLayout?) -> [String]
   {
      return layout.map { BattleProgression.derived_inputs($0).filter { $0.role == role }.map(\.name) } ?? []
   }

   /// The places of the entries that fill a role.
   static func fillers(_ project: BattleProject, _ role: String) -> [Int]
   {
      return entries(project).indices.filter { entries(project)[$0].object?.text(ROLE_KEY) == role }
   }

   private static func rename(_ project: BattleProject, _ mapping: [String: String], role: (String, String)? = nil)
   {
      for entry in entries(project).compactMap(\.object)
      {
         if let (old, new) = role, entry.text(ROLE_KEY) == old
         {
            entry[ROLE_KEY] = .string(new)
         }

         if let text = entry.text(Way.derived.rawValue)
         {
            entry[Way.derived.rawValue] = .string(ExpressionWords.replaced(in: text) { mapping[$0] })
         }
      }
   }

   /// Follows a role's rename.
   /// - Parameter layout: the layout before the rename.
   static func rename_role(_ project: BattleProject, _ old: String, to new: String, _ layout: RecordLayout?)
   {
      let mapping = names(of: old, layout).map { ($0, new + $0.dropFirst(old.count)) }
      rename(project, Dictionary(uniqueKeysWithValues: mapping), role: (old, new))
   }

   /// Follows a role's removal: refused while an expression reads it; entries that fill a role of the game's own go.
   static func drop_role(_ project: BattleProject, _ role: String, is_custom: Bool) throws
   {
      let users = readers(project, Set(names(of: role, try? project.compiled_layout())))

      guard users.isEmpty else
      {
         throw DocumentError("role \(JsonText.repr(role)) is read by the derived expression of " +
                             BattleChecks.listed(users))
      }

      if is_custom, !is_default(project)
      {
         listed(project).items.removeAll { $0.object?.text(ROLE_KEY) == role }
      }
   }

   /// The entries whose expression reads a species field.
   static func field_readers(_ project: BattleProject, _ name: String) -> [String]
   {
      return readers(project, [BattleProgression.SPECIES_PREFIX + name])
   }

   /// Follows a species field's rename.
   static func rename_field(_ project: BattleProject, _ old: String, to new: String)
   {
      rename(project, [BattleProgression.SPECIES_PREFIX + old: BattleProgression.SPECIES_PREFIX + new])
   }
}
