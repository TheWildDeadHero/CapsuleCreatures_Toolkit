/// The cells of a map: sparse chunks of 8 x 8 metatiles. Each chunk holds an attribute cell per metatile (null:
/// unpainted, the border shows there) and one grid of dictionary indices per tile layer. Functions that change a map
/// belong inside its document's edit().
public enum MapCells
{
   /// Most cells one flood fill changes.
   public static let FILL_LIMIT = 65536

   /// The four neighbours a flood fill spreads to.
   private static let NEIGHBOURS = [(1, 0), (-1, 0), (0, 1), (0, -1)]

   // -- chunks -------------------------------------------------------------------------------------------------------

   /// A map's chunks (the manifest's own objects).
   public static func chunks(_ map: JsonObject) -> [JsonObject] { map.objects("chunks") }

   /// A chunk's position, in chunks.
   public static func position(_ chunk: JsonObject) throws -> Cell
   {
      guard let at = chunk.array("at"), at.count == 2, at.integers.count == 2 else
      {
         throw DocumentError("a chunk of the map has no position")
      }

      return Cell(at.integers[0], at.integers[1])
   }

   /// Chunks by position, for views that read many cells.
   public static func chunk_index(_ map: JsonObject) throws -> [Cell: JsonObject]
   {
      return Dictionary(try chunks(map).map { (try position($0), $0) }, uniquingKeysWith: { _, last in last })
   }

   /// The position of the chunk holding a cell.
   public static func chunk_of(_ cell: Cell) -> Cell
   {
      return Cell(cell.x >> MapFormat.CHUNK_SHIFT, cell.y >> MapFormat.CHUNK_SHIFT)
   }

   /// The metatiles covered by every chunk, or nil without chunks.
   public static func bounds(_ map: JsonObject) throws -> CellArea?
   {
      return CellArea.around(try chunks(map).map(position)).map { span in
         CellArea(span.x * MapFormat.CHUNK, span.y * MapFormat.CHUNK, span.w * MapFormat.CHUNK,
                  span.h * MapFormat.CHUNK)
      }
   }

   /// Removes the chunks without a painted cell.
   public static func trim(_ map: JsonObject)
   {
      map.array_or_new("chunks").items.removeAll { entry in
         guard let chunk = entry.object else
         {
            return false
         }

         return (chunk.array("cells")?.arrays ?? []).allSatisfy { row in row.items.allSatisfy(\.is_null) }
      }
   }

   /// A chunk's grid for a tile layer, created when missing.
   static func grid(_ chunk: JsonObject, layer: Int, layer_count: Int) -> JsonArray
   {
      let grids = chunk.array_or_new("layers")

      while grids.count < layer_count
      {
         grids.append(.array(empty_grid()))
      }

      if let found = grids[layer].array
      {
         return found
      }

      // A layer that shows nothing in the chunk may be stored as null.
      let made = empty_grid()
      grids[layer] = .array(made)
      return made
   }

   private static func empty_grid() -> JsonArray
   {
      return JsonArray((0..<MapFormat.CHUNK).map { _ in .array(JsonArray(repeating: .null, count: MapFormat.CHUNK)) })
   }

   private static func find_chunk(_ map: JsonObject, _ cell: Cell) throws -> JsonObject?
   {
      let wanted = chunk_of(cell)
      return try chunks(map).first { try position($0) == wanted }
   }

   /// The chunk holding a cell, added empty when missing (chunks stay sorted by row, then column).
   private static func chunk_or_new(_ map: JsonObject, _ cell: Cell) throws -> JsonObject
   {
      if let found = try find_chunk(map, cell)
      {
         return found
      }

      let at = chunk_of(cell)
      let made = JsonObject([
         ("at", .integers([at.x, at.y])),
         ("cells", .array(empty_grid())),
         ("layers", .array(JsonArray(MapLayers.of(map).map { _ in .array(empty_grid()) }))),
      ])

      let sorted = try (chunks(map) + [made])
         .map { (at: try position($0), chunk: $0) }
         .sorted { ($0.at.y, $0.at.x) < ($1.at.y, $1.at.x) }
      map.array_or_new("chunks").items = sorted.map { .object($0.chunk) }
      return made
   }

   // -- entries ------------------------------------------------------------------------------------------------------

   private static func entry(_ grid: JsonArray?, _ cell: Cell) -> Json
   {
      let (column, row) = (cell.x & MapFormat.CHUNK_MASK, cell.y & MapFormat.CHUNK_MASK)

      guard let grid, row < grid.count, let cells = grid[row].array, column < cells.count else
      {
         return .null
      }

      return cells[column]
   }

   private static func put(_ grid: JsonArray?, _ cell: Cell, _ value: Json) throws
   {
      let (column, row) = (cell.x & MapFormat.CHUNK_MASK, cell.y & MapFormat.CHUNK_MASK)

      guard let grid, row < grid.count, let cells = grid[row].array, column < cells.count else
      {
         throw DocumentError("the map is damaged: a chunk's grid is not \(MapFormat.CHUNK) x \(MapFormat.CHUNK)")
      }

      cells[column] = value
   }

   /// A chunk's attribute cell, or nil when unpainted.
   public static func attribute(in chunk: JsonObject?, _ cell: Cell) -> Int?
   {
      return entry(chunk?.array("cells"), cell).integer
   }

   /// The dictionary index a chunk shows on a layer, or nil for nothing.
   public static func tile(in chunk: JsonObject?, layer: Int, _ cell: Cell) -> Int?
   {
      guard let grids = chunk?.array("layers"), layer < grids.count else
      {
         return nil
      }

      return entry(grids[layer].array, cell).integer
   }

   /// An attribute cell, or nil when it is unpainted.
   public static func attribute(_ map: JsonObject, _ cell: Cell) -> Int?
   {
      return attribute(in: try? find_chunk(map, cell), cell)
   }

   /// The dictionary index painted on a layer, or nil.
   public static func tile(_ map: JsonObject, layer: Int, _ cell: Cell) -> Int?
   {
      return tile(in: try? find_chunk(map, cell), layer: layer, cell)
   }

   /// Whether a cell is painted (elsewhere the border shows, and it is always blocked).
   public static func is_painted(_ map: JsonObject, _ cell: Cell) -> Bool { attribute(map, cell) != nil }

   // -- painting -----------------------------------------------------------------------------------------------------

   /// Paints a dictionary index on a layer, or clears the layer there (nil). A tile on an unpainted cell paints the
   /// cell with default attributes; painting outside every chunk adds one.
   public static func paint(_ map: JsonObject, layer: Int, _ cell: Cell, _ tile: Int?) throws
   {
      try MapLayers.check_layer(map, layer)

      if let chunk = try tile == nil ? find_chunk(map, cell) : chunk_or_new(map, cell)
      {
         try put_tile(chunk, layer: layer, layer_count: MapLayers.of(map).count, cell, tile)
      }
   }

   /// Paints cells from a pattern of dictionary indices (a nil entry leaves its cell alone).
   public static func paint_all(_ map: JsonObject, layer: Int, _ cells: [Cell], _ pattern: (Cell) -> Int?) throws
   {
      for cell in cells
      {
         if let tile = pattern(cell)
         {
            try paint(map, layer: layer, cell, tile)
         }
      }
   }

   /// Unpaints a cell: its attributes and every layer's tile go, so the border shows.
   public static func erase(_ map: JsonObject, _ cell: Cell) throws
   {
      guard let chunk = try find_chunk(map, cell) else
      {
         return
      }

      try put(chunk.array("cells"), cell, .null)

      for grid in chunk.array("layers")?.arrays ?? []
      {
         try put(grid, cell, .null)
      }
   }

   /// Changes one attribute of a painted cell; unpainted cells stay as they are.
   public static func set_attribute(_ map: JsonObject, _ cell: Cell, _ field: AttributeField, _ value: Int) throws
   {
      if let chunk = try find_chunk(map, cell), let old = attribute(in: chunk, cell)
      {
         try put(chunk.array("cells"), cell, .int(try AttributeCell.with(old, field, value)))
      }
   }

   private static func put_tile(_ chunk: JsonObject, layer: Int, layer_count: Int, _ cell: Cell, _ tile: Int?) throws
   {
      if tile != nil && attribute(in: chunk, cell) == nil
      {
         try put(chunk.array("cells"), cell, .int(AttributeCell.DEFAULT))
      }

      try put(grid(chunk, layer: layer, layer_count: layer_count), cell, .optional(tile))
   }

   // -- filling ------------------------------------------------------------------------------------------------------

   /// What a flood fill compares: whether a cell is unpainted, and what it shows on the layer.
   private struct FillKey: Equatable
   {
      let is_unpainted: Bool
      let tile: Int?
   }

   /// Fills the area of cells that show the same thing on a layer as the start does, inside existing chunks. Painted
   /// and unpainted cells are kept apart.
   public static func fill(_ map: JsonObject, layer: Int, from start: Cell, _ pattern: (Cell) -> Int?,
                           is_single: Bool) throws
   {
      try MapLayers.check_layer(map, layer)
      let layer_count = MapLayers.of(map).count

      func key(_ chunk: JsonObject, _ cell: Cell) -> FillKey
      {
         return FillKey(is_unpainted: attribute(in: chunk, cell) == nil, tile: tile(in: chunk, layer: layer, cell))
      }

      // One metatile over an area already showing it changes nothing.
      if is_single, let first = try find_chunk(map, start),
         key(first, start) == FillKey(is_unpainted: false, tile: pattern(start))
      {
         return
      }

      try flood(map, from: start, key: key) { chunk, cell in
         if let tile = pattern(cell)
         {
            try put_tile(chunk, layer: layer, layer_count: layer_count, cell, tile)
         }
      }
   }

   /// Fills one attribute over the painted cells around the start that have the same value of it.
   public static func fill_attribute(_ map: JsonObject, from start: Cell, _ field: AttributeField,
                                     _ value: Int) throws
   {
      guard let old = attribute(map, start), AttributeCell.get(old, field) != value else
      {
         return
      }

      try flood(map, from: start,
                key: { chunk, cell in attribute(in: chunk, cell).map { AttributeCell.get($0, field) } },
                change: { chunk, cell in
         if let found = attribute(in: chunk, cell)
         {
            try put(chunk.array("cells"), cell, .int(try AttributeCell.with(found, field, value)))
         }
      })
   }

   /// Visits the cells connected to the start whose key equals the start's.
   private static func flood<Key: Equatable>(_ map: JsonObject, from start: Cell, key: (JsonObject, Cell) -> Key,
                                             change: (JsonObject, Cell) throws -> Void) throws
   {
      let index = try chunk_index(map)

      guard let first = index[chunk_of(start)] else
      {
         return
      }

      let wanted = key(first, start)
      var seen: Set<Cell> = [start]
      var pending = [start]
      var changed = 0

      while changed < FILL_LIMIT, let cell = pending.popLast()
      {
         guard let chunk = index[chunk_of(cell)], key(chunk, cell) == wanted else
         {
            continue
         }

         try change(chunk, cell)
         changed += 1

         for (x, y) in NEIGHBOURS
         {
            let next = Cell(cell.x + x, cell.y + y)

            if seen.insert(next).inserted
            {
               pending.append(next)
            }
         }
      }
   }
}
