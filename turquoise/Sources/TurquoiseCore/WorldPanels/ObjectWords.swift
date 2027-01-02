import Foundation

/// Says what map objects and their pages are, and what is wrong with them.
enum ObjectWords
{
   /// The parts of an object about how it moves.
   /// - Parameter is_page: also says what is the default, as a page replaces the object's own.
   private static func motion(_ of: JsonObject, is_page: Bool) -> [String]
   {
      var parts: [String] = []

      for (key, normal) in [("speed", ObjectCompiler.DEFAULT_SPEED), ("frequency", ObjectCompiler.DEFAULT_FREQUENCY)]
         where of.has(key) && (is_page || of[key] != .int(normal))
      {
         parts.append("\(key) \(of[key].words)")
      }

      if let options = of.child("options"), options.count > 0 || is_page
      {
         let on = options.entries.filter { $1 == true }.map(\.0)
         let off = options.entries.filter { $1 == false }.map { "no \($0.0)" }
         parts.append("options " + (on.isEmpty && off.isEmpty ? "default" : (on + off).joined(separator: ", ")))
      }

      if let route = of.child("route")
      {
         let once = route.get("repeat", missing: true).is_truthy ? "" : ", once"
         parts.append("route of \(route.array("steps")?.count ?? 0) step(s)\(once)")
      }

      if of.has("trigger"), is_page || of.text("trigger") != ObjectEdits.ACTION
      {
         parts.append("trigger \(of["trigger"].words)")
      }

      return parts
   }

   private static func range(_ value: Json) -> String?
   {
      return value.array.flatMap { $0.count == 2 ? "\($0[0].words)x\($0[1].words)" : nil }
   }

   private static func arguments(_ of: JsonObject) -> String?
   {
      guard let given = of.child("movement_args"), given.count > 0 else
      {
         return nil
      }

      return given.entries.map { key, value in
         value == true ? key.replacingOccurrences(of: "_", with: " ")
                       : "\(key) \(value.array?.items.map(\.words).joined(separator: ", ") ?? value.words)"
      }.joined(separator: "; ")
   }

   static func describe(_ object: JsonObject) -> String
   {
      let shown = { (key: String, missing: Json) in object.get(key, missing: missing).words }
      var movement = shown("movement", .string(ObjectEdits.STANDING))

      if ObjectEdits.RANGED.contains(movement)
      {
         movement += range(object.get("range", missing: [1, 1])).map { " \($0)" } ?? ""
      }

      movement += arguments(object).map { " (\($0))" } ?? ""
      var parts = ["\(shown("sprite", "?")), \(movement), facing \(shown("facing", "down"))"]
      parts += motion(object, is_page: false)

      if let spotter = object.child("spotter")
      {
         let until = spotter.has("until") ? " until \(spotter["until"].words)" : ""
         parts.append("spotter, sight \(spotter["sight"].words)\(until)")
      }

      if object.has("script")
      {
         parts.append("talk: \(shown("script", .null))")
      }

      if object.has("flag")
      {
         parts.append("hidden while \(shown("flag", .null))")
      }

      if object["self_switches"].is_truthy
      {
         parts.append("self switches")
      }

      let pages = ObjectEdits.pages(object).count

      if pages > 0
      {
         parts.append("\(pages) page(s)")
      }

      if object["elevation"].is_truthy
      {
         parts.append("level \(shown("elevation", .null))")
      }

      return parts.joined(separator: "; ")
   }

   /// The conditions of a page.
   private static func describe(when value: Json) -> String
   {
      guard let when = value.object else
      {
         return "?"
      }

      var parts = when.has("flag") ? [when["flag"].words] : []

      if when.has("var")
      {
         parts.append("\(when["var"].words) \(when["equal"].is_truthy ? "==" : ">=") " +
                      when.get("value", missing: "?").words)
      }

      if when["self"].is_truthy
      {
         parts.append("self \(when.array("self")?.texts.joined(separator: "+") ?? when["self"].words)")
      }

      return parts.isEmpty ? "nothing" : parts.joined(separator: ", ")
   }

   static func describe(page: JsonObject) -> String
   {
      let head = "when \(describe(when: page["when"])): "

      if page["hidden"].is_truthy
      {
         return head + "hidden"
      }

      let fields = ["sprite", "movement", "facing", "script"].filter(page.has).map { "\($0) \(page[$0].words)" }
      let range = page.has("range") ? ["range \(range(page["range"]) ?? "?")"] : []
      let parts = fields + range + motion(page, is_page: true)
      return head + (parts.isEmpty ? "nothing" : parts.joined(separator: ", "))
   }

   // -- problems -----------------------------------------------------------------------------------------------------

   /// The sprites of the game's assets, or nil when it has no assets that can be read.
   static func sprites(_ world: World) -> Set<String>?
   {
      guard let project = ProjectManifest.find(for: world.file.path), let data = try? JsonText.load(project),
            let path = try? ProjectManifest.files(data, at: project)["assets"], let assets = try? JsonText.load(path) else
      {
         return nil
      }

      let keys = assets.objects("assets").compactMap { $0.text("key") }
      return Set(keys.filter { $0.lowercased().hasPrefix(ObjectEdits.NAME_SPACE) }.map(canonical))
   }

   /// A reference as the engine compares it: its name in capitals, with single spaces.
   private static func canonical(_ reference: String) -> String
   {
      let parts = reference.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
      let name = parts.count > 1 ? parts[1].uppercased().split(whereSeparator: \.isWhitespace) : []
      return "\(parts.first ?? ""):\(name.joined(separator: " "))"
   }

   /// What the build would refuse, and objects that won't be seen or can't be reached.
   /// - Parameters:
   ///   - error: what the event compiler refuses, or nil.
   ///   - names: the maps looked at.
   static func problems(_ world: World, error: String?, sprites: Set<String>?, maps names: [String]) -> [String]
   {
      var found = error.map { ["error: \($0)"] } ?? []

      for name in names
      {
         guard let map = try? world.map(name).data else
         {
            continue
         }

         let warps = Set(EventEdits.events(map, .warps).compactMap(EventEdits.cell))
         let is_stacked = map[ObjectEdits.STACKED] == true
         var standing: [Cell: String] = [:]

         for (index, object) in ObjectEdits.rows(map)
         {
            guard let cell = EventEdits.cell(of: object) else
            {
               continue
            }

            let own_name = object["name"].words
            let label = "map \(name): object \(index) (\(own_name))"

            if is_stacked, let other = standing[cell]
            {
               found.append("info: \(label) shares its cell with \(other) (stacked objects: the game's flags keep one " +
                            "there at a time)")
            }

            standing[cell] = standing[cell] ?? own_name

            if let attributes = MapCells.attribute(map, cell), AttributeCell.get(attributes, .collision) != 0
            {
               found.append("warning: \(label) stands on a cell with collision")
            }

            // The walker passes through it, so it hides no warp.
            let is_open = object.child("options")?["through"] == true

            if let sprites, let sprite = object.text("sprite"), !sprites.contains(canonical(sprite))
            {
               found.append("warning: \(label): the game's assets have no \(sprite); it would be invisible " +
                            "(\(is_open ? "the walker passes through it" : "but still solid"))")
            }

            if warps.contains(cell), !is_open
            {
               found.append("info: \(label) stands on a warp, which the walker cannot reach while it is there")
            }
         }
      }

      return found
   }
}
