/// Reads a battle manifest: its content (battle.json) and the structure manifest it names, as one object (the engine's
/// tools/battlec/manifest.py).
public enum BattleManifest
{
   /// Schema of the content manifest.
   public static let SCHEMA = "capsule.battle/1"

   /// Schema of the structure manifest.
   public static let STRUCTURE_SCHEMA = "capsule.structure/1"

   /// The content manifest's key that names the structure manifest.
   public static let STRUCTURE_KEY = "structure"

   private static let SCHEMA_KEY = "schema"
   private static let CONTENT_FILE = "battle.json"
   private static let STRUCTURE_FILE = "structure.json"
   private static let MIGRATION_COMMAND = "python3 tools/battle_split.py"

   /// Keys of the structure manifest besides its schema.
   public static let STRUCTURE_KEYS =
      ["monster_layout", "stats", "stages", "rules", "chart", "categories", "statuses", "volatiles", "weathers",
       "side_conditions", "field_conditions", "move_flags", "tags", "growth", "formats", "turn", "learn",
       "exp_policy", "generation", "terms", "resources", "category_by_type", "passive_slots", "species_fields",
       "hit_category_by_type", "pockets", "delayed_hits", "recruit", "storage", "transformation", "training",
       "weather_suppress_tag", "lead", "field_effects", "field_actions", "step_effects", "combine_methods", "eggs",
       "nursery", "nurseries", "calls", "transfer_eggs", "unowned_item_roll", "battle_context"]

   /// Keys of the content manifest.
   public static let CONTENT_KEYS =
      ["schema", "id", "ruleset", "structure", "types", "moves", "passives", "items", "traits", "species",
       "presenters", "parties", "messages", "effects", "texts", "cues", "shops", "ai_profiles"]

   private static let RETIRED_KEYS =
      [("stage_names", "stage_names is gone: each stage of \"stages\" has its \"label\" (and its name, kind, range " +
                       "and table)")]

   /// The lists whose entries may carry connector blocks.
   static let EXTENDED_LISTS = ["species", "moves", "items", "parties", "presenters"]

   /// Refuses keys a battle manifest's object does not know.
   static func check_keys(_ found: JsonObject, _ allowed: [String], _ where_: String) throws
   {
      let unknown = found.keys.filter { !allowed.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): unknown key(s) \(unknown.joined(separator: ", "))")
      }
   }

   private static func check_retired(_ manifest: JsonObject, _ where_: String) throws
   {
      if let (_, why) = RETIRED_KEYS.first(where: { manifest.has($0.0) })
      {
         throw ManifestError("\(where_): \(why)")
      }
   }

   static func load(_ path: String, _ sources: ManifestSources) throws -> Json
   {
      do
      {
         return try sources.load(path, path)
      }
      catch let error as ManifestError
      {
         // This compiler words a missing file differently.
         let prefix = "\(path): cannot read \(path): "

         guard error.message.hasPrefix(prefix) else
         {
            throw error
         }

         throw ManifestError("\(path): cannot read (\(error.message.dropFirst(prefix.count)))")
      }
   }

   private static func structure_path(_ battle: JsonObject, _ path: String) throws -> String
   {
      let where_ = Files.name(of: path)

      if battle[STRUCTURE_KEY].is_null
      {
         let inline = STRUCTURE_KEYS.filter(battle.has)

         guard inline.isEmpty else
         {
            let stem = where_.split(separator: ".").dropLast().joined(separator: ".")
            let split_file = where_ == CONTENT_FILE ? STRUCTURE_FILE : "\(stem).\(STRUCTURE_FILE)"
            throw ManifestError("\(where_): the battle structure (\(inline.joined(separator: ", "))) moved to its " +
                                "own manifest, \(STRUCTURE_SCHEMA); split this file with `\(MIGRATION_COMMAND) " +
                                "\(path)` (it writes \(split_file) and names it under \"\(STRUCTURE_KEY)\")")
         }
      }

      guard let name = battle.text(STRUCTURE_KEY), !name.isEmpty else
      {
         throw ManifestError("\(where_): \(STRUCTURE_KEY) must name a \(STRUCTURE_SCHEMA) file")
      }

      return Files.join(Files.folder(of: path), name)
   }

   /// The two manifests as one object, without connector blocks.
   public static func read(_ path: String, _ sources: ManifestSources) throws -> JsonObject
   {
      let where_ = Files.name(of: path)

      guard let battle = try load(path, sources).object, battle.text(SCHEMA_KEY) == SCHEMA else
      {
         throw ManifestError("\(where_): schema must be \(SCHEMA)")
      }

      try check_retired(battle, where_)
      let structure_path = try structure_path(battle, path)
      let structure_name = Files.name(of: structure_path)
      let moved = STRUCTURE_KEYS.filter(battle.has)

      guard moved.isEmpty else
      {
         throw ManifestError("\(where_): \(moved.joined(separator: ", ")) belong(s) in the structure manifest " +
                             "\(structure_name) (\(STRUCTURE_SCHEMA))")
      }

      let plain = Manifests.battle_without_extensions(battle)
      let own = battle.shallow_copy()
      own.remove(Manifests.EXTENSION_KEY)
      try check_keys(own, CONTENT_KEYS, where_)

      guard let structure = try load(structure_path, sources).object,
            structure.text(SCHEMA_KEY) == STRUCTURE_SCHEMA else
      {
         throw ManifestError("\(structure_name): schema must be \(STRUCTURE_SCHEMA)")
      }

      try check_retired(structure, structure_name)
      let content = CONTENT_KEYS.filter { $0 != SCHEMA_KEY && structure.has($0) }

      guard content.isEmpty else
      {
         throw ManifestError("\(structure_name): \(content.joined(separator: ", ")) belong(s) in the battle manifest " +
                             "\(where_) (\(SCHEMA))")
      }

      try check_keys(structure, [SCHEMA_KEY] + STRUCTURE_KEYS, structure_name)

      for (key, value) in structure.entries where key != SCHEMA_KEY
      {
         plain[key] = value
      }

      return plain
   }
}
