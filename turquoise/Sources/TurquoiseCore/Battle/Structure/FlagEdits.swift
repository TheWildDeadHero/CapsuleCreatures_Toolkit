/// The flags of moves and the tags of conditions (Structure > Flags and tags). Changes run inside
/// `BattleProject.edit`.
public enum FlagEdits
{
   private static let SUPPRESS_KEY = "weather_suppress_tag"

   /// Which names.
   public enum List: String, CaseIterable
   {
      case move_flags
      case tags

      public var key: String { rawValue }

      /// One of its names, for messages.
      public var singular: String { self == .move_flags ? "move flag" : "tag" }

      /// The most names it holds.
      public var most: Int { self == .move_flags ? BattleConditions.MAX_MOVE_FLAGS : EffectLanguage.MAX_TAGS }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The names in the order of their bits.
   public static func names(_ project: BattleProject, _ list: List) -> [String]
   {
      return project.data_of(list.key).array(list.key)?.items.compactMap(\.text) ?? []
   }

   /// The places outside the effect code; with a new name they follow.
   private static func follow(_ project: BattleProject, _ list: List, _ name: String, to new: String?) -> [String]
   {
      let data = project.merged()
      var walk = ReferenceWalk(name, to: new)

      switch list
      {
         case .move_flags:
            data.objects("moves").forEach { walk.items($0.array("flags"), "move \($0["name"].words)") }
            data.objects("statuses").forEach { walk.value($0, "thawed_by_move", "status \($0["name"].words)") }
            data.objects("volatiles").forEach {
               walk.value($0.child("chain"), "kept_by", "volatile \($0["name"].words) chain")
            }

         case .tags:
            for (kind, key) in ConditionEdits.LISTS.entries
            {
               data.objects(key).forEach { walk.items($0.array("tags"), "\(kind) \($0["name"].words)") }
            }

            walk.value(project.data_of(SUPPRESS_KEY), SUPPRESS_KEY, "structure \(SUPPRESS_KEY)")
      }

      return walk.found
   }

   /// Everything that uses a name.
   public static func uses(_ project: BattleProject, _ list: List, _ name: String) throws -> [String]
   {
      return follow(project, list, name, to: nil) +
             (try LogicReferences.follow(project, [list.key], name, to: nil, "Rename \(list.singular)"))
   }

   /// How many places use each name.
   public static func use_counts(_ project: BattleProject, _ list: List) throws -> OrderedMap<String, Int>
   {
      let in_code = try LogicReferences.names(project)[list.key]
      return OrderedMap(names(project, list).map { name in
         (name, follow(project, list, name, to: nil).count + (in_code?[name]?.count ?? 0))
      })
   }

   /// The tag whose holders keep the weather from acting while they are on the field.
   public static func weather_suppress_tag(_ project: BattleProject) -> String?
   {
      return project.data_of(SUPPRESS_KEY).text(SUPPRESS_KEY)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func check_name(_ project: BattleProject, _ list: List, _ given: String,
                                  current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a \(list.singular) is a lower-case identifier (got \(JsonText.repr(given)))")
      }

      guard name == current || !names(project, list).contains(name) else
      {
         throw DocumentError("there is already a \(list.singular) \(JsonText.repr(name))")
      }

      return name
   }

   private static func require(_ project: BattleProject, _ list: List, _ name: String) throws
   {
      guard names(project, list).contains(name) else
      {
         throw DocumentError("no \(list.singular) \(JsonText.repr(name))")
      }
   }

   private static func listed(_ project: BattleProject, _ list: List) -> JsonArray
   {
      return project.data_of(list.key).array_or_new(list.key)
   }

   /// Adds a name and says its place.
   @discardableResult
   public static func add(_ project: BattleProject, _ list: List, _ given: String, at index: Int? = nil) throws -> Int
   {
      let name = try check_name(project, list, given)

      guard names(project, list).count < list.most else
      {
         throw DocumentError("at most \(list.most) \(list.key) (the engine's limit)")
      }

      let listed = listed(project, list)
      let place = BattleEditing.place(index, in: listed.count)
      listed.items.insert(.string(name), at: place)
      return place
   }

   /// Removes a name nothing uses.
   public static func remove(_ project: BattleProject, _ list: List, _ name: String) throws
   {
      try require(project, list, name)
      let users = LogicReferences.per_owner(try uses(project, list, name))

      guard users.isEmpty else
      {
         let shown = Set(users).sorted { $0.unicodeScalars.lexicographicallyPrecedes($1.unicodeScalars) }
            .prefix(BattleEditing.REFERENCES_SHOWN)
         throw DocumentError("\(list.singular) \(JsonText.repr(name)) is still used by: \(BattleChecks.listed(shown))")
      }

      let listed = listed(project, list)
      listed.items.firstIndex { $0.text == name }.map { _ = listed.items.remove(at: $0) }
   }

   /// Renames a name and every use, and says how many followed.
   @discardableResult
   public static func rename(_ project: BattleProject, _ list: List, _ old: String, to given: String) throws -> Int
   {
      try require(project, list, old)
      let new = try check_name(project, list, given, current: old)

      guard new != old else
      {
         return 0
      }

      let count = follow(project, list, old, to: new).count +
                  (try LogicReferences.follow(project, [list.key], old, to: new, "Rename \(list.singular)").count)
      let listed = listed(project, list)
      listed.items.firstIndex { $0.text == old }.map { listed.items[$0] = .string(new) }
      return count
   }

   /// Moves a name up or down. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ list: List, _ name: String, by delta: Int) throws -> Bool
   {
      let listed = listed(project, list)

      guard let index = listed.items.firstIndex(where: { $0.text == name }) else
      {
         throw DocumentError("no \(list.singular) \(JsonText.repr(name))")
      }

      return BattleEditing.move(listed, index, by: delta)
   }

   /// Names the tag that keeps the weather from acting; nil for none.
   public static func set_weather_suppress_tag(_ project: BattleProject, _ name: String?) throws
   {
      let tags = names(project, .tags)

      if let name, !tags.contains(name)
      {
         throw DocumentError("no tag \(JsonText.repr(name)) (tags: \(BattleEditing.listed(tags)))")
      }

      project.data_of(SUPPRESS_KEY).set(SUPPRESS_KEY, name.map(Json.string))
   }
}
