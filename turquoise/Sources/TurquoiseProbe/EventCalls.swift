import TurquoiseCore

/// The calls about events and objects.
enum EventCalls
{
   /// Compiles a world's events, objects and step hooks.
   static func compile(_ request: JsonObject) throws -> Json
   {
      let world = request.child("world") ?? JsonObject()
      let maps = (request.child("maps") ?? JsonObject()).entries.map { (name: $0, map: $1.object ?? JsonObject()) }
      let compiled = try WorldEvents(world: world, maps: maps, names: names(request.child("names")))
      let answer = JsonObject()

      for (name, _) in maps
      {
         guard let events = compiled.events[name], let objects = compiled.objects[name] else
         {
            continue
         }

         let ranges = events.ranges.sorted { $0.key < $1.key }
         answer[name] = [.int(events.area), .array(JsonArray(events.events.map(record))),
                         .array(JsonArray(events.warps.map(warp))),
                         .array(JsonArray(ranges.map { .integers([$0.key, $0.value.first, $0.value.count]) })),
                         .array(JsonArray(objects.objects.map(object))), .array(JsonArray(objects.pages.map(page))),
                         .array(JsonArray(objects.routes.map { .integers($0.map(Int.init)) }))]
      }

      let hooks = compiled.hooks.map { hook -> Json in [.string(hook.name), .int(hook.period), .int(hook.phase)] }
      return [.object(answer), .array(JsonArray(hooks)), .int(compiled.self_bits)]
   }

   /// The names table a request carries, as the engine's script compiler made it.
   static func names(_ given: JsonObject?) -> WorldNames
   {
      var names = WorldNames()

      guard let given else
      {
         return names
      }

      names.scripts = ids(given.child("scripts"))
      names.flags = ids(given.child("flags"))
      names.source = given.text("source") ?? ""
      names.self_scripts = Set(given.texts("self_scripts"))
      names.waiting = Set(given.texts("waiting"))

      for (name, value) in (given.child("variables") ?? JsonObject()).entries
      {
         let numbers = value.array?.integers ?? []
         names.variables[name] = WorldNames.Variable(id: numbers[0], range: numbers[1]...numbers[2])
      }

      return names
   }

   private static func ids(_ given: JsonObject?) -> [String: Int]
   {
      return Dictionary(uniqueKeysWithValues: (given ?? JsonObject()).entries.map { ($0, $1.integer ?? 0) })
   }

   private static func record(_ event: EventRecord) -> Json
   {
      return .integers([event.local, event.kind.rawValue, event.elevation, event.direction, event.target,
                        event.condition, event.value])
   }

   private static func warp(_ warp: WarpTarget) -> Json
   {
      return .integers([warp.map, warp.cell.x, warp.cell.y, warp.transition, warp.number, warp.origin.x,
                        warp.origin.y])
   }

   private static func movement(_ movement: ObjectMovement) -> [Int]
   {
      return [movement.movement, movement.range, movement.route, movement.argument, movement.flags]
   }

   private static func object(_ object: ObjectRecord) -> Json
   {
      return .integers([Int(object.sprite), object.cell.x, object.cell.y, object.elevation, object.facing] +
                       movement(object.movement) +
                       [object.motion, object.options, object.trigger, object.script, object.flag, object.kind,
                        object.sight, object.until, object.is_pair ? 1 : 0, object.self_base, object.first_page,
                        object.page_count])
   }

   private static func page(_ page: ObjectPage) -> Json
   {
      return .integers([page.flag, page.variable, page.value, page.needs_equal ? 1 : 0, page.self_mask,
                        page.fields.rawValue, Int(page.sprite), page.script] + movement(page.movement) +
                       [page.facing, page.trigger, page.motion, page.options])
   }
}
