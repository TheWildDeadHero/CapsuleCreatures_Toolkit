/// Moves the structure keys of a single-file battle manifest, the form older games have, to a manifest of their own.
public enum BattleSplit
{
   private static let CONTENT_FILE = "battle.json"

   /// The refusal to open a single-file manifest before it is split.
   static func needed(_ path: String, _ keys: [String]) -> DocumentError
   {
      let name = Files.name(of: path)
      return DocumentError("\(name): single-file battle data (the structure keys \(BattleChecks.listed(keys)) are " +
                           "inline); split it into \(name) + \(Files.name(of: target(of: path))) " +
                           "(capsule-studio battle \(path) split) to open it")
   }

   /// The structure keys a battle manifest holds itself; none when it is split already.
   public static func inline_keys(_ path: String) throws -> [String]
   {
      let data = try JsonText.load(path)
      return data[BattleManifest.STRUCTURE_KEY].is_null ? BattleManifest.STRUCTURE_KEYS.filter(data.has) : []
   }

   /// The structure manifest `split` writes: structure.json beside a battle.json, NAME.structure.json beside others.
   public static func target(of path: String) -> String
   {
      let name = Files.name(of: path)
      let stem = name.split(separator: ".").dropLast().joined(separator: ".")
      let file = name == CONTENT_FILE ? BattleProject.STRUCTURE_FILE : "\(stem).\(BattleProject.STRUCTURE_FILE)"
      return Files.join(Files.folder(of: Files.full_path(path)), file)
   }

   /// The content manifest and the structure manifest of a single-file one. Keys keep their order.
   static func parts(_ merged: JsonObject, structure_name: String) throws -> (battle: JsonObject, structure: JsonObject)
   {
      let key = BattleManifest.STRUCTURE_KEY

      guard merged.text("schema") == BattleManifest.SCHEMA else
      {
         throw ManifestError("schema must be \(BattleManifest.SCHEMA)")
      }

      guard !merged.has(key) else
      {
         throw ManifestError("already split: it names the structure manifest \(JsonText.repr(merged[key]))")
      }

      let battle = JsonObject()
      let structure = JsonObject([("schema", .string(BattleManifest.STRUCTURE_SCHEMA))])

      // The structure is named after the ruleset, the other file the manifest names, else after the id.
      let before = [BattleProject.RULESET_KEY, "id"].first(where: merged.has)

      for (name, value) in merged.entries
      {
         if BattleManifest.STRUCTURE_KEYS.contains(name)
         {
            structure[name] = value
            continue
         }

         battle[name] = value

         if name == before
         {
            battle[key] = .string(structure_name)
         }
      }

      if before == nil
      {
         battle[key] = .string(structure_name)
      }

      return (battle, structure)
   }

   /// JSON one value per line, one space deeper each level, as the engine's split tool writes it.
   private static func text(_ value: Json, _ level: Int = 0) -> String
   {
      let outer = "\n" + String(repeating: " ", count: level)
      let inner = outer + " "

      if let object = value.object, object.count > 0
      {
         let rows = object.entries.map { "\(JsonText.format_flat(.string($0))): \(text($1, level + 1))" }
         return "{" + inner + rows.joined(separator: "," + inner) + outer + "}"
      }

      if let array = value.array, array.count > 0
      {
         return "[" + inner + array.items.map { text($0, level + 1) }.joined(separator: "," + inner) + outer + "]"
      }

      return JsonText.format_flat(value)
   }

   /// Splits a single-file manifest: writes the structure manifest and rewrites the battle manifest.
   /// - Parameter only_check: whether to write nothing.
   /// - Returns: the structure manifest's path and the keys that move there.
   @discardableResult
   public static func split(_ path: String, only_check: Bool = false) throws -> (path: String, keys: [String])
   {
      let target = target(of: path)

      do
      {
         let (battle, structure) = try parts(JsonText.load(path), structure_name: Files.name(of: target))

         guard !Files.exists(target) else
         {
            throw ManifestError("\(target) exists already; nothing written")
         }

         if !only_check
         {
            try Files.write(target, Array((text(.object(structure)) + "\n").utf8))
            try Files.write(path, Array((text(.object(battle)) + "\n").utf8))
         }

         return (target, structure.keys.filter(BattleManifest.STRUCTURE_KEYS.contains))
      }
      catch
      {
         throw DocumentError("\(path): \(words(for: error))")
      }
   }
}
