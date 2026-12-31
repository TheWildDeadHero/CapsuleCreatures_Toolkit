using System.Text.Json;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using Jade.Core.Worlds;

namespace Jade.Core.Assets.Doors;

/// <summary>The sounds a door can name: the manifest's own, and the constants of the game's scripts.</summary>
/// <param name="keys">Their keys.</param>
/// <param name="has_scripts">Whether the game's scripts were found.</param>
public sealed partial record DoorSounds(IReadOnlySet<string> keys, bool has_scripts)
{
   private const string PREFIX = "sound:";
   private const string WORLD_FILE = "world.json";

   /// <summary>The worlds near a manifest: the one its game names, else those in the folders around it.</summary>
   public static List<string> worlds_near(string manifest_path) => NearbyFiles.find(manifest_path, "maps", WORLD_FILE);

   /// <summary>Looks them up.</summary>
   public static DoorSounds of(Document manifest)
   {
      HashSet<string> keys = manifest.assets().Select(asset => PythonValues.text_of(asset.get("key")))
                                              .Where(key =>
                                                     key.StartsWith(PREFIX, StringComparison.Ordinal)).ToHashSet();

      if (scripts_near(manifest.path) is not string scripts)
      {
         return new DoorSounds(keys, false);
      }

      foreach (object? source in read(scripts)?.array("sources") ?? [])
      {
         keys.UnionWith(constants(Path.Combine(Path.GetDirectoryName(scripts)!, PythonValues.text_of(source)))
                           .Select(name => PREFIX + name));
      }

      return new DoorSounds(keys, true);
   }

   /// <summary>What is wrong with a door's sounds.</summary>
   public List<string> problems(JsonObject door)
   {
      string looked = has_scripts ? "a sound asset or a scripts constant"
                                  : "a sound asset (no scripts manifest found near the manifest)";
      return (door.child("sounds") ?? []).OrderBy(sound => sound.Key, PythonText.order).Select(sound =>
      {
         string where = $"warning: {PythonValues.text_of(door.get("key"))} {sound.Key} sound";
         return sound.Value is not string name || !name.StartsWith(PREFIX, StringComparison.Ordinal)
            ? $"{where} {JsonText.repr(sound.Value)} is no sound key ({PREFIX}NAME)"
            : keys.Contains(name) ? null : $"{where} {name}: the game has no such sound ({looked})";
      }).OfType<string>().ToList();
   }

   private static string? scripts_near(string manifest_path)
   {
      if (NearbyFiles.named(manifest_path, "scripts") is string named && File.Exists(named))
      {
         return named;
      }

      return worlds_near(manifest_path)
         .Select(world => read(world)?.text("scripts") is string scripts
                    ? PathText.real(Path.Combine(Path.GetDirectoryName(world)!, scripts)) : null)
         .FirstOrDefault(File.Exists);
   }

   private static IEnumerable<string> constants(string path)
   {
      try
      {
         return declaration().Matches(File.ReadAllText(path)).Select(match => match.Groups["name"].Value).ToList();
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return [];
      }
   }

   private static JsonObject? read(string path)
   {
      try
      {
         return JsonText.load(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return null;
      }
   }

   [GeneratedRegex(@"^[ \t]*const[ \t]+(?<name>[A-Za-z_]\w*)[ \t]*=", RegexOptions.Multiline)]
   private static partial Regex declaration();
}
