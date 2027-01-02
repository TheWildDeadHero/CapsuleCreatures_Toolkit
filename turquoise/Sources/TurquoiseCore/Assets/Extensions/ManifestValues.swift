/// Reads values the way the engine's tools do, which take a little more than what the manifests are meant to hold.
enum ManifestValues
{
   /// A value that must be an object.
   static func object(_ value: Json, _ where_: String) throws -> JsonObject
   {
      guard let found = value.object else
      {
         throw ManifestError("\(where_): \(JsonText.repr(value)) is no object")
      }

      return found
   }

   /// A field that must be an object; a missing one is empty.
   static func child(_ parent: JsonObject, _ key: String, _ where_: String) throws -> JsonObject
   {
      return parent.has(key) ? try object(parent[key], "\(where_): \(key)") : JsonObject()
   }

   /// A field that must be a list; a missing one is empty. A text is the list of its letters.
   static func items(_ parent: JsonObject, _ key: String, _ where_: String) throws -> [Json]
   {
      switch parent.get(key, missing: [])
      {
         case .array(let found):
            return found.items

         case .string(let text):
            return text.map { .string(String($0)) }

         case .object(let found):
            return found.keys.map(Json.string)

         case let value:
            throw ManifestError("\(where_): \(key): \(JsonText.repr(value)) is no list")
      }
   }

   /// A whole number; true counts as 1.
   static func whole(_ value: Json) -> Int? { value.integer ?? value.flag.map { $0 ? 1 : 0 } }

   /// A field's number, which may also be written as text; a missing one is 0.
   static func number(_ value: Json, _ where_: String) throws -> Int
   {
      if case .double(let number) = value, let cut = Int(exactly: number.rounded(.towardZero))
      {
         return cut
      }

      guard let number = whole(value) ?? value.text.flatMap({ Int($0.trimmed) }) else
      {
         throw ManifestError("\(where_): \(JsonText.repr(value)) is no number")
      }

      return number
   }
}
