using System.Text.Json;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>What a world takes from its game's battle data: names of species and items, and the level cap.</summary>
public sealed class BattleNames
{
   private const string BATTLE_SCHEMA = "capsule.battle/1";
   private const string STRUCTURE_SCHEMA = "capsule.structure/1";
   private const string STRUCTURE_KEY = "structure";
   private const int DEFAULT_LEVEL_MAX = 255;
   private const int MIN_LEVEL_MAX = 2;

   private readonly Dictionary<uint, int> index_by_key;

   private BattleNames(string file, JsonObject battle, JsonObject structure)
   {
      this.file = file;
      this.battle = battle;
      this.structure = structure;
      List<string> given = [];

      foreach (JsonObject entry in battle.array("species")?.objects() ?? [])
      {
         given.Add(entry.text("name") is { Length: > 0 } name ? name : throw new ManifestError(
            $"world battle: {file}: every species needs a name"));
      }

      List<(uint key, string name)> keyed = given
         .Select(name => (Manifests.asset_key("species", name, $"battle species {JsonText.repr(name)}"), name))
         .OrderBy(s => s.Item1).ThenBy(s => s.name, Text.PythonText.order).ToList();
      species = keyed.Select(s => s.name).ToList();
      index_by_key = keyed.Select((s, i) => (s.key, i)).GroupBy(s => s.key).ToDictionary(g => g.Key, g => g.Last().i);
      items = battle.array("items")?.objects().Select(i => i.text("name") ?? "").ToList() ?? [];
      level_max = structure.child("rules")?.get("level_max") is long and >= MIN_LEVEL_MAX and <= DEFAULT_LEVEL_MAX
                     and long highest
         ? (int)highest
         : DEFAULT_LEVEL_MAX;
      context = structure.child("battle_context") ?? [];
   }

   /// <summary>The battle manifest's file name.</summary>
   public string file { get; }

   /// <summary>The species in the order of their asset keys.</summary>
   public IReadOnlyList<string> species { get; }

   /// <summary>The items, in order.</summary>
   public IReadOnlyList<string> items { get; }

   /// <summary>The moves, in order.</summary>
   public IReadOnlyList<string> moves =>
      battle.array("moves")?.objects().Select(move => Rules.text_of(move.get("name"))).ToList() ?? [];

   /// <summary>The battle manifest.</summary>
   internal JsonObject battle { get; }

   /// <summary>Its structure.</summary>
   internal JsonObject structure { get; }

   /// <summary>The highest level.</summary>
   public int level_max { get; }

   /// <summary>The names of the world the battle data relies on.</summary>
   public JsonObject context { get; }

   /// <summary>Reads a battle manifest and its structure.</summary>
   /// <param name="path">The battle manifest.</param>
   /// <param name="files">Where manifests are read.</param>
   public static BattleNames load(string path, WorldFiles files)
   {
      string file = Path.GetFileName(path);

      if (files.load(path, "world battle") is not JsonObject battle || battle.text("schema") != BATTLE_SCHEMA)
      {
         throw new ManifestError($"world battle: {file} is not a {BATTLE_SCHEMA} manifest");
      }

      if (battle.text(STRUCTURE_KEY) is not { Length: > 0 } relative)
      {
         throw new ManifestError($"world battle: {file}: {STRUCTURE_KEY} must name a {STRUCTURE_SCHEMA} file");
      }

      string structure_path = WorldFiles.resolve(Path.GetDirectoryName(Path.GetFullPath(path))!, relative);
      return files.load(structure_path, "world battle") is JsonObject structure &&
             structure.text("schema") == STRUCTURE_SCHEMA
         ? new BattleNames(file, battle, structure)
         : throw new ManifestError($"world battle: {Path.GetFileName(structure_path)}: schema must be " +
                                   STRUCTURE_SCHEMA);
   }

   /// <summary>A species' number.</summary>
   public int species_index(object? name, string where)
   {
      if (name is not string text || text.Trim().Length == 0)
      {
         throw new ManifestError($"{where}: species needs a name");
      }

      return index_by_key.TryGetValue(Manifests.asset_key("species", text, where), out int index)
         ? index
         : throw new ManifestError($"{where}: unknown species {JsonText.repr(name)} (not in {file})");
   }

   /// <summary>Refuses a world whose lists differ from those the battle data was made for.</summary>
   /// <param name="key">"encounter_methods" or "map_kinds".</param>
   /// <param name="given">The world's names, or null when it states none.</param>
   public void check_world(string key, IReadOnlyList<string>? given)
   {
      List<string> expected = context.array(key)?.OfType<string>().ToList() ?? [];

      if (given is not null && expected.Count > 0 && !expected.SequenceEqual(given))
      {
         throw new ManifestError($"world battle: the battle structure's battle_context.{key} " +
                                 $"({string.Join(", ", expected)}) must be the world's {key} in its order " +
                                 $"({given.listed("none")})");
      }
   }
}
