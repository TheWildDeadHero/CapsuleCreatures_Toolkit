/// The layout of a creature's record: the roles it holds, in the order of their bits. Changes run inside
/// `BattleProject.edit`.
public enum RecordEdits
{
   static let LAYOUT_KEY = "monster_layout"
   private static let ROLES_KEY = "roles"
   private static let PARTY_SIZE_KEY = "party_size"
   private static let MOVE_SLOTS_KEY = "move_slots"
   private static let ROLE_KEY = "role"
   private static let CUSTOM_KEY = "custom"
   private static let WIDTH_KEY = "width"
   private static let COUNT_KEY = "count"
   private static let DEFAULT_KEY = "default"
   private static let STORED_KEY = "stored"

   /// The effect compiler's list of the roles.
   private static let ROLES_LIST = "roles"

   /// The properties of a role that `set` changes.
   public static let PROPERTIES = [WIDTH_KEY, COUNT_KEY, DEFAULT_KEY]

   /// The role with each input of the stats' formulas that a creature has of its own.
   public static let STAT_INPUT_ROLES: OrderedMap<String, String> = OrderedMap([
      ("gene", "stat_genes"), ("training", "stat_training"), ("awaken", "stat_awaken")])

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func layout(_ project: BattleProject) -> Json { project.data_of(LAYOUT_KEY)[LAYOUT_KEY] }

   static func listed(_ project: BattleProject) -> [Json]
   {
      let given = layout(project)
      return (given.object?.array(ROLES_KEY) ?? given.array)?.items ?? []
   }

   /// The role an entry names.
   static func name(of entry: Json) -> String?
   {
      return entry.text ?? entry.object.flatMap { $0.has(CUSTOM_KEY) ? $0.text(CUSTOM_KEY) : $0.text(ROLE_KEY) }
   }

   /// Whether an entry is a role of the game's own.
   static func is_custom(_ entry: Json) -> Bool
   {
      return entry.object?.has(CUSTOM_KEY) == true || entry.text.map(RecordRoleTable.RETIRED_ROLES.contains) == true
   }

   /// Whether the record holds the role; else it is computed on reading.
   static func is_stored(_ entry: Json) -> Bool
   {
      return !(entry.object?.has(CUSTOM_KEY) == true && entry.object?[STORED_KEY].flag == false)
   }

   /// The roles in the record's order.
   public static func role_names(_ project: BattleProject) -> [String] { listed(project).compactMap(name) }

   private static func place(_ project: BattleProject, _ name: String) throws -> Int
   {
      guard let index = listed(project).firstIndex(where: { self.name(of: $0) == name }) else
      {
         throw DocumentError("the record holds no role \(JsonText.repr(name)) (roles: " +
                             "\(BattleEditing.listed(role_names(project))))")
      }

      return index
   }

   /// How many moves a creature knows.
   public static func move_slots(_ project: BattleProject) -> Int
   {
      return layout(project).object?.integer(MOVE_SLOTS_KEY) ?? RecordRoleTable.DEFAULT_MOVE_SLOTS
   }

   /// How many creatures a party holds.
   public static func party_size(_ project: BattleProject) -> Int
   {
      return layout(project).object?.integer(PARTY_SIZE_KEY) ?? RecordRoleTable.DEFAULT_PARTY_SIZE
   }

   private static func states(_ project: BattleProject, _ key: String) -> Bool
   {
      return layout(project).object?.integer(key) != nil
   }

   /// Most creatures a party holds on every platform.
   public static func max_party_size(_ targets: [String]? = nil) throws -> Int
   {
      return try StatEdits.chosen(targets).map { try limits($0).max_party_size }.min() ?? 0
   }

   /// The engine's roles the layout does not hold yet.
   public static func free_engine_roles(_ project: BattleProject) -> [String]
   {
      let held = role_names(project)
      return engine_roles.filter { !held.contains($0) }
   }

   private static var engine_roles: [String]
   {
      return RecordRoleTable.ROLE_NAMES.filter { !RecordRoleTable.RETIRED_ROLES.contains($0) }
   }

   /// The highest value an element of a role holds.
   public static func role_max(_ project: BattleProject, _ name: String) -> Int
   {
      if let layout = try? project.compiled_layout()
      {
         return layout.role_max_value(name)
      }

      // The layout does not compile: the width it states for the role, else the engine's.
      let width = rows(project).first { $0.name == name }?.width
      return (1 << (width ?? RecordRoleTable.role(name)?.width ?? RecordRoleTable.MAX_ROLE_BITS)) - 1
   }

   /// The inputs of the stats' formulas a creature of this layout has, with the highest value of each.
   public static func stat_inputs(_ project: BattleProject) -> OrderedMap<String, Int>
   {
      let held = role_names(project)
      return OrderedMap(STAT_INPUT_ROLES.entries.filter { held.contains($0.1) }.map { ($0, role_max(project, $1)) })
   }

   /// Refuses values of the stats' inputs that the record cannot hold.
   static func check_stat_inputs(_ project: BattleProject, _ values: [(String, [Int])]) throws
   {
      for (key, given) in values
      {
         let role = STAT_INPUT_ROLES[key]!
         let most = role_max(project, role)

         if let wrong = given.first(where: { !(0...most).contains($0) })
         {
            throw DocumentError("\(key): 0 to \(most) (the record layout's \(role) width), got \(wrong)")
         }
      }
   }

   // -- the layout's own numbers -------------------------------------------------------------------------------------

   private static func keeping<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      return try project.keeping(project.compiled_layout, change)
   }

   /// The layout as an object that states its party size and its move slots; a list becomes one.
   private static func own(_ project: BattleProject) -> JsonObject
   {
      let (size, slots) = (party_size(project), move_slots(project))

      guard let given = layout(project).object else
      {
         let roles = layout(project).array ?? JsonArray()
         let made = JsonObject([(PARTY_SIZE_KEY, .int(size)), (MOVE_SLOTS_KEY, .int(slots)),
                                (ROLES_KEY, .array(roles))])
         project.data_of(LAYOUT_KEY)[LAYOUT_KEY] = .object(made)
         return made
      }

      if !states(project, PARTY_SIZE_KEY) || !states(project, MOVE_SLOTS_KEY)
      {
         given[PARTY_SIZE_KEY] = .int(size)
         given[MOVE_SLOTS_KEY] = .int(slots)
         put_in_order(given)
      }

      return given
   }

   private static func put_in_order(_ layout: JsonObject)
   {
      let entries = Array(layout.entries)
      let first = [PARTY_SIZE_KEY, MOVE_SLOTS_KEY, ROLES_KEY]
      layout.keys.forEach { layout.remove($0) }
      (first.compactMap { key in entries.first { $0.0 == key } } + entries.filter { !first.contains($0.0) })
         .forEach { layout[$0.0] = $0.1 }
   }

   private static func entries(_ project: BattleProject) -> JsonArray { own(project).array_or_new(ROLES_KEY) }

   private static func members(_ project: BattleProject) -> [(party: String, members: [Json])]
   {
      return project.rows("parties").map { ($0["name"].words, $0.array("members")?.items ?? []) }
   }

   private static func check(_ value: Int, _ range: ClosedRange<Int>, _ what: String) throws -> Int
   {
      guard range.contains(value) else
      {
         throw DocumentError("\(what): a whole number from \(range.lowerBound) to \(range.upperBound) (got \(value))")
      }

      return value
   }

   private static func set(_ project: BattleProject, _ key: String, to value: Int) throws
   {
      try keeping(project) {
         let layout = own(project)
         layout[key] = .int(value)
         put_in_order(layout)
      }
   }

   private static func shown(_ names: [String]) -> String
   {
      return BattleChecks.listed(names.prefix(BattleEditing.REFERENCES_SHOWN))
   }

   /// Sets how many moves a creature knows; refused while a party member names more.
   @discardableResult
   public static func set_move_slots(_ project: BattleProject, _ value: Int) throws -> Bool
   {
      _ = try check(value, 1...RecordRoleTable.MAX_MOVE_SLOTS, MOVE_SLOTS_KEY)

      guard value != move_slots(project) || !states(project, MOVE_SLOTS_KEY) else
      {
         return false
      }

      let over = members(project).flatMap { party, members in
         members.enumerated().filter { ($0.element.object?.array("moves")?.count ?? 0) > value }
            .map { "\(party) member \($0.offset + 1)" }
      }

      guard over.isEmpty else
      {
         throw DocumentError("\(shown(over)) name(s) more than \(value) moves")
      }

      try set(project, MOVE_SLOTS_KEY, to: value)
      return true
   }

   /// Sets how many creatures a party holds; refused while a party or a format's limit is larger.
   @discardableResult
   public static func set_party_size(_ project: BattleProject, _ value: Int, targets: [String]? = nil) throws -> Bool
   {
      let what = "\(PARTY_SIZE_KEY) (on \(BattleChecks.listed(StatEdits.chosen(targets))))"
      _ = try check(value, 1...max_party_size(targets), what)

      guard value != party_size(project) || !states(project, PARTY_SIZE_KEY) else
      {
         return false
      }

      let formats = project.rows("formats").filter { ($0.integer("party_max") ?? 0) > value }
      let over = members(project).filter { $0.members.count > value }.map(\.party) +
                 formats.map { "format \($0["name"].words) (party_max)" }

      guard over.isEmpty else
      {
         throw DocumentError("\(shown(over)): larger than a party of \(value)")
      }

      try set(project, PARTY_SIZE_KEY, to: value)
      return true
   }

   // -- the list of roles --------------------------------------------------------------------------------------------

   private static func check_new_name(_ project: BattleProject, _ given: String,
                                      current: String? = nil) throws -> String
   {
      let name = given.trimmed
      let shown = JsonText.repr(name)

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a custom role's name is a lower-case identifier (got \(shown))")
      }

      guard !engine_roles.contains(name) else
      {
         throw DocumentError("\(shown) is an engine role (add it as one)")
      }

      guard name == current || !role_names(project).contains(name) else
      {
         throw DocumentError("the record already holds a role \(shown)")
      }

      return name
   }

   private static func insert(_ project: BattleProject, _ entry: Json, _ index: Int?) throws -> Int
   {
      return try keeping(project) {
         let list = entries(project)
         let place = BattleEditing.place(index, in: list.count)
         list.items.insert(entry, at: place)
         return place
      }
   }

   /// Adds an engine role and says its place.
   @discardableResult
   public static func add_engine_role(_ project: BattleProject, _ name: String, at index: Int? = nil,
                                      width: Int? = nil, count: Int? = nil) throws -> Int
   {
      let shown = JsonText.repr(name)

      guard !RecordRoleTable.RETIRED_ROLES.contains(name) else
      {
         throw DocumentError("\(shown) is a custom role now (add it as a custom role)")
      }

      guard engine_roles.contains(name) else
      {
         throw DocumentError("unknown engine role \(shown) (engine roles: \(BattleChecks.listed(engine_roles)))")
      }

      guard !role_names(project).contains(name) else
      {
         throw DocumentError("the record already holds \(shown)")
      }

      let place = try insert(project, .string(name), index)
      try width.map { _ = try set(project, name, WIDTH_KEY, .int($0)) }
      try count.map { _ = try set(project, name, COUNT_KEY, .int($0)) }
      return place
   }

   private static func highest(_ bits: Int) -> Int { (1 << bits) - 1 }

   /// Adds a role of the game's own, which scripts read and write, and says its place.
   @discardableResult
   public static func add_custom_role(_ project: BattleProject, _ given: String, width: Int, count: Int? = nil,
                                      default: Int? = nil, at index: Int? = nil) throws -> Int
   {
      let name = try check_new_name(project, given)

      guard listed(project).count(where: is_custom) < RecordRoleTable.MAX_CUSTOM_ROLES else
      {
         throw DocumentError("at most \(RecordRoleTable.MAX_CUSTOM_ROLES) custom roles")
      }

      _ = try check(width, 1...RecordRoleTable.MAX_ROLE_BITS, WIDTH_KEY)
      let entry = JsonObject([(CUSTOM_KEY, .string(name)), (WIDTH_KEY, .int(width))])

      if let count
      {
         entry[COUNT_KEY] = .int(try check(count, 1...RecordRoleTable.MAX_CUSTOM_COUNT, COUNT_KEY))
      }

      if let `default`
      {
         entry[DEFAULT_KEY] = .int(try check(`default`, 0...highest(width), DEFAULT_KEY))
      }

      return try insert(project, .object(entry), index)
   }

   /// The rules besides the effect code that name a role.
   private static func follow(_ project: BattleProject, _ name: String, to new: String?) -> [String]
   {
      let data = project.merged()
      return FieldReferences.follow_role(data, name, to: new) + CombineReferences.follow_role(data, name, to: new) +
             EggReferences.follow_role(data, name, to: new) + CallReferences.follow_role(data, name, to: new)
   }

   /// Removes a role nothing uses; the entries that fill a role of the game's own in new records go too.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let index = try place(project, name)
      let shown = JsonText.repr(name)

      guard !RecordRoleTable.REQUIRED_ROLES.contains(name) else
      {
         throw DocumentError("battles need the role \(shown)")
      }

      let held = ResourceEdits.users(project, of_role: name)

      guard held.isEmpty else
      {
         throw DocumentError("role \(shown) holds \(BattleChecks.listed(held)): change that on the Resources page " +
                             "first")
      }

      let users = LogicReferences.per_owner(try LogicReferences.follow(project, [ROLES_LIST], name, to: nil)) +
                  follow(project, name, to: nil)

      guard users.isEmpty else
      {
         throw DocumentError("role \(shown) is still used by: \(self.shown(users))")
      }

      try ProgressionEdits.drop_role(project, name, is_custom: is_custom(listed(project)[index]))
      try keeping(project) { _ = entries(project).items.remove(at: index) }
      drop_transfer_role(project, name)
   }

   /// Moves a role to another place in the record; the numbers of the game's own roles follow their order.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, to index: Int) throws -> Bool
   {
      let list = entries(project)
      let from = try place(project, name)
      let target = max(0, min(list.count - 1, index))

      guard from != target else
      {
         return false
      }

      try keeping(project) { list.items.insert(list.items.remove(at: from), at: target) }
      return true
   }

   /// Moves a role up or down the record.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let from = try place(project, name)
      return try listed(project).indices.contains(from + delta) && move(project, name, to: from + delta)
   }

   // -- one role -----------------------------------------------------------------------------------------------------

   /// The entry of a role of the game's own as an object; one named the short way is written out.
   private static func custom_entry(_ project: BattleProject, _ index: Int) -> JsonObject
   {
      let list = entries(project)

      if let entry = list.items[index].object
      {
         return entry
      }

      let name = list.items[index].text ?? ""
      let role = RecordRoleTable.role(name)
      let entry = JsonObject([(CUSTOM_KEY, .string(name)), (WIDTH_KEY, .int(role?.width ?? 1))])

      if let count = role?.count, count != 1
      {
         entry[COUNT_KEY] = .int(count)
      }

      list.items[index] = .object(entry)
      return entry
   }

   /// Renames a role of the game's own; everything that names it follows.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> Bool
   {
      let index = try place(project, old)

      guard is_custom(listed(project)[index]) else
      {
         throw DocumentError("\(JsonText.repr(old)) is an engine role: its name is fixed")
      }

      let new = try check_new_name(project, given, current: old)

      guard new != old else
      {
         return false
      }

      let before = try? project.compiled_layout()

      try keeping(project) {
         custom_entry(project, index)[CUSTOM_KEY] = .string(new)
         ResourceEdits.rename_role(project, old, to: new)
         RecruitEdits.follow_role(project.merged(), old, to: new)
         TransformationEdits.follow_role(project.merged(), old, to: new)
         _ = follow(project, old, to: new)
      }

      ProgressionEdits.rename_role(project, old, to: new, before)
      _ = try LogicReferences.follow(project, [ROLES_LIST], old, to: new, "Rename role")
      return true
   }

   private static func set_engine(_ project: BattleProject, _ index: Int, _ name: String, _ key: String,
                                  _ value: Json) throws
   {
      let shown = JsonText.repr(name)
      let role = RecordRoleTable.role(name)!

      guard key != DEFAULT_KEY else
      {
         throw DocumentError("\(shown) is an engine role: only custom roles have a default here")
      }

      if !value.is_null
      {
         let most = key == WIDTH_KEY ? RecordRoleTable.ROLE_MAX_WIDTHS[name] : RecordRoleTable.ROLE_MAX_COUNTS[name]

         guard let most else
         {
            let by = role.rule == .move ? MOVE_SLOTS_KEY : role.rule == .stat ? "the stats" : "1"
            throw DocumentError(key == WIDTH_KEY ? "the width of role \(shown) is fixed (\(role.width) bits)"
                                                 : "the count of role \(shown) is fixed by the layout (\(by))")
         }

         try check(value, 1...most, "\(name) \(key)")
      }

      let list = entries(project)
      let entry = list.items[index].object ?? JsonObject([(ROLE_KEY, .string(name))])
      entry.set(key, value.present)

      // An entry that chooses nothing is written as the name alone.
      list.items[index] = entry.keys == [ROLE_KEY] ? .string(name) : .object(entry)
   }

   private static func check(_ value: Json, _ range: ClosedRange<Int>, _ what: String) throws
   {
      guard let number = value.integer else
      {
         throw DocumentError("\(what): a whole number from \(range.lowerBound) to \(range.upperBound) (got " +
                             "\(JsonText.repr(value)))")
      }

      _ = try check(number, range, what)
   }

   private static func set_custom(_ project: BattleProject, _ index: Int, _ key: String, _ value: Json) throws
   {
      let entry = custom_entry(project, index)
      let bits = RecordRoleTable.MAX_ROLE_BITS

      switch key
      {
         case WIDTH_KEY:
            guard !value.is_null else
            {
               throw DocumentError("a custom role needs a width (1-\(bits) bits)")
            }

            try check(value, 1...bits, key)

            if let given = entry.integer(DEFAULT_KEY), given > highest(value.integer!)
            {
               throw DocumentError("the default \(given) does not fit in \(value.integer!) bits")
            }

         case COUNT_KEY where !value.is_null:
            try check(value, 1...RecordRoleTable.MAX_CUSTOM_COUNT, key)

         case DEFAULT_KEY where !value.is_null:
            try check(value, 0...highest(entry.integer(WIDTH_KEY) ?? bits), key)

         default:
            break
      }

      entry.set(key, value.present)
   }

   /// Sets a role's width, count or default; null puts the usual one in place. Says whether anything changed.
   @discardableResult
   public static func set(_ project: BattleProject, _ name: String, _ key: String, _ value: Json) throws -> Bool
   {
      guard PROPERTIES.contains(key) else
      {
         throw DocumentError("unknown role property \(JsonText.repr(key)) (properties: " +
                             "\(BattleChecks.listed(PROPERTIES)); the name: rename)")
      }

      let index = try place(project, name)
      let before = listed(project)[index].copy()

      if is_custom(before)
      {
         try keeping(project) { try set_custom(project, index, key, value) }
      }
      else if RecordRoleTable.role(name) != nil
      {
         try keeping(project) { try set_engine(project, index, name, key, value) }
      }
      else
      {
         throw DocumentError("unknown role \(JsonText.repr(name))")
      }

      return listed(project)[index] != before
   }

   /// Why a role of the game's own cannot be computed on reading, or nil: it needs exactly one entry that derives it or
   /// gives it a constant.
   public static func computing_problem(_ project: BattleProject, _ name: String) -> String?
   {
      let entries = ProgressionEdits.entries(project)
      let ways = ProgressionEdits.fillers(project, name).map { index in
         entries[index].object.flatMap(ProgressionEdits.Way.of)?.rawValue
      }
      let kinds = BattleProgression.UNSTORED_KINDS

      guard ways.count != 1 || ways[0].map(kinds.contains) != true else
      {
         return nil
      }

      return "role \(JsonText.repr(name)) is computed on read when unstored: give it exactly one " +
             "\(kinds.joined(separator: " or ")) generation entry first (Progression page; it has " +
             "\(BattleEditing.listed(ways.map { $0 ?? "None" })))"
   }

   /// Sets whether the record holds a role of the game's own; else it is computed on reading and takes no bits.
   @discardableResult
   public static func set_stored(_ project: BattleProject, _ name: String, _ stored: Bool) throws -> Bool
   {
      let index = try place(project, name)

      guard is_custom(listed(project)[index]) else
      {
         throw DocumentError("\(JsonText.repr(name)) is an engine role: the record always holds it")
      }

      guard is_stored(listed(project)[index]) != stored else
      {
         return false
      }

      if !stored, let problem = computing_problem(project, name)
      {
         throw DocumentError(problem)
      }

      let part = ProgressionEdits.GENERATION_KEY

      try project.keeping({ try ProgressionEdits.check(project, part) }) {
         try keeping(project) { custom_entry(project, index).set(STORED_KEY, stored ? nil : false) }
      }

      return true
   }

   // -- transfers to other games -------------------------------------------------------------------------------------

   private static let TRANSFER_KEY = "transfer_defaults"

   /// What a stat gets when a game without it sends a creature.
   public struct TransferDefault
   {
      public let stat: String?

      /// The value of each role that has one per stat.
      public let values: OrderedMap<String, Json>

      /// Whether the layout says so; else it is 0.
      public let given: Bool

      /// Whether one number counts for every role.
      public let uniform: Bool
   }

   private static func transfers(_ project: BattleProject) -> JsonObject?
   {
      return layout(project).object?.child(TRANSFER_KEY)
   }

   /// The held roles that have an element per stat.
   public static func per_stat_roles(_ project: BattleProject) -> [String]
   {
      return role_names(project).filter(RecordRoleTable.PER_STAT_ROLES.contains)
   }

   public static func transfer_defaults(_ project: BattleProject) -> [TransferDefault]
   {
      let given = transfers(project)
      let roles = per_stat_roles(project)

      return StatEdits.rows(project).map { stat in
         let value = given?[stat.name ?? ""] ?? .null
         let own = value.object
         let whole = value.integer ?? 0
         return TransferDefault(stat: stat.name,
                                values: OrderedMap(roles.map { ($0, own?.get($0, missing: 0) ?? .int(whole)) }),
                                given: stat.name.map { given?.has($0) == true } == true, uniform: own == nil)
      }
   }

   /// Sets what a stat gets when a game without it sends a creature.
   /// - Parameters:
   ///   - value: nil takes the setting away.
   ///   - role: one role, or nil for every role with an element per stat.
   public static func set_transfer_default(_ project: BattleProject, _ stat: String, _ value: Int?,
                                           role: String? = nil) throws
   {
      guard project.stat_names.contains(stat) else
      {
         throw DocumentError("no stat \(JsonText.repr(stat))")
      }

      let roles = per_stat_roles(project)

      if let role, !roles.contains(role)
      {
         throw DocumentError("\(JsonText.repr(role)) is no per-stat role of the layout " +
                             "(\(BattleEditing.listed(roles)))")
      }

      if let value
      {
         for role in role.map({ [$0] }) ?? roles
         {
            _ = try check(value, 0...role_max(project, role), "\(TRANSFER_KEY).\(stat).\(role)")
         }
      }

      try keeping(project) {
         let defaults = own(project).child_or_new(TRANSFER_KEY)

         if let role
         {
            let whole = defaults.integer(stat)
            let same = whole.map { number in roles.map { ($0, Json.int(number)) } } ?? []
            let own = defaults.child(stat)?.shallow_copy() ?? JsonObject(same)
            own.set(role, value.map(Json.int))
            defaults.set(stat, own.count > 0 ? .some(.object(own)) : .none)
         }
         else
         {
            defaults.set(stat, value.map(Json.int))
         }

         drop_empty_transfers(project)
      }
   }

   private static func drop_empty_transfers(_ project: BattleProject)
   {
      if transfers(project)?.count == 0
      {
         layout(project).object?.remove(TRANSFER_KEY)
      }
   }

   /// Follows a stat's rename.
   static func rename_transfer_stat(_ project: BattleProject, _ old: String, to new: String)
   {
      if let defaults = transfers(project), defaults.has(old)
      {
         let value = defaults[old]
         defaults.remove(old)
         defaults[new] = value
      }
   }

   /// Follows a stat's removal.
   static func drop_transfer_stat(_ project: BattleProject, _ name: String)
   {
      if let defaults = transfers(project), defaults.has(name)
      {
         defaults.remove(name)
         drop_empty_transfers(project)
      }
   }

   private static func drop_transfer_role(_ project: BattleProject, _ role: String)
   {
      for (stat, value) in transfers(project).map({ Array($0.entries) }) ?? []
      {
         if let own = value.object, own.has(role)
         {
            own.remove(role)

            if own.count == 0
            {
               transfers(project)?.remove(stat)
            }
         }
      }

      drop_empty_transfers(project)
   }
}
