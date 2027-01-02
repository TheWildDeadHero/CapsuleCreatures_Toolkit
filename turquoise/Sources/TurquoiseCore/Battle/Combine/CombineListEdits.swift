/// The lists the result of a combination inherits besides its moves, such as the best genes. Changes run inside
/// `BattleProject.edit`.
public enum CombineListEdits
{
   private static let LISTS_KEY = "lists"
   private static let ROLE_KEY = "role"
   private static let AMOUNTS_KEY = "amounts"
   private static let PARTS: Set = ["entries", AMOUNTS_KEY, "from", "limit", "chooser", "fill", "amount", "names"]

   /// The values of the parts that need not be written.
   private static let OWN_VALUES: [String: Json] = ["limit": 0, "chooser": .string(CombineMoves.CHOOSERS[0]),
                                                    "fill": true]

   /// What a list's role holds: values, or a number for each place.
   public static let ENTRIES = CombineList.LIST_ENTRIES

   /// What a list's entries may be called besides names of their own.
   public static let NAME_WORDS = CombineList.LIST_NAMES.filter { $0 != CombineList.OWN_NAMES }

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func lists(of method: JsonObject) -> [JsonObject] { method.objects(LISTS_KEY) }

   /// The roles a list can inherit with their elements; none while the battle data is broken.
   public static func role_counts(_ project: BattleProject) -> OrderedMap<String, Int>
   {
      return (try? project.compiled()).map { CombineList.counts($0.layout) } ?? OrderedMap()
   }

   /// Whether a role has one element for each stat, which makes its list one of places.
   public static func is_per_stat(_ role: String) -> Bool { RecordRoleTable.PER_STAT_ROLES.contains(role) }

   /// The roles that can hold the amounts beside a list's values: others of as many elements.
   public static func amount_roles(_ project: BattleProject, _ role: String) -> [String]
   {
      guard !is_per_stat(role) else
      {
         return []
      }

      let counts = role_counts(project)
      return counts.entries.filter { $0.0 != role && $0.1 == counts[role] && !is_per_stat($0.0) }.map(\.0)
   }

   private static func list(_ project: BattleProject, _ name: String, _ role: String) throws -> JsonObject
   {
      let lists = lists(of: try CombineEdits.method(project, name))

      guard let found = lists.first(where: { $0.text(ROLE_KEY) == role }) else
      {
         let known = BattleEditing.listed(lists.map { $0[ROLE_KEY].words })
         throw DocumentError("\(name) has no list \(JsonText.repr(role)) (lists: \(known))")
      }

      return found
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Lets the result inherit a list: every entry in order, until its parts say else.
   public static func add(_ project: BattleProject, _ name: String, _ role: String, at index: Int? = nil) throws
   {
      let method = try CombineEdits.method(project, name)
      let known = lists(of: method)

      guard known.count < CombineList.MAX_LISTS else
      {
         throw DocumentError("at most \(CombineList.MAX_LISTS) lists")
      }

      // Without roles the data was broken already: there is nothing to check against.
      let roles = role_counts(project).keys

      if !roles.isEmpty
      {
         try CombineEdits.check_choice(role, roles, "list")
      }

      guard !known.contains(where: { $0.text(ROLE_KEY) == role || $0.text(AMOUNTS_KEY) == role }) else
      {
         throw DocumentError("\(role) is in a list of \(name) already")
      }

      try project.guarded {
         let list = method.array_or_new(LISTS_KEY)
         list.items.insert(.object(JsonObject([(ROLE_KEY, .string(role))])),
                           at: BattleEditing.place(index, in: list.count))
      }
   }

   /// Removes a list; the result keeps its own entries.
   public static func remove(_ project: BattleProject, _ name: String, _ role: String) throws
   {
      let method = try CombineEdits.method(project, name)
      let removed = try list(project, name, role)

      try project.guarded {
         let lists = method.array_or_new(LISTS_KEY)
         lists.items.removeAll { $0.object === removed }

         if lists.count == 0
         {
            method.remove(LISTS_KEY)
         }
      }
   }

   /// Moves a list up or down; the player chooses from them in order.
   public static func move(_ project: BattleProject, _ name: String, _ role: String, by delta: Int) throws
   {
      let method = try CombineEdits.method(project, name)
      let moved = try list(project, name, role)
      let lists = lists(of: method)
      let index = lists.firstIndex { $0 === moved }! + delta

      guard lists.indices.contains(index) else
      {
         return
      }

      try project.guarded { method.array(LISTS_KEY)?.swap(moved, lists[index]) }
   }

   /// Writes parts of a list: entries, amounts, from, limit, chooser, fill, amount and names. Null, an empty text and
   /// the engine's own value take a part out.
   public static func set(_ project: BattleProject, _ name: String, _ role: String, _ parts: [(String, Json)]) throws
   {
      let changed = try list(project, name, role)
      let unknown = Set(parts.map(\.0)).subtracting(PARTS)

      guard unknown.isEmpty else
      {
         throw DocumentError("unknown list part(s) \(BattleChecks.listed(unknown.sorted()))")
      }

      try project.guarded {
         for (key, value) in parts
         {
            changed.set(key, value.text == "" || value == OWN_VALUES[key] ? .none : .some(value.copy()))
         }
      }
   }
}
