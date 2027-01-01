using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A behavior of the world.</summary>
/// <param name="index">Its number: what cells hold.</param>
/// <param name="name">Its name.</param>
/// <param name="solid">Whether nothing enters it.</param>
/// <param name="passable">The movement modes that enter it, or null for all.</param>
/// <param name="kind">What it does.</param>
/// <param name="direction">Where to, or null.</param>
/// <param name="walls">The sides a step can't cross.</param>
public sealed record BehaviorRow(int index, string name, bool solid, IReadOnlyList<string>? passable, string kind,
                                 string? direction, IReadOnlyList<string> walls);

/// <summary>The world's behaviors: what cells do.</summary>
public static class Behaviors
{
   /// <summary>The kind that does nothing.</summary>
   public const string NONE = "none";

   private const string KEY = "behaviors";
   private const string PASSABLE = "passable";
   private const string WALLS = "walls";
   private const string SOLID = "solid";
   private static readonly string[] undirected = ["slide", "counter"];

   private static IEnumerable<string> doing => WorldSettings.BEHAVIOR_KINDS.Skip(1);

   /// <summary>Whether a kind has a direction.</summary>
   public static bool has_direction(string kind) => kind != NONE && !undirected.Contains(kind);

   /// <summary>The behaviors, in order.</summary>
   public static List<BehaviorRow> rows(JsonObject world)
   {
      return (world.array(KEY) ?? []).Select((entry, i) =>
      {
         JsonObject behavior = entry as JsonObject ?? [];
         string kind = doing.FirstOrDefault(k => Rules.is_set(behavior.get(k))) ?? NONE;
         return new BehaviorRow(i, behavior.text("name") ?? "", behavior.get(SOLID) is true,
                                behavior.array(PASSABLE)?.Select(Rules.text_of).ToList(), kind,
                                has_direction(kind) ? behavior.text(kind) : null,
                                behavior.array(WALLS)?.Select(Rules.text_of).ToList() ?? []);
      }).ToList();
   }

   /// <summary>Adds a behavior every mode enters.</summary>
   public static void add(JsonObject world, string name)
   {
      if (name.Trim().Length == 0)
      {
         throw new DocumentError("a behavior needs a name");
      }

      if (world.array(KEY)?.objects().Any(b => b.text("name") == name) == true)
      {
         throw new DocumentError($"the world already has a behavior {JsonText.repr(name)}");
      }

      if (world.array(KEY)?.Count >= WorldSettings.MAX_BEHAVIORS)
      {
         throw new DocumentError($"a world has at most {WorldSettings.MAX_BEHAVIORS} behaviors");
      }

      if (world.array(KEY) is not JsonArray listed)
      {
         world[KEY] = listed = [new JsonObject { ["name"] = MapFormat.DEFAULT_BEHAVIOR }];
      }

      listed.Add(new JsonObject { ["name"] = name });
   }

   /// <summary>Sets what a behavior does.</summary>
   public static void set_kind(JsonObject world, string name, string kind, string? direction)
   {
      if (!WorldSettings.BEHAVIOR_KINDS.Contains(kind))
      {
         throw new DocumentError($"a behavior's kind is one of {string.Join(", ", WorldSettings.BEHAVIOR_KINDS)}");
      }

      JsonObject behavior = find(world, name);

      foreach (string other in doing)
      {
         behavior.Remove(other);
      }

      if (kind == NONE)
      {
         return;
      }

      if (!has_direction(kind))
      {
         behavior[kind] = true;
         return;
      }

      behavior[kind] = Rules.DIRECTIONS.holds(direction) ? direction : throw new DocumentError(
         $"a {kind} needs a direction ({string.Join(", ", Rules.DIRECTIONS)})");
   }

   /// <summary>Sets the sides a step can't cross.</summary>
   public static void set_walls(JsonObject world, string name, IReadOnlyList<string> sides)
   {
      if (!sides.All(Rules.DIRECTIONS.Contains) || sides.Distinct().Count() != sides.Count)
      {
         throw new DocumentError($"walls list directions ({string.Join(", ", Rules.DIRECTIONS)}), each once");
      }

      set(find(world, name), WALLS,
          sides.Count > 0 ? new JsonArray(Rules.DIRECTIONS.Where(sides.Contains)) : null);
   }

   /// <summary>Sets whether nothing enters a behavior's cells.</summary>
   public static void set_solid(JsonObject world, string name, bool solid)
   {
      set(find(world, name), SOLID, solid ? true : null);
   }

   /// <summary>Sets the movement modes that enter a behavior's cells; null: every one.</summary>
   public static void set_passable(JsonObject world, string name, IReadOnlyList<string>? modes)
   {
      List<string> known = MovementModes.names(world);

      if (modes?.All(known.Contains) == false)
      {
         throw new DocumentError($"passable lists movement modes ({string.Join(", ", known)})");
      }

      set(find(world, name), PASSABLE, modes is null ? null : new JsonArray(known.Where(modes.Contains)));
   }

   private static JsonObject find(JsonObject world, string name)
   {
      return world.array(KEY)?.objects().FirstOrDefault(b => b.text("name") == name) ??
             throw new DocumentError($"the world has no behavior {JsonText.repr(name)}");
   }

   private static void set(JsonObject behavior, string key, object? value)
   {
      if (value is null)
      {
         behavior.Remove(key);
      }
      else
      {
         behavior[key] = value;
      }
   }
}
