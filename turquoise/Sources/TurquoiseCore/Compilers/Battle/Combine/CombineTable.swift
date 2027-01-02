/// A table that gives a group of species for two creatures' groups.
public struct CombineTable
{
   public static let TYPE_KEY = "type"
   public static let KEY_KINDS = ["field", "type"]
   public static let MAX_TABLES = 8
   public static let MAX_CELLS = 1024
   private static let CELL_VALUES = 3
   private static let KEYS: Set = ["key", "inputs", "symmetric", "cells"]

   /// Two groups and what they give.
   public struct Cell: Equatable
   {
      public let a: Int
      public let b: Int
      public let value: Int
   }

   /// What the groups are: a species field, or the first type.
   public let key: String
   public let key_kind: Int
   public let field: Int

   /// The slots it reads.
   public let inputs: [Int]

   /// Whether the creatures' order does not matter.
   public let symmetric: Bool

   public let cells: [Cell]

   /// The number of a group given by name or number.
   static func group(_ value: Json, _ key: String, _ content: CombineScope.Content, _ where_: String) throws -> Int
   {
      let shown = JsonText.repr(value)

      if key == TYPE_KEY
      {
         guard let index = value.text.flatMap(content.types.firstIndex) else
         {
            throw ManifestError("\(where_): \(shown) is not a type (\(BattleChecks.listed(content.types)))")
         }

         return index
      }

      let field = content.fields.first { $0.name == key }!

      guard let name = value.text else
      {
         return try BattleChecks.integer(value, 0, field.max, where_)
      }

      guard let index = field.values.firstIndex(of: name) else
      {
         let known = field.values.isEmpty ? "none" : BattleChecks.listed(field.values)
         throw ManifestError("\(where_): \(shown) is not a value of \(JsonText.repr(key)) (\(known))")
      }

      return index
   }

   /// Reads a method's tables.
   static func tables(_ value: Json, _ record: CombineRecord, _ content: CombineScope.Content,
                      _ where_: String) throws -> OrderedMap<String, CombineTable>
   {
      guard let entries = value.is_null ? JsonObject() : value.object, entries.count <= MAX_TABLES else
      {
         throw ManifestError("\(where_): {name: table}, at most \(MAX_TABLES)")
      }

      return OrderedMap(try entries.entries.map { name, value in
         guard BattleChecks.is_lower_name(name) else
         {
            throw ManifestError("\(where_).\(name): a table's name is a lower-case identifier")
         }

         return (name, try CombineTable(value, record, content, "\(where_).\(name)"))
      })
   }

   private init(_ value: Json, _ record: CombineRecord, _ content: CombineScope.Content, _ where_: String) throws
   {
      let entry = try BattleChecks.keys(value, CombineTable.KEYS, where_)
      let fields = content.fields.map(\.name)

      guard let key = entry.text("key"), key == CombineTable.TYPE_KEY || fields.contains(key) else
      {
         let known = fields.isEmpty ? "none declared" : BattleChecks.listed(fields)
         throw ManifestError("\(where_).key: a species field (\(known)) or '\(CombineTable.TYPE_KEY)'")
      }

      let roles = record.roles.indices

      guard let inputs = entry.get("inputs", missing: [0, 1]).array, inputs.count == BattleChecks.PAIR,
            inputs.integers.count == inputs.count, inputs.integers.allSatisfy(roles.contains),
            inputs.integers[0] != inputs.integers[1] else
      {
         throw ManifestError("\(where_).inputs: two different input slots (0 to \(roles.count - 1))")
      }

      guard inputs.integers.allSatisfy({ record.records[$0] != nil }) else
      {
         throw ManifestError("\(where_).inputs: a table is keyed by records' species, not by an item slot")
      }

      let is_symmetric = try BattleChecks.flag(entry, "symmetric", true, where_)

      guard let cells = entry.get("cells", missing: []).array, cells.count <= CombineTable.MAX_CELLS else
      {
         throw ManifestError("\(where_).cells: a list of [a, b, value], at most \(CombineTable.MAX_CELLS)")
      }

      var seen: Set<[Int]> = []
      var found: [Cell] = []

      for (index, value) in cells.items.enumerated()
      {
         let place = "\(where_).cells[\(index)]"

         guard let cell = value.array, cell.count == CombineTable.CELL_VALUES else
         {
            throw ManifestError("\(place): [a, b, value]")
         }

         let numbers = try cell.items.map { try CombineTable.group($0, key, content, place) }
         let pair = Array(numbers.dropLast())

         guard seen.insert(is_symmetric ? pair.sorted() : pair).inserted else
         {
            throw ManifestError("\(place): the pair \(JsonText.repr(cell[0])), \(JsonText.repr(cell[1])) is given " +
                                "twice")
         }

         found.append(Cell(a: pair[0], b: pair[1], value: numbers.last!))
      }

      self.key = key
      key_kind = CombineTable.KEY_KINDS.firstIndex(of: key == CombineTable.TYPE_KEY ? "type" : "field")!
      field = fields.contains(key) && key != CombineTable.TYPE_KEY ? fields.firstIndex(of: key)! : BattleChecks.NONE8
      self.inputs = inputs.integers
      symmetric = is_symmetric
      self.cells = found
   }
}
