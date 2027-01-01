import Foundation

/// Checks every compiler shares, with the engine compilers' wording.
public enum Manifests
{
   /// Key of editor-only data, dropped before compiling.
   private static let EDITOR_KEY = "editor"

   /// First character of keys that are dropped too.
   private static let PRIVATE_MARK = "_"

   /// Key of a connector plugin's block.
   static let EXTENSION_KEY = "ext"

   /// Key of a map's per-cell connector blocks.
   private static let CELL_EXTENSION_KEY = "cell_ext"

   /// Starting value of the asset key hash (FNV-1a, 32 bits).
   private static let HASH_BASIS: UInt32 = 0x811C9DC5

   /// Multiplier of the asset key hash.
   private static let HASH_PRIME: UInt32 = 0x01000193

   /// The key that means "the current list item", which no asset may hash to.
   private static let ITEM_KEY: UInt32 = 0xFFFFFFFF

   /// A copy without editor-only data.
   public static func strip(_ value: Json) -> Json
   {
      switch value
      {
         case .object(let source):
            return .object(strip(source))

         case .array(let source):
            return .array(JsonArray(source.items.map(strip)))

         default:
            return value
      }
   }

   /// A copy of an object without editor-only data.
   public static func strip(_ source: JsonObject) -> JsonObject
   {
      return JsonObject(source.entries.filter { key, _ in key != EDITOR_KEY && !key.hasPrefix(PRIVATE_MARK) }
                                      .map { ($0, strip($1)) })
   }

   /// A stripped map without its plugins' connector blocks, which are checked on their own.
   static func map_without_extensions(_ map: JsonObject) -> JsonObject
   {
      map.remove(EXTENSION_KEY)
      map.remove(CELL_EXTENSION_KEY)
      map.objects("layers").forEach { $0.remove(EXTENSION_KEY) }
      return map
   }

   /// A copy of a battle manifest without its plugins' connector blocks.
   static func battle_without_extensions(_ battle: JsonObject) -> JsonObject
   {
      let plain = battle.shallow_copy()
      plain.remove(EXTENSION_KEY)

      for key in BattleManifest.EXTENDED_LISTS
      {
         guard let listed = battle.array(key) else
         {
            continue
         }

         plain[key] = .array(JsonArray(listed.items.map { value in
            guard let entry = value.object, entry.has(EXTENSION_KEY) else
            {
               return value
            }

            let own = entry.shallow_copy()
            own.remove(EXTENSION_KEY)
            return .object(own)
         }))
      }

      return plain
   }

   /// Refuses anything but an object with known keys.
   @discardableResult
   public static func check_keys(_ value: Json, _ allowed: Set<String>, _ where_: String) throws -> JsonObject
   {
      guard let found = value.object else
      {
         throw ManifestError("\(where_): expected an object")
      }

      let unknown = found.keys.filter { !allowed.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): unknown key(s) \(unknown.joined(separator: ", "))")
      }

      return found
   }

   /// A whole number inside a range.
   @discardableResult
   public static func integer(_ value: Json, _ lowest: Int, _ highest: Int, _ where_: String) throws -> Int
   {
      guard let number = value.integer, number >= lowest, number <= highest else
      {
         throw ManifestError("\(where_): expected an integer \(lowest)-\(highest), got \(JsonText.repr(value))")
      }

      return number
   }

   /// A list, or an empty one when the key is missing.
   public static func list(_ from: JsonObject, _ key: String, _ message: String) throws -> JsonArray
   {
      guard let found = from.get(key, missing: []).array else
      {
         throw ManifestError(message)
      }

      return found
   }

   /// Text, or a default when the key is missing.
   public static func text(_ from: JsonObject, _ key: String, missing: Json = .null, _ where_: String) throws -> String
   {
      guard let found = from.get(key, missing: missing).text else
      {
         throw ManifestError("\(where_): \(key) must be text")
      }

      return found
   }

   /// The 32-bit key of an asset: a hash of its namespace and its name in capitals, runs of spaces counted as one.
   public static func asset_key(_ name_space: String, _ name: String, _ where_: String) throws -> UInt32
   {
      let capitals = name.precomposedStringWithCanonicalMapping.uppercased()
      let canonical = capitals.split(whereSeparator: \.isWhitespace).joined(separator: " ")
      let hash = "\(name_space):\(canonical)".utf8.reduce(HASH_BASIS) { ($0 ^ UInt32($1)) &* HASH_PRIME }

      guard hash != ITEM_KEY else
      {
         throw ManifestError("\(where_): \(JsonText.repr("\(name_space):\(name)")) hashes to the reserved $item " +
                             "key; rename the asset")
      }

      return hash
   }

   /// Whether a manifest's path is absolute on any system the tools run on: "/x", "C:..." or "//server/share", also
   /// written with backslashes.
   public static func is_absolute(_ path: String) -> Bool
   {
      if path.hasPrefix("/") || path.hasPrefix("\\")
      {
         return true
      }

      guard let first = path.first, first.isASCII, first.isLetter else
      {
         return false
      }

      return path.dropFirst().hasPrefix(":")
   }
}
