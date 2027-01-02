/// Puts keys in a place of their own: people read manifests, so new keys go where they belong.
extension JsonObject
{
   /// Gives the object other entries.
   func replace(_ entries: [(String, Json)])
   {
      keys.forEach(remove)
      entries.forEach { self[$0.0] = $0.1 }
   }

   /// Adds entries before the first of some keys, or at the end when there is none of them.
   func insert(_ added: [(String, Json)], before: (String) -> Bool)
   {
      var entries = Array(self.entries)
      entries.insert(contentsOf: added, at: entries.firstIndex { before($0.0) } ?? entries.count)
      replace(entries.map { ($0.0, $0.1) })
   }

   /// Adds entries after a key, or at the end when it is missing.
   func insert(_ added: [(String, Json)], after key: String)
   {
      var entries = Array(self.entries)
      entries.insert(contentsOf: added, at: entries.firstIndex { $0.0 == key }.map { $0 + 1 } ?? entries.count)
      replace(entries.map { ($0.0, $0.1) })
   }
}
