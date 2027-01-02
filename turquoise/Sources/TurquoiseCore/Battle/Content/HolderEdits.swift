/// The passives and items creatures hold, and the points their code changes (Content > Passives, Content > Items).
/// Changes run inside `BattleProject.edit`.
public enum HolderEdits
{
   private static let LISTS = ["passives", "items"]
   private static let ANNOUNCE_KEY = "announce"
   static let HANDLERS_KEY = "handlers"
   static let POINT_KEY = "point"
   static let CODE_KEY = "code"

   /// The lists whose entries change points, with the kind of each: first those that keep their handlers themselves,
   /// then those that have them in their effect code.
   public static let HANDLER_LISTS = OrderedMap(PointHandlers.OWNER_LISTS.map { ($0, PointHandlers.OWNER_KINDS[$0]!) })
   public static let CODE_LISTS = PointHandlers.OWNER_LISTS.filter {
      !PointHandlers.MANIFEST_HANDLER_LISTS.contains($0)
   }

   /// The kind of a list whose entries change points.
   static func check_list(_ list: String) throws -> String
   {
      guard let kind = HANDLER_LISTS[list] else
      {
         throw DocumentError("unknown list \(JsonText.repr(list)) (lists with point handlers: " +
                             "\(BattleChecks.listed(HANDLER_LISTS.keys)))")
      }

      return kind
   }

   /// A passive or an item as the page shows it.
   public struct Row
   {
      public let index: Int
      public let name: String?

      /// Whether the battle shows it when its code says so.
      public let announce: Bool

      /// How many points it changes itself, and what names it.
      public let handlers: Int
      public let uses: [String]
   }

   /// The passives or the items.
   public static func rows(_ project: BattleProject, _ list: String) throws -> [Row]
   {
      guard LISTS.contains(list) else
      {
         throw DocumentError("unknown holder list \(JsonText.repr(list)) (lists: \(BattleChecks.listed(LISTS)))")
      }

      return (project.data_of(list).array(list)?.items ?? []).enumerated().compactMap { index, value in
         value.object.map { entry in
            let name = entry.text("name")
            return Row(index: index, name: name, announce: entry[ANNOUNCE_KEY].flag != false,
                       handlers: entry.array(HANDLERS_KEY)?.count ?? 0,
                       uses: name.flatMap { try? BattleReferences.users(project, list, $0) } ?? [])
         }
      }
   }

   /// Whether the battle shows an entry when its code says so; showing it is the engine's way and left out.
   public static func set_announce(_ project: BattleProject, _ list: String, _ name: String, _ on: Bool) throws
   {
      try BattleEntries.entry(project, list, name).set(ANNOUNCE_KEY, on ? .none : .some(false))
   }

   // -- points -------------------------------------------------------------------------------------------------------

   /// The ruleset's points an entry of a list may change: those that ask its kind, alone or as the user's or the
   /// target's.
   public static func point_choices(_ project: BattleProject, _ list: String) throws -> [String]
   {
      _ = try check_list(list)
      let kind = PointHandlers.OWNER_SOURCES[list] ?? ""

      return (project.ruleset.data.child("points")?.entries).map { Array($0) }?.filter { _, point in
         point.object?.array("sources")?.texts.contains { $0 == kind || $0.hasSuffix(".\(kind)") } == true
      }.map(\.0) ?? []
   }

   /// A point an entry changes, and the code that does.
   public struct Handler
   {
      public let point: Json
      public let code: Json
   }

   /// The points an entry changes.
   public static func handlers(_ project: BattleProject, _ list: String, _ name: String) throws -> [Handler]
   {
      let kind = try check_list(list)

      guard CODE_LISTS.contains(list) else
      {
         return try BattleEntries.entry(project, list, name).objects(HANDLERS_KEY).map {
            Handler(point: $0[POINT_KEY], code: $0[CODE_KEY])
         }
      }

      guard project.names_of(list).contains(name) else
      {
         throw DocumentError("no \(kind) \(JsonText.repr(name)) in \(list)")
      }

      guard try LogicOwners.rows(project, kind: kind).contains(where: { $0.name == name }) else
      {
         return []
      }

      return try LogicOwners.tree(project, "\(kind):\(name)").objects(HANDLERS_KEY).filter { $0.has(POINT_KEY) }.map {
         Handler(point: $0[POINT_KEY], code: .string(try EffectFormatter.point_code($0)))
      }
   }
}
