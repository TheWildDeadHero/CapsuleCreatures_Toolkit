/// The kinds of a game's assets by key, for the checks of what scripts refer to. The manifest itself is checked
/// elsewhere; here only what keeps it from being read is an error.
enum AssetKinds
{
   private static let TABLE_SCHEMA = "capsule.texts/1"
   private static let TEXT = "text"

   static func read(_ path: String) throws -> [UInt32: String]
   {
      var kinds: [UInt32: String] = [:]
      var seen: Set<String> = []
      try add(path, to: &kinds, &seen)
      return kinds
   }

   private static func add(_ path: String, to kinds: inout [UInt32: String], _ seen: inout Set<String>) throws
   {
      let manifest = try JsonText.load(path)
      let folder = Files.folder(of: path)

      for asset in manifest.objects("assets")
      {
         note(asset["key"], asset.text("kind") ?? "", &kinds)
      }

      for relative in manifest.texts("text_tables")
      {
         let table = try JsonText.load(Files.join(folder, relative))

         guard table.text("schema") == TABLE_SCHEMA, let texts = table.child("texts") else
         {
            throw ManifestError("\(Files.name(of: relative)): schema must be \(JsonText.repr(TABLE_SCHEMA)), with texts")
         }

         texts.keys.forEach { note(.string($0), TEXT, &kinds) }
      }

      for relative in manifest.texts("includes")
      {
         let included = Files.join(folder, relative)

         guard seen.insert(included).inserted else
         {
            throw ManifestError("includes: \(relative) is included twice (or includes itself)")
         }

         try add(included, to: &kinds, &seen)
      }
   }

   /// A key that is none is the asset compiler's to report.
   private static func note(_ key: Json, _ kind: String, _ kinds: inout [UInt32: String])
   {
      if let key = try? SequenceValue.asset(key, "asset")
      {
         kinds[UInt32(key)] = kind
      }
   }
}
