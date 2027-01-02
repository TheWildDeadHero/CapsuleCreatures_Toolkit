import Foundation

/// The names the effect logic uses: in the effect sources, and in the point handlers of the manifests' entries.
public enum LogicReferences
{
   /// Between an owner and the line of its place.
   private static let LINE_WORD = " line "

   /// What the edit of a source is called when its names follow a rename.
   private static let FOLLOW_LABEL = " (logic)"
   private static let POINT_KEY = "point"
   private static let CODE_KEY = "code"
   private static let NAME_KEY = "name"

   private typealias Lists = OrderedMap<String, [String]>

   // -- finding ------------------------------------------------------------------------------------------------------

   /// The uses in each owner of a source, by the owner's place.
   private static func uses(_ source: LogicSource, _ lists: Lists) -> [(owner: Int, use: LogicWalker.Use)]
   {
      return source.owners.enumerated().flatMap { index, owner in
         var walker = LogicWalker(lists) { node in
            source.places.place(of: node).map {
               "\(source.path): \(owner.kind) \(owner.name)\(LINE_WORD)\($0.line)"
            } ?? ""
         }

         walker.owner(owner.node)
         return walker.uses.map { (index, $0) }
      }
   }

   /// A point handler of a manifest's entry, read.
   private typealias Member = (handler: JsonObject, tree: JsonObject, uses: [LogicWalker.Use])

   private static func members(_ project: BattleProject, _ lists: Lists) -> [Member]
   {
      return PointHandlers.MANIFEST_HANDLER_LISTS.flatMap { list -> [Member] in
         let kind = PointHandlers.OWNER_KINDS[list]!

         return project.rows(list).filter { $0.text(NAME_KEY) != nil }.flatMap { entry in
            entry.objects("handlers").compactMap { member($0, kind, entry[NAME_KEY].words, lists) }
         }
      }
   }

   private static func member(_ handler: JsonObject, _ kind: String, _ owner: String, _ lists: Lists) -> Member?
   {
      guard let point = handler.text(POINT_KEY), let code = handler.text(CODE_KEY) else
      {
         return nil
      }

      let text = "\(kind) \(JsonText.format_flat(.string(owner))) {\n   point \(point) \(code)\n}\n"

      guard let tree = try? EffectParser.parse(text, "").tree.objects("owners").first?.objects("handlers").first else
      {
         return nil
      }

      var walker = LogicWalker(lists) { _ in "\(kind) \(owner) (point \(point) handler)" }
      walker.member(tree)
      return (handler, tree, walker.uses)
   }

   /// Every name the logic uses with its places, by its list; a name whose list is not evident is under "".
   public static func names(_ project: BattleProject) throws -> OrderedMap<String, OrderedMap<String, [String]>>
   {
      let lists = LogicNames.lists(project)
      let found = try project.logic_sources().flatMap { uses($0, lists).map(\.use) } +
                  members(project, lists).flatMap(\.uses)
      var made: OrderedMap<String, OrderedMap<String, [String]>> = OrderedMap()

      for use in found
      {
         var names = made[use.list ?? ""] ?? OrderedMap()
         names[use.name] = (names[use.name] ?? []) + [use.place]
         made[use.list ?? ""] = names
      }

      return made
   }

   // -- following ----------------------------------------------------------------------------------------------------

   private static func follow_members(_ project: BattleProject, _ wanted: [String], _ name: String, _ new: String?,
                                      _ lists: Lists) throws -> [String]
   {
      return try members(project, lists).flatMap { handler, tree, uses in
         let own = uses.filter { $0.name == name && $0.list.map(wanted.contains) == true }

         if let new, !own.isEmpty
         {
            own.forEach { $0.rename(new) }
            handler[POINT_KEY] = tree[POINT_KEY]
            handler[CODE_KEY] = .string(try EffectFormatter.point_code(tree))
         }

         return own.map(\.place)
      }
   }

   private static func follow_source(_ source: LogicSource, _ wanted: [String], _ name: String, _ new: String?,
                                     _ label: String, _ lists: Lists) throws -> [String]
   {
      let own = uses(source, lists).filter { $0.use.name == name && $0.use.list.map(wanted.contains) == true }

      guard let new, !own.isEmpty else
      {
         return own.map(\.use.place)
      }

      own.forEach { $0.use.rename(new) }
      let changed = try Set(own.map(\.owner)).map { ($0, Optional(try LogicSource.text(source.owners[$0].node))) }
      try EffectSource.write(source.document, source.text(replacing: Dictionary(uniqueKeysWithValues: changed)),
                             label + FOLLOW_LABEL)
      return own.map(\.use.place)
   }

   /// The places where the logic uses a name of some lists. With a new name they follow, and so do the bench scenarios;
   /// only the owners that change are written anew.
   static func follow(_ project: BattleProject, _ lists: [String], _ name: String, to new: String?,
                      _ label: String = "Rename") throws -> [String]
   {
      let known = LogicNames.lists(project)
      var found = try follow_members(project, lists, name, new, known)

      // The kept trees are shared, so a rename changes trees of its own.
      let shared = try project.logic_sources()
      let sources = try new == nil ? shared : shared.map { try LogicSource($0.path, $0.document) }
      found += try sources.flatMap { try follow_source($0, lists, name, new, label, known) }

      if let new
      {
         for list in lists
         {
            _ = try BenchFollow.rename(project, list, name, to: new, label)
         }
      }

      return found
   }

   /// The values of a tree that are a subject or start with it and a dot; with a new subject they follow.
   private static func follow_subject(_ value: Json, _ old: String, to new: String?) -> Bool
   {
      if let node = value.object
      {
         return node.keys.reduce(false) { found, key in
            guard let text = node.text(key), text == old || text.hasPrefix(old + ".") else
            {
               return follow_subject(node[key], old, to: new) || found
            }

            if let new
            {
               node[key] = .string(new + text.dropFirst(old.count))
            }

            return true
         }
      }

      return value.array?.items.reduce(false) { follow_subject($1, old, to: new) || $0 } ?? false
   }

   /// The owners whose code reads a subject (`input.first`); with a new one they follow.
   static func follow_subject(_ project: BattleProject, _ old: String, to new: String?,
                              _ label: String = "Rename") throws -> [String]
   {
      // The kept trees are shared, so a rename changes trees of its own.
      let shared = try project.logic_sources()
      let sources = try new == nil ? shared : shared.map { try LogicSource($0.path, $0.document) }

      return try sources.flatMap { source in
         let found = source.owners.indices.filter { follow_subject(.object(source.owners[$0].node), old, to: new) }

         if new != nil, !found.isEmpty
         {
            let blocks = try found.map { ($0, Optional(try LogicSource.text(source.owners[$0].node))) }
            try EffectSource.write(source.document, source.text(replacing: Dictionary(uniqueKeysWithValues: blocks)),
                                   label + FOLLOW_LABEL)
         }

         return found.map { "\(source.path): \(source.owners[$0].kind) \(source.owners[$0].name)" }
      }
   }

   /// The places without their lines, each owner once.
   static func per_owner(_ found: [String]) -> [String]
   {
      return OrderedMap(found.map { place in
         (place.range(of: LINE_WORD, options: .backwards).map { String(place[..<$0.lowerBound]) } ?? place, true)
      }).keys
   }

   // -- points -------------------------------------------------------------------------------------------------------

   /// The points each owner has a handler for. A source that does not read is left out: its points show again when it
   /// does.
   static func points(_ project: BattleProject) -> [OwnerKey: [String]]
   {
      var found: [OwnerKey: [String]] = [:]

      for (list, kind) in PointHandlers.OWNER_KINDS
      {
         for entry in project.rows(list)
         {
            found[OwnerKey(kind, entry[NAME_KEY].words), default: []] +=
               entry.objects("handlers").compactMap { $0.text(POINT_KEY) }
         }
      }

      for owner in project.effect_paths.compactMap({ try? project.logic_source($0) }).flatMap(\.owners)
      {
         found[OwnerKey(owner.kind, owner.name), default: []] +=
            owner.node.objects("handlers").compactMap { $0.text(POINT_KEY) }
      }

      return found
   }

   /// The owners with a handler for a point, in the order of the manifests.
   static func owners(_ project: BattleProject, of point: String) -> [String]
   {
      let points = points(project)

      return PointHandlers.OWNER_LISTS.flatMap { list in
         let kind = PointHandlers.OWNER_KINDS[list]!
         return project.rows(list).map { $0[NAME_KEY].words }
            .filter { points[OwnerKey(kind, $0)]?.contains(point) == true }.map { "\(kind) \($0)" }
      }
   }
}
