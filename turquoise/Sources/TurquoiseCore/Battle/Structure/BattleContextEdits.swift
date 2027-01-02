/// The names of where and how battles happen (encounter methods, map kinds, battle kinds, times of day), which effect
/// code compares with. Changes run inside `BattleProject.edit`.
public enum BattleContextEdits
{
   /// Most places a refused removal lists.
   private static let USES_SHOWN = 5
   private static let CONTEXT_KEY = "battle_context"
   private static let TIMES_KEY = BattleContext.LISTS[3]
   private static let KINDS_KEY = "map_kinds"
   private static let METHODS_KEY = "encounter_methods"

   /// The lists a world has too.
   public static let WORLD_LISTS = [METHODS_KEY, KINDS_KEY]

   private static func check_list(_ key: String) throws
   {
      guard BattleContext.LISTS.contains(key) else
      {
         throw DocumentError("no battle context list \(JsonText.repr(key)) (lists: " +
                             "\(BattleChecks.listed(BattleContext.LISTS)))")
      }
   }

   private static func given(_ project: BattleProject) -> JsonObject? { project.section(CONTEXT_KEY) }

   /// The periods of the day the transformation's clock knows.
   private static func clock_periods(_ project: BattleProject) -> [String]
   {
      let values = project.section("transformation")?.objects("context_values") ?? []
      let clock = values.first { $0.text("name") == GrowthContext.TIME_OF_DAY && $0.array("values") != nil }
      return clock?.array("values")?.items.map(\.words) ?? []
   }

   /// A list's names as the engine reads them; the times of day are the clock's unless given.
   public static func names(_ project: BattleProject, _ key: String) -> [String]
   {
      guard key != TIMES_KEY || is_given(project, key) else
      {
         return clock_periods(project)
      }

      return given(project)?.array(key)?.items.map(\.words) ?? []
   }

   /// Whether the data gives a list itself.
   public static func is_given(_ project: BattleProject, _ key: String) -> Bool { given(project)?.has(key) == true }

   // -- references ---------------------------------------------------------------------------------------------------

   private static func follow(_ project: BattleProject, _ key: String, _ old: String, to new: String?,
                              _ label: String) throws -> [String]
   {
      let found = try LogicReferences.follow(project, [key], old, to: new, label)
      let change = BattleProject.Rename(kind: key, old: old, new: new, label: label)
      return try found + project.rename_hooks.flatMap { try $0(project, change) }
   }

   /// Where a name is used.
   public static func uses(_ project: BattleProject, _ key: String, _ name: String) throws -> [String]
   {
      try check_list(key)
      return try follow(project, key, name, to: nil, "")
   }

   // -- editing ------------------------------------------------------------------------------------------------------

   /// The rename a new list makes of an old one: one name changed in its place.
   public static func renamed_pair(_ before: [String], _ after: [String]) -> (old: String, new: String)?
   {
      let changed = zip(before, after).filter { $0 != $1 }

      guard before.count == after.count, changed.count == 1, !after.contains(changed[0].0),
            !before.contains(changed[0].1) else
      {
         return nil
      }

      return (changed[0].0, changed[0].1)
   }

   /// Sets a list; nil takes it out. One name changed in its place is a rename, which what uses it follows. A name
   /// taken out must be unused.
   /// - Returns: The places that followed a rename.
   @discardableResult
   public static func set(_ project: BattleProject, _ key: String, _ values: [String]?) throws -> [String]
   {
      try check_list(key)
      let before = names(project, key)
      let after = values ?? (key == TIMES_KEY ? clock_periods(project) : [])
      let pair = renamed_pair(before, after)

      for name in before where !after.contains(name) && name != pair?.old
      {
         let places = try uses(project, key, name)

         guard places.isEmpty else
         {
            let shown = LogicReferences.per_owner(places).prefix(USES_SHOWN)
            throw DocumentError("\(key) \(JsonText.repr(name)) is still used by: \(BattleChecks.listed(shown)) " +
                                "(rename it in its place instead, or change what uses it first)")
         }
      }

      return try project.guarded
      {
         let followed = try pair.map { pair in
            try follow(project, key, pair.old, to: pair.new, "Rename \(key) \(pair.old)")
         } ?? []
         let data = project.data_of(CONTEXT_KEY)
         let section = data.child(CONTEXT_KEY) ?? JsonObject()
         section.set(key, values.map(Json.strings))
         data.set(CONTEXT_KEY, section.count > 0 ? .some(.object(section)) : .none)
         return followed
      }
   }

   /// Renames one name in its place with what uses it.
   @discardableResult
   public static func rename(_ project: BattleProject, _ key: String, _ old: String,
                             to given: String) throws -> [String]
   {
      try check_list(key)
      let names = names(project, key)

      guard names.contains(old) else
      {
         throw DocumentError("\(key) has no \(JsonText.repr(old)) (names: \(BattleEditing.listed(names)))")
      }

      let new = try BattleEditing.name(given)

      guard new != old else
      {
         return []
      }

      guard !names.contains(new) else
      {
         throw DocumentError("\(key) already has \(JsonText.repr(new))")
      }

      return try set(project, key, names.map { $0 == old ? new : $0 })
   }

   // -- the world's lists --------------------------------------------------------------------------------------------

   /// The encounter methods and map kinds of a world.
   private static func lists(of world: JsonObject) -> [String: [String]]
   {
      return [METHODS_KEY: world.objects(METHODS_KEY).filter { $0.has("name") }.map { $0["name"].words },
              KINDS_KEY: world.array(KINDS_KEY)?.texts ?? []]
   }

   /// A world's data, for `take` and `differences`.
   public static func world(at path: String) throws -> JsonObject
   {
      do
      {
         return try JsonText.load(path)
      }
      catch
      {
         throw DocumentError("\(path): \(words(for: error))")
      }
   }

   /// Takes a world's lists over, and says which changed. A list the world has nothing for is taken out.
   @discardableResult
   public static func take(_ project: BattleProject, from world: JsonObject) throws -> [String]
   {
      let found = lists(of: world)

      return try WORLD_LISTS.filter { key in
         let names = found[key] ?? []
         let wanted = names.isEmpty ? Json.null : .strings(names)

         guard wanted != given(project)?[key] ?? .null else
         {
            return false
         }

         try set(project, key, names.isEmpty ? nil : names)
         return true
      }
   }

   /// Where the lists differ from a world's.
   public static func differences(_ project: BattleProject, from world: JsonObject) -> [String]
   {
      let found = lists(of: world)

      return WORLD_LISTS.compactMap { key in
         let names = names(project, key)
         let wanted = found[key] ?? []
         return names.isEmpty || names == wanted ? nil
                : "\(key): \(BattleChecks.listed(names)) (the world's: \(BattleEditing.listed(wanted)))"
      }
   }
}
