/// A JSON object that keeps its keys in file order, so a saved manifest diffs cleanly.
public final class JsonObject: Equatable
{
   private var content: OrderedMap<String, Json>

   /// An empty object.
   public init()
   {
      content = OrderedMap()
   }

   /// An object holding some entries.
   public init(_ entries: [(String, Json)])
   {
      content = OrderedMap(entries)
   }

   private init(content: OrderedMap<String, Json>)
   {
      self.content = content
   }

   /// The keys, in file order.
   public var keys: [String] { content.keys }

   /// The keys and values, in file order.
   public var entries: Zip2Sequence<[String], [Json]> { content.entries }

   /// Entries held.
   public var count: Int { content.count }

   /// Whether a key is present, also with the value null.
   public func has(_ key: String) -> Bool { content.contains(key) }

   /// A key's value, or null when it is missing. A new key goes last.
   public subscript(key: String) -> Json
   {
      get { content[key] ?? .null }
      set { content[key] = newValue }
   }

   /// A key's value, or a default when the key is missing (a stored null stays null).
   public func get(_ key: String, missing: Json) -> Json { content[key] ?? missing }

   /// The array a key holds, or nil when it holds something else.
   public func array(_ key: String) -> JsonArray? { self[key].array }

   /// The object a key holds, or nil when it holds something else.
   public func child(_ key: String) -> JsonObject? { self[key].object }

   /// The text a key holds, or nil when it holds something else.
   public func text(_ key: String) -> String? { self[key].text }

   /// The whole number a key holds, or nil when it holds something else.
   public func integer(_ key: String) -> Int? { self[key].integer }

   /// The objects of the array a key holds (none when it holds something else).
   public func objects(_ key: String) -> [JsonObject] { array(key)?.objects ?? [] }

   /// The texts of the array a key holds (none when it holds something else).
   public func texts(_ key: String) -> [String] { array(key)?.texts ?? [] }

   /// The array a key holds, added empty when there is none.
   public func array_or_new(_ key: String) -> JsonArray
   {
      if let found = array(key)
      {
         return found
      }

      let made = JsonArray()
      self[key] = .array(made)
      return made
   }

   /// The object a key holds, added empty when there is none.
   public func child_or_new(_ key: String) -> JsonObject
   {
      if let found = child(key)
      {
         return found
      }

      let made = JsonObject()
      self[key] = .object(made)
      return made
   }

   /// Removes a key, if it is present.
   public func remove(_ key: String) { content.remove(key) }

   /// Takes over the keys and values of another object.
   func replace(with other: JsonObject) { content = other.content }

   /// Gives a key another name, keeping its place.
   public func rename(_ key: String, to new_key: String) { content.rename(key, to: new_key) }

   /// A copy sharing no container with this one.
   public func copy() -> JsonObject
   {
      return JsonObject(entries.map { ($0, $1.copy()) })
   }

   /// A copy sharing the values with this one.
   public func shallow_copy() -> JsonObject { JsonObject(content: content) }

   /// Whether both hold the same values; the order of the keys does not count.
   public static func == (a: JsonObject, b: JsonObject) -> Bool
   {
      return a === b || (a.count == b.count && a.entries.allSatisfy { key, value in b.content[key] == value })
   }
}

/// A JSON array.
public final class JsonArray: Equatable
{
   /// The entries.
   public var items: [Json]

   /// An array holding some values.
   public init(_ items: [Json] = [])
   {
      self.items = items
   }

   /// An array holding one value a number of times.
   public convenience init(repeating value: Json, count: Int)
   {
      self.init(Array(repeating: value, count: count))
   }

   /// Entries held.
   public var count: Int { items.count }

   /// One entry.
   public subscript(index: Int) -> Json
   {
      get { items[index] }
      set { items[index] = newValue }
   }

   /// The objects among the entries.
   public var objects: [JsonObject] { items.compactMap(\.object) }

   /// The arrays among the entries.
   public var arrays: [JsonArray] { items.compactMap(\.array) }

   /// The texts among the entries.
   public var texts: [String] { items.compactMap(\.text) }

   /// The whole numbers among the entries.
   public var integers: [Int] { items.compactMap(\.integer) }

   /// Adds an entry at the end.
   public func append(_ value: Json) { items.append(value) }

   /// Where an object is, compared by identity.
   public func position(of wanted: JsonObject) -> Int?
   {
      return items.firstIndex { $0.object === wanted }
   }

   /// A copy sharing no container with this one.
   public func copy() -> JsonArray { JsonArray(items.map { $0.copy() }) }

   /// Whether both hold the same values in the same order.
   public static func == (a: JsonArray, b: JsonArray) -> Bool { a === b || a.items == b.items }
}
