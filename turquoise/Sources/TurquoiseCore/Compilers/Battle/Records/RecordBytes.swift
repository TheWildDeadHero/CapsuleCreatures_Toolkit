/// The bytes of a creature's record. Fields are packed bit by bit, the lowest first.
struct RecordBytes
{
   private let table: RecordTable
   private(set) var bytes: [UInt8]

   /// A new record: the game's own roles at their defaults, everything else 0.
   init(_ table: RecordTable)
   {
      self.table = table
      bytes = [UInt8](repeating: 0, count: table.bytes)

      for role in table.roles
      {
         (0..<role.count).forEach { set(role, $0, role.default_value) }
      }
   }

   /// A record with some values by role: numbers, `{stat: number}` for the roles of stats, or lists.
   init(_ table: RecordTable, _ values: JsonObject) throws
   {
      self.init(table)

      for (name, value) in values.entries
      {
         guard let role = table.role(name) else
         {
            throw DocumentError("the layout holds no role \(JsonText.repr(name))")
         }

         for (element, given) in try RecordBytes.elements(table, role, value)
         {
            guard let number = given.whole, (0...role.max_value).contains(number) else
            {
               throw DocumentError("\(name)[\(element)]: \(JsonText.repr(given)) does not fit \(role.width) bits")
            }

            set(role, element, number)
         }
      }
   }

   private static func elements(_ table: RecordTable, _ role: RecordTable.Role,
                                _ value: Json) throws -> [(element: Int, value: Json)]
   {
      if role.is_per_stat
      {
         guard let stats = value.object else
         {
            throw DocumentError("\(role.name): a per-stat role takes {stat name: value}")
         }

         let unknown = Set(stats.keys).subtracting(table.stat_names).sorted()

         guard unknown.isEmpty else
         {
            throw DocumentError("\(role.name): no stat \(BattleChecks.listed(unknown))")
         }

         return stats.entries.map { stat, value in (table.stat_names.firstIndex(of: stat) ?? 0, value) }
      }

      let values = value.array?.items ?? [value]

      guard values.count <= role.count else
      {
         throw DocumentError("\(role.name): at most \(role.count) elements")
      }

      return Array(values.enumerated()).map { ($0.offset, $0.element) }
   }

   func value(_ role: RecordTable.Role, _ element: Int) -> Int
   {
      let start = role.offset + element * role.width

      return (0..<role.width).reduce(0) { value, bit in
         let at = start + bit
         return value | Int(bytes[at / UInt8.bitWidth] >> (at % UInt8.bitWidth) & 1) << bit
      }
   }

   /// Writes an element; bits above its width are dropped.
   mutating func set(_ role: RecordTable.Role, _ element: Int, _ value: Int)
   {
      let start = role.offset + element * role.width

      for bit in 0..<role.width
      {
         let at = start + bit
         let mask = UInt8(1) << (at % UInt8.bitWidth)
         bytes[at / UInt8.bitWidth] = value >> bit & 1 == 1 ? bytes[at / UInt8.bitWidth] | mask
                                                            : bytes[at / UInt8.bitWidth] & ~mask
      }
   }

   /// The values by role.
   var values: JsonObject
   {
      return JsonObject(table.roles.map { role in
         let values = (0..<role.count).map { Json.int(value(role, $0)) }

         if role.is_per_stat
         {
            return (role.name, .object(JsonObject(Array(zip(table.stat_names, values)))))
         }

         return (role.name, role.is_single ? values[0] : .array(JsonArray(values)))
      })
   }
}
