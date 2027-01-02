import Foundation

/// A node of the world's map tree: a map, or a group or a level of the worlds tree with its content.
public struct MapNode: Hashable
{
   /// The map's, group's or level's name.
   public let name: String

   /// A group's path from the top, or nil for a map or a level.
   public let path: [String]?

   /// What is inside a group or level.
   public let children: [MapNode]

   /// A level's kind, or nil for a map or a group.
   public var level: TreeLevel.Kind?

   /// Whether the node is a map.
   public var is_map: Bool { path == nil && level == nil }
}

/// The world's tree of map groups. A group is addressed by its path, the group names from the top; maps in no group
/// come last. Functions that change the world belong inside its document's edit().
public enum MapGroups
{
   /// Deepest nesting the compiler takes.
   public static let MAX_DEPTH = 8

   private static let TOP_KEY = "map_groups"

   /// The world's maps as a tree.
   public static func tree(_ world: JsonObject, map_names: [String]) -> [MapNode]
   {
      var listed: Set<String> = []
      let groups = nodes(world.objects(TOP_KEY), parent: [], map_names, &listed)
      return groups + map_names.filter { !listed.contains($0) }.map(map_node)
   }

   /// The nodes whose map names contain a text, in any case; a group or level stays when a map in it does.
   public static func filtered(_ nodes: [MapNode], by wanted: String) -> [MapNode]
   {
      guard !wanted.isEmpty else
      {
         return nodes
      }

      return nodes.compactMap { node in
         if node.is_map
         {
            return node.name.localizedCaseInsensitiveContains(wanted) ? node : nil
         }

         let left = filtered(node.children, by: wanted)
         return left.isEmpty ? nil : MapNode(name: node.name, path: node.path, children: left, level: node.level)
      }
   }

   /// The path of the group a map is in (empty: the top level), or nil when the tree does not hold it.
   public static func group(of map: String, in nodes: [MapNode], _ path: [String] = []) -> [String]?
   {
      if nodes.contains(where: { $0.is_map && $0.name == map })
      {
         return path
      }

      return nodes.lazy.compactMap { node in node.path.flatMap { group(of: map, in: node.children, $0) } }.first
   }

   /// The path of every group, each before its subgroups.
   public static func paths(_ nodes: [MapNode]) -> [[String]]
   {
      return nodes.flatMap { node in node.path.map { [$0] + paths(node.children) } ?? [] }
   }

   /// Adds an empty group.
   public static func add(_ world: JsonObject, parent: [String], name: String) throws
   {
      guard parent.count < MAX_DEPTH else
      {
         throw DocumentError("groups nest at most \(MAX_DEPTH) deep")
      }

      let siblings = try subgroups(world, parent)
      try check_name(name, siblings.objects)
      siblings.append(["name": .string(name), "maps": []])
   }

   /// Renames a group.
   public static func rename(_ world: JsonObject, path: [String], name: String) throws
   {
      let group = try find(world, path)
      try check_name(name, subgroups(world, path.dropLast()).objects.filter { $0 !== group })
      group["name"] = .string(name)
   }

   /// Removes a group; its maps and subgroups move up into its parent.
   public static func remove(_ world: JsonObject, path: [String]) throws
   {
      let group = try find(world, path)
      let siblings = try subgroups(world, path.dropLast())
      let inside = group.objects("groups")

      for moved in inside
      {
         try check_name(moved.text("name") ?? "", siblings.objects.filter { $0 !== group })
      }

      if let position = siblings.position(of: group)
      {
         siblings.items.replaceSubrange(position...position, with: inside.map(Json.object))
      }

      // The maps of a top-level group are simply no longer listed.
      if path.count > 1
      {
         try find(world, path.dropLast()).array_or_new("maps").items += group.array("maps")?.items ?? []
      }

      if world.array(TOP_KEY)?.count == 0
      {
         world.remove(TOP_KEY)
      }
   }

   /// Puts a map at the end of a group, or takes it out of every group (an empty path).
   public static func move_map(_ world: JsonObject, name: String, to path: [String]) throws
   {
      guard world.child("maps")?.has(name) == true else
      {
         throw DocumentError("the world has no map \(JsonText.repr(name))")
      }

      let target = path.isEmpty ? nil : try find(world, path)
      drop_map(world.objects(TOP_KEY), name)
      target?.array_or_new("maps").append(.string(name))
   }

   static func map_node(_ name: String) -> MapNode { MapNode(name: name, path: nil, children: []) }

   private static func nodes(_ groups: [JsonObject], parent: [String], _ map_names: [String],
                             _ listed: inout Set<String>) -> [MapNode]
   {
      var found: [MapNode] = []

      for group in groups
      {
         let name = group.text("name") ?? "?"
         var children = nodes(group.objects("groups"), parent: parent + [name], map_names, &listed)

         // A map listed twice shows once.
         for map in group.texts("maps") where map_names.contains(map) && listed.insert(map).inserted
         {
            children.append(map_node(map))
         }

         found.append(MapNode(name: name, path: parent + [name], children: children))
      }

      return found
   }

   /// Whether there is a group at a path.
   static func has(_ world: JsonObject, _ path: [String]) -> Bool { (try? find(world, path)) != nil }

   private static func find(_ world: JsonObject, _ path: [String]) throws -> JsonObject
   {
      var level = world.objects(TOP_KEY)
      var found: JsonObject?

      for name in path
      {
         found = level.first { $0.text("name") == name }
         level = found?.objects("groups") ?? []
      }

      guard let found else
      {
         throw DocumentError("no group \(JsonText.repr(path.joined(separator: "/")))")
      }

      return found
   }

   private static func subgroups(_ world: JsonObject, _ path: [String]) throws -> JsonArray
   {
      return path.isEmpty ? world.array_or_new(TOP_KEY) : try find(world, path).array_or_new("groups")
   }

   private static func check_name(_ name: String, _ siblings: [JsonObject]) throws
   {
      if name.allSatisfy(\.isWhitespace) || name.contains("/")
      {
         throw DocumentError("a group needs a name without '/'")
      }

      if siblings.contains(where: { $0.text("name") == name })
      {
         throw DocumentError("there is already a group \(JsonText.repr(name)) here")
      }
   }

   private static func drop_map(_ groups: [JsonObject], _ name: String)
   {
      for group in groups
      {
         if let maps = group.array("maps"), let position = maps.items.firstIndex(of: .string(name))
         {
            maps.items.remove(at: position)
         }

         drop_map(group.objects("groups"), name)
      }
   }
}
