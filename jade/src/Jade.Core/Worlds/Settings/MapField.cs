using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>
/// What the field asks of the world and its maps: kinds of object and of map, map tags, darkness, the escape point,
/// the colors of warps' fades and the flight points.
/// </summary>
public static partial class MapField
{
   /// <summary>Key of the world's kinds of object.</summary>
   public const string OBJECT_KINDS = "object_kinds";

   /// <summary>Key of the world's map tags.</summary>
   public const string MAP_TAGS = "map_tags";

   /// <summary>Key of the world's kinds of map.</summary>
   public const string MAP_KINDS = "map_kinds";

   private const string LEVELS = "darkness_levels";
   private const string DARKNESS = "darkness";
   private const string TAGS = "tags";
   private const string ESCAPE_POINT = "escape_point";
   private const string KIND = "kind";
   private const string OBJECTS = "objects";
   private const string WHERE = "map";

   /// <summary>The rules of the worlds tree's levels that name a map tag, and those that name a kind of map.</summary>
   private static readonly string[] tag_rules = [TAGS];
   private static readonly string[] kind_rules = [KIND, FADE_RULES];

   /// <summary>A darkness level's numbers.</summary>
   public static IReadOnlyList<string> level_keys { get; } = ["lit", "brightness"];

   /// <summary>What the build says against the world's part of this, or null.</summary>
   public static string? problem(JsonObject world)
   {
      return Edits.problem(() =>
      {
         WorldSettings.object_kinds(world);
         WorldSettings.map_tags(world);
         FadeRule.read(world);
         WorldSettings.darkness_levels(world);
         WorldSettings.flight_points(world, map_names(world));
      });
   }

   private static List<string> map_names(JsonObject world) => world.child("maps")?.Keys.ToList() ?? [];

   private static void guarded(JsonObject world, Action change) => Edits.guarded(() => problem(world), change);

   private static T or<T>(Func<T> read, T otherwise)
   {
      try
      {
         return read();
      }
      catch (ManifestError)
      {
         return otherwise;
      }
   }

   // -- names -----------------------------------------------------------------------------------------------------

   /// <summary>A list of names of the world; empty when it is wrong.</summary>
   /// <param name="world">The world.</param>
   /// <param name="key">Which list.</param>
   public static List<string> names(JsonObject world, string key)
   {
      return or(() => key switch
      {
         OBJECT_KINDS => WorldSettings.object_kinds(world),
         MAP_TAGS => WorldSettings.map_tags(world),
         _ => WorldSettings.map_kinds(world),
      }, []);
   }

   /// <summary>Where a name is used: maps, objects, fade rules, the worlds tree and the game's field actions.</summary>
   public static List<string> users(World world, string key, string name)
   {
      switch (key)
      {
         case MAP_KINDS:
            return
            [
               .. maps(world).Where(m => name.Equals(m.data.get(KIND))).Select(m => m.name),
               .. maps(world).Where(m => RegionRules.fades_name(m.data.get(FADE_RULES), name))
                             .Select(m => $"{m.name} fade rules"),
               .. fade_rules(world.file.data).Index().Where(r => rule_sides.Any(s => name.Equals(r.Item.get(s))))
                                             .Select(r => $"fade rule {r.Index + 1}"),
               .. RegionRules.users(world.file.data, kind_rules, name),
            ];
         case OBJECT_KINDS:
            return
            [
               .. maps(world).SelectMany(m => with_kind(m.data, name).Select(
                  o => $"{m.name}: {Rules.text_of(o.get("name"))}")),
               .. FieldActionTargets.users(world, key, name),
            ];
         default:
            return
            [
               .. maps(world).Where(m => m.data.array(TAGS)?.Contains(name) == true).Select(m => m.name),
               .. RegionRules.users(world.file.data, tag_rules, name),
               .. FieldActionTargets.users(world, key, name),
            ];
      }
   }

   private static IEnumerable<(string name, JsonObject data)> maps(World world)
   {
      return world.map_names.Where(n => world.map_problem(n) is null).Select(n => (n, world.map(n).data)).ToList();
   }

   private static List<JsonObject> with_kind(JsonObject map, string kind)
   {
      return map.array(OBJECTS)?.objects().Where(o => kind.Equals(o.get(KIND))).ToList() ?? [];
   }

   /// <summary>Adds a name to a list of the world.</summary>
   public static void add_name(JsonObject world, string key, string name)
   {
      string bare = name.Trim();

      if (bare.Length == 0)
      {
         throw new DocumentError("a name is needed");
      }

      JsonArray live = world.array_or_new(key);

      if (live.Contains(bare))
      {
         throw new DocumentError($"there is already {JsonText.repr(bare)} in {key}");
      }

      guarded(world, () => live.Add(bare));
   }

   /// <summary>Removes a name nothing uses. Part of an edit of the world's file.</summary>
   public static void remove_name(World world, string key, string name)
   {
      JsonArray live = named(world, key, name);
      List<string> used = users(world, key, name);

      if (used.Count > 0)
      {
         throw new DocumentError($"{JsonText.repr(name)} is used by {string.Join(", ", used)}");
      }

      guarded(world.file.data, () => live.Remove(name));
   }

   /// <summary>
   /// Renames a name, in the maps, the fade rules and the worlds tree too, as one undo step. The game's field
   /// actions follow when the world is saved.
   /// </summary>
   /// <returns>The maps changed.</returns>
   public static List<string> rename_name(World world, string key, string old, string name)
   {
      string label = key switch
      {
         MAP_KINDS => "Rename map kind",
         OBJECT_KINDS => "Rename object kind",
         _ => "Rename map tag",
      };
      List<string> changed = [];
      EditGroup.run(label, () =>
      {
         world.file.edit(label, () => rename_in_world(world, key, old, name.Trim()));
         changed = world.map_names.Where(n => world.map_problem(n) is null &&
                                              rename_in_map(world.map(n), label, key, old, name.Trim())).ToList();
      });
      return changed;
   }

   private static void rename_in_world(World world, string key, string old, string name)
   {
      JsonArray live = named(world, key, old);

      if (name.Length == 0 || (name != old && live.Contains(name)))
      {
         throw new DocumentError($"{JsonText.repr(name)} is empty or taken");
      }

      JsonObject data = world.file.data;
      guarded(data, () =>
      {
         live[live.IndexOf(old)] = name;

         if (key == MAP_KINDS)
         {
            RegionRules.rename(data, kind_rules, old, name);
            RegionRules.rename_in_fades(data.array(FADE_RULES) ?? [], old, name);
         }
         else if (key == MAP_TAGS)
         {
            RegionRules.rename(data, tag_rules, old, name);
         }
      });
   }

   private static bool rename_in_map(Document map, string label, string key, string old, string name)
   {
      Action? change = key switch
      {
         MAP_KINDS => old.Equals(map.data.get(KIND)) || RegionRules.fades_name(map.data.get(FADE_RULES), old)
            ? () => rename_kind(map.data, old, name)
            : null,
         OBJECT_KINDS => with_kind(map.data, old).Count > 0
            ? () => with_kind(map.data, old).ForEach(o => o[KIND] = name)
            : null,
         _ => map.data.array(TAGS)?.Contains(old) == true
            ? () => map.data.array(TAGS)![map.data.array(TAGS)!.IndexOf(old)] = name
            : null,
      };

      if (change is not null)
      {
         map.edit(label, change);
      }

      return change is not null;
   }

   private static void rename_kind(JsonObject map, string old, string name)
   {
      if (old.Equals(map.get(KIND)))
      {
         map[KIND] = name;
      }

      RegionRules.rename_in_fades(map.array(FADE_RULES) ?? [], old, name);
   }

   private static JsonArray named(World world, string key, string name)
   {
      JsonArray live = world.file.data.array_or_new(key);
      return live.Contains(name) ? live : throw new DocumentError($"no {JsonText.repr(name)} in {key}");
   }

   // -- darkness --------------------------------------------------------------------------------------------------

   /// <summary>The darkness levels, the engine's when the world states none; empty when they are wrong.</summary>
   public static IReadOnlyList<DarknessLevel> darkness_levels(JsonObject world)
   {
      return or(() => WorldSettings.darkness_levels(world), []);
   }

   /// <summary>Whether the levels are the engine's.</summary>
   public static bool has_default_levels(JsonObject world) => !world.ContainsKey(LEVELS);

   /// <summary>Adds a level after the others.</summary>
   /// <returns>Its number.</returns>
   public static int add_level(JsonObject world, int lit, int brightness)
   {
      JsonArray live = levels(world);
      guarded(world, () => live.Add(new JsonObject { ["lit"] = (long)lit, ["brightness"] = (long)brightness }));
      return live.Count;
   }

   /// <summary>Sets a number of a level, from 1.</summary>
   public static void set_level(JsonObject world, int level, string key, int value)
   {
      if (!level_keys.Contains(key))
      {
         throw new DocumentError($"a darkness level has {string.Join(", ", level_keys)}");
      }

      JsonArray live = levels(world);

      if (level < 1 || level > live.Count)
      {
         throw new DocumentError($"no darkness level {level} (1 to {live.Count})");
      }

      guarded(world, () => ((JsonObject)live[level - 1]!)[key] = (long)value);
   }

   /// <summary>Removes the darkest level, which no map may have. Part of an edit of the world's file.</summary>
   public static void remove_level(World world)
   {
      JsonArray live = levels(world.file.data);

      if (live.Count == 0)
      {
         throw new DocumentError("the world has no darkness levels");
      }

      List<string> used = maps(world).Where(m => of_map(m.data).darkness >= live.Count).Select(m => m.name).ToList();

      if (used.Count > 0)
      {
         throw new DocumentError($"darkness level {live.Count} is used by {string.Join(", ", used)}");
      }

      guarded(world.file.data, () => live.RemoveAt(live.Count - 1));
   }

   private static JsonArray levels(JsonObject world)
   {
      if (world.array(LEVELS) is JsonArray live)
      {
         return live;
      }

      JsonArray written = new(darkness_levels(world).Select(
         d => new JsonObject { ["lit"] = (long)d.lit, ["brightness"] = (long)d.brightness }));
      world[LEVELS] = written;
      return written;
   }

   // -- maps ------------------------------------------------------------------------------------------------------

   /// <summary>What a map states; 0, none and false where it states nothing.</summary>
   public static (int darkness, IReadOnlyList<string> tags, bool is_escape_point, string? kind) of_map(JsonObject map)
   {
      return ((int)Math.Clamp(map.integer(DARKNESS, 0), int.MinValue, int.MaxValue),
              map.array(TAGS)?.OfType<string>().ToList() ?? [], map.get(ESCAPE_POINT) is true, map.text(KIND));
   }

   /// <summary>Sets a map's darkness level (0: lit).</summary>
   public static void set_darkness(JsonObject map, JsonObject world, int level)
   {
      put(map, DARKNESS, level == 0 ? null : (long)level);
      check_map(map, world);
   }

   /// <summary>Sets a map's tags.</summary>
   public static void set_tags(JsonObject map, JsonObject world, IReadOnlyList<string> tags)
   {
      put(map, TAGS, tags.Count > 0 ? new JsonArray(tags) : null);
      check_map(map, world);
   }

   /// <summary>Sets whether warps that leave a map record where to escape to.</summary>
   public static void set_escape_point(JsonObject map, JsonObject world, bool on)
   {
      put(map, ESCAPE_POINT, on ? true : null);
      check_map(map, world);
   }

   /// <summary>Sets a map's kind; null or empty: none.</summary>
   public static void set_map_kind(JsonObject map, JsonObject world, string? kind)
   {
      put(map, KIND, string.IsNullOrEmpty(kind) ? null : kind);
      List<string> kinds = names(world, MAP_KINDS);

      if (map.get(KIND) is object given && !kinds.holds(given))
      {
         throw new DocumentError($"{WHERE}: kind {JsonText.repr(given)} is not one of the world's map_kinds " +
                                 $"({kinds.listed()})");
      }
   }

   private static void check_map(JsonObject map, JsonObject world)
   {
      List<string> tags = names(world, MAP_TAGS);
      Edits.refuse(() => Manifests.integer(map.get(DARKNESS, 0L), 0, darkness_levels(world).Count,
                                           $"{WHERE} {DARKNESS}"));

      if (map.get(TAGS, new JsonArray()) is not JsonArray given || !given.All(tags.holds) ||
          given.Distinct().Count() != given.Count)
      {
         throw new DocumentError($"{WHERE}: tags lists the world's map_tags ({tags.listed()}), each once");
      }

      if (map.get(ESCAPE_POINT, false) is not bool)
      {
         throw new DocumentError($"{WHERE}: escape_point must be true or false");
      }
   }

   private static void put(JsonObject into, string key, object? value)
   {
      if (value is null)
      {
         into.Remove(key);
      }
      else
      {
         into[key] = value;
      }
   }
}
