/// Changes of the world's door bindings: a door asset on every cell that shows a metatile. Call them inside the world
/// document's `edit`.
enum DoorBindingEdits
{
   static let KEY = "doors"
   static let FIELDS = ["tileset", "metatile", "door"]

   static func bindings(_ world: JsonObject) -> [Json] { world.array(KEY)?.items ?? [] }

   private static func store(_ world: JsonObject, _ bindings: [Json]) throws
   {
      let value = Json.array(JsonArray(bindings))
      _ = try DoorBinding.read(JsonObject([(KEY, value)]), [], [:])
      world[KEY] = value
   }

   private static func binding(_ bindings: [Json], _ index: Int) throws -> JsonObject
   {
      guard bindings.indices.contains(index), let binding = bindings[index].object else
      {
         throw DocumentError("no door binding \(index)")
      }

      return binding
   }

   /// Adds a binding; the values follow `FIELDS`.
   static func add(_ world: JsonObject, _ values: [String]) throws
   {
      let binding = JsonObject(zip(FIELDS, values).map { ($0, .string($1)) })
      try store(world, bindings(world) + [.object(binding)])
   }

   static func set(_ world: JsonObject, _ index: Int, _ values: [String]) throws
   {
      var all = bindings(world)
      let changed = try binding(all, index).copy()
      zip(FIELDS, values).forEach { changed[$0] = .string($1) }
      all[index] = .object(changed)
      try store(world, all)
   }

   static func remove(_ world: JsonObject, _ index: Int) throws
   {
      var all = bindings(world)

      guard all.indices.contains(index) else
      {
         throw DocumentError("no door binding \(index)")
      }

      all.remove(at: index)

      if all.isEmpty
      {
         world.remove(KEY)
      }
      else
      {
         world[KEY] = .array(JsonArray(all))
      }
   }

   /// The doors a world may bind: the game's door assets, and what its bindings name.
   static func door_keys(_ world: World) -> [String]
   {
      let bound = bindings(world.file.data).compactMap { $0.object?.text("door") }

      let assets = GameFiles.find("assets", GameFiles.ASSETS, for: world.file.path).flatMap { path in
         ((try? JsonText.load(path))?.objects("assets") ?? []).filter { $0.text("kind") == DoorBinding.NAME_SPACE }
      }

      return Set(bound + assets.compactMap { $0.text("key") }).sorted()
   }
}
