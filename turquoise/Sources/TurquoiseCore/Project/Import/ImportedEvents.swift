/// The events, objects and override sets of imported maps: those that still find what they name stay. Warps between
/// imported maps follow their new names and numbers.
struct ImportedEvents
{
   private typealias Need = (kind: WorldNameKind, name: Json)

   /// What scripts manifests declare.
   private enum WorldNameKind
   {
      case script
      case flag
      case variable
   }

   private static let OVERRIDE_SETS = "override_sets"
   private static let ROUTE_WORDS = ["set", "clear"]
   private static let FLAG_STEP_WORDS = 2
   private static let LACKING = "scripts, flags or variables this world lacks"

   private let world: World
   private let plan: WorldImport.Plan
   private let names: WorldScripts.Names

   init(_ task: WorldImport, _ plan: WorldImport.Plan)
   {
      world = task.world
      self.plan = plan
      names = WorldScripts(task.world) { task.engine }.names
   }

   /// Keeps what still works on each new map.
   /// - Returns: what was left out.
   func run(_ maps: OrderedMap<String, JsonObject>) -> [String]
   {
      var lines = follow_areas(maps)
      let events = keep_events(maps)
      lines += note("events", events, "they name maps not imported, or \(ImportedEvents.LACKING)")
      let objects = maps.values.map(keep_objects).reduce(0, +)
      lines += note("objects", objects, "they name \(ImportedEvents.LACKING)")
      let (sets, renamed) = keep_sets(maps)
      return lines + renamed + note("override sets", sets,
                                    "they persist through flags or variables this world's scripts manifest lacks")
   }

   private func note(_ what: String, _ count: Int, _ reason: String) -> [String]
   {
      return count == 0 ? [] : ["\(what): \(count) left out (\(names.problem ?? reason))"]
   }

   private func has(_ need: Need) -> Bool
   {
      guard names.problem == nil, let name = need.name.text else
      {
         return false
      }

      switch need.kind
      {
         case .script: return names.scripts.contains(name)
         case .flag: return names.flags.contains(name)
         case .variable: return names.variables.contains { $0.name == name }
      }
   }

   private func follow_areas(_ maps: OrderedMap<String, JsonObject>) -> [String]
   {
      var lines: [String] = []

      for (name, map) in maps.entries where map.has("area")
      {
         if let area = map.text("area").flatMap(plan.map)
         {
            map["area"] = .string(area)
         }
         else
         {
            lines.append("map \(name): its area \(JsonText.repr(map["area"])) was not imported; it is its own area now")
            map.remove("area")
         }
      }

      return lines
   }

   // -- events -------------------------------------------------------------------------------------------------------

   private static func warps(_ map: JsonObject) -> [JsonObject] { map.child("events")?.objects("warps") ?? [] }

   /// Which warps of each map stay: those landing on a warp that stays.
   private func kept_warps(_ maps: OrderedMap<String, JsonObject>) -> [String: [Bool]]
   {
      var kept = Dictionary(uniqueKeysWithValues: maps.entries.map { name, map in
         (name, ImportedEvents.warps(map).map { $0.text("to").flatMap(plan.map) != nil })
      })
      var has_changed = true

      while has_changed
      {
         has_changed = false

         for (name, map) in maps.entries
         {
            for (index, warp) in ImportedEvents.warps(map).enumerated() where kept[name]?[index] == true
            {
               let landings = warp.text("to").flatMap(plan.map).flatMap { kept[$0] } ?? []
               let number = warp.get("warp", missing: 0).whole ?? -1

               if !landings.indices.contains(number) || !landings[number]
               {
                  kept[name]?[index] = false
                  has_changed = true
               }
            }
         }
      }

      return kept
   }

   private func keep_events(_ maps: OrderedMap<String, JsonObject>) -> Int
   {
      let kept = kept_warps(maps)
      var dropped = 0

      for (name, map) in maps.entries
      {
         guard let events = map.child("events") else
         {
            continue
         }

         let warps = ImportedEvents.warps(map)
         let staying = zip(warps, kept[name] ?? []).filter(\.1).map(\.0)
         dropped += warps.count - staying.count
         events["warps"] = .array(JsonArray(staying.map { .object(followed($0, kept)) }))
         dropped += keep(events, "triggers", [("script", .script), ("var", .variable)])
         dropped += keep(events, "signs", [("script", .script), ("flag", .flag)])
         events.keys.filter { !events[$0].is_truthy }.forEach(events.remove)

         if events.count == 0
         {
            map.remove("events")
         }
      }

      return dropped
   }

   /// A warp with its landing's new map and number.
   private func followed(_ warp: JsonObject, _ kept: [String: [Bool]]) -> JsonObject
   {
      let made = warp.shallow_copy()
      let map = warp.text("to").flatMap(plan.map) ?? ""
      made["to"] = .string(map)
      made["warp"] = .int((kept[map] ?? []).prefix(warp.integer("warp") ?? 0).count { $0 })
      return made
   }

   private func keep(_ events: JsonObject, _ key: String, _ needs: [(key: String, kind: WorldNameKind)]) -> Int
   {
      let items = events.array(key)?.items ?? []
      let kept = items.filter { item in
         guard let event = item.object, names.problem == nil else
         {
            return false
         }

         return needs.allSatisfy { event[$0.key].is_null || has(($0.kind, event[$0.key])) }
      }

      events[key] = .array(JsonArray(kept))
      return items.count - kept.count
   }

   // -- objects ------------------------------------------------------------------------------------------------------

   /// Turns the overrides of older objects into pages: of those the first that holds counts, of pages the last.
   private static func convert_overrides(_ object: JsonObject)
   {
      let overrides = object.objects("overrides")
      object.remove("overrides")
      let pages = overrides.reversed().filter { $0.has("flag") }.map { given -> Json in
         let page = JsonObject([("when", ["flag": given["flag"]])])
         given.entries.filter { $0.0 != "flag" }.forEach { page[$0.0] = $0.1 }
         return .object(page)
      }

      if !pages.isEmpty
      {
         object["pages"] = .array(JsonArray((object.array("pages")?.items ?? []) + pages))
      }
   }

   private static func route_flags(_ holder: JsonObject) -> [Need]
   {
      return (holder.child("route")?.texts("steps") ?? []).compactMap { step in
         let words = step.split(whereSeparator: \.isWhitespace).map(String.init)
         return words.count == FLAG_STEP_WORDS && ROUTE_WORDS.contains(words[0]) ? (.flag, .string(words[1])) : nil
      }
   }

   private static func needs(_ object: JsonObject) -> [Need]
   {
      var needs: [Need] = [(.script, object["script"]), (.flag, object["flag"])] + route_flags(object)
      needs.append((.flag, object.child("spotter")?["until"] ?? nil))

      for page in object.objects("pages")
      {
         let when = page.child("when") ?? JsonObject()
         needs += [(.flag, when["flag"]), (.variable, when["var"]), (.script, page["script"])] + route_flags(page)
      }

      return needs.filter { !$0.name.is_null }
   }

   private func keep_objects(_ map: JsonObject) -> Int
   {
      guard !map["objects"].is_null else
      {
         return 0
      }

      guard let items = map.array("objects")?.items else
      {
         map.remove("objects")
         return 1
      }

      let kept = items.filter { item in
         guard let object = item.object else
         {
            return false
         }

         ImportedEvents.convert_overrides(object)
         return ImportedEvents.needs(object).allSatisfy(has)
      }

      map["objects"] = .array(JsonArray(kept))

      if kept.isEmpty
      {
         map.remove("objects")
      }

      return items.count - kept.count
   }

   // -- override sets ------------------------------------------------------------------------------------------------

   private static func need(_ set: JsonObject) -> Need?
   {
      return set.child("persist").map { $0.has("flag") ? (.flag, $0["flag"]) : (.variable, $0["var"]) }
   }

   private func keep_sets(_ maps: OrderedMap<String, JsonObject>) -> (dropped: Int, renamed: [String])
   {
      let sets = ImportedEvents.OVERRIDE_SETS
      var taken = Set(world.map_names.filter { maps[$0] == nil }.flatMap { name in
         ((try? world.map(name))?.data.objects(sets) ?? []).map { $0["name"].words }
      })
      var (dropped, renamed): (Int, [String]) = (0, [])

      for map in maps.values where map.array(sets) != nil
      {
         let given = map.objects(sets)
         let kept = given.filter { set in ImportedEvents.need(set).map(has) ?? true }
         dropped += given.count - kept.count

         for set in kept
         {
            let name = set["name"].words
            var (free, number) = (name, WorldImport.FIRST_NUMBER)

            while taken.contains(free)
            {
               free = "\(name)_\(number)"
               number += 1
            }

            if free != name
            {
               set["name"] = .string(free)
               renamed.append("override set \(name) is \(free) here (another map has \(name)); its scripts are not " +
                              "imported")
            }

            taken.insert(free)
         }

         map[sets] = .array(JsonArray(kept.map(Json.object)))

         if kept.isEmpty
         {
            map.remove(sets)
         }
      }

      return (dropped, renamed)
   }
}
