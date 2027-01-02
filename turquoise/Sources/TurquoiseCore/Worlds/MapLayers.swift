/// A map's tile layers. A layer is addressed by its position in the manifest's "layers", which is also the position of
/// its grid in every chunk. Functions that change a map belong inside its document's edit().
public enum MapLayers
{
   /// A map's tile layers (the manifest's own objects).
   public static func of(_ map: JsonObject) -> [JsonObject] { map.objects("layers") }

   /// The background a layer is drawn on.
   public static func bg(_ layer: JsonObject) -> Int { layer.integer("bg") ?? 0 }

   /// A layer's draw priority (0 is the front); without one it is the background's number.
   public static func priority(_ layer: JsonObject) -> Int { layer.integer("priority") ?? bg(layer) }

   /// A layer's purpose.
   public static func purpose(_ layer: JsonObject) -> String { layer.text("purpose") ?? MapFormat.DEFAULT_PURPOSE }

   /// Layer indices back to front, the way the GBA stacks them.
   public static func draw_order(_ map: JsonObject) -> [Int]
   {
      return draw_order(of(map).map { (bg: bg($0), priority: priority($0)) })
   }

   /// Positions of layers back to front: higher priority numbers behind, and on a tie the higher background behind.
   static func draw_order(_ layers: [(bg: Int, priority: Int)]) -> [Int]
   {
      return layers.indices.sorted {
         (layers[$0].priority, layers[$0].bg) > (layers[$1].priority, layers[$1].bg)
      }
   }

   /// Backgrounds no tile layer uses yet.
   public static func free_bgs(_ map: JsonObject) -> [Int]
   {
      let used = of(map).map(bg)
      return (0..<MapFormat.MAX_LAYERS).filter { !used.contains($0) }
   }

   /// A short name for a layer, like "BG2 terrain (priority 2)".
   public static func label(_ layer: JsonObject) -> String
   {
      return "BG\(bg(layer)) \(purpose(layer)) (priority \(priority(layer)))"
   }

   /// Adds an empty tile layer and gives its index.
   @discardableResult
   public static func add(_ map: JsonObject, bg new_bg: Int) throws -> Int
   {
      try check_free(map, new_bg)
      var border = MapBorder(of: map)
      let layers = map.array_or_new("layers")

      layers.append([
         "bg": .int(new_bg),
         "priority": .int(new_bg),
         "content": .string(MapFormat.LAYER_CONTENT),
         "purpose": .string(MapFormat.DEFAULT_PURPOSE),
      ])

      for chunk in MapCells.chunks(map)
      {
         _ = MapCells.grid(chunk, layer: layers.count - 1, layer_count: layers.count)
      }

      border.patterns.append(Array(repeating: nil, count: border.w * border.h))
      border.store(in: map)
      return layers.count - 1
   }

   /// Removes a tile layer and everything painted on it.
   public static func remove(_ map: JsonObject, layer: Int) throws
   {
      try check_layer(map, layer)
      var border = MapBorder(of: map)
      map.array("layers")?.items.remove(at: layer)

      for chunk in MapCells.chunks(map)
      {
         if let grids = chunk.array("layers"), layer < grids.count
         {
            grids.items.remove(at: layer)
         }
      }

      border.patterns.remove(at: layer)
      border.store(in: map)
      try MapDictionary.compact(map)
   }

   /// Changes a tile layer's background, priority and purpose.
   public static func set(_ map: JsonObject, layer: Int, bg new_bg: Int, priority: Int, purpose: String) throws
   {
      try check_layer(map, layer)
      let changed = of(map)[layer]

      if new_bg != bg(changed)
      {
         try check_free(map, new_bg)
         changed["bg"] = .int(new_bg)
      }

      guard (0...MapFormat.MAX_PRIORITY).contains(priority) else
      {
         throw DocumentError("priority is 0-\(MapFormat.MAX_PRIORITY)")
      }

      guard MapFormat.PURPOSES.contains(purpose) else
      {
         throw DocumentError("purpose is one of \(MapFormat.PURPOSES.joined(separator: ", "))")
      }

      changed["priority"] = .int(priority)
      changed["purpose"] = .string(purpose)
   }

   /// Whether something is painted on a layer.
   public static func is_used(_ map: JsonObject, layer: Int) -> Bool
   {
      return MapCells.chunks(map).contains { chunk in
         guard let grids = chunk.array("layers"), layer < grids.count, let grid = grids[layer].array else
         {
            return false
         }

         return grid.arrays.contains { row in row.items.contains { !$0.is_null } }
      }
   }

   /// Refuses a layer index the map does not have.
   static func check_layer(_ map: JsonObject, _ layer: Int) throws
   {
      guard of(map).indices.contains(layer) else
      {
         throw DocumentError("the map has no layer \(layer)")
      }
   }

   private static func check_free(_ map: JsonObject, _ new_bg: Int) throws
   {
      guard (0...MapFormat.MAX_BG).contains(new_bg) else
      {
         throw DocumentError("backgrounds are BG0-BG\(MapFormat.MAX_BG)")
      }

      guard free_bgs(map).contains(new_bg) else
      {
         throw DocumentError("BG\(new_bg) already holds a layer")
      }
   }
}
