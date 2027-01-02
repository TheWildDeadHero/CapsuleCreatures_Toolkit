/// A map's border: one repeating pattern per tile layer, shown wherever the map is unpainted. This is a copy to work
/// on; `store` writes it back.
public struct MapBorder
{
   /// Pattern width, metatiles.
   public let w: Int

   /// Pattern height, metatiles.
   public let h: Int

   /// Columns the pattern is shifted by.
   public let phase_x: Int

   /// Rows the pattern is shifted by.
   public let phase_y: Int

   /// Per tile layer, w * h dictionary indices, rows first (nil: the layer shows nothing there).
   public var patterns: [[Int?]]

   /// Reads a map's border.
   public init(of map: JsonObject)
   {
      func pair(_ key: String, missing: Int) -> (Int, Int)
      {
         let values = map.child("border")?.array(key)?.integers ?? []
         return values.count >= 2 ? (values[0], values[1]) : (missing, missing)
      }

      (w, h) = pair("size", missing: 1)
      (phase_x, phase_y) = pair("phase", missing: 0)
      let stored = map.child("border")?.array("layers")
      let size = w * h

      patterns = MapLayers.of(map).indices.map { layer in
         let cells = stored.flatMap { layer < $0.count ? $0[layer].array : nil }
         return (0..<size).map { i in cells.flatMap { i < $0.count ? $0[i].integer : nil } }
      }
   }

   private init(w: Int, h: Int, phase_x: Int, phase_y: Int, patterns: [[Int?]])
   {
      self.w = w
      self.h = h
      self.phase_x = phase_x
      self.phase_y = phase_y
      self.patterns = patterns
   }

   /// The border's cells.
   public var area: CellArea { CellArea(0, 0, w, h) }

   /// The position in a pattern that a map cell shows.
   public func position(at cell: Cell) -> Int
   {
      return Stamp.wrap(cell.y + phase_y, h) * w + Stamp.wrap(cell.x + phase_x, w)
   }

   /// Writes the border into a map.
   public func store(in map: JsonObject)
   {
      let border = JsonObject([
         ("size", .integers([w, h])),
         ("layers", .array(JsonArray(patterns.map { .array(JsonArray($0.map(Json.optional))) }))),
      ])

      if (phase_x, phase_y) != (0, 0)
      {
         border["phase"] = .integers([Stamp.wrap(phase_x, w), Stamp.wrap(phase_y, h)])
      }

      map["border"] = .object(border)
   }

   /// Changes the border's size, keeping the cells that still fit; new cells are empty.
   public static func resize(_ map: JsonObject, w: Int, h: Int) throws
   {
      let sizes = 1...MapFormat.MAX_BORDER_SIZE

      guard sizes.contains(w), sizes.contains(h) else
      {
         throw DocumentError("the border is 1-\(sizes.upperBound) x 1-\(sizes.upperBound) metatiles")
      }

      let old = MapBorder(of: map)
      let patterns = old.patterns.map { pattern in
         CellArea(0, 0, w, h).cells.map { old.area.contains($0) ? pattern[$0.y * old.w + $0.x] : nil }
      }

      MapBorder(w: w, h: h, phase_x: old.phase_x, phase_y: old.phase_y, patterns: patterns).store(in: map)
      try MapDictionary.compact(map)
   }

   /// Paints border cells of a layer from a stamp repeated from an anchor (its empty entries paint nothing). Cells
   /// outside the pattern are left out.
   public static func paint(_ map: JsonObject, layer: Int, _ cells: [Cell], _ stamp: Stamp, anchor: Cell,
                            _ metatiles: MetatileNames) throws
   {
      try change(map, layer: layer, cells) { cell, old in
         guard let name = stamp.at(anchor: anchor, cell) else
         {
            return old
         }

         return try MapDictionary.index(of: name, in: map, metatiles)
      }
   }

   /// Clears border cells of a layer.
   public static func clear(_ map: JsonObject, layer: Int, _ cells: [Cell]) throws
   {
      try change(map, layer: layer, cells) { _, _ in nil }
   }

   private static func change(_ map: JsonObject, layer: Int, _ cells: [Cell],
                              _ entry: (Cell, Int?) throws -> Int?) throws
   {
      try MapLayers.check_layer(map, layer)
      var border = MapBorder(of: map)

      for cell in cells where border.area.contains(cell)
      {
         let position = cell.y * border.w + cell.x
         border.patterns[layer][position] = try entry(cell, border.patterns[layer][position])
      }

      border.store(in: map)
      try MapDictionary.compact(map)
   }
}
