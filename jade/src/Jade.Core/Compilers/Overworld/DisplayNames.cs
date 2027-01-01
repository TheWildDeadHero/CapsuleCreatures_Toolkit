using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>The rule that names shown to the player are given once, and the world's switch that lifts it.</summary>
public static class DisplayNames
{
   /// <summary>The world's key of its advanced settings.</summary>
   public const string ADVANCED = "advanced";

   /// <summary>The setting that allows shown names twice.</summary>
   public const string DUPLICATES = "duplicate_display_names";

   /// <summary>Checks a world's advanced settings.</summary>
   public static void check_settings(JsonObject world)
   {
      if (world.get(ADVANCED) is not object raw)
      {
         return;
      }

      if (raw is not JsonObject settings)
      {
         throw new ManifestError($"world {ADVANCED}: an object of settings ({DUPLICATES})");
      }

      List<string> unknown = settings.Keys.Where(k => k != DUPLICATES).Order(Text.PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"world {ADVANCED}: unknown setting(s) {string.Join(", ", unknown)} " +
                                 $"(the settings: {DUPLICATES})");
      }

      if (settings.TryGetValue(DUPLICATES, out object? value) && value is not bool)
      {
         throw new ManifestError($"world {ADVANCED} {DUPLICATES}: true or false");
      }
   }

   /// <summary>Whether a world allows shown names twice.</summary>
   public static bool are_duplicates_allowed(JsonObject world)
   {
      return world.child(ADVANCED)?.get(DUPLICATES) is true;
   }

   /// <summary>What is wrong when two owners show the same name, or null.</summary>
   public static string? repeated(IEnumerable<(string owner, string name)> owners, JsonObject world)
   {
      Dictionary<string, string> first = [];

      foreach ((string owner, string name) in are_duplicates_allowed(world) ? [] : owners)
      {
         if (!first.TryAdd(name, owner))
         {
            return $"{owner} shows the same name {JsonText.repr(name)} as {first[name]} (shown names repeat only " +
                   $"with the world's \"{ADVANCED}\": {{\"{DUPLICATES}\": true}})";
         }
      }

      return null;
   }
}
