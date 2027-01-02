import Foundation

/// Changes of the world's movement modes. Call them inside the world document's `edit`.
enum ModeEdits
{
   static let KEY = "vehicle_classes"
   static let WALK = "walk"
   static let RUN = "run"
   static let CAN_RUN = "can_run"
   static let FIRST_ANIMATION = "first_animation"
   static let PASSABLE = "passable"
   static let DISMOUNT = "dismount"
   static let TURN_FRAMES = "turn_frames"
   static let BUMPS = "bumps"
   static let KEEPS_MOVING = "keeps_moving"

   private static let ON_FOOT = "foot"
   private static let SPEEDS = "speeds"
   private static let FIELDS = [WALK, RUN, CAN_RUN, FIRST_ANIMATION, PASSABLE, DISMOUNT, TURN_FRAMES, BUMPS,
                                KEEPS_MOVING]

   /// The world's lists whose entries name movement modes, and the field that does.
   private static let USERS = [("behaviors", PASSABLE), ("encounter_methods", "vehicles")]

   /// A mode as the editor shows it.
   struct Row
   {
      let name: String
      let walk: Int
      let run: Int
      let can_run: Bool
      let first_animation: Int

      /// The behaviors it may enter, or nil: every one that lets it.
      let passable: [String]?

      /// The behaviors it enters in the end.
      let enters: [String]
      let dismount: Bool
      let turn_frames: Int
      let bumps: Bool
      let keeps_moving: Bool
   }

   private static func name(_ mode: Json) -> String { (mode.object?["name"] ?? mode).words }

   private static func given(_ world: JsonObject) -> [Json] { world.array(KEY)?.items ?? [.string(ON_FOOT)] }

   static func names(_ world: JsonObject) -> [String] { given(world).map(name) }

   static func behaviors(_ world: JsonObject) -> [String] { world.objects("behaviors").map { $0["name"].words } }

   static func rows(_ world: JsonObject) -> [Row]
   {
      let names = names(world)
      let behaviors = world.objects("behaviors")

      return given(world).enumerated().map { index, value in
         let mode = value.object ?? JsonObject()
         let speeds = mode.child(SPEEDS) ?? JsonObject()
         let passable = mode.array(PASSABLE)?.texts

         let enters = behaviors.filter { behavior in
            let lets_in = behavior.array(PASSABLE).map { $0.texts.contains(names[index]) } ?? true
            return !behavior["solid"].is_truthy && lets_in && passable?.contains(behavior["name"].words) != false
         }

         return Row(name: names[index], walk: speeds.integer(WALK) ?? VehicleClass.DEFAULT_WALK,
                    run: speeds.integer(RUN) ?? VehicleClass.DEFAULT_RUN, can_run: mode[CAN_RUN].flag ?? true,
                    first_animation: mode.integer(FIRST_ANIMATION) ?? 0, passable: passable,
                    enters: enters.map { $0["name"].words }, dismount: mode[DISMOUNT].flag == true,
                    turn_frames: mode.integer(TURN_FRAMES) ?? 0, bumps: mode[BUMPS].flag == true,
                    keeps_moving: mode[KEEPS_MOVING].flag == true)
      }
   }

   /// The world's modes, written out when it gives none.
   private static func modes(_ world: JsonObject) -> JsonArray
   {
      if let own = world.array(KEY)
      {
         return own
      }

      let made = JsonArray([.string(ON_FOOT)])
      world[KEY] = .array(made)
      return made
   }

   private static func index(_ world: JsonObject, _ name: String) throws -> Int
   {
      guard let index = names(world).firstIndex(of: name) else
      {
         throw DocumentError("no movement mode \(JsonText.repr(name))")
      }

      return index
   }

   private static func new_name(_ world: JsonObject, _ given: String) throws -> String
   {
      let name = given.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError("movement mode names can't be empty")
      }

      guard !names(world).contains(name) else
      {
         throw DocumentError("there is already a movement mode \(JsonText.repr(name))")
      }

      return name
   }

   static func add(_ world: JsonObject, _ name: String) throws
   {
      let name = try new_name(world, name)

      guard names(world).count < VehicleClass.MAX_CLASSES else
      {
         throw DocumentError("at most \(VehicleClass.MAX_CLASSES) movement modes (the engine's limit)")
      }

      try LevelEdits.guarded(world) { modes(world).append(.string(name)) }
   }

   /// Renames a mode in the behaviors and encounter methods, or takes it out of them.
   private static func follow(_ world: JsonObject, _ old: String, to new: String?)
   {
      for (key, field) in USERS
      {
         for user in world.objects(key)
         {
            if let listed = user.array(field), listed.items.contains(.string(old))
            {
               user[field] = .array(JsonArray(listed.items.compactMap { item in
                  item == .string(old) ? new.map(Json.string) : item
               }))
            }
         }
      }
   }

   /// Renames a mode; the behaviors and encounter methods follow. Scripts don't: see `script_uses`.
   static func rename(_ world: JsonObject, _ old: String, to new: String) throws
   {
      let name = try new_name(world, new)

      try LevelEdits.guarded(world)
      {
         let index = try index(world, old)
         let modes = modes(world)

         if let mode = modes.items[index].object
         {
            mode["name"] = .string(name)
         }
         else
         {
            modes.items[index] = .string(name)
         }

         follow(world, old, to: name)
      }
   }

   /// Removes a mode, also from the behaviors and encounter methods.
   static func remove(_ world: JsonObject, _ name: String) throws
   {
      let index = try index(world, name)

      guard index > 0 else
      {
         throw DocumentError("class 0 is on foot: rename it instead")
      }

      try LevelEdits.guarded(world)
      {
         modes(world).items.remove(at: index)
         follow(world, name, to: nil)
      }
   }

   /// Moves a mode up or down; the first stays on foot.
   static func move(_ world: JsonObject, _ name: String, by delta: Int) throws
   {
      let index = try index(world, name)

      if index > 0, (1..<names(world).count).contains(index + delta)
      {
         let modes = modes(world)
         modes.items.insert(modes.items.remove(at: index), at: index + delta)
      }
   }

   /// Sets a field; null takes it away, so its default applies.
   static func set(_ world: JsonObject, _ name: String, _ field: String, _ value: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("a movement mode's fields are \(FIELDS.joined(separator: ", "))")
      }

      if field == PASSABLE, !value.is_null
      {
         let known = behaviors(world)
         let unknown = value.array.map { $0.items.filter { !known.contains($0.words) } } ?? [value]

         guard unknown.isEmpty else
         {
            throw DocumentError("passable lists behaviors (\(known.joined(separator: ", "))), got " +
                                "[\(unknown.map { JsonText.repr($0) }.joined(separator: ", "))]")
         }
      }

      try LevelEdits.guarded(world)
      {
         let modes = modes(world)

         guard let index = names(world).firstIndex(of: name) else
         {
            throw DocumentError("no movement mode \(JsonText.repr(name)) (\(names(world).joined(separator: ", ")))")
         }

         let mode = modes.items[index].object ?? JsonObject([("name", modes.items[index])])
         modes.items[index] = .object(mode)
         let holder = field == WALK || field == RUN ? mode.child_or_new(SPEEDS) : mode

         if value.is_null
         {
            holder.remove(field)
         }
         else
         {
            holder[field] = value
         }

         if mode.child(SPEEDS)?.count == 0
         {
            mode.remove(SPEEDS)
         }
      }
   }

   /// Where the game's scripts name a mode: renaming or removing it breaks them.
   static func script_uses(_ world_path: String, _ name: String) -> [String]
   {
      guard let project = ProjectManifest.find(for: world_path), let data = try? JsonText.load(project),
            let path = try? ProjectManifest.files(data, at: project)["scripts"],
            let scripts = try? JsonText.load(path),
            let statement = try? NSRegularExpression(pattern: "\\bvehicle\\s+([A-Za-z_][A-Za-z0-9_]*)\\s*;") else
      {
         return []
      }

      return scripts.texts("sources").flatMap { file -> [String] in
         guard let bytes = try? Files.read(Files.join(Files.folder(of: path), file)),
               let text = String(validatingUTF8: bytes.map(CChar.init(bitPattern:)) + [0]) else
         {
            return []
         }

         let source = text as NSString
         let found = statement.matches(in: text, range: NSRange(location: 0, length: source.length))

         return found.filter { source.substring(with: $0.range(at: 1)) == name }.map {
            let line = source.substring(to: $0.range.location).unicodeScalars.filter { $0 == "\n" }.count + 1
            return "scripts: \(file) line \(line)"
         }
      }
   }
}
