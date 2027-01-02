/// Brings maps and tilesets of another world into an open one, with what they need: tilesets, images, behaviors, map
/// tags, object kinds, encounters, events, objects and locations.
///
/// A name the world has already gets a number, unless both name the same tileset, which is then shared. The world's own
/// definitions win. The files are new and unsaved; what the world itself gains is one undo step.
struct WorldImport
{
   /// What an import would do.
   struct Plan
   {
      /// The new names of the maps and the tilesets, by their names in the other world.
      var maps: [(old: String, new: String)] = []
      var tilesets: [Imported] = []

      /// Names the world lacks.
      var behaviors: [String] = []
      var modes: [String] = []
      var tags: [String] = []
      var kinds: [String] = []

      /// What the user should know.
      var notes: [String] = []

      /// A map's new name, or nil when it isn't imported.
      func map(_ name: String) -> String? { maps.first { $0.old == name }?.new }

      fileprivate func tileset(_ name: String) -> String { tilesets.first { $0.old == name }?.new ?? name }
   }

   /// A tileset the maps need.
   struct Imported
   {
      let old: String
      let new: String

      /// Whether the world has the same one already.
      let is_shared: Bool
   }

   private static let MAX_BEHAVIORS = 256

   /// The number the first copy of a name gets.
   static let FIRST_NUMBER = 2

   /// Where a new world's start goes on a map without a free cell.
   private static let FALLBACK_START = Cell(3, 3)

   private static let COORDINATES = 2
   private static let SHEET_FOLDER = "sheets"
   private static let BEHAVIORS = "behaviors"

   let world: World
   let source: World
   let engine: String

   init(into world: World, from source: World, engine: String)
   {
      self.world = world
      self.source = source
      self.engine = engine
   }

   // -- planning -----------------------------------------------------------------------------------------------------

   /// The first name nothing in the world uses.
   private func free_name(_ name: String, _ taken: Set<String>, _ folder: String) -> String
   {
      var (made, number) = (name, WorldImport.FIRST_NUMBER)

      while taken.contains(made) || Files.exists(world.resolve("\(folder)/\(made).json"))
      {
         made = "\(name)_\(number)"
         number += 1
      }

      return made
   }

   /// Whether two tilesets have the same content and the same pictures, whatever their files are called.
   private static func are_same(_ a: Document, _ b: Document) -> Bool
   {
      let (first, second) = (content(a), content(b))
      return first.data == second.data && first.images.elementsEqual(second.images) { $0?.w == $1?.w && $0?.h == $1?.h
                                                                                     && $0?.rgba == $1?.rgba }
   }

   private static func content(_ tileset: Document) -> (data: JsonObject, images: [PixelImage?])
   {
      let data = tileset.data.copy()
      data.remove("id")
      data.remove("editor")
      var images: [PixelImage?] = []

      for sheet in data.objects("sheets") where sheet.has("image")
      {
         images.append(sheet.text("image").flatMap { DocumentImages.read(tileset, $0) })
         sheet["image"] = nil
      }

      return (data, images)
   }

   /// The tilesets to bring: those asked for, then those the maps draw from.
   private func needed_tilesets(_ asked: [String], _ maps: [JsonObject]) -> [String]
   {
      var needed = asked

      for map in maps
      {
         needed += MapDictionary.tilesets(map, world_tilesets: source.tileset_names)
         needed += map.texts("metatiles").map(MapDictionary.tileset).filter(source.tileset_names.contains)
      }

      return needed.distinct()
   }

   private static func definitions(_ world: World) -> [String: JsonObject]
   {
      return Dictionary(world.file.data.objects(BEHAVIORS).map { ($0["name"].words, $0) },
                        uniquingKeysWith: { $1 })
   }

   private static func levels(_ world: World) -> [[Int]]?
   {
      return (try? Elevation.read(world.file.data))?.map { [$0.meets, $0.keeps ? 1 : 0, $0.priority] }
   }

   /// Works out what an import would do, without changing anything.
   func plan(maps: [String], tilesets: [String]) throws -> Plan
   {
      guard Files.real_path(source.file.path) != Files.real_path(world.file.path) else
      {
         throw DocumentError("that is the world already open")
      }

      let unknown = maps.filter { !source.map_names.contains($0) } +
         tilesets.filter { !source.tileset_names.contains($0) }

      if let first = unknown.first
      {
         throw DocumentError("the source world has no map or tileset \(JsonText.repr(first))")
      }

      var plan = Plan()
      let files = try maps.map { try source.map($0).data }
      try plan_tilesets(&plan, needed_tilesets(tilesets, files))
      plan_maps(&plan, maps)
      try plan_behaviors(&plan, files)
      plan_names(&plan, files)

      if !maps.isEmpty, WorldImport.levels(source) != WorldImport.levels(world)
      {
         plan.notes.append("elevation levels differ between the worlds (meets, on arrive or priority); this world's " +
                           "are kept")
      }

      return plan
   }

   private func plan_tilesets(_ plan: inout Plan, _ needed: [String]) throws
   {
      var taken = Set(world.tileset_names)

      for name in needed
      {
         let is_known = world.tileset_names.contains(name)

         if is_known, try WorldImport.are_same(world.tileset(name), source.tileset(name))
         {
            plan.tilesets.append(Imported(old: name, new: name, is_shared: true))
            plan.notes.append("tileset \(name): the world already has the same one; reused")
            continue
         }

         let new = free_name(name, taken, "tilesets")

         if is_known
         {
            plan.notes.append("tileset \(name): the world has a different \(JsonText.repr(name)); imported as " +
                              JsonText.repr(new))
         }

         taken.insert(new)
         plan.tilesets.append(Imported(old: name, new: new, is_shared: false))
      }
   }

   private func plan_maps(_ plan: inout Plan, _ maps: [String])
   {
      var taken = Set(world.map_names)

      for name in maps where plan.map(name) == nil
      {
         let new = free_name(name, taken, "maps")

         if new != name
         {
            plan.notes.append("map \(name): the world already has a map \(JsonText.repr(name)); imported as " +
                              JsonText.repr(new))
         }

         taken.insert(new)
         plan.maps.append((name, new))
      }
   }

   private func plan_behaviors(_ plan: inout Plan, _ maps: [JsonObject]) throws
   {
      let (theirs, ours) = (WorldImport.definitions(source), WorldImport.definitions(world))
      let modes = ModeEdits.names(world.file.data)
      let used = maps.flatMap { MapDictionary.behaviors($0, source.behavior_names) }.distinct()

      for name in used
      {
         let theirs = theirs[name] ?? JsonObject([("name", .string(name))])

         if let ours = ours[name]
         {
            if ours != theirs
            {
               plan.notes.append("behavior \(name): kept this world's definition (the source's differs)")
            }

            continue
         }

         plan.behaviors.append(name)
         plan.modes += theirs.texts("passable").filter { !modes.contains($0) && !plan.modes.contains($0) }.distinct()
      }

      guard modes.count + plan.modes.count <= VehicleClass.MAX_CLASSES else
      {
         throw DocumentError("the world would need \(modes.count + plan.modes.count) vehicle classes; at most " +
                             "\(VehicleClass.MAX_CLASSES)")
      }

      guard world.behavior_names.count + plan.behaviors.count <= WorldImport.MAX_BEHAVIORS else
      {
         throw DocumentError("the world would have more than \(WorldImport.MAX_BEHAVIORS) behaviors")
      }
   }

   private func plan_names(_ plan: inout Plan, _ maps: [JsonObject])
   {
      let tags = (try? WorldRules.map_tags(world.file.data)) ?? []
      let kinds = (try? WorldRules.object_kinds(world.file.data)) ?? []
      plan.tags = maps.flatMap { $0.texts("tags") }.distinct().filter { !tags.contains($0) }
      plan.kinds = maps.flatMap { $0.objects("objects") }.compactMap { $0.text("kind") }.distinct()
         .filter { !kinds.contains($0) }
   }

   // -- importing ----------------------------------------------------------------------------------------------------

   private struct NewTileset
   {
      let name: String
      let data: JsonObject

      /// The sheets with a picture, and the name its file had.
      var images: [(sheet: JsonObject, stem: String, image: PixelImage)] = []
   }

   private func copied_tilesets(_ plan: Plan) throws -> [NewTileset]
   {
      return try plan.tilesets.filter { !$0.is_shared }.map { tileset in
         let origin = try source.tileset(tileset.old)
         let data = origin.data.copy()
         data["id"] = .string(tileset.new)
         var made = NewTileset(name: tileset.new, data: data)

         for sheet in data.objects("sheets") where sheet.has("image")
         {
            let file = sheet["image"].words

            guard let image = DocumentImages.read(origin, file) else
            {
               throw DocumentError("tileset \(tileset.old): cannot read the sheet image \(file)")
            }

            sheet.remove("image")
            made.images.append((sheet, PlainPath.stem(file), image))
         }

         return made
      }
   }

   private func copied_maps(_ plan: Plan) throws -> OrderedMap<String, JsonObject>
   {
      return OrderedMap(try plan.maps.map { map in
         let data = try source.map(map.old).data.copy()
         data["id"] = .string(map.new)

         if !MapDictionary.uses_all(data)
         {
            data["metatiles"] = .strings(data.texts("metatiles").map { name in
               let tileset = MapDictionary.tileset(of: name)
               return plan.tileset(tileset) + name.dropFirst(tileset.count)
            })
         }

         if data.array("tilesets") != nil
         {
            data["tilesets"] = .strings(data.texts("tilesets").map(plan.tileset))
         }

         if !data["behaviors"].is_truthy
         {
            data["behaviors"] = .strings([source.behavior_names.first ?? MapFormat.DEFAULT_BEHAVIOR])
         }

         return (map.new, data)
      })
   }

   /// Imports maps and tilesets.
   /// - Returns: what was done.
   func run(maps: [String], tilesets: [String]) throws -> [String]
   {
      let plan = try plan(maps: maps, tilesets: tilesets)
      let new_tilesets = try copied_tilesets(plan)
      let new_maps = try copied_maps(plan)
      try world.file.edit("Import") { try add_to_world(plan, new_tilesets, new_maps) }

      for tileset in new_tilesets
      {
         let document = try world.adopt_tileset(tileset.name, tileset.data)

         for (sheet, stem, image) in tileset.images
         {
            let file = DocumentImages.unique_path(document, folder: WorldImport.SHEET_FOLDER, stem: stem)
            document.add_image(file, image)
            sheet["image"] = .string(file)
         }
      }

      var lines = try ImportedEncounters(self, plan).run(new_maps)
      lines += ImportedEvents(self, plan).run(new_maps)
      lines += try ImportedLocations(self).run(new_maps)
      try new_maps.entries.forEach { try world.adopt_map($0, $1) }
      return [WorldImport.summary(plan)] + plan.notes + lines
   }

   private func add_to_world(_ plan: Plan, _ tilesets: [NewTileset], _ maps: OrderedMap<String, JsonObject>) throws
   {
      let data = world.file.data
      add_modes(plan.modes)
      add_behaviors(plan.behaviors)

      for (key, names) in [(FieldEdits.MAP_TAGS, plan.tags), (FieldEdits.OBJECT_KINDS, plan.kinds)] where !names.isEmpty
      {
         data[key] = .array(JsonArray((data.array(key)?.items ?? []) + names.map(Json.string)))
      }

      tilesets.forEach { data.child_or_new("tilesets")[$0.name] = .string("tilesets/\($0.name).json") }
      maps.keys.forEach { data.child_or_new("maps")[$0] = .string("maps/\($0).json") }
      try plan.maps.forEach { try add_to_group(old: $0.old, new: $0.new) }

      if data.child("start") == nil, let (name, map) = maps.entries.first(where: { _ in true })
      {
         let cell = WorldImport.free_cell(map)
         data["start"] = ["map": .string(name), "x": .int(cell.x), "y": .int(cell.y), "facing": "down"]
      }
   }

   private func add_modes(_ names: [String])
   {
      guard !names.isEmpty else
      {
         return
      }

      let data = world.file.data
      let theirs = Dictionary(zip(ModeEdits.names(source.file.data),
                                  source.file.data.array(ModeEdits.KEY)?.items ?? []),
                              uniquingKeysWith: { $1 })
      let own = data[ModeEdits.KEY].is_truthy ? data.array(ModeEdits.KEY)?.items ?? []
                                              : ModeEdits.names(data).map(Json.string)
      data[ModeEdits.KEY] = .array(JsonArray(own + names.map { theirs[$0]?.copy() ?? .string($0) }))
   }

   private func add_behaviors(_ names: [String])
   {
      guard !names.isEmpty else
      {
         return
      }

      let data = world.file.data
      let theirs = WorldImport.definitions(source)

      if !data.has(WorldImport.BEHAVIORS)
      {
         data[WorldImport.BEHAVIORS] = [["name": .string(MapFormat.DEFAULT_BEHAVIOR)]]
      }

      data.array_or_new(WorldImport.BEHAVIORS).items += names.map { name in
         .object(theirs[name]?.copy() ?? JsonObject([("name", .string(name))]))
      }
   }

   /// Puts a map in the group it had, making the groups on the way.
   private func add_to_group(old: String, new: String) throws
   {
      guard let path = MapGroups.group(of: old, in: MapGroups.tree(source.file.data, map_names: source.map_names)),
            !path.isEmpty else
      {
         return
      }

      for depth in path.indices where !MapGroups.has(world.file.data, Array(path[...depth]))
      {
         try MapGroups.add(world.file.data, parent: Array(path[..<depth]), name: path[depth])
      }

      try MapGroups.move_map(world.file.data, name: new, to: path)
   }

   /// A painted cell the walker can stand on.
   private static func free_cell(_ map: JsonObject) -> Cell
   {
      for chunk in map.objects("chunks")
      {
         let at = chunk.array("at")?.integers ?? []

         for (y, row) in (chunk.array("cells")?.arrays ?? []).enumerated() where at.count == COORDINATES
         {
            for (x, cell) in row.items.enumerated()
            {
               if let cell = cell.integer, AttributeCell.get(cell, .collision) == 0
               {
                  return Cell(at[0] * MapFormat.CHUNK + x, at[1] * MapFormat.CHUNK + y)
               }
            }
         }
      }

      return FALLBACK_START
   }

   private static func summary(_ plan: Plan) -> String
   {
      func renamed(_ kind: String, _ old: String, _ new: String) -> String
      {
         return "\(kind) \(old)" + (new == old ? "" : " as \(new)")
      }

      let lists = [("behaviors", plan.behaviors), ("vehicle classes", plan.modes), ("map tags", plan.tags),
                   ("object kinds", plan.kinds)]
      let lines = plan.tilesets.filter { !$0.is_shared }.map { renamed("tileset", $0.old, $0.new) } +
         plan.maps.map { renamed("map", $0.old, $0.new) } +
         lists.filter { !$0.1.isEmpty }.map { "\($0.0) \($0.1.joined(separator: ", "))" }
      return "imported: " + (lines.isEmpty ? "nothing new" : lines.joined(separator: "; "))
   }
}
