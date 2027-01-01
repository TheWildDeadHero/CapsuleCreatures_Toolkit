using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A level of the world.</summary>
/// <param name="index">Its number: what cells hold.</param>
/// <param name="name">Its name.</param>
/// <param name="meets">What it meets, as the manifest says it: "all", "same" or a list of levels.</param>
/// <param name="on_arrive">Whether arriving on it takes the level or keeps the walker's.</param>
/// <param name="priority">The priority sprites draw at.</param>
/// <param name="met">The levels it meets.</param>
public sealed record LevelRow(int index, string? name, object? meets, object? on_arrive, object? priority,
                              IReadOnlyList<int> met);

/// <summary>The world's levels: which cells stand on the same ground.</summary>
public static class ElevationLevels
{
   /// <summary>What a level can meet besides a list.</summary>
   public static readonly IReadOnlyList<string> MEETS = ["all", "same"];

   /// <summary>What arriving on a level does.</summary>
   public static readonly IReadOnlyList<string> ON_ARRIVE = ["take", "keep"];

   private const string KEY = "elevations";
   private const string PRIORITIES = "elevation_priority";
   private static readonly string[] fields = ["meets", "on_arrive", "priority"];

   /// <summary>What the engine says about the levels and movement modes, or null.</summary>
   public static string? problem(JsonObject world)
   {
      return Edits.problem(() =>
      {
         WorldSettings.vehicle_classes(world);
         WorldSettings.elevations(world);
      });
   }

   /// <summary>Whether the world has the engine's levels.</summary>
   public static bool are_default(JsonObject world) => world.array(KEY) is null;

   /// <summary>The levels, in order.</summary>
   public static List<LevelRow> rows(JsonObject world)
   {
      JsonArray raw = world.array(KEY) ?? defaults(world);
      List<ElevationLevel>? compiled = null;

      try
      {
         compiled = WorldSettings.elevations(world);
      }
      catch (ManifestError)
      {
         // Shown as written; the problem has its own line.
      }

      return Enumerable.Range(0, WorldSettings.ELEVATIONS).Select(i =>
      {
         JsonObject level = raw.ElementAtOrDefault(i) as JsonObject ?? [];
         List<int> met = Enumerable.Range(0, WorldSettings.ELEVATIONS)
                                   .Where(k => ((compiled?[i].meets ?? 0) >> k & 1) != 0).ToList();
         return new LevelRow(i, level.text("name"), level.get("meets", MEETS[1]), level.get("on_arrive", ON_ARRIVE[0]),
                             level.get("priority", (long)WorldSettings.DEFAULT_SPRITE_PRIORITY), met);
      }).ToList();
   }

   /// <summary>Sets a field of a level.</summary>
   public static void set(JsonObject world, int index, string key, object? value)
   {
      if (!fields.Contains(key))
      {
         throw new DocumentError($"a level's fields are {string.Join(", ", fields)} (its name: rename_level())");
      }

      Edits.guarded(() => problem(world), () => level(world, index)[key] = JsonValues.copy(value));
   }

   /// <summary>Renames a level, also where others meet it.</summary>
   /// <returns>How many levels name it.</returns>
   public static int rename(JsonObject world, int index, string name)
   {
      name = name.Trim();

      if (name.Length == 0)
      {
         throw new DocumentError("level names can't be empty");
      }

      object? old = level(world, index).get("name");

      if (Equals(old, name))
      {
         return 0;
      }

      int changed = 0;
      Edits.guarded(() => problem(world), () =>
      {
         foreach (JsonArray meets in own(world).objects().Select(l => l.array("meets")).OfType<JsonArray>()
                                               .Where(m => m.Contains(old)).ToList())
         {
            for (int i = 0; i < meets.Count; i++)
            {
               meets[i] = Equals(meets[i], old) ? name : meets[i];
            }

            changed++;
         }

         level(world, index)["name"] = name;
      });
      return changed;
   }

   /// <summary>Goes back to the engine's levels.</summary>
   public static bool reset(JsonObject world) => world.Remove(KEY);

   private static JsonArray defaults(JsonObject world)
   {
      JsonArray? priorities = world.array(PRIORITIES);
      bool fits = priorities?.Count == WorldSettings.ELEVATIONS && priorities.All(p => p is long);
      return WorldSettings.default_elevations(fits ? priorities!.Select(p => (int)(long)p!).ToList() : null);
   }

   /// <summary>The world's own levels, written out first when it has the engine's.</summary>
   private static JsonArray own(JsonObject world)
   {
      if (world.array(KEY) is not JsonArray listed)
      {
         world[KEY] = listed = defaults(world);
         world.Remove(PRIORITIES);
      }

      return listed;
   }

   private static JsonObject level(JsonObject world, int index)
   {
      if (index is < 0 or >= WorldSettings.ELEVATIONS)
      {
         throw new DocumentError($"levels are 0-{WorldSettings.ELEVATIONS - 1}, got {index}");
      }

      return own(world)[index] as JsonObject ?? throw new DocumentError($"level {index} is not an object");
   }
}
