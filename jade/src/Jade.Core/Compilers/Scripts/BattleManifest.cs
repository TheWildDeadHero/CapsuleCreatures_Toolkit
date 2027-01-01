using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>A game's battle.json together with the structure manifest it names.</summary>
/// <param name="data">Both as one object, without plugin data.</param>
/// <param name="structure_name">The structure manifest's file name.</param>
/// <param name="files">The files read.</param>
internal sealed partial record BattleManifest(JsonObject data, string structure_name, IReadOnlyList<string> files)
{
   private const string BATTLE_SCHEMA = "capsule.battle/1";
   private const string STRUCTURE_SCHEMA = "capsule.structure/1";
   private const string STRUCTURE_KEY = "structure";
   private const string EXTENSION_KEY = "ext";
   private const string RETIRED_KEY = "stage_names";

   private static readonly string[] structure_keys =
   [
      "monster_layout", "stats", "stages", "rules", "chart", "categories", "statuses", "volatiles", "weathers",
      "side_conditions", "field_conditions", "move_flags", "tags", "growth", "formats", "turn", "learn", "exp_policy",
      "generation", "terms", "resources", "category_by_type", "passive_slots", "species_fields",
      "hit_category_by_type", "pockets", "delayed_hits", "recruit", "storage", "transformation", "training",
      "weather_suppress_tag", "lead", "field_effects", "field_actions", "step_effects", "combine_methods", "eggs",
      "nursery", "nurseries", "calls", "transfer_eggs", "unowned_item_roll", "battle_context",
   ];

   private static readonly string[] battle_keys =
   [
      "schema", "id", "ruleset", STRUCTURE_KEY, "types", "moves", "passives", "items", "traits", "species",
      "presenters", "parties", "messages", "effects", "texts", "cues", "shops", "ai_profiles",
   ];

   private static readonly string[] extended_lists = ["species", "moves", "items", "parties", "presenters"];

   /// <summary>Reads a battle.</summary>
   /// <param name="path">Its battle.json.</param>
   /// <exception cref="ManifestError">A file cannot be read or breaks a rule.</exception>
   public static BattleManifest load(string path)
   {
      string full = PathText.real(path);
      string where = Path.GetFileName(full);
      JsonObject battle = read(full, where, BATTLE_SCHEMA);
      string structure_path = PathText.real(Path.Combine(Path.GetDirectoryName(full)!, structure_of(battle, full)));

      if (listed(structure_keys, battle) is { Length: > 0 } moved)
      {
         throw new ManifestError($"{where}: {moved} belong(s) in the structure manifest " +
                                 $"{Path.GetFileName(battle.text(STRUCTURE_KEY))} ({STRUCTURE_SCHEMA})");
      }

      check_keys(battle, [.. battle_keys, EXTENSION_KEY], where);
      string structure_name = Path.GetFileName(structure_path);
      JsonObject structure = read(structure_path, structure_name, STRUCTURE_SCHEMA);

      if (listed(battle_keys.Where(key => key != "schema"), structure) is { Length: > 0 } content)
      {
         throw new ManifestError($"{structure_name}: {content} belong(s) in the battle manifest {where} " +
                                 $"({BATTLE_SCHEMA})");
      }

      check_keys(structure, ["schema", .. structure_keys], structure_name);
      JsonObject merged = [];

      foreach ((string key, object? value) in battle.Concat(structure.Where(entry => entry.Key != "schema")))
      {
         if (key != EXTENSION_KEY)
         {
            merged[key] = extended_lists.Contains(key) && value is JsonArray list ? without_extensions(list) : value;
         }
      }

      return new BattleManifest(merged, structure_name, [full, structure_path]);
   }

   /// <summary>Refuses keys a manifest does not know, in the battle compiler's words.</summary>
   public static JsonObject check_keys(object? value, IEnumerable<string> allowed, string where)
   {
      if (value is not JsonObject found)
      {
         throw new ManifestError($"{where}: must be an object");
      }

      List<string> unknown = found.Keys.Except(allowed).Order(PythonText.order).ToList();
      return unknown.Count == 0
         ? found
         : throw new ManifestError($"{where}: unknown key(s) {string.Join(", ", unknown)}");
   }

   /// <summary>A whole number in a range, in the battle compiler's words.</summary>
   public static int integer(object? value, long lowest, long highest, string where)
   {
      return value is long number && number >= lowest && number <= highest
         ? (int)number
         : throw new ManifestError($"{where}: must be an integer {lowest}-{highest}, got {JsonText.repr(value)}");
   }

   /// <summary>Whether a text is a lower-case identifier.</summary>
   public static bool is_identifier(string text) => identifier().IsMatch(text);

   /// <summary>How many characters a text has.</summary>
   public static int characters(string text) => text.EnumerateRunes().Count();

   /// <summary>The label of an entry; its name when it has none.</summary>
   public static string label_of(JsonObject entry, string missing, string where)
   {
      const int LONGEST = 16;
      return entry.get("label", missing) is string { Length: > 0 } label && characters(label) <= LONGEST
         ? label
         : throw new ManifestError($"{where}.label: 1 to {LONGEST} letters");
   }

   private static string structure_of(JsonObject battle, string path)
   {
      string where = Path.GetFileName(path);

      if (battle.get(STRUCTURE_KEY) is null && listed(structure_keys, battle) is { Length: > 0 } inline)
      {
         string wanted = where == "battle.json" ? "structure.json"
            : Path.GetFileNameWithoutExtension(where) + ".structure.json";
         throw new ManifestError(
            $"{where}: the battle structure ({inline}) moved to its own manifest, {STRUCTURE_SCHEMA}; split this " +
            $"file with `python3 tools/battle_split.py {path}` (it writes {wanted} and names it under " +
            $"\"{STRUCTURE_KEY}\")");
      }

      return battle.text(STRUCTURE_KEY) is { Length: > 0 } name
         ? name
         : throw new ManifestError($"{where}: {STRUCTURE_KEY} must name a {STRUCTURE_SCHEMA} file");
   }

   private static JsonObject read(string path, string where, string schema)
   {
      object? value;

      try
      {
         value = Manifests.strip(ManifestFiles.json(path));
      }
      catch (UnreadableFile e)
      {
         throw new ManifestError($"{path}: {(e.is_refused ? "cannot read" : "invalid JSON")} ({e.reason})");
      }

      if (value is not JsonObject found || found.text("schema") != schema)
      {
         throw new ManifestError($"{where}: schema must be {schema}");
      }

      return !found.ContainsKey(RETIRED_KEY) ? found : throw new ManifestError(
         $"{where}: stage_names is gone: each stage of \"stages\" has its \"label\" (and its name, kind, range and " +
         "table)");
   }

   private static string listed(IEnumerable<string> keys, JsonObject manifest)
   {
      return string.Join(", ", keys.Where(manifest.ContainsKey));
   }

   private static JsonArray without_extensions(JsonArray list)
   {
      return new JsonArray(list.Select(entry =>
      {
         if (entry is not JsonObject found || !found.ContainsKey(EXTENSION_KEY))
         {
            return entry;
         }

         JsonObject kept = [];

         foreach ((string key, object? value) in found.Where(part => part.Key != EXTENSION_KEY))
         {
            kept[key] = value;
         }

         return kept;
      }));
   }

   [GeneratedRegex(@"\A[a-z][a-z0-9_]*\z")]
   private static partial Regex identifier();
}
