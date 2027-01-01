using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>Rules between maps: the colors of warps' fades, and the flight points.</content>
public static partial class MapField
{
   /// <summary>Highest number of fade rules.</summary>
   public const int MAX_FADE_RULES = 255;

   private const string FADE_RULES = "fade_rules";
   private const string FLIGHT_POINTS = "flight_points";
   private const string FACING = "facing";
   private const string LABEL = "label";

   private static readonly string[] flight_keys = [LABEL, "map", "x", "y", FACING];

   /// <summary>Keys of a rule's kinds of map.</summary>
   public static IReadOnlyList<string> rule_sides { get; } = ["from", "to"];

   /// <summary>Keys of a rule's colors.</summary>
   public static IReadOnlyList<string> rule_colors { get; } = ["out", "in"];

   /// <summary>The colors; the first is used where nothing is stated.</summary>
   public static IReadOnlyList<string> fade_colors { get; } = ["black", "white"];

   /// <summary>The fade rules, the first that matches a warp first.</summary>
   public static List<JsonObject> fade_rules(JsonObject world) => world.array(FADE_RULES)?.objects().ToList() ?? [];

   /// <summary>Adds a rule for any two maps, white both ways.</summary>
   /// <returns>Its place.</returns>
   public static int add_fade_rule(JsonObject world)
   {
      JsonArray live = world.array_or_new(FADE_RULES);

      if (live.Count >= MAX_FADE_RULES)
      {
         throw new DocumentError($"a world has at most {MAX_FADE_RULES} fade rules");
      }

      JsonObject rule = [];

      foreach (string key in rule_colors)
      {
         rule[key] = fade_colors[^1];
      }

      guarded(world, () => live.Add(rule));
      return live.Count - 1;
   }

   /// <summary>Sets a kind (null: any) or a color of a rule.</summary>
   public static void set_fade_rule(JsonObject world, int index, string key, string? value)
   {
      bool is_side = rule_sides.Contains(key);

      if (!is_side && !rule_colors.Contains(key))
      {
         throw new DocumentError($"a fade rule has no {JsonText.repr(key)}");
      }

      JsonObject rule = fade_rule(world, index);
      guarded(world, () => put(rule, key, !is_side && value == fade_colors[0] ? null : value));
   }

   /// <summary>Removes a rule.</summary>
   public static void remove_fade_rule(JsonObject world, int index)
   {
      fade_rule(world, index);
      JsonArray live = world.array(FADE_RULES)!;
      guarded(world, () => live.RemoveAt(index));

      if (live.Count == 0)
      {
         world.Remove(FADE_RULES);
      }
   }

   /// <summary>Moves a rule.</summary>
   /// <returns>Its new place.</returns>
   public static int move_fade_rule(JsonObject world, int index, int by)
   {
      fade_rule(world, index);
      JsonArray live = world.array(FADE_RULES)!;
      int to = index + by;

      if (to < 0 || to >= live.Count)
      {
         return index;
      }

      (live[index], live[to]) = (live[to], live[index]);
      return to;
   }

   private static JsonObject fade_rule(JsonObject world, int index)
   {
      JsonArray live = world.array_or_new(FADE_RULES);
      return index >= 0 && index < live.Count && live[index] is JsonObject rule
         ? rule
         : throw new DocumentError($"no fade rule {index + 1}");
   }

   // -- flight points ---------------------------------------------------------------------------------------------

   /// <summary>The flight points; empty when one is wrong.</summary>
   public static List<FlightPoint> flight_points(JsonObject world)
   {
      return or(() => WorldSettings.flight_points(world, map_names(world)), []);
   }

   /// <summary>Adds a flight point.</summary>
   public static void add_flight_point(JsonObject world, string name, string map, Cell cell, string? label = null,
                                       string facing = "down")
   {
      JsonArray live = world.array_or_new(FLIGHT_POINTS);

      if (live.objects().Any(f => name.Equals(f.get("name"))))
      {
         throw new DocumentError($"there is already a flight point {JsonText.repr(name)}");
      }

      if (live.Count >= WorldSettings.MAX_FLIGHT_POINTS)
      {
         throw new DocumentError($"at most {WorldSettings.MAX_FLIGHT_POINTS} flight points");
      }

      JsonObject point = new() { ["name"] = name };

      if (!string.IsNullOrEmpty(label) && label != name)
      {
         point[LABEL] = label;
      }

      (point["map"], point["x"], point["y"]) = (map, (long)cell.x, (long)cell.y);

      if (facing != Rules.DIRECTIONS[0])
      {
         point[FACING] = facing;
      }

      live.Add(point);
      refuse_wrong(world);
   }

   /// <summary>Sets a flight point's label, map, x, y or facing.</summary>
   public static void set_flight_point(JsonObject world, string name, string key, object? value)
   {
      if (!flight_keys.Contains(key))
      {
         throw new DocumentError($"a flight point's fields are {string.Join(", ", flight_keys)}");
      }

      bool is_default = (key == LABEL && (value is null or "" || name.Equals(value))) ||
                        (key == FACING && Rules.DIRECTIONS[0].Equals(value));
      JsonObject point = flight_point(world, name);

      if (is_default)
      {
         point.Remove(key);
      }
      else
      {
         point[key] = value;
      }

      refuse_wrong(world);
   }

   /// <summary>Removes a flight point.</summary>
   public static void remove_flight_point(JsonObject world, string name)
   {
      JsonObject point = flight_point(world, name);
      guarded(world, () => world.array(FLIGHT_POINTS)!.Remove(point));
   }

   private static JsonObject flight_point(JsonObject world, string name)
   {
      return world.array_or_new(FLIGHT_POINTS).objects().FirstOrDefault(f => name.Equals(f.get("name"))) ??
             throw new DocumentError($"no flight point {JsonText.repr(name)}");
   }

   /// <summary>Refuses the edit when the world is wrong after it, whatever was wrong before.</summary>
   private static void refuse_wrong(JsonObject world)
   {
      if (problem(world) is string error)
      {
         throw new DocumentError(error);
      }
   }

   // -- in words --------------------------------------------------------------------------------------------------

   /// <summary>Everything as lines of text.</summary>
   public static List<string> lines(World world)
   {
      JsonObject data = world.file.data;
      string levels = string.Join(", ", darkness_levels(data).Select(
         (d, i) => $"{i + 1}: lit {d.lit} brightness {d.brightness}"));
      List<string> found =
      [
         $"object kinds: {names(data, OBJECT_KINDS).listed("none")}",
            $"map tags: {names(data, MAP_TAGS).listed("none")}",
         $"darkness levels{(has_default_levels(data) ? " (defaults)" : "")}: {(levels.Length > 0 ? levels : "none")}",
         $"map kinds: {names(data, MAP_KINDS).listed("none")}",
      ];
      found.AddRange(fade_rules(data).Select(
         (r, i) =>
            $"fade rule {i + 1}: {Rules.text_of(r.get("from", "any"))} -> {Rules.text_of(r.get("to", "any"))}, " +
                   $"out {Rules.text_of(r.get("out", fade_colors[0]))}, in " +
                   $"{Rules.text_of(r.get("in", fade_colors[0]))}"));
      found.AddRange(flight_points(data).Select(
         f => $"flight point {f.name} ({f.label}): {f.map} {f.cell.x},{f.cell.y} facing {Rules.DIRECTIONS[f.facing]}"));

      foreach ((string name, JsonObject map) in maps(world))
      {
         (int darkness, IReadOnlyList<string> tags, bool is_escape_point, string? kind) = of_map(map);

         if (darkness != 0 || tags.Count > 0 || is_escape_point || !string.IsNullOrEmpty(kind))
         {
            found.Add($"map {name}: darkness {darkness}, tags {tags.listed("none")}" +
                      $"{(is_escape_point ? ", escape point" : "")}{(string.IsNullOrEmpty(kind) ? "" : $", kind {kind}")}");
         }
      }

      return found;
   }
}
