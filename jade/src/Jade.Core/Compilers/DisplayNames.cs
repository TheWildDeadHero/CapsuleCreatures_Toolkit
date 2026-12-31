using Jade.Core.Json;

namespace Jade.Core.Compilers;

/// <summary>
/// The names a player sees, and the world's advanced configuration that lets them repeat. By default two levels of
/// one kind may not show the same name.
/// </summary>
public static class DisplayNames
{
   /// <summary>The world manifest key of the advanced configuration.</summary>
   private const string ADVANCED_KEY = "advanced";

   /// <summary>The setting that lets shown names repeat, the only one there is.</summary>
   private const string DUPLICATES_KEY = "duplicate_display_names";

   /// <summary>Checks a world's advanced configuration and says whether shown names may repeat.</summary>
   /// <param name="world">The world manifest, without editor-only data.</param>
   /// <exception cref="ManifestError">A setting is unknown or not true or false.</exception>
   public static bool duplicates_allowed(JsonObject world)
   {
      object? raw = world.get(ADVANCED_KEY);

      if (raw is null)
      {
         return false;
      }

      if (raw is not JsonObject settings)
      {
         throw new ManifestError($"world {ADVANCED_KEY}: an object of settings ({DUPLICATES_KEY})");
      }

      List<string> unknown = settings.Keys.Where(k => k != DUPLICATES_KEY).Order(StringComparer.Ordinal).ToList();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"world {ADVANCED_KEY}: unknown setting(s) {string.Join(", ", unknown)} " +
                                 $"(the settings: {DUPLICATES_KEY})");
      }

      return settings.get(DUPLICATES_KEY, false) as bool? ??
             throw new ManifestError($"world {ADVANCED_KEY} {DUPLICATES_KEY}: true or false");
   }

   /// <summary>Says which two owners are the first to show the same name, or null when every name differs.</summary>
   /// <param name="shown">Each owner, as messages call it, and the name it shows, in the manifest's order.</param>
   public static string? repeated(IEnumerable<(string owner, string text)> shown)
   {
      Dictionary<string, string> first = [];

      foreach ((string owner, string text) in shown)
      {
         if (!first.TryAdd(text, owner))
         {
            return $"{owner} shows the same name {JsonText.repr(text)} as {first[text]} (shown names repeat only " +
                   $"with the world's \"{ADVANCED_KEY}\": {{\"{DUPLICATES_KEY}\": true}})";
         }
      }

      return null;
   }
}
