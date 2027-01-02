/// The numbers the engine knows asset keys by.
enum AssetKeys
{
   private static let WHERE = "asset"

   /// The number of a key as text, "namespace:NAME".
   static func hash(_ key: Json) throws -> Int { try AssetValues.key(key, WHERE) }
}
