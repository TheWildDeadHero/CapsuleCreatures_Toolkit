import Foundation
@testable import TurquoiseCore

/// Changes of a world and its maps, for the comparison with the Python editor.
enum WorldEditCalls
{
   /// Runs one change on a world and gives its files after it and the problems found.
   static func edit(_ request: JsonObject) throws -> Json
   {
      let world = try World.open(request.text("path") ?? "")

      switch request.text("part")
      {
         case "locations":
            try change_locations(world, request)

         case "rules":
            try world.file.edit("change") { try change_rules(world.file.data, request) }

         case "ground":
            try world.file.edit("change") { try change_ground(world.file.data, request) }

         case "doors":
            try world.file.edit("change") { try change_doors(world.file.data, request) }

         case "field":
            try change_field(world, request)

         case "events":
            try change_events(world, request)

         case "objects":
            let map = try world.map(request.text("map") ?? "")
            try map.edit("change") { try change_objects(map.data, request) }

         case "encounters":
            try change_encounters(world, request)

         case "regions":
            try change_regions(world, request)

         default:
            throw DocumentError("unknown part")
      }

      let maps = try world.map_names.map { Json.string(PlainJson.format(.object(try world.map($0).data))) }
      let (shown, problems) = try state(world, request)
      return [.string(PlainJson.format(.object(world.file.data))), .array(JsonArray(maps)), .strings(shown),
              .strings(problems)]
   }

   /// What the lists of a part show, and its problems.
   private static func state(_ world: World, _ request: JsonObject) throws -> ([String], [String])
   {
      let data = world.file.data
      let engine = request.text("engine") ?? ""

      if request.text("part") == "rules"
      {
         let levels = LevelEdits.rows(data).map {
            "\($0.name) \($0.meets.text ?? JsonText.repr($0.meets)) \($0.met) \($0.on_arrive) \($0.priority)"
         }
         let modes = ModeEdits.rows(data).map {
            "\($0.name) \($0.walk) \($0.run) \($0.can_run) \($0.first_animation) " +
               "\($0.passable.map { "\($0.count)" } ?? "every") \($0.enters.joined(separator: ",")) \($0.dismount) " +
               "\($0.turn_frames) \($0.bumps) \($0.keeps_moving)"
         }
         return (levels + modes, [LevelEdits.problem(data)].compactMap { $0 })
      }

      if request.text("part") == "ground"
      {
         let behaviors = BehaviorEdits.rows(data).map {
            "\($0.name) \($0.is_solid) \($0.passable?.joined(separator: ",") ?? "every") \($0.kind) " +
               "\($0.direction ?? "-") \($0.walls.joined(separator: ","))"
         }
         let scripts = WorldScripts(world) { engine }
         return (behaviors, InteractionEdits.problems(data, scripts.names))
      }

      if request.text("part") == "doors"
      {
         let sprites = request.objects("sprites").map {
            DrawOrderEdits.Sprite(name: $0.text("name") ?? "", bottom: $0.integer("bottom") ?? 0,
                                  elevation: $0.integer("elevation") ?? 0)
         }
         let ordered = try DrawOrderEdits.order(data, sprites)
         return (DoorBindingEdits.door_keys(world) + ordered.map { "\($0.name) \($0.key)" }, [])
      }

      if request.text("part") == "events"
      {
         let scripts = WorldScripts(world) { engine }
         let events = try world.map_names.flatMap { name in
            EventEdits.rows(try world.map(name).data).map { EventEdits.describe($0.kind, $0.event) }
         }
         let problems = EventEdits.problems(world, error: EventCheck(world, scripts).error(),
                                            waiting: scripts.names.waiting, maps: world.map_names)
         return (events, problems)
      }

      if request.text("part") == "objects"
      {
         let scripts = WorldScripts(world) { engine }
         let objects = try world.map_names.flatMap { name in
            ObjectEdits.rows(try world.map(name).data).flatMap { row in
               [ObjectWords.describe(row.object)] +
                  ObjectEdits.pages(row.object).compactMap(\.object).map(ObjectWords.describe(page:)) +
                  ObjectEdits.sight_cells(row.object).map { "\($0.x),\($0.y)" }
            }
         }
         let problems = ObjectWords.problems(world, error: EventCheck(world, scripts).error(),
                                             sprites: ObjectWords.sprites(world), maps: world.map_names)
         return (objects, problems)
      }

      if request.text("part") == "field"
      {
         let followed = request["save"].flag == true ? try world.save_all() : []
         return (try field_lines(world) + followed, [FieldEdits.problem(data)].compactMap { $0 })
      }

      if request.text("part") == "encounters"
      {
         return try encounter_state(world)
      }

      if request.text("part") == "regions"
      {
         return (try region_lines(world), [])
      }

      let locations = LocationEdits.locations(data)
      let shown = locations.entries.map { LocationEdits.describe(location: $1) } +
                  LocationEdits.styles(data).entries.map { LocationEdits.describe(style: $1) } +
                  locations.keys.flatMap {
                     (LocationEdits.sequences(data, $0)?.items ?? []).map(LocationEdits.describe(entry:))
                  }
      return (shown, LocationEdits.problems(world) { try EngineFolder.default_page(engine) })
   }

   /// The worlds tree with each level's rules, then the rules each map gets or why there are none.
   private static func region_lines(_ world: World) throws -> [String]
   {
      let data = world.file.data

      func words(_ rows: [RegionEdits.Row]) -> [String]
      {
         return rows.map { "\($0.group).\($0.key) = \($0.value ?? "none") (\($0.source))" }
      }

      func lines(_ nodes: [MapNode]) throws -> [String]
      {
         return try nodes.flatMap { node in
            let rules = try node.level.map { words(try RegionEdits.rows(data, $0, node.name)) } ?? []
            return ["\(node.level?.rawValue ?? "map") \(node.name)"] + rules + (try lines(node.children))
         }
      }

      var found = try lines(RegionEdits.tree(data, map_names: world.map_names))

      do
      {
         if try world.tree() != nil
         {
            found += try world.map_names.flatMap { words(try RegionEdits.rows(world, map: $0)) }
         }
      }
      catch
      {
         found.append((error as? ManifestError)?.message ?? "\(error)")
      }

      return found
   }

   private static func change_regions(_ world: World, _ request: JsonObject) throws
   {
      let kind = TreeLevel.Kind(rawValue: request.text("kind") ?? "") ?? .world
      let (name, new) = (request.text("name") ?? "", request.text("new"))
      let (key, map_name) = (request.text("key") ?? "", request.text("map") ?? "")

      if request.text("do") == "map rule"
      {
         let map = try world.map(map_name)
         return try map.edit("change") { try RegionEdits.set_map_rule(map.data, key, request["value"]) }
      }

      if request.text("do") == "new map"
      {
         try world.add_map(map_name, tilesets: [], group: [], subregion: new)
         return
      }

      try world.file.edit("change")
      {
         let data = world.file.data

         switch request.text("do")
         {
            case "add":
               try RegionEdits.add(data, kind, name, in: new)

            case "rename":
               try RegionEdits.rename(data, kind, name, to: new ?? "")

            case "remove":
               try RegionEdits.remove(data, kind, name)

            case "move":
               try RegionEdits.move(data, map: map_name, to: name)

            case "rule":
               try RegionEdits.set_rule(data, kind, name, key, request["value"])

            case "label":
               try RegionEdits.set_label(data, kind, name, new)

            case "repeat":
               RegionEdits.set_duplicates_allowed(data, request["value"].flag == true)

            case "build":
               try RegionEdits.build_from_groups(data, name: new)

            default:
               throw DocumentError("unknown change")
         }
      }
   }

   /// What the Encounters tab and the marks on the map show, and the problems.
   private static func encounter_state(_ world: World) throws -> ([String], [String])
   {
      let own = try world.map_names.compactMap { name in try EncounterEdits.file(world, of: name).map { (name, $0) } }
      let files = own + (try EncounterEdits.shared_file(world).map { [("None", $0)] } ?? [])
      var rows: [String] = []

      for (name, file) in files
      {
         rows.append("\(name) \(PlainJson.format(.object(file.data)))")

         for table in EncounterEdits.tables(file.data)
         {
            let (rate, entries) = EncounterEdits.resolved(world, table)
            rows.append("\(EncounterEdits.describe(rate: rate)) \(EncounterEdits.label(table))")
            rows += zip(entries, EncounterEdits.shares(entries, ["night"])).map { entry, share in
               "\(String(format: "%.4f", share)) \(EncounterEdits.text(modifiers: entry["modifiers"]))"
            }
         }
      }

      for name in world.map_names
      {
         let cells = EncounterEdits.cells(try world.map(name).data)
         rows += cells.sorted { $0.key < $1.key }.map { slot, cells in
            "\(slot): [\(cells.map { "(\($0.x), \($0.y))" }.joined(separator: ", "))]"
         } + [0, 1, 3].map { EncounterEdits.describe(world, name, slot: $0) }
      }

      for text in ["rain x0, night x2.5", "night*2", "swarm x1/2 , ", "night", "", "a b x50%"]
      {
         do
         {
            rows.append("\(text): \(EncounterEdits.text(modifiers: try EncounterEdits.modifiers(from: text)))")
         }
         catch
         {
            rows.append("\(text): \(words(for: error))")
         }
      }

      do
      {
         let (names, highest) = try EncounterEdits.species(world)
         rows.append("\(JsonText.repr(.strings(names))) \(highest)")
      }
      catch
      {
         rows.append(words(for: error))
      }

      let error = EncounterEdits.error(world, map: nil).map { ["error: \($0)"] } ?? []
      return (rows, error + world.map_names.flatMap { EncounterEdits.problems(world, map: $0) })
   }

   private static func change_encounters(_ world: World, _ request: JsonObject) throws
   {
      let data = world.file.data
      let kind = EncounterEdits.Named(rawValue: request.text("kind") ?? "") ?? .method
      let (name, new, index) = (request.text("name") ?? "", request.text("new") ?? "", request.integer("index") ?? 0)
      let (value, slot, entry) = (request["value"], request.integer("slot") ?? 0, request.integer("entry") ?? 0)
      let fields = request.child("fields") ?? JsonObject()

      switch request.text("do")
      {
         case "add method":
            return try world.file.edit("change") { try EncounterEdits.add_method(data, name, trigger: new) }

         case "set method":
            return try world.file.edit("change")
            {
               try EncounterEdits.set_method(data, name, trigger: new, vehicles: request.array("names")?.texts)
            }

         case "add condition":
            return try world.file.edit("change") { try EncounterEdits.add_condition(data, name) }

         case "rename":
            return try EncounterEdits.rename(world, kind, name, to: new)

         case "remove":
            return try EncounterEdits.remove(world, kind, name)

         default:
            break
      }

      let file = try request.text("map").map { try EncounterEdits.file_or_new(world, of: $0) }
                 ?? EncounterEdits.shared_file_or_new(world)

      try file.edit("change")
      {
         let tables = file.data

         switch request.text("do")
         {
            case "add table":
               try EncounterEdits.add_table(tables, slot: slot, method: name, rate: value,
                                            label: request.text("label") ?? "", shared: request.text("new"))

            case "add shared":
               try EncounterEdits.add_shared(tables, name, rate: value)

            case "remove table":
               try EncounterEdits.remove_table(tables, index)

            case "set table":
               try EncounterEdits.set_table(tables, index, slot: slot, method: name, label: request.text("label"))

            case "rate":
               try EncounterEdits.set_table(tables, index, rate: value)

            case "link":
               try EncounterEdits.link(tables, index, new)

            case "unlink":
               try EncounterEdits.unlink(world, tables, index)

            case "add entry":
               try EncounterEdits.add_entry(tables, index, species: name, levels: request["levels"], weight: value, fields)

            case "set entry":
               try EncounterEdits.set_entry(tables, index, entry, fields)

            case "remove entry":
               try EncounterEdits.remove_entry(tables, index, entry)

            case "move entry":
               try EncounterEdits.move_entry(tables, index, entry, by: request.integer("delta") ?? 0)

            default:
               throw DocumentError("unknown change")
         }
      }
   }

   private static func change_doors(_ data: JsonObject, _ request: JsonObject) throws
   {
      let index = request.integer("index") ?? 0

      switch request.text("do")
      {
         case "bind":
            try DoorBindingEdits.add(data, request.texts("names"))

         case "rebind":
            try DoorBindingEdits.set(data, index, request.texts("names"))

         case "unbind":
            try DoorBindingEdits.remove(data, index)

         case "order":
            try DrawOrderEdits.set(data, request.text("key") ?? "", request["value"])

         case "base":
            try DrawOrderEdits.set_base(data, index, request.integer("value") ?? 0)

         default:
            throw DocumentError("unknown change")
      }
   }

   /// What the Field tab shows, a line each.
   private static func field_lines(_ world: World) throws -> [String]
   {
      let data = world.file.data
      let listed = { (names: [String]) in names.isEmpty ? "none" : names.joined(separator: ", ") }
      let names = { (key: String) in listed(FieldEdits.names(data, key)) }

      let levels = FieldEdits.levels(data).enumerated().map { "\($0 + 1): lit \($1.lit) brightness \($1.brightness)" }
      let fades = FieldEdits.fades(data).enumerated().map { index, rule in
         let side = { (key: String) in rule.get(key, missing: "any").words }
         let color = { (key: String) in rule.get(key, missing: "black").words }
         return "fade rule \(index + 1): \(side("from")) -> \(side("to")), out \(color("out")), in \(color("in"))"
      }
      let flights = FieldEdits.flights(data).map { point in
         let facing = Direction.allCases.first { $0.number == point.facing }?.rawValue ?? ""
         return "flight point \(point.name) (\(point.label)): \(point.map) \(point.cell.x),\(point.cell.y) facing \(facing)"
      }
      let maps = try world.map_names.compactMap { name -> String? in
         let map = try world.map(name).data
         let (darkness, tags, kind) = (FieldEdits.darkness(map), FieldEdits.tags(map), FieldEdits.kind(map))
         let is_escape = FieldEdits.is_escape_point(map)
         return darkness == 0 && tags.isEmpty && kind == nil && !is_escape ? nil :
            "map \(name): darkness \(darkness), tags \(listed(tags))\(is_escape ? ", escape point" : "")" +
            (kind.map { ", kind \($0)" } ?? "")
      }

      return ["object kinds: \(names(FieldEdits.OBJECT_KINDS))", "map tags: \(names(FieldEdits.MAP_TAGS))",
              "darkness levels\(data.has(FieldEdits.LEVELS) ? "" : " (defaults)"): \(listed(levels))",
              "map kinds: \(names(FieldEdits.MAP_KINDS))"] + fades + flights + maps
   }

   private static func change_field(_ world: World, _ request: JsonObject) throws
   {
      let data = world.file.data
      let (key, name, new) = (request.text("key") ?? "", request.text("name") ?? "", request.text("new"))
      let (index, value) = (request.integer("index") ?? 0, request.integer("value") ?? 0)
      let change = { (work: () throws -> Void) in try world.file.edit("change", work) }

      let change_map = { (work: (JsonObject) throws -> Void) in
         let map = try world.map(request.text("map") ?? "")
         try map.edit("change") { try work(map.data) }
      }

      switch request.text("do")
      {
         case "add name":
            try change { try FieldEdits.add(data, key, name) }

         case "remove name":
            try change { try FieldEdits.remove(world, key, name) }

         case "rename":
            try FieldEdits.rename(world, key, name, to: new ?? "")

         case "darkness":
            try change_map { try FieldEdits.set_darkness($0, data, value) }

         case "tags":
            try change_map { try FieldEdits.set_tags($0, data, request.texts("names")) }

         case "escape":
            try change_map { try FieldEdits.set_escape_point($0, data, value != 0) }

         case "map kind":
            try change_map { try FieldEdits.set_kind($0, data, new) }

         case "add level":
            try change { try FieldEdits.add_level(data, lit: index, brightness: value) }

         case "set level":
            try change { try FieldEdits.set_level(data, index, key, value) }

         case "remove level":
            try change { try FieldEdits.remove_level(world) }

         case "add fade":
            try change { try FieldEdits.add_fade(data) }

         case "set fade":
            try change { try FieldEdits.set_fade(data, index, key, new) }

         case "remove fade":
            try change { try FieldEdits.remove_fade(data, index) }

         case "move fade":
            try change { _ = try FieldEdits.move_fade(data, index, by: value) }

         case "add flight":
            try change { try FieldEdits.add_flight(data, name, map: request.text("map") ?? "", Cell(index, value)) }

         case "set flight":
            try change { try FieldEdits.set_flight(data, name, key, request["value"]) }

         case "remove flight":
            try change { try FieldEdits.remove_flight(data, name) }

         default:
            throw DocumentError("unknown change")
      }
   }

   private static func change_events(_ world: World, _ request: JsonObject) throws
   {
      let data = world.file.data
      let (map_name, index) = (request.text("map") ?? "", request.integer("index") ?? 0)
      let map = try world.map(map_name)
      let cell = Cell(request.integer("x") ?? 0, request.integer("y") ?? 0)
      let fields = request.child("fields") ?? JsonObject()

      guard let kind = MapEventKind(rawValue: request.text("kind") ?? "") else
      {
         throw DocumentError("unknown kind")
      }

      switch request.text("do")
      {
         case "add":
            try map.edit("change") { try EventEdits.add(map.data, kind, at: cell, fields) }

         case "set":
            try map.edit("change") { try EventEdits.set(map.data, kind, index, fields) }

         case "move":
            try map.edit("change") { try EventEdits.move(map.data, kind, index, to: cell) }

         case "remove":
            try map.edit("change") { try EventEdits.remove(world, map_name, kind, index) }

         case "area":
            try map.edit("change") { EventEdits.set_area(map.data, map_name, request.text("root")) }

         case "unpainted":
            try map.edit("change") { EventEdits.set_unpainted(map.data, index != 0) }

         case "add hook":
            try world.file.edit("change") { try EventEdits.add_hook(data, request.text("root") ?? "", period: index) }

         case "remove hook":
            try world.file.edit("change") { try EventEdits.remove_hook(data, request.text("root") ?? "") }

         default:
            throw DocumentError("unknown change")
      }
   }

   private static func change_objects(_ map: JsonObject, _ request: JsonObject) throws
   {
      let (index, page) = (request.integer("index") ?? 0, request.integer("page"))
      let fields = request.child("fields") ?? JsonObject()
      let cell = Cell(request.integer("x") ?? 0, request.integer("y") ?? 0)

      switch request.text("do")
      {
         case "add":
            try ObjectEdits.add(map, at: cell, name: request.text("name"), fields)

         case "set":
            try ObjectEdits.set(map, index, fields)

         case "rename":
            try ObjectEdits.rename(map, index, to: request.text("name") ?? "")

         case "move":
            try ObjectEdits.move(map, index, to: cell)

         case "remove":
            try ObjectEdits.remove(map, index)

         case "route":
            try ObjectEdits.set_route(map, index, page: page, request.text("text").map(ObjectEdits.steps),
                                      repeats: request["repeat"].flag, skips: request["skip"].flag)

         case "option":
            try ObjectEdits.set_option(map, index, page: page, request.text("name") ?? "", request["value"].flag)

         case "add page":
            try ObjectEdits.add_page(map, index, when: request.child("when") ?? JsonObject(), fields)

         case "set page":
            try ObjectEdits.set_page(map, index, page ?? 0, when: request.child("when"), fields)

         case "move page":
            try ObjectEdits.move_page(map, index, page ?? 0, to: cell.x)

         case "remove page":
            try ObjectEdits.remove_page(map, index, page ?? 0)

         case "view":
            try ObjectEdits.set_view(map, request.array("value")?.integers)

         case "stacked":
            ObjectEdits.set_stacked(map, request["value"] == true)

         default:
            throw DocumentError("unknown change")
      }
   }

   private static func change_ground(_ data: JsonObject, _ request: JsonObject) throws
   {
      let key = request.text("key") ?? ""
      let new = request.text("new")
      let index = request.integer("index") ?? 0
      let names = request["names"].is_null ? nil : request.texts("names")
      let rule = request.child("rule") ?? JsonObject()

      switch request.text("do")
      {
         case "add behavior":
            try BehaviorEdits.add(data, key)

         case "kind":
            try BehaviorEdits.set_kind(data, key, new ?? "", request.text("direction"))

         case "walls":
            try BehaviorEdits.set_walls(data, key, names ?? [])

         case "solid":
            try BehaviorEdits.set_solid(data, key, index != 0)

         case "passable":
            try BehaviorEdits.set_passable(data, key, names)

         case "add rule":
            try InteractionEdits.add(data, rule, at: request.integer("index"))

         case "set rule":
            try InteractionEdits.set(data, index, rule)

         case "remove rule":
            try InteractionEdits.remove(data, index)

         case "move rule":
            try InteractionEdits.move(data, index, by: request.integer("delta") ?? 0)

         default:
            throw DocumentError("unknown change")
      }
   }

   private static func change_rules(_ data: JsonObject, _ request: JsonObject) throws
   {
      let key = request.text("key") ?? ""
      let new = request.text("new") ?? ""
      let index = request.integer("index") ?? 0

      switch request.text("do")
      {
         case "level":
            try LevelEdits.set(data, index, key, request["value"])

         case "meets":
            try LevelEdits.set(data, index, "meets", LevelEdits.meets(new))

         case "rename level":
            try LevelEdits.rename(data, index, to: new)

         case "default levels":
            data.remove(LevelEdits.KEY)

         case "add mode":
            try ModeEdits.add(data, new)

         case "rename mode":
            try ModeEdits.rename(data, key, to: new)

         case "remove mode":
            try ModeEdits.remove(data, key)

         case "move mode":
            try ModeEdits.move(data, key, by: index)

         case "mode":
            try ModeEdits.set(data, key, new, request["value"])

         default:
            throw DocumentError("unknown change")
      }
   }

   private static func change_locations(_ world: World, _ request: JsonObject) throws
   {
      let key = request.text("key") ?? ""
      let new = request.text("new")
      let index = request.integer("index") ?? 0
      let when = request.texts("when")

      /// Runs a change of the world's manifest.
      func change(_ work: (JsonObject) throws -> Void) throws
      {
         try world.file.edit("change") { try work(world.file.data) }
      }

      switch request.text("do")
      {
         case "transition":
            try change { try LocationEdits.set_transition($0, new) }

         case "add style":
            try change { try LocationEdits.add_style($0, key, fields(request)) }

         case "set style":
            try change { try LocationEdits.set_style($0, key, fields(request)) }

         case "rename style":
            try change { try LocationEdits.rename_style($0, key, to: new ?? "") }

         case "remove style":
            try change { try LocationEdits.remove_style($0, key) }

         case "add":
            try change { try LocationEdits.add($0, key, name: request.text("name") ?? "", banner: new) }

         case "set name":
            try change { try LocationEdits.set_name($0, key, new ?? "") }

         case "set banner":
            try change { try LocationEdits.set_banner($0, key, new) }

         case "rename":
            try LocationEdits.rename(world, key, to: new ?? "")

         case "remove":
            try LocationEdits.remove(world, key)

         case "map":
            let map = try world.map(request.text("map") ?? "")
            try map.edit("change") { try LocationEdits.set_location(world.file.data, of: map.data, new) }

         case "preview":
            try change { try LocationEdits.set_preview($0, key, new) }

         case "add sequence":
            try change { try LocationEdits.add_sequence($0, key, new ?? "", when: when) }

         case "set sequence":
            try change {
               try LocationEdits.set_sequence($0, key, index, file: new, when: request.has("when") ? when : nil)
            }

         case "remove sequence":
            try change { try LocationEdits.remove_sequence($0, key, index) }

         default:
            throw DocumentError("unknown change")
      }
   }

   private static func fields(_ request: JsonObject) -> [(String, Json)]
   {
      return (request.child("fields") ?? JsonObject()).entries.map { ($0, $1) }
   }
}
