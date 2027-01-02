import Foundation

/// The world's worlds tree as the editor changes it: worlds, their regions and their subregions, the maps in each, and
/// the rules every level gives its maps. A level is addressed by its kind and its name. In a world with a tree every map
/// is in exactly one subregion. Functions that change a world belong inside its document's edit().
public enum RegionEdits
{
   private static let NAME = "name"
   private static let LABEL = "label"
   private static let RULES = "rules"
   private static let MAPS = "maps"
   private static let REPLACE = "replace"
   private static let FADES = "fade_rules"
   private static let FADE_SIDES = ["from", "to"]

   /// The region and subregion of maps no group lists.
   private static let UNGROUPED = "other"

   /// The first number put after a name in use.
   private static let FIRST_SUFFIX = 2

   /// The source of a value the level itself gives.
   static let HERE = "here"

   /// A level with the one above it.
   private typealias Found = (level: JsonObject, parent: JsonObject?)

   // -- finding ------------------------------------------------------------------------------------------------------

   public static func has_tree(_ world: JsonObject) -> Bool { world.array(WorldTree.KEY)?.count ?? 0 > 0 }

   /// Every level of a kind, in tree order.
   private static func levels(_ world: JsonObject, _ kind: TreeLevel.Kind) -> [Found]
   {
      guard let above = kind.above else
      {
         return world.objects(WorldTree.KEY).map { ($0, nil) }
      }

      return levels(world, above).flatMap { found in
         found.level.objects(above.children_key).map { ($0, found.level) }
      }
   }

   /// The names of a kind's levels.
   public static func names(_ world: JsonObject, _ kind: TreeLevel.Kind) -> [String]
   {
      return levels(world, kind).compactMap { $0.level.text(NAME) }
   }

   public static func find(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String) -> JsonObject?
   {
      return levels(world, kind).first { $0.level.text(NAME) == name }?.level
   }

   private static func known(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String) throws -> JsonObject
   {
      guard let found = find(world, kind, name) else
      {
         throw DocumentError("no \(kind.rawValue) \(JsonText.repr(name))")
      }

      return found
   }

   /// The level above a level, or nil.
   static func parent(_ world: JsonObject, of kind: TreeLevel.Kind, _ name: String) -> JsonObject?
   {
      return levels(world, kind).first { $0.level.text(NAME) == name }?.parent
   }

   /// The subregion a map is in, or nil.
   public static func subregion(_ world: JsonObject, of map: String) -> String?
   {
      return levels(world, .subregion).first { $0.level.texts(MAPS).contains(map) }?.level.text(NAME)
   }

   /// The world, region and subregion a map is in; nil when it is in none.
   static func place(_ world: JsonObject, of map: String) -> [String]?
   {
      guard let subregion = subregion(world, of: map),
            let region = parent(world, of: .subregion, subregion)?.text(NAME),
            let top = parent(world, of: .region, region)?.text(NAME) else
      {
         return nil
      }

      return [top, region, subregion]
   }

   /// The world's maps by the tree; maps in no subregion come last.
   public static func tree(_ world: JsonObject, map_names: [String]) -> [MapNode]
   {
      var listed: Set<String> = []

      func node(_ kind: TreeLevel.Kind, _ level: JsonObject) -> MapNode
      {
         let inside: [MapNode]

         if let below = kind.below
         {
            inside = level.objects(kind.children_key).map { node(below, $0) }
         }
         else
         {
            inside = level.texts(MAPS).filter { map_names.contains($0) && !listed.contains($0) }.map(MapGroups.map_node)
            listed.formUnion(inside.map(\.name))
         }

         return MapNode(name: level.text(NAME) ?? "?", path: nil, children: inside, level: kind)
      }

      let worlds = levels(world, .world).map { node(.world, $0.level) }
      return worlds + map_names.filter { !listed.contains($0) }.map(MapGroups.map_node)
   }

   // -- levels -------------------------------------------------------------------------------------------------------

   private static func check_new(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String,
                                 except: JsonObject? = nil) throws
   {
      guard WorldTree.is_name(name) else
      {
         throw DocumentError("a \(kind.rawValue) name is letters, digits and underscores, starting with a letter: " +
                             JsonText.repr(name))
      }

      if levels(world, kind).contains(where: { $0.level !== except && $0.level.text(NAME) == name })
      {
         throw DocumentError("there is already a \(kind.rawValue) named \(JsonText.repr(name))")
      }
   }

   /// Adds an empty level; a region needs its world and a subregion its region.
   public static func add(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String, in parent: String? = nil) throws
   {
      try check_new(world, kind, name)
      let level: Json = [NAME: .string(name)]

      guard let above = kind.above else
      {
         world.array_or_new(WorldTree.KEY).append(level)
         return
      }

      guard let holder = find(world, above, parent ?? "") else
      {
         throw DocumentError("no \(above.rawValue) \(parent.map(JsonText.repr) ?? "None") to put the " +
                             "\(kind.rawValue) in")
      }

      holder.array_or_new(above.children_key).append(level)
   }

   public static func rename(_ world: JsonObject, _ kind: TreeLevel.Kind, _ old: String, to new: String) throws
   {
      let level = try known(world, kind, old)
      try check_new(world, kind, new, except: level)
      level[NAME] = .string(new)
   }

   /// The maps in a level and the levels under it.
   private static func maps(under level: JsonObject, _ kind: TreeLevel.Kind) -> [String]
   {
      return kind.below.map { below in
         level.objects(kind.children_key).flatMap { maps(under: $0, below) }
      } ?? level.texts(MAPS)
   }

   /// Removes a level that holds no map. The last world takes the tree with it.
   public static func remove(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String) throws
   {
      let level = try known(world, kind, name)
      let held = maps(under: level, kind)

      guard held.isEmpty else
      {
         throw DocumentError("\(kind.rawValue) \(JsonText.repr(name)) still holds \(held.joined(separator: ", ")): " +
                             "move them to another subregion first")
      }

      let siblings = kind.above.map { parent(world, of: kind, name)?.array($0.children_key) }
                     ?? world.array(WorldTree.KEY)

      if let siblings, let position = siblings.position(of: level)
      {
         siblings.items.remove(at: position)
      }

      if !has_tree(world)
      {
         world.remove(WorldTree.KEY)
      }
   }

   // -- maps ---------------------------------------------------------------------------------------------------------

   private static func drop(_ world: JsonObject, map: String)
   {
      for (level, _) in levels(world, .subregion)
      {
         if let maps = level.array(MAPS), let position = maps.items.firstIndex(of: .string(map))
         {
            maps.items.remove(at: position)
         }
      }
   }

   /// Puts a map into a subregion, out of the one it was in.
   public static func move(_ world: JsonObject, map: String, to subregion: String) throws
   {
      guard world.child(MAPS)?.has(map) == true else
      {
         throw DocumentError("the world has no map \(JsonText.repr(map))")
      }

      guard let target = find(world, .subregion, subregion) else
      {
         throw DocumentError("no subregion \(JsonText.repr(subregion))")
      }

      drop(world, map: map)
      target.array_or_new(MAPS).append(.string(map))
   }

   /// Where a new map goes when nothing else is said: the start map's subregion, else the first; nil without a tree.
   static func subregion_for_new_map(_ world: JsonObject) -> String?
   {
      let start = world.child("start")?.text("map")
      return start.flatMap { subregion(world, of: $0) } ?? names(world, .subregion).first
   }

   /// A level name made from any text: letters, digits and underscores, with a number when it is taken.
   private static func unique(_ text: String, _ taken: inout Set<String>) -> String
   {
      let characters = text.trimmed.unicodeScalars.map { WorldTree.is_name_part($0) ? Character($0) : "_" }
      var base = characters.isEmpty ? "level" : String(characters)

      if !WorldTree.is_name(base)
      {
         base = "level_" + base
      }

      var (name, number) = (base, FIRST_SUFFIX)

      while !taken.insert(name).inserted
      {
         name = "\(base)_\(number)"
         number += 1
      }

      return name
   }

   /// Builds the tree from the map groups: one world, a region for each top group, and in it a subregion for the group's
   /// own maps and one for each of its subgroups. Maps in no group go to a region and subregion "other". The groups stay.
   public static func build_from_groups(_ world: JsonObject, name: String? = nil) throws
   {
      guard !has_tree(world) else
      {
         throw DocumentError("the world has a worlds tree already")
      }

      let map_names = world.child(MAPS)?.keys ?? []

      guard !map_names.isEmpty else
      {
         throw DocumentError("the world has no maps to place")
      }

      var (worlds, regions, subregions): (Set<String>, Set<String>, Set<String>) = ([], [], [])
      var placed: Set<String> = []

      // A group's own maps, each only where it is met first.
      func own_maps(_ group: JsonObject) -> [String]
      {
         let found = group.texts(MAPS).filter { map_names.contains($0) && !placed.contains($0) }
         placed.formUnion(found)
         return found
      }

      func all_maps(_ group: JsonObject) -> [String]
      {
         return own_maps(group) + group.objects("groups").flatMap(all_maps)
      }

      func subregion(_ name: String, _ maps: [String]) -> Json
      {
         return [NAME: .string(unique(name, &subregions)), MAPS: .strings(maps)]
      }

      let top_name = unique(name ?? world.text("id") ?? "world", &worlds)
      var made: [Json] = []

      for group in world.objects("map_groups")
      {
         let group_name = group[NAME].words
         let region_name = unique(group_name, &regions)
         let own = own_maps(group)
         let parts = (own.isEmpty ? [] : [subregion(group_name, own)]) +
                     group.objects("groups").map { inner in
                        let maps = all_maps(inner)
                        return subregion(inner[NAME].words, maps)
                     }

         if !parts.isEmpty
         {
            made.append([NAME: .string(region_name), "subregions": .array(JsonArray(parts))])
         }
      }

      let rest = map_names.filter { !placed.contains($0) }

      if !rest.isEmpty || made.isEmpty
      {
         made.append([NAME: .string(unique(UNGROUPED, &regions)),
                      "subregions": .array(JsonArray([subregion(UNGROUPED, rest)]))])
      }

      world[WorldTree.KEY] = [[NAME: .string(top_name), "regions": .array(JsonArray(made))]]
   }

   // -- rules --------------------------------------------------------------------------------------------------------

   private static func property(_ key: String) throws -> TreeProperty
   {
      guard let found = TreeProperty.ALL.first(where: { $0.key == key }) else
      {
         let known = TreeProperty.ALL.map(\.key).joined(separator: ", ")
         throw DocumentError("unknown rule \(JsonText.repr(key)) (the rules: \(known))")
      }

      return found
   }

   private static func group(of level: JsonObject, _ key: String) -> JsonObject?
   {
      return TreeProperty.ALL.first { $0.key == key }.flatMap { level.child(RULES)?.child($0.group) }
   }

   /// A level's own value of a rule, or null.
   static func rule(_ level: JsonObject, _ key: String) -> Json { group(of: level, key)?[key] ?? .null }

   /// Sets a level's rule; null clears it.
   public static func set_rule(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String, _ key: String,
                               _ value: Json) throws
   {
      let level = try known(world, kind, name)
      let property = try property(key)
      let rules = level.child_or_new(RULES)
      let group = rules.child_or_new(property.group)

      guard value.is_null else
      {
         group[key] = value
         return
      }

      group.remove(key)

      if group.count == 0
      {
         rules.remove(property.group)
      }

      if rules.count == 0
      {
         level.remove(RULES)
      }
   }

   /// The name a player sees of a level, or nil.
   static func label(_ level: JsonObject) -> String? { level.text(LABEL) }

   /// Sets the name a player sees; none, or a blank one, clears it.
   public static func set_label(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String, _ label: String?) throws
   {
      let level = try known(world, kind, name)

      if let label, !label.is_blank
      {
         level[LABEL] = .string(label)
      }
      else
      {
         level.remove(LABEL)
      }
   }

   /// Lets shown names repeat, or not.
   public static func set_duplicates_allowed(_ world: JsonObject, _ is_on: Bool)
   {
      if is_on
      {
         world.child_or_new(DisplayNames.ADVANCED_KEY)[DisplayNames.DUPLICATES_KEY] = true
         return
      }

      guard let advanced = world.child(DisplayNames.ADVANCED_KEY) else
      {
         return
      }

      advanced.remove(DisplayNames.DUPLICATES_KEY)

      if advanced.count == 0
      {
         world.remove(DisplayNames.ADVANCED_KEY)
      }
   }

   /// Sets a map's own value of a rule that belongs in the advanced configuration; null clears it.
   public static func set_map_rule(_ map: JsonObject, _ key: String, _ value: Json) throws
   {
      let offered = TreeProperty.ALL.filter(\.is_advanced).map(\.key)

      guard offered.contains(key) else
      {
         throw DocumentError("a map gives itself \(JsonText.repr(key)) on its own tabs; the advanced rules here are " +
                             offered.joined(separator: ", "))
      }

      if value.is_null
      {
         map.remove(key)
      }
      else
      {
         map[key] = value
      }
   }

   // -- names that rules use -----------------------------------------------------------------------------------------

   /// The names a rule's value lists, or nil when it is no list of names.
   private static func listed(_ value: Json) -> JsonArray? { (value.object?[REPLACE] ?? value).array }

   private static func names(_ value: Json, _ key: String, _ name: String) -> Bool
   {
      if key == FADES
      {
         return value.array?.objects.contains { rule in FADE_SIDES.contains { rule.text($0) == name } } == true
      }

      return listed(value)?.texts.contains(name) ?? (value.text == name)
   }

   /// The levels whose rules use a tag, a map kind or a location.
   static func users(_ world: JsonObject, _ keys: [String], _ name: String) -> [String]
   {
      return TreeLevel.Kind.allCases.flatMap { kind in
         levels(world, kind).flatMap { found in
            keys.filter { names(rule(found.level, $0), $0, name) }.map {
               "\(kind.rawValue) \(JsonText.repr(found.level[NAME])) \($0)"
            }
         }
      }
   }

   /// Renames a tag, a map kind or a location in the levels' rules.
   static func rename_in_rules(_ world: JsonObject, _ keys: [String], _ old: String, to new: String)
   {
      for level in TreeLevel.Kind.allCases.flatMap({ levels(world, $0) }).map(\.level)
      {
         for key in keys where names(rule(level, key), key, old)
         {
            let value = rule(level, key)

            if key == FADES
            {
               rename_in_fades(value, old, to: new)
            }
            else if let list = listed(value), let position = list.items.firstIndex(of: .string(old))
            {
               list.items[position] = .string(new)
            }
            else
            {
               group(of: level, key)?[key] = .string(new)
            }
         }
      }
   }

   /// Whether a map's own fade rules name a map kind.
   static func own_fades(_ map: JsonObject, name kind: String) -> Bool { names(map[FADES], FADES, kind) }

   /// Renames a map kind in fade rules.
   static func rename_in_fades(_ rules: Json, _ old: String, to new: String)
   {
      for rule in rules.array?.objects ?? []
      {
         FADE_SIDES.filter { rule.text($0) == old }.forEach { rule[$0] = .string(new) }
      }
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   /// A rule of the table: its value in words, or nil when nothing gives one, and where that comes from.
   struct Row: Equatable
   {
      let group: String
      let key: String
      let value: String?
      let source: String
   }

   /// A level's rules as it sees them: its own, else the nearest of the levels above. Names join from the world down.
   static func rows(_ world: JsonObject, _ kind: TreeLevel.Kind, _ name: String) throws -> [Row]
   {
      var path = [(level: try known(world, kind, name), source: HERE)]
      var (kind, name) = (kind, name)

      while let above = kind.above, let parent = parent(world, of: kind, name)
      {
         (kind, name) = (above, parent.text(NAME) ?? "")
         path.append((parent, "\(kind.rawValue) \(JsonText.repr(name))"))
      }

      return TreeProperty.ALL.map { property in
         let given = path.map { (value: rule($0.level, property.key), source: $0.source) }.filter { !$0.value.is_null }

         guard let nearest = given.first else
         {
            return Row(group: property.group, key: property.key, value: nil, source: "")
         }

         // A value that is no list of names, which the problem line tells, is shown as it is.
         guard property.combination == .names, given.allSatisfy({ listed($0.value) != nil }) else
         {
            return Row(group: property.group, key: property.key, value: JsonText.format_flat(nearest.value),
                       source: nearest.source)
         }

         let names = given.reversed().reduce([Json]()) { names, step in
            let items = listed(step.value)?.items ?? []
            return (step.value.object == nil ? names : []) + items.filter {
               step.value.object != nil || !names.contains($0)
            }
         }

         return Row(group: property.group, key: property.key, value: JsonText.format_flat(.array(JsonArray(names))),
                    source: given.reversed().map(\.source).joined(separator: ", "))
      }
   }

   /// A map's rules as its place in the tree gives them.
   static func rows(_ world: World, map name: String) throws -> [Row]
   {
      let rules = try world.tree()?.resolve(name, Manifests.strip(world.map(name).data)) ?? [:]

      return TreeProperty.ALL.map { property in
         let rule = rules[property.key]
         return Row(group: property.group, key: property.key, value: rule.map { words(for: $0.value) },
                    source: rule?.source ?? "")
      }
   }

   private static func words(for value: RuleValue) -> String
   {
      switch value
      {
         case .one(let value):
            return JsonText.format_flat(value)

         case .names(let names, _):
            return JsonText.format_flat(.strings(names))

         case .fades(let rules):
            return rules.map { rule in
               rule.text + (rule.white_out ? " (white out)" : "") + (rule.white_in ? " (white in)" : "")
            }.joined(separator: ", ")
      }
   }

   /// What the build refuses in the tree, in what maps set themselves of it or in the shown names; nil without a problem.
   static func problem(_ world: World) -> String?
   {
      return Compiled { () throws -> Void in
         let data = Manifests.strip(world.file.data)
         _ = try DisplayNames.advanced(data)

         if var tree = try WorldTree(world: data, map_names: world.map_names)
         {
            try tree.check_maps(world.map_names.map { ($0, try world.map($0).data) })
         }

         let places = data.child("locations")?.entries.map {
            (owner: "location \(JsonText.repr($0))", text: $1.object?.text("name") ?? "")
         } ?? []

         if let problem = DisplayNames.repeated(places, data)
         {
            throw ManifestError("world locations: \(problem)")
         }
      }.error
   }
}
