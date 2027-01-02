/// Changes of the world's behaviors: what ground does to who walks on it. Call them inside the world document's `edit`.
enum BehaviorEdits
{
   static let KEY = "behaviors"
   static let NO_KIND = Behavior.KINDS[0]

   private static let WALLS = "walls"
   private static let SOLID = "solid"

   /// A behavior as the editor shows it.
   struct Row
   {
      let name: String
      let is_solid: Bool

      /// The movement modes that enter it, or nil: every one.
      let passable: [String]?
      let kind: String

      /// A ledge's or push's direction, or nil.
      let direction: String?
      let walls: [String]
   }

   static func rows(_ world: JsonObject) -> [Row]
   {
      return (world.array(KEY)?.items ?? []).map { value in
         let behavior = value.object ?? JsonObject()
         let kind = Behavior.KINDS.dropFirst().first { behavior[$0].is_truthy } ?? NO_KIND
         return Row(name: behavior["name"].words, is_solid: behavior[SOLID].flag == true,
                    passable: behavior.array(ModeEdits.PASSABLE)?.texts, kind: kind,
                    direction: Behavior.DIRECTED.contains(kind) ? behavior[kind].words : nil,
                    walls: behavior.texts(WALLS))
      }
   }

   private static func behavior(_ world: JsonObject, _ name: String) throws -> JsonObject
   {
      guard let found = world.objects(KEY).first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("the world has no behavior \(JsonText.repr(name))")
      }

      return found
   }

   /// Adds a behavior that every mode enters.
   static func add(_ world: JsonObject, _ name: String) throws
   {
      let known = world.objects(KEY)

      guard !name.trimmed.isEmpty else
      {
         throw DocumentError("a behavior needs a name")
      }

      guard !known.contains(where: { $0.text("name") == name }) else
      {
         throw DocumentError("the world already has a behavior \(JsonText.repr(name))")
      }

      guard known.count < MapFormat.MAX_BEHAVIORS else
      {
         throw DocumentError("a world has at most \(MapFormat.MAX_BEHAVIORS) behaviors")
      }

      func made(_ name: String) -> Json { .object(JsonObject([("name", .string(name))])) }

      if world.array(KEY) == nil
      {
         // The engine's own list, written out.
         world[KEY] = .array(JsonArray([made(MapFormat.DEFAULT_BEHAVIOR)]))
      }

      world.array(KEY)?.append(made(name))
   }

   /// Sets what a behavior does to the walker. The kinds exclude each other.
   static func set_kind(_ world: JsonObject, _ name: String, _ kind: String, _ direction: String?) throws
   {
      guard Behavior.KINDS.contains(kind) else
      {
         throw DocumentError("a behavior's kind is one of \(Behavior.KINDS.joined(separator: ", "))")
      }

      let behavior = try behavior(world, name)
      Behavior.KINDS.dropFirst().forEach(behavior.remove)

      if kind == NO_KIND
      {
         return
      }

      guard Behavior.DIRECTED.contains(kind) else
      {
         behavior[kind] = true
         return
      }

      guard let direction, Direction(rawValue: direction) != nil else
      {
         throw DocumentError("a \(kind) needs a direction (\(Direction.LISTED))")
      }

      behavior[kind] = .string(direction)
   }

   /// Sets the sides of its cells that no step crosses, leaving or entering.
   static func set_walls(_ world: JsonObject, _ name: String, _ sides: [String]) throws
   {
      guard sides.allSatisfy({ Direction(rawValue: $0) != nil }), Set(sides).count == sides.count else
      {
         throw DocumentError("walls list directions (\(Direction.LISTED)), each once")
      }

      let behavior = try behavior(world, name)

      if sides.isEmpty
      {
         behavior.remove(WALLS)
      }
      else
      {
         // In the engine's order, as the compiler numbers them.
         behavior[WALLS] = .strings(Direction.allCases.map(\.rawValue).filter(sides.contains))
      }
   }

   /// Sets whether nothing enters its cells.
   static func set_solid(_ world: JsonObject, _ name: String, _ is_solid: Bool) throws
   {
      let behavior = try behavior(world, name)

      if is_solid
      {
         behavior[SOLID] = true
      }
      else
      {
         behavior.remove(SOLID)
      }
   }

   /// Sets the movement modes that may enter its cells; nil: every one.
   static func set_passable(_ world: JsonObject, _ name: String, _ modes: [String]?) throws
   {
      let known = ModeEdits.names(world)

      guard modes?.allSatisfy(known.contains) != false else
      {
         throw DocumentError("passable lists movement modes (\(known.joined(separator: ", ")))")
      }

      let behavior = try behavior(world, name)

      if let modes
      {
         behavior[ModeEdits.PASSABLE] = .strings(known.filter(modes.contains))
      }
      else
      {
         behavior.remove(ModeEdits.PASSABLE)
      }
   }
}
