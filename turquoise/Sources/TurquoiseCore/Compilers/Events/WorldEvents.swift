/// Every map's events and objects, and the world's step hooks.
public struct WorldEvents
{
   /// The events by map.
   public let events: [String: MapEvents]

   /// The objects by map.
   public let objects: [String: MapObjects]

   /// The step hooks.
   public let hooks: [StepHook]

   /// How many self switches the world's objects use.
   public let self_bits: Int

   /// Compiles them from the maps' manifests alone; tilesets are not needed.
   /// - Parameters:
   ///   - world: the world's stripped manifest.
   ///   - maps: the maps' stripped manifests, in the world's order.
   ///   - names: the names of the scripts manifest.
   public init(world: JsonObject, maps: [(name: String, map: JsonObject)], names: WorldNames) throws
   {
      events = try EventCompiler.compile(maps, names)
      hooks = try StepHook.read(world["step_hooks"])
      let sources = try ObjectCompiler.read(maps)
      let compiled = try ObjectCompiler.compile(maps, sources, names, kinds: WorldRules.object_kinds(world),
                                                vehicles: WorldRules.vehicle_names(world))
      objects = compiled.maps
      self_bits = compiled.self_bits
      try IdNames.check(maps.map(\.name), objects: compiled.maps.mapValues { $0.objects.map(\.name) })
   }
}
