using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Reads the manifests a battle is made of.</summary>
/// <param name="sources">Unsaved manifests and effect texts by their full paths, or null.</param>
internal sealed class BattleSource(IReadOnlyDictionary<string, object?>? sources = null)
{
   /// <summary>The schema of a battle.</summary>
   public const string SCHEMA = "capsule.battle/1";

   /// <summary>The schema of a battle's structure.</summary>
   public const string STRUCTURE_SCHEMA = "capsule.structure/1";

   /// <summary>Names a battle's structure.</summary>
   public const string STRUCTURE = "structure";

   /// <summary>Names a battle's ruleset.</summary>
   public const string RULESET = "ruleset";

   private const string SCHEMA_KEY = "schema";
   private const string EXTENSIONS = "ext";
   private const string RETIRED = "stage_names";

   private const string RETIRED_MESSAGE =
      "stage_names is gone: each stage of \"stages\" has its \"label\" (and its name, kind, range and table)";

   private static readonly IReadOnlyList<string> extended = ["species", "moves", "items", "parties", "presenters"];

   /// <summary>The keys of a structure.</summary>
   public static readonly IReadOnlyList<string> STRUCTURE_KEYS =
   [
      "monster_layout", "stats", "stages", "rules", "chart", "categories", "statuses", "volatiles", "weathers",
      "side_conditions", "field_conditions", "move_flags", "tags", "growth", "formats", "turn", "learn", "exp_policy",
      "generation", "terms", "resources", "category_by_type", "passive_slots", "species_fields",
      "hit_category_by_type", "pockets", "delayed_hits", "recruit", "storage", "transformation", "training",
      "weather_suppress_tag", "lead", "field_effects", "field_actions", "step_effects", "combine_methods", "eggs",
      "nursery", "nurseries", "calls", "transfer_eggs", "unowned_item_roll", "battle_context",
   ];

   /// <summary>The keys of a battle.</summary>
   public static readonly IReadOnlyList<string> BATTLE_KEYS =
   [
      SCHEMA_KEY, "id", RULESET, STRUCTURE, "types", "moves", "passives", "items", "traits", "species", "presenters",
      "parties", "messages", "effects", "texts", "cues", "shops", "ai_profiles",
   ];

   private static readonly HashSet<string> battle_keys = [.. BATTLE_KEYS];
   private static readonly HashSet<string> structure_keys = [SCHEMA_KEY, .. STRUCTURE_KEYS];

   /// <summary>The files that were read, in order.</summary>
   public List<string> files { get; } = [];

   /// <summary>A manifest without the editor's notes.</summary>
   public object? read(string path)
   {
      if (sources is not null && sources.TryGetValue(path, out object? given))
      {
         return Manifests.strip(given);
      }

      try
      {
         return Manifests.strip(JsonText.parse(File.ReadAllText(path)));
      }
      catch (Exception error) when (error is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{path}: cannot read ({reason(error, path)})");
      }
      catch (System.Text.Json.JsonException error)
      {
         throw new ManifestError($"{path}: invalid JSON ({error.Message})");
      }
   }

   /// <summary>The text of an effect source.</summary>
   /// <param name="path">Its full path.</param>
   /// <param name="name">What the battle calls it.</param>
   /// <param name="where">The battle's name, for messages.</param>
   public string read_effects(string path, string name, string where)
   {
      files.Add(path);

      if (sources is not null && sources.TryGetValue(path, out object? given))
      {
         return given as string ??
            throw new ManifestError($"{where}: the unsaved source of {name} must be its text");
      }

      if (!File.Exists(path))
      {
         throw new ManifestError($"{where}: effects lists {name}, which does not exist");
      }

      try
      {
         return File.ReadAllText(path);
      }
      catch (Exception error) when (error is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{where}: cannot read {name} ({reason(error, path)})");
      }
   }

   /// <summary>A battle with its structure in one manifest.</summary>
   /// <param name="path">The battle's path.</param>
   public JsonObject read_battle(string path)
   {
      string full = PathText.real(path);
      (JsonObject battle, JsonObject structure, string structure_path) = read_parts(full);
      files.AddRange([full, structure_path]);
      JsonObject merged = merge(battle, structure);
      merged.Remove(EXTENSIONS);

      foreach (string key in extended)
      {
         if (merged.array(key) is JsonArray entries)
         {
            merged[key] = new JsonArray(entries.Select(without_extension));
         }
      }

      return merged;
   }

   /// <summary>A battle, its structure and the structure's path.</summary>
   public (JsonObject battle, JsonObject structure, string structure_path) read_parts(string path)
   {
      string where = Path.GetFileName(path);
      JsonObject battle = checked_manifest(read(path), SCHEMA, where);
      string structure_path = structure_path_of(battle, path);
      List<string> moved = STRUCTURE_KEYS.Where(battle.ContainsKey).ToList();

      if (moved.Count > 0)
      {
         throw new ManifestError($"{where}: {string.Join(", ", moved)} belong(s) in the structure manifest " +
                                 $"{Path.GetFileName(battle.text(STRUCTURE))} ({STRUCTURE_SCHEMA})");
      }

      check_keys(new JsonObject(battle.Where(entry => entry.Key != EXTENSIONS)), battle_keys, where);
      string structure_where = Path.GetFileName(structure_path);
      JsonObject structure = checked_manifest(read(structure_path), STRUCTURE_SCHEMA, structure_where);
      List<string> content = BATTLE_KEYS.Where(key => key != SCHEMA_KEY && structure.ContainsKey(key)).ToList();

      if (content.Count > 0)
      {
         throw new ManifestError($"{structure_where}: {string.Join(", ", content)} belong(s) in the battle manifest " +
                                 $"{where} ({SCHEMA})");
      }

      check_keys(structure, structure_keys, structure_where);
      return (battle, structure, structure_path);
   }

   /// <summary>Takes the structure out of a battle that is one manifest.</summary>
   /// <param name="merged">The battle.</param>
   /// <param name="name">The structure's file, as the battle will name it.</param>
   /// <returns>The battle that is left, and its structure.</returns>
   public static (JsonObject battle, JsonObject structure) split(JsonObject merged, string name)
   {
      if (merged.text(SCHEMA_KEY) != SCHEMA)
      {
         throw new ManifestError($"schema must be {SCHEMA}");
      }

      if (merged.ContainsKey(STRUCTURE))
      {
         throw new ManifestError($"already split: it names the structure manifest " +
                                 $"{JsonText.repr(merged[STRUCTURE])}");
      }

      JsonObject structure = new() { [SCHEMA_KEY] = STRUCTURE_SCHEMA };

      foreach ((string key, object? value) in merged.Where(entry => STRUCTURE_KEYS.Contains(entry.Key)))
      {
         structure[key] = value;
      }

      JsonObject battle = [];
      string? after = merged.ContainsKey(RULESET) ? RULESET : merged.ContainsKey("id") ? "id" : null;

      foreach ((string key, object? value) in merged.Where(entry => !STRUCTURE_KEYS.Contains(entry.Key)))
      {
         battle[key] = value;

         if (key == after)
         {
            battle[STRUCTURE] = name;
         }
      }

      battle.TryAdd(STRUCTURE, name);
      return (battle, structure);
   }

   /// <summary>A battle and its structure in one manifest.</summary>
   public static JsonObject merge(JsonObject battle, JsonObject structure)
   {
      JsonObject merged = new(battle);

      foreach ((string key, object? value) in structure.Where(entry => entry.Key != SCHEMA_KEY))
      {
         merged[key] = value;
      }

      return merged;
   }

   /// <summary>The full path of a battle's structure.</summary>
   public static string structure_path_of(JsonObject battle, string path)
   {
      string where = Path.GetFileName(path);
      List<string> inline = STRUCTURE_KEYS.Where(battle.ContainsKey).ToList();

      if (battle.get(STRUCTURE) is null && inline.Count > 0)
      {
         throw new ManifestError(
            $"{where}: the battle structure ({string.Join(", ", inline)}) moved to its own manifest, " +
            $"{STRUCTURE_SCHEMA}; split this file with `python3 tools/battle_split.py {path}` (it writes " +
            $"{structure_file_for(where)} and names it under \"{STRUCTURE}\")");
      }

      return battle.text(STRUCTURE) is { Length: > 0 } name
         ? PathText.real(Path.Combine(Path.GetDirectoryName(path)!, name))
         : throw new ManifestError($"{where}: {STRUCTURE} must name a {STRUCTURE_SCHEMA} file");
   }

   /// <summary>How a new structure of a battle's file is called.</summary>
   public static string structure_file_for(string battle)
   {
      return battle == "battle.json" ? "structure.json" : Path.GetFileNameWithoutExtension(battle) + ".structure.json";
   }

   private static JsonObject checked_manifest(object? value, string schema, string where)
   {
      if (value is not JsonObject manifest || manifest.text(SCHEMA_KEY) != schema)
      {
         throw new ManifestError($"{where}: schema must be {schema}");
      }

      return !manifest.ContainsKey(RETIRED) ? manifest : throw new ManifestError($"{where}: {RETIRED_MESSAGE}");
   }

   private static object? without_extension(object? entry)
   {
      return entry is JsonObject given && given.ContainsKey(EXTENSIONS)
         ? new JsonObject(given.Where(one => one.Key != EXTENSIONS))
         : entry;
   }

   private static string reason(Exception error, string path)
   {
      return Directory.Exists(path) ? "Is a directory"
         : error is FileNotFoundException or DirectoryNotFoundException ? "No such file or directory" : error.Message;
   }
}
