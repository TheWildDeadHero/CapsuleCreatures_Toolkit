import TurquoiseCore

/// The calls about a world's own sections. Requests hold the files they need, by path.
enum WorldCalls
{
   private static let WORLD_PATH = "/w/data/world.json"

   private static func sources(_ request: JsonObject) -> ManifestSources
   {
      let files = (request.child("files") ?? JsonObject()).entries.map { ($0, $1) }
      return ManifestSources(Dictionary(uniqueKeysWithValues: files))
   }

   /// Compiles one of a world's own sections.
   static func section(_ request: JsonObject) throws -> Json
   {
      let world = request.child("world") ?? JsonObject()
      let map_names = request.texts("map_names")

      switch request.text("section")
      {
         case "vehicles":
            return .array(JsonArray(try VehicleClass.read(world).map(vehicle)))

         case "behaviors":
            let behaviors = try Behavior.read(world, VehicleClass.read(world))
            return .array(JsonArray(behaviors.map { [.int($0.classes), .int($0.kind), .int($0.direction),
                                                     .string($0.name), .int($0.walls)] }))

         case "elevations":
            return .array(JsonArray(try Elevation.read(world).map { [.int($0.meets), .int($0.keeps ? 1 : 0),
                                                                     .int($0.priority), .string($0.name)] }))

         case "clock":
            return try WorldClock(world).map(clock) ?? .null

         case "start":
            let start = try WorldStart(world, map_names)
            return .integers([start.map, start.cell.x, start.cell.y, start.facing])

         case "map_groups":
            try MapGroups.check(world, map_names)
            return .null

         case "flight_points":
            let points = try FlightPoint.read(world, map_names)
            return .array(JsonArray(points.map { [.string($0.name), .string($0.label), .string($0.map),
                                                  .int($0.cell.x), .int($0.cell.y), .int($0.facing)] }))

         case "draw_order":
            return try DrawOrder(world).map { .integers($0.base + [$0.bias, $0.mask, $0.row_shift, $0.rows, $0.row_step,
                                                                   $0.add]) } ?? .null

         case "interactions":
            let vehicles = try VehicleClass.read(world)
            let rules = try Interaction.read(world, behaviors: Behavior.read(world, vehicles).map(\.name),
                                             classes: vehicles.map(\.name),
                                             EventCalls.names(request.child("names")))
            return .array(JsonArray(rules.map { .integers([$0.script, $0.flag, $0.behavior, $0.facing, $0.vehicle,
                                                           ($0.same_level ? 1 : 0) | ($0.after_actions ? 2 : 0)]) }))

         case "spotters":
            let rule = try SpotterRule(world, EventCalls.names(request.child("names")))
            return rule.map { .integers([$0.script, $0.positions, $0.order]) } ?? .null

         case "doors":
            let maps = (request.child("maps") ?? JsonObject()).entries.map {
               (name: $0, dictionary: $1.array?.texts ?? [])
            }
            let bindings = try DoorBinding.read(world, maps, [:])
            return .object(JsonObject(maps.map { name, _ in
               (name, .array(JsonArray((bindings[name] ?? []).map { .integers([Int($0.key), $0.metatile ?? -1]) })))
            }))

         case "plots":
            let objects = (request.child("objects") ?? JsonObject()).entries.map { ($0, $1.array?.texts ?? []) }
            let items = request["items"].is_null ? nil : request.texts("items")
            return try Plots(world, map_names, objects: Dictionary(uniqueKeysWithValues: objects),
                             items: { items }).map(plots) ?? .null

         case let name:
            throw DocumentError("unknown section \(name ?? "")")
      }
   }

   private static func vehicle(_ vehicle: VehicleClass) -> Json
   {
      return [.string(vehicle.name), .int(vehicle.walk), .int(vehicle.run), .bool(vehicle.can_run),
              .int(vehicle.first_animation), vehicle.passable.map { .strings($0) } ?? .null, .bool(vehicle.dismount),
              .int(vehicle.turn_frames), .bool(vehicle.bumps), .bool(vehicle.keeps_moving)]
   }

   private static func clock(_ clock: WorldClock) -> Json
   {
      return [.integers(clock.periods), .int(clock.start_hour), .int(clock.start_weekday), .int(clock.cooldown),
              .int(clock.max_wait), .strings(clock.seasons), .int(clock.mode), .int(clock.length_days)]
   }

   private static func plots(_ plots: Plots) -> Json
   {
      let kinds = plots.kinds.map { Json.integers([$0.stages, $0.water ? 1 : 0, $0.ripe_hours, $0.regrow,
                                                   $0.replant ? 1 : 0, Int($0.sprite)]) }
      let crops = plots.crops.map { Json.integers([$0.item, $0.kind, $0.stage_hours, $0.least, $0.most,
                                                   Int($0.sprite)]) }
      let places = plots.places.map { Json.integers([$0.map, $0.object, $0.kind, $0.start]) }
      return [.bool(plots.storage == 0), .array(JsonArray(kinds)), .array(JsonArray(crops)),
              .array(JsonArray(places)), .strings(plots.places.map(\.name)), .strings(plots.crops.map(\.id))]
   }

   /// Compiles a sequence.
   static func sequence(_ request: JsonObject) throws -> Json
   {
      let made = try SequenceCompiler(request["sequence"], page: CodePage(request.child("page") ?? JsonObject(), "page"))
      let commands = made.commands.map { Json.integers([$0.operation, $0.a, $0.b, $0.c]) }
      let stages = made.stages.map {
         Json.integers([$0.first_track, $0.track_count, $0.flags, $0.skip, $0.timeout] + $0.targets +
                       [$0.first_combo, $0.combo_count, $0.fast_keys, $0.fast_speed, $0.fast_condition])
      }
      let combos = made.combos.map { Json.integers([$0.held, $0.pressed, $0.target, $0.condition]) }
      return [.array(JsonArray(commands)), .integers(made.tracks), .array(JsonArray(stages)),
              .array(JsonArray(combos)), .int(made.start), .strings(made.warnings)]
   }

   /// Compiles a world's locations; files it reads besides sequences are real ones.
   static func locations(_ request: JsonObject) throws -> Json
   {
      let maps = (request.child("maps") ?? JsonObject()).entries.map { (name: $0, map: $1.object ?? JsonObject()) }
      let page = try CodePage(request.child("page") ?? JsonObject(), "page")
      let widths = (request.child("field") ?? JsonObject()).entries.map { ($0, $1.integer ?? 0) }
      let field = request["field"].is_null ? nil :
         FieldText(page: page, placeholders: try TextFormat.field_placeholders(widths.map(\.0)),
                   widths: Dictionary(uniqueKeysWithValues: widths))
      let made = try LocationCompiler(request.child("world") ?? JsonObject(), folder: request.text("folder") ?? "",
                                      maps: maps, conditions: request.texts("conditions"), page: page, field: field,
                                      sources(request))
      let styles = made.styles.map { style -> Json in
         [.string(style.name), .integers((style.tiles ?? []).flatMap { $0 }), .integers(style.palette),
          .int(style.frames), .int(style.slide)]
      }
      let locations = made.locations.map { place -> Json in
         [.string(place.name), .integers(place.codes), .int(place.banner), .int(place.first_visit_only ? 1 : 0),
          .int(place.first_preview), .int(place.preview_count)]
      }
      return [.array(JsonArray(styles)), .array(JsonArray(locations)), .integers(made.previews),
              .object(JsonObject(made.location_of.map { ($0, .int($1)) })), .int(made.transition)]
   }

   /// Compiles a world's encounters.
   static func encounters(_ request: JsonObject) throws -> Json
   {
      let world = request.child("world") ?? JsonObject()
      let maps = (request.child("maps") ?? JsonObject()).entries.map { (name: $0, path: $1.text ?? "") }
      let found = try EncounterCompiler.compile(world, world_path: WORLD_PATH, classes: request.texts("classes"),
                                                maps: maps, sources(request))
      let methods = found.methods.map { method -> Json in
         [.string(method.name), .int(method.trigger), .int(method.vehicles)]
      }
      let tables = found.tables.map { table -> Json in
         [.int(table.rate_n), .int(table.rate_m), .array(JsonArray(table.entries.map(entry)))]
      }
      let uses = found.uses.map { name, uses -> (String, Json) in
         (name, .array(JsonArray(uses.map { .integers([$0.slot, $0.method, $0.table]) })))
      }
      return [.array(JsonArray(methods)), .strings(found.conditions), .array(JsonArray(tables)),
              .object(JsonObject(uses)), .strings(found.species), .strings(found.shared)]
   }

   private static func entry(_ entry: EncounterCompiler.Entry) -> Json
   {
      let modifiers = entry.modifiers.map { Json.integers([$0.condition, $0.factor]) }
      return [.int(entry.species), .int(entry.lowest), .int(entry.highest), .int(entry.weight), .int(entry.requires),
              .int(entry.excludes), .array(JsonArray(modifiers))]
   }
}
