/// A dictionary that keeps its keys in the order they were added.
public struct OrderedMap<Key: Hashable, Value>
{
   /// The keys, in order.
   public private(set) var keys: [Key] = []

   /// The values, in the keys' order.
   public private(set) var values: [Value] = []

   /// Where each key is.
   private var positions: [Key: Int] = [:]

   /// An empty map.
   public init()
   {
   }

   /// A map holding some entries.
   public init(_ entries: [(Key, Value)])
   {
      for (key, value) in entries
      {
         self[key] = value
      }
   }

   /// Entries held.
   public var count: Int { keys.count }

   /// Whether it holds nothing.
   public var is_empty: Bool { keys.isEmpty }

   /// The entries, in order.
   public var entries: Zip2Sequence<[Key], [Value]> { zip(keys, values) }

   /// Whether a key is held.
   public func contains(_ key: Key) -> Bool { positions[key] != nil }

   /// A key's value. A new key goes last; setting nil removes the key.
   public subscript(key: Key) -> Value?
   {
      get
      {
         return positions[key].map { values[$0] }
      }

      set
      {
         guard let new_value = newValue else
         {
            remove(key)
            return
         }

         if let position = positions[key]
         {
            values[position] = new_value
         }
         else
         {
            positions[key] = keys.count
            keys.append(key)
            values.append(new_value)
         }
      }
   }

   /// Removes a key, if it is held.
   public mutating func remove(_ key: Key)
   {
      guard let position = positions.removeValue(forKey: key) else
      {
         return
      }

      keys.remove(at: position)
      values.remove(at: position)

      for index in position..<keys.count
      {
         positions[keys[index]] = index
      }
   }

   /// Gives a key another name, keeping its place. Does nothing when the key is missing.
   public mutating func rename(_ key: Key, to new_key: Key)
   {
      guard key != new_key, contains(key) else
      {
         return
      }

      // Another entry with the new name goes first, which may move this one.
      remove(new_key)

      if let position = positions.removeValue(forKey: key)
      {
         keys[position] = new_key
         positions[new_key] = position
      }
   }
}
