@testable import TurquoiseCore

/// A value as JSON, member by member, for comparing compiled data with the Python compilers' dictionaries.
enum ValueDump
{
   /// Members that only help the compiler.
   private static let SKIPPED: Set = ["tree", "node"]

   /// A value as JSON; structures become objects with their members' names.
   static func json(_ value: Any) -> Json
   {
      switch value
      {
         case let value as DumpedValue:
            return value.dumped

         case let value as Json:
            return value

         case let value as Int:
            return .int(value)

         case let value as UInt8:
            return .int(Int(value))

         case let value as String:
            return .string(value)

         case let value as Bool:
            return .bool(value)

         default:
            return reflected(value)
      }
   }

   /// A map's key as text.
   static func key(_ value: Any) -> String
   {
      return (value as? OwnerKey).map { "\($0.kind) \($0.name)" } ?? "\(value)"
   }

   private static func reflected(_ value: Any) -> Json
   {
      let mirror = Mirror(reflecting: value)

      switch mirror.displayStyle
      {
         case .optional:
            return mirror.children.first.map { json($0.value) } ?? .null

         case .collection, .tuple:
            return .array(JsonArray(mirror.children.map { json($0.value) }))

         case .set:
            return .array(JsonArray(mirror.children.map { json($0.value) }.sorted { $0.words < $1.words }))

         case .struct, .class:
            let made = JsonObject()

            for case let (name?, member) in mirror.children where !SKIPPED.contains(name)
            {
               made[name] = json(member)
            }

            return .object(made)

         default:
            return .string("\(value)")
      }
   }
}

/// A value with its own form.
protocol DumpedValue
{
   var dumped: Json { get }
}

extension OrderedMap: DumpedValue
{
   var dumped: Json { .object(JsonObject(entries.map { (ValueDump.key($0), ValueDump.json($1)) })) }
}

extension Dictionary: DumpedValue
{
   var dumped: Json { .object(JsonObject(map { (ValueDump.key($0), ValueDump.json($1)) }.sorted { $0.0 < $1.0 })) }
}

extension JsonObject: DumpedValue
{
   var dumped: Json { .object(self) }
}

extension JsonArray: DumpedValue
{
   var dumped: Json { .array(self) }
}

extension ValueRange: DumpedValue
{
   var dumped: Json { json }
}

extension BattleValues.Ratio: DumpedValue
{
   var dumped: Json { json }
}

extension OwnerKey: DumpedValue
{
   var dumped: Json { [.string(kind), .string(name)] }
}

extension BattleConditions.Text: DumpedValue
{
   var dumped: Json
   {
      switch self
      {
         case .text(let codes):
            return ["text", .integers(codes)]

         case .message(let name):
            return ["message", .string(name)]
      }
   }
}
