/// A record a plugin's data can be on, in the file that holds it.
struct BlockTarget
{
   /// A step from a file's top to the record.
   enum Step
   {
      case key(String)
      case index(Int)
   }

   /// The key of a record's plugin data, of a map's data on cells, and of a cell's place in it.
   private static let DATA = "ext"
   private static let CELLS = "cell_ext"
   private static let AT = "at"
   private static let AT_LENGTH = 2

   let point: AttachPoint

   /// Its name; a cell's is "MAP@x,y".
   let name: String
   let path: String
   let steps: [Step]

   /// A cell's place, or nil.
   let cell: CellPlace?

   struct CellPlace: Equatable
   {
      let x: Int
      let y: Int

      fileprivate var json: Json { [.int(x), .int(y)] }
   }

   init(_ point: AttachPoint, _ name: String, _ path: String, _ steps: [Step] = [], cell: CellPlace? = nil)
   {
      self.point = point
      self.name = name
      self.path = path
      self.steps = steps
      self.cell = cell
   }

   /// Takes a cell's name apart.
   static func parse_cell(_ name: String) throws -> (map: String, cell: CellPlace)
   {
      let parts = name.split(separator: "@", maxSplits: 1, omittingEmptySubsequences: false)
      let numbers = parts.last?.split(separator: ",", omittingEmptySubsequences: false).map { Int(String($0).trimmed) }
         ?? []

      guard parts.count == AT_LENGTH, !parts[0].isEmpty, numbers.count == AT_LENGTH, let x = numbers[0],
            let y = numbers[1] else
      {
         throw DocumentError("a cell is named MAP@x,y, not \(JsonText.repr(name))")
      }

      return (String(parts[0]), CellPlace(x: x, y: y))
   }

   /// The object the data is in.
   private func holder(_ data: JsonObject) throws -> JsonObject
   {
      var here = Json.object(data)

      for step in steps
      {
         switch step
         {
            case .key(let key):
               here = here.object?[key] ?? .null

            case .index(let index):
               let items = here.array?.items ?? []
               here = items.indices.contains(index) ? items[index] : .null
         }
      }

      guard let found = here.object else
      {
         throw DocumentError("\(path): \(point.rawValue) \(JsonText.repr(name)) has moved; read the file again")
      }

      return found
   }

   private static func entries(_ cells: JsonObject?, _ plugin: String) -> [Json] { cells?.array(plugin)?.items ?? [] }

   /// A place's two numbers, or none.
   private static func place(_ entry: Json) -> [Int]
   {
      return entry.object?.array(AT)?.items.compactMap(\.whole) ?? []
   }

   private func is_here(_ entry: Json) -> Bool { cell.map { BlockTarget.place(entry) == [$0.x, $0.y] } ?? false }

   /// A plugin's data on the record, or null.
   func get(_ data: JsonObject, _ plugin: String) throws -> Json
   {
      let holder = try holder(data)

      guard cell != nil else
      {
         return holder.child(BlockTarget.DATA)?[plugin] ?? .null
      }

      let entry = BlockTarget.entries(holder.child(BlockTarget.CELLS), plugin).first(where: is_here)?.object
      return entry.map { found in .object(JsonObject(found.entries.filter { $0.0 != BlockTarget.AT })) } ?? .null
   }

   /// Sets a plugin's data on the record; null removes it. A place for data left empty goes too, so a file without any
   /// stays as it was.
   func set(_ data: JsonObject, _ plugin: String, _ block: Json) throws
   {
      let holder = try holder(data)
      let key = cell == nil ? BlockTarget.DATA : BlockTarget.CELLS

      guard holder[key].is_null && !holder.has(key) || holder.child(key) != nil else
      {
         throw DocumentError("\(path): \(JsonText.repr(key)) of \(point.rawValue) \(JsonText.repr(name)) is no " +
                             "object of plugin id -> block")
      }

      let blocks = holder.child_or_new(key)

      if cell == nil
      {
         block.is_null ? blocks.remove(plugin) : (blocks[plugin] = block)
      }
      else
      {
         let kept = with_cell(BlockTarget.entries(blocks, plugin).filter { !is_here($0) }, block)
         kept.isEmpty ? blocks.remove(plugin) : (blocks[plugin] = .array(JsonArray(kept)))
      }

      if blocks.count == 0
      {
         holder.remove(key)
      }
   }

   /// A map's data on cells with this cell's added, in the order of the cells.
   private func with_cell(_ kept: [Json], _ block: Json) -> [Json]
   {
      guard let block = block.object, let cell else
      {
         return kept
      }

      let added = JsonObject([(BlockTarget.AT, cell.json)] + Array(block.entries))
      return (kept + [.object(added)]).enumerated().sorted { a, b in
         let (left, right) = (BlockTarget.place(a.element), BlockTarget.place(b.element))
         return left == right ? a.offset < b.offset : left.lexicographicallyPrecedes(right)
      }.map(\.element)
   }

   /// The cells of a map with a plugin's data.
   static func cells(_ data: JsonObject, _ plugin: String) -> [CellPlace]
   {
      return entries(data.child(CELLS), plugin).compactMap { entry in
         let place = place(entry)
         return place.count == AT_LENGTH ? CellPlace(x: place[0], y: place[1]) : nil
      }
   }
}
