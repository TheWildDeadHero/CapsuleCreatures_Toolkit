@testable import TurquoiseCore

/// Door animations: their edits, their pictures and where a world has them.
enum DoorCalls
{
   /// Worlds opened for pictures, by path.
   private static var worlds: [String: World] = [:]

   private static func world(_ step: JsonObject) throws -> World
   {
      let path = step.text("world") ?? ""

      if let world = worlds[path]
      {
         return world
      }

      let world = try World.open(path)
      worlds[path] = world
      return world
   }

   private static func door(_ step: JsonObject, _ project: AssetProject) throws -> CompiledDoor
   {
      guard case .door(let door) = try ScreenGraphics.check(project, project.get(step.text("key") ?? "")) else
      {
         throw DocumentError("no door")
      }

      return door
   }

   private static func place(_ place: DoorPlaces.Place) -> Json
   {
      return [.int(place.cell.x), .int(place.cell.y), .string(place.door), .string(place.reason)]
   }

   static func shown(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let key = step.text("key") ?? ""

      switch name
      {
         case "door list":
            let sounds = DoorSounds(project)
            return .strings(project.assets(DoorEdits.KIND).flatMap { DoorEdits.describe(project, $0, sounds) })

         case "door timeline":
            let times = DoorEdits.timeline(try project.get(key), step.text("which") ?? "")
            return .array(JsonArray(times.map { $0.map(Json.int) ?? .string(DoorCompiler.CLOSED) }))

         case "door picture":
            return AssetEditCalls.digest(DoorPicture.alone(try door(step, project), step.integer("frame")))

         case "door on map":
            let map = try world(step).compiled_map(step.text("map") ?? "").value
            let cell = Cell(step.integer("x") ?? 0, step.integer("y") ?? 0)
            let door = try door(step, project)
            return map.map { AssetEditCalls.digest(DoorPicture.on($0, at: cell, door, step.integer("frame"))) } ?? .null

         case "door entry":
            let entry = try DoorEntry.parse(step.text("text") ?? "")
            return [entry, .string(DoorEntry.text(entry))]

         case "door entries":
            let door = try project.get(key)
            let (w, h) = DoorEdits.size(door)
            return .strings((0..<w * h * DoorEdits.layers(door)).flatMap { row in
               DoorEdits.SLOTS.indices.map { slot in
                  DoorEdits.entry(door, frame: step.integer("frame") ?? 0, cell: row / DoorEdits.layers(door),
                                  layer: row % DoorEdits.layers(door), slot: slot).map(DoorEntry.text) ?? "?"
               }
            })

         case "door cells":
            let places = try DoorPlaces.on(world(step), step.text("map") ?? "", step.text("key"))
            return .array(JsonArray(places.map(place)))

         case "door place":
            let found = try DoorPlaces.first(world(step), key, on: step.text("map"))
            return found.map { [.string($0.map), place($0.place)] } ?? .null

         case "door worlds":
            return .strings(GameFiles.worlds(for: project.document.path))

         default:
            return nil
      }
   }

   static func edit(_ name: String, _ step: JsonObject, _ project: AssetProject) throws -> Json?
   {
      let (key, number) = (step.text("key") ?? "", step.integer("value") ?? 0)
      let (w, h) = (step.integer("w") ?? 0, step.integer("h") ?? 0)

      switch name
      {
         case "add door": try DoorEdits.add(project, key, w: w, h: h, show: step.text("show") ?? DoorEdits.Show.TILES)
         case "door size": try DoorEdits.set_size(project, key, w: w, h: h)
         case "door layers": try DoorEdits.set_layers(project, key, number)
         case "door show": try DoorEdits.set_show(project, key, step.text("show") ?? "")
         case "door fields": try DoorEdits.set(project, key, step.child("fields")?.entries.map { ($0, $1) } ?? [])
         case "door steps": try DoorEdits.set_steps(project, key, step.text("which") ?? "", step["steps"])
         case "door sheet": try DoorEdits.set_sheet(project, key, from: step.text("path") ?? "")

         case "set door entry":
            try DoorEdits.set_entry(project, key, frame: step.integer("frame") ?? 0, cell: step.integer("cell") ?? 0,
                                    layer: step.integer("layer") ?? 0, slot: step.integer("slot") ?? 0, step["entry"])

         default:
            return nil
      }

      return .null
   }
}
