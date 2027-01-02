/// How a rule's values combine down the worlds tree.
public enum RuleCombination
{
   /// The nearest level that gives a value wins.
   case nearest

   /// Every level's names join, the world's first; {"replace": [...]} drops those of the levels above.
   case names

   /// The nearest level's fade rules are tried first.
   case rules
}

/// One rule a level of the worlds tree may set for its maps.
public struct TreeProperty
{
   /// Its key, on a level and on a map.
   public let key: String

   /// Its group on a level.
   public let group: String

   /// How it combines.
   public let combination: RuleCombination

   /// One line for the editor.
   public let help: String

   /// Whether only the tree reads a map's own value: a world without a tree refuses the key.
   public let is_tree_only: Bool

   /// Whether a map's own value belongs in the collapsed advanced section.
   public let is_advanced: Bool

   /// The groups, in order.
   public static let GROUPS = ["field", "encounters", "battle", "presentation"]

   /// Every property, in the order the editor lists them.
   public static let ALL =
   [
      TreeProperty("can_run", "field", .nearest, "running allowed (default true)"),
      TreeProperty("darkness", "field", .nearest, "darkness level on entering (default 0)"),
      TreeProperty("tags", "field", .names, "the world's map tags the maps carry"),
      TreeProperty("escape_point", "field", .nearest, "outdoors: warps from here record the escape point"),
      TreeProperty("flight_menu", "field", .nearest, "which recorded flight points the flight menu lists",
                   tree_only: true, advanced: true),
      TreeProperty("encounters", "encounters", .nearest, "the maps' encounter tables file"),
      TreeProperty("rule_modules", "battle", .names, "rule modules battles started here load", tree_only: true),
      TreeProperty("location", "presentation", .nearest, "the location (name banner, preview)"),
      TreeProperty("kind", "presentation", .nearest, "the map kind (fade colours, battles' map kind)"),
      TreeProperty("transition", "presentation", .nearest, "the transition of warps that name none",
                   tree_only: true, advanced: true),
      TreeProperty("fade_rules", "presentation", .rules, "fade rules for warps leaving the maps",
                   tree_only: true, advanced: true),
   ]

   /// The map keys only the tree reads.
   public static let TREE_ONLY_KEYS = ALL.filter(\.is_tree_only).map(\.key)

   private init(_ key: String, _ group: String, _ combination: RuleCombination, _ help: String,
                tree_only: Bool = false, advanced: Bool = false)
   {
      self.key = key
      self.group = group
      self.combination = combination
      self.help = help
      is_tree_only = tree_only
      is_advanced = advanced
   }
}

/// A rule's checked value.
public enum RuleValue
{
   /// A value the nearest level gives.
   case one(Json)

   /// Names, and whether they replace those of the levels above.
   case names([String], replace: Bool)

   /// Fade rules.
   case fades([FadeRule])
}

/// A rule as one map gets it.
public struct ResolvedRule
{
   /// The value. Names are complete and in order; fade rules come nearest first.
   public let value: RuleValue

   /// Where it comes from: "map", or the levels as messages name them.
   public let source: String
}

/// One world, region or subregion.
public final class TreeLevel
{
   /// The kinds of levels, from the top.
   public enum Kind: String, CaseIterable
   {
      case world, region, subregion

      /// The key that lists what is inside.
      public var children_key: String
      {
         switch self
         {
            case .world: return "regions"
            case .region: return "subregions"
            case .subregion: return "maps"
         }
      }

      /// The kind above it, or nil.
      public var above: Kind?
      {
         switch self
         {
            case .world: return nil
            case .region: return .world
            case .subregion: return .region
         }
      }

      /// The kind below it, or nil: a subregion holds maps.
      public var below: Kind?
      {
         switch self
         {
            case .world: return .region
            case .region: return .subregion
            case .subregion: return nil
         }
      }
   }

   /// Its kind.
   public let kind: Kind

   /// Its name, unique among its kind.
   public let name: String

   /// Its index among its kind.
   public let index: Int

   /// The level above it, or nil for a world.
   public let parent: TreeLevel?

   /// The rules it sets, by property.
   public fileprivate(set) var rules: [String: RuleValue] = [:]

   /// A subregion's maps, in the manifest's order.
   public fileprivate(set) var maps: [String] = []

   /// The name a player sees, or nil.
   public fileprivate(set) var shown: String?

   init(kind: Kind, name: String, index: Int, parent: TreeLevel?)
   {
      self.kind = kind
      self.name = name
      self.index = index
      self.parent = parent
   }

   /// How messages name it.
   public var label: String { "\(kind.rawValue) \(JsonText.repr(name))" }

   /// It and the levels above it, nearest first.
   public var chain: [TreeLevel] { [self] + (parent?.chain ?? []) }
}

/// The world manifest's "worlds" tree: worlds, their regions and their subregions, and the rules each level gives its
/// maps. The compilers read every map as resolved, so an inherited value compiles like one the map gave itself.
public struct WorldTree
{
   /// World manifest key of the tree.
   public static let KEY = "worlds"

   /// Most rule modules (capsule::world_tree::kRuleModuleBits).
   public static let MAX_RULE_MODULES = 32

   /// The flight menu scopes, in the engine's order.
   public static let FLIGHT_MENUS = ["all", "world", "region", "subregion"]

   /// The transitions a warp may name, in the engine's order.
   public static let TRANSITIONS = ["none", "fade", "white", "mosaic", "wipe_h", "wipe_v", "box"]

   /// What a value from the map itself is called.
   public static let MAP_SOURCE = "map"

   private static let MAX_LEVELS = 255
   private static let MAX_FADES = 255
   private static let MAX_MAP_FADES = 255
   private static let REPLACE_KEY = "replace"
   private static let MODULES_KEY = "rule_modules"
   private static let FADES_KEY = "fade_rules"
   private static let TRANSITION_KEY = "transition"
   private static let ENCOUNTERS_KEY = "encounters"

   /// The world manifest's names that rules refer to.
   private struct Lists
   {
      let tags: [String]
      let kinds: [String]
      let locations: [String]
      let darkest: Int

      /// What is wrong with the kinds as a whole; only fade rules check it.
      let kinds_problem: String?

      init(_ world: JsonObject)
      {
         kinds_problem = Compiled { try WorldRules.map_kinds(world) }.error
         tags = world.texts("map_tags")
         kinds = world.texts("map_kinds")
         locations = world.child("locations")?.keys ?? []
         darkest = world.array("darkness_levels")?.count ?? WorldRules.DEFAULT_DARKNESS_LEVELS.count
      }
   }

   /// The levels of each kind, in tree order.
   public private(set) var levels: [TreeLevel.Kind: [TreeLevel]] = [.world: [], .region: [], .subregion: []]

   /// Each map's subregion.
   public private(set) var subregion_of: [String: TreeLevel] = [:]

   /// The rule module names, in the order they first appear.
   public private(set) var modules: [String] = []

   private let lists: Lists

   /// The names met so far, per kind, with where.
   private var seen: [TreeLevel.Kind: [String: String]] = [:]

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The tree of a stripped world manifest, checked, or nil when the world has none.
   public init?(world: JsonObject, map_names: [String]) throws
   {
      guard !world[WorldTree.KEY].is_null else
      {
         return nil
      }

      guard let worlds = world.array(WorldTree.KEY), worlds.count > 0 else
      {
         throw ManifestError("world \(WorldTree.KEY): a list of one or more worlds")
      }

      lists = Lists(world)

      for (i, entry) in worlds.items.enumerated()
      {
         try read_level(.world, entry, parent: nil, "world \(WorldTree.KEY) \(i)", map_names)
      }

      for kind in TreeLevel.Kind.allCases
      {
         try check_levels(levels[kind] ?? [], kind, world)
      }

      let missing = map_names.filter { subregion_of[$0] == nil }

      guard missing.isEmpty else
      {
         throw ManifestError("world \(WorldTree.KEY): map(s) \(missing.map(JsonText.repr).joined(separator: ", ")) " +
                             "are in no subregion (with a tree, every map is in exactly one)")
      }

      for level in TreeLevel.Kind.allCases.flatMap({ levels[$0] ?? [] })
      {
         if case .names(let names, _)? = level.rules[WorldTree.MODULES_KEY]
         {
            modules = (modules + names).distinct()
         }
      }

      seen = [:]
   }

   private mutating func read_level(_ kind: TreeLevel.Kind, _ value: Json, parent: TreeLevel?, _ at: String,
                                    _ map_names: [String]) throws
   {
      let source = try Manifests.check_keys(value, ["name", "label", "rules", kind.children_key], at)

      guard let name = source.text("name"), WorldTree.is_name(name) else
      {
         throw ManifestError("\(at): needs a name (letters, digits and underscores, a letter first)")
      }

      if let other = seen[kind]?[name]
      {
         throw ManifestError("\(at): another \(kind.rawValue) is named \(JsonText.repr(name)) (\(other))")
      }

      seen[kind, default: [:]][name] = at
      let level = TreeLevel(kind: kind, name: name, index: levels[kind]?.count ?? 0, parent: parent)
      let where_ = level.label
      level.shown = try WorldTree.shown_name(source["label"], where_)
      level.rules = try read_rules(source["rules"], where_)

      if kind == .subregion
      {
         try read_maps(source.get("maps", missing: []), level, map_names)
         levels[kind]?.append(level)
         return
      }

      levels[kind]?.append(level)
      let child: TreeLevel.Kind = kind == .world ? .region : .subregion

      guard let children = source.array(kind.children_key), children.count > 0 else
      {
         throw ManifestError("\(where_): \(kind.children_key) lists one or more \(kind.children_key)")
      }

      for (i, entry) in children.items.enumerated()
      {
         try read_level(child, entry, parent: level, "\(where_) \(child.rawValue) \(i)", map_names)
      }
   }

   private mutating func read_maps(_ value: Json, _ level: TreeLevel, _ map_names: [String]) throws
   {
      guard let listed = value.array, listed.texts.count == listed.count else
      {
         throw ManifestError("\(level.label): maps lists map names")
      }

      for map in listed.texts
      {
         guard map_names.contains(map) else
         {
            throw ManifestError("\(level.label): unknown map \(JsonText.repr(map))")
         }

         if let other = subregion_of[map]
         {
            throw ManifestError("\(level.label): map \(JsonText.repr(map)) is already in \(other.label) (a map is in " +
                                "exactly one subregion)")
         }

         subregion_of[map] = level
      }

      level.maps = listed.texts
   }

   private func check_levels(_ found: [TreeLevel], _ kind: TreeLevel.Kind, _ world: JsonObject) throws
   {
      guard found.count <= WorldTree.MAX_LEVELS else
      {
         throw ManifestError("world \(WorldTree.KEY): \(found.count) \(kind.rawValue)s; at most " +
                             "\(WorldTree.MAX_LEVELS)")
      }

      let owners = found.compactMap { level in level.shown.map { (owner: level.label, text: $0) } }

      if let problem = DisplayNames.repeated(owners, world)
      {
         throw ManifestError("world \(WorldTree.KEY): \(problem)")
      }
   }

   private static func shown_name(_ value: Json, _ where_: String) throws -> String?
   {
      guard !value.is_null else
      {
         return nil
      }

      guard let text = value.text, text.contains(where: { !$0.isWhitespace }) else
      {
         throw ManifestError("\(where_) label: a name to show (text, not empty)")
      }

      return text
   }

   /// Whether a text is a level's or rule module's name: ASCII letters, digits and underscores, a letter first.
   public static func is_name(_ text: String) -> Bool
   {
      let scalars = text.unicodeScalars
      return scalars.first.map(is_letter) == true && scalars.allSatisfy(is_name_part)
   }

   private static func is_letter(_ c: Unicode.Scalar) -> Bool { ("a"..."z").contains(c) || ("A"..."Z").contains(c) }

   /// Whether a name may hold a character after its first.
   static func is_name_part(_ c: Unicode.Scalar) -> Bool { is_letter(c) || ("0"..."9").contains(c) || c == "_" }

   // -- rules --------------------------------------------------------------------------------------------------------

   private func read_rules(_ value: Json, _ where_: String) throws -> [String: RuleValue]
   {
      guard !value.is_null else
      {
         return [:]
      }

      let groups = TreeProperty.GROUPS.joined(separator: ", ")

      guard let given = value.object else
      {
         throw ManifestError("\(where_) rules: expected an object of groups (\(groups))")
      }

      var found: [String: RuleValue] = [:]

      for (group, body) in given.entries
      {
         let at = "\(where_) rules \(group)"

         guard TreeProperty.GROUPS.contains(group) else
         {
            throw ManifestError("\(where_) rules: unknown group \(JsonText.repr(group)) (the groups: \(groups))")
         }

         guard let rules = body.object else
         {
            throw ManifestError("\(at): expected an object")
         }

         let known = TreeProperty.ALL.filter { $0.group == group }.map(\.key)

         for (key, rule) in rules.entries
         {
            guard known.contains(key) else
            {
               throw ManifestError("\(at): unknown rule \(JsonText.repr(key)) (the \(group) rules: " +
                                   "\(known.joined(separator: ", ")))")
            }

            found[key] = try read_rule(key, rule, "\(at) \(key)")
         }
      }

      return found
   }

   private func read_rule(_ key: String, _ value: Json, _ where_: String) throws -> RuleValue
   {
      let refuse = { (message: String) in ManifestError("\(where_): \(message)") }

      switch key
      {
         case "can_run", "escape_point":
            guard value.flag != nil else
            {
               throw refuse("true or false")
            }

         case "darkness":
            guard let level = value.integer, (0...lists.darkest).contains(level) else
            {
               throw refuse("a level from 0 to the world's darkest, \(lists.darkest)")
            }

         case "tags":
            return try WorldTree.read_names(value, allowed: lists.tags, "map_tags", where_)

         case WorldTree.MODULES_KEY:
            return try WorldTree.read_names(value, allowed: nil, "rule module names", where_)

         case "flight_menu":
            guard let name = value.text, WorldTree.FLIGHT_MENUS.contains(name) else
            {
               throw refuse("one of \(WorldTree.FLIGHT_MENUS.joined(separator: ", "))")
            }

         case WorldTree.ENCOUNTERS_KEY:
            guard let path = value.text, !path.isEmpty, !Manifests.is_absolute(path) else
            {
               throw refuse("a capsule.encounters/1 file, relative to the world file")
            }

         case "location":
            try require(value, in: lists.locations, "locations", where_)

         case "kind":
            try require(value, in: lists.kinds, "map_kinds", where_)

         case WorldTree.TRANSITION_KEY:
            guard let name = value.text, WorldTree.TRANSITIONS.contains(name) else
            {
               throw refuse("one of \(WorldTree.TRANSITIONS.joined(separator: ", "))")
            }

         default:
            if let problem = lists.kinds_problem
            {
               throw refuse(problem)
            }

            do
            {
               return .fades(try FadeRule.read(value, kinds: lists.kinds, place: "rule"))
            }
            catch let error as ManifestError
            {
               throw refuse(error.message)
            }
      }

      return .one(value)
   }

   private func require(_ value: Json, in names: [String], _ what: String, _ where_: String) throws
   {
      guard let name = value.text, names.contains(name) else
      {
         let known = names.isEmpty ? "none declared" : names.joined(separator: ", ")
         throw ManifestError("\(where_): \(JsonText.repr(value)) is not one of the world's \(what) (\(known))")
      }
   }

   /// Names that join those of the levels above, or {"replace": [names]}.
   private static func read_names(_ value: Json, allowed: [String]?, _ what: String,
                                  _ where_: String) throws -> RuleValue
   {
      var listed = value
      let replaces = value.object != nil

      if replaces
      {
         listed = try Manifests.check_keys(value, [REPLACE_KEY], where_)[REPLACE_KEY]
      }

      guard let array = listed.array, array.texts.count == array.count, !array.texts.contains(""),
            array.texts.distinct().count == array.count else
      {
         throw ManifestError("\(where_): a list of \(what), each once, or {\"\(REPLACE_KEY)\": [...]}")
      }

      for name in array.texts
      {
         if let allowed, !allowed.contains(name)
         {
            let known = allowed.isEmpty ? "none declared" : allowed.joined(separator: ", ")
            throw ManifestError("\(where_): \(JsonText.repr(name)) is not one of the world's \(what) (\(known))")
         }

         if allowed == nil && !is_name(name)
         {
            throw ManifestError("\(where_): \(JsonText.repr(name)) is not a name (letters, digits and underscores, a " +
                                "letter first)")
         }
      }

      return .names(array.texts, replace: replaces)
   }

   // -- resolving ----------------------------------------------------------------------------------------------------

   /// A map's own value of a property, or nil without one. A broken tags value is left to the map compiler.
   private func own_value(_ property: TreeProperty, _ name: String, _ map: JsonObject) throws -> RuleValue?
   {
      let value = map[property.key]

      if value.is_null
      {
         return nil
      }

      if property.is_tree_only
      {
         return try read_rule(property.key, value, "map \(JsonText.repr(name)) \(property.key)")
      }

      guard property.combination == .names else
      {
         return .one(value)
      }

      let replaced = value.object.flatMap { $0.count == 1 ? $0.array(WorldTree.REPLACE_KEY) : nil }

      guard let names = value.array ?? replaced, names.texts.count == names.count else
      {
         return nil
      }

      return .names(names.texts, replace: replaced != nil)
   }

   /// Every rule a map gets, by property, with where each value comes from. A value nobody gives is left out.
   public func resolve(_ name: String, _ map: JsonObject) throws -> [String: ResolvedRule]
   {
      let chain = subregion_of[name]?.chain ?? []
      var found: [String: ResolvedRule] = [:]

      for property in TreeProperty.ALL
      {
         let key = property.key
         let own = try own_value(property, name, map)

         // The map comes first, then its subregion, its region and its world.
         let steps = (own.map { [($0, WorldTree.MAP_SOURCE)] } ?? []) +
                     chain.compactMap { level in level.rules[key].map { ($0, level.label) } }

         guard let nearest = steps.first else
         {
            continue
         }

         switch property.combination
         {
            case .nearest:
               found[key] = ResolvedRule(value: nearest.0, source: nearest.1)

            case .names:
               let is_unreadable = own == nil && !map[key].is_null
               found[key] = is_unreadable ? nil : WorldTree.joined(steps.reversed())

            case .rules:
               let given = steps.map { step -> (rules: [FadeRule], source: String) in
                  guard case .fades(let rules) = step.0 else
                  {
                     return ([], step.1)
                  }

                  return (rules, step.1)
               }.filter { !$0.rules.isEmpty }

               if !given.isEmpty
               {
                  found[key] = ResolvedRule(value: .fades(given.flatMap(\.rules)),
                                            source: given.map(\.source).joined(separator: ", "))
               }
         }
      }

      return found
   }

   /// The location a map's levels give it, or nil.
   func location(of map: String) -> String?
   {
      let given = subregion_of[map]?.chain.lazy.compactMap { $0.rules["location"] }.first

      if case .one(let name)? = given
      {
         return name.text
      }

      return nil
   }

   /// Names joined from the world down to the map.
   private static func joined(_ steps: [(RuleValue, String)]) -> ResolvedRule
   {
      var names: [String] = []
      var sources: [String] = []

      for (value, source) in steps
      {
         guard case .names(let items, let replaces) = value else
         {
            continue
         }

         if replaces
         {
            names = []
            sources = []
         }

         for item in items where !names.contains(item)
         {
            names.append(item)
            sources = (sources + [source]).distinct()
         }
      }

      return ResolvedRule(value: .names(names, replace: false),
                          source: sources.isEmpty ? steps.last?.1 ?? "" : sources.joined(separator: ", "))
   }

   /// A map as the compilers read it: a copy with the values its levels give filled in.
   public func resolved_map(_ name: String, _ map: JsonObject, map_path: String,
                            world_path: String) throws -> JsonObject
   {
      let values = try resolve(name, map)

      // Only the events are changed inside: a large map's cells need no copy.
      let result = map.shallow_copy()

      for property in TreeProperty.ALL where !property.is_tree_only
      {
         guard let rule = values[property.key] else
         {
            continue
         }

         switch rule.value
         {
            case .names(let names, _):
               if !names.isEmpty || result.has(property.key)
               {
                  result[property.key] = .strings(names)
               }

            case .one(let value) where rule.source != WorldTree.MAP_SOURCE:
               let is_file = property.key == WorldTree.ENCOUNTERS_KEY
               result[property.key] = !is_file ? value.copy() : value.text.map {
                  // Relative to the world file on a level, to the map file on a map.
                  .string(Files.relative(Files.join(Files.folder(of: world_path), $0), to: Files.folder(of: map_path)))
               } ?? .null

            case .one, .fades:
               break
         }
      }

      TreeProperty.TREE_ONLY_KEYS.forEach(result.remove)

      // Warps that name no transition take the map's own, else its level's.
      if case .one(let transition)? = values[WorldTree.TRANSITION_KEY]?.value, result.has("events")
      {
         result["events"] = result["events"].copy()

         for warp in result.child("events")?.objects("warps") ?? [] where warp[WorldTree.TRANSITION_KEY].is_null
         {
            warp[WorldTree.TRANSITION_KEY] = transition
         }
      }

      return result
   }

   /// Checks what only all maps together can break: the number of rule modules and of fade rules.
   /// - Parameter maps: every map's manifest as read, in the world's order.
   public mutating func check_maps(_ maps: [(name: String, map: JsonObject)]) throws
   {
      var own_fades = 0

      for (name, map) in maps
      {
         let resolved = try resolve(name, map)

         if case .names(let names, _)? = resolved[WorldTree.MODULES_KEY]?.value
         {
            modules = (modules + names).distinct()
         }

         guard modules.count <= WorldTree.MAX_RULE_MODULES else
         {
            throw ManifestError("world \(WorldTree.KEY): \(modules.count) rule modules; at most " +
                                "\(WorldTree.MAX_RULE_MODULES)")
         }

         own_fades += map.array(WorldTree.FADES_KEY)?.count ?? 0
      }

      guard own_fades <= WorldTree.MAX_MAP_FADES else
      {
         throw ManifestError("world \(WorldTree.KEY): the maps give \(own_fades) fade rules of their own; at most " +
                             "\(WorldTree.MAX_MAP_FADES)")
      }

      let level_fades = levels.values.joined().reduce(0) { count, level in
         if case .fades(let rules)? = level.rules[WorldTree.FADES_KEY]
         {
            return count + rules.count
         }

         return count
      }

      guard level_fades <= WorldTree.MAX_FADES else
      {
         throw ManifestError("world \(WorldTree.KEY): \(level_fades) fade rules in the tree; at most " +
                             "\(WorldTree.MAX_FADES)")
      }
   }
}
