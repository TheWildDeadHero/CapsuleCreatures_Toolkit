using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A sprite of a drawing order.</summary>
/// <param name="name">Its name.</param>
/// <param name="bottom">Its bottom edge in screen pixels.</param>
/// <param name="elevation">Its level.</param>
/// <param name="priority">The level's sprite priority.</param>
/// <param name="sub">Its place among sprites of its priority.</param>
public sealed record OrderedSprite(string name, int bottom, int elevation, int priority, int sub = 0)
{
   private const int PRIORITY_SHIFT = 8;

   /// <summary>What sprites are sorted by; lower draws in front.</summary>
   public int key => priority << PRIORITY_SHIFT | sub;
}

/// <summary>The world's rule for which of two sprites draws in front.</summary>
public static class DrawOrder
{
   /// <summary>The value per elevation.</summary>
   public const string BASE = "elevation_base";

   private const string KEY = "draw_order";
   private const int SUB_MASK = 0xFF;
   private const int BYTE = 255;
   private const int WRAP = 256;

   /// <summary>The rule's fields, with what they may be.</summary>
   public static readonly IReadOnlyDictionary<string, (int lowest, int highest)> RANGES =
      new OrderedDictionary<string, (int, int)>
      {
         [BASE] = (0, BYTE), ["bias"] = (sbyte.MinValue, sbyte.MaxValue), ["row_pixels"] = (1, WRAP),
         ["rows"] = (0, BYTE), ["row_step"] = (0, BYTE), ["add"] = (0, BYTE), ["wrap"] = (1, WRAP),
      };

   /// <summary>The rule of a world that states none.</summary>
   public static JsonObject defaults()
   {
      return new JsonObject
      {
         [BASE] = JsonArray.repeat(0L, WorldSettings.ELEVATIONS), ["bias"] = 8L, ["row_pixels"] = 16L, ["rows"] = 16L,
         ["row_step"] = 2L, ["add"] = 1L, ["wrap"] = 256L,
      };
   }

   /// <summary>Whether the world states a rule.</summary>
   public static bool is_set(JsonObject world) => world.child(KEY) is not null;

   /// <summary>The rule in use, every field given.</summary>
   public static JsonObject rule(JsonObject world)
   {
      JsonObject rule = defaults();

      foreach ((string key, object? value) in world.child(KEY) ?? [])
      {
         rule[key] = JsonValues.copy(value);
      }

      return rule;
   }

   /// <summary>Sets a field.</summary>
   public static void set(JsonObject world, string name, object? value)
   {
      if (!RANGES.ContainsKey(name))
      {
         throw new DocumentError(
            $"the draw order rule has {string.Join(", ", RANGES.Keys)}, not {JsonText.repr(name)}");
      }

      JsonObject raw = JsonValues.copy_object(world.child(KEY) ?? []);
      raw[name] = JsonValues.copy(value);
      check(raw);
      JsonObject missing = defaults();
      JsonObject kept = [];

      foreach ((string key, object? given) in raw.Where(entry => !JsonValues.same(missing.get(entry.Key), entry.Value)))
      {
         kept[key] = given;
      }

      if (kept.Count > 0)
      {
         world[KEY] = kept;
      }
      else
      {
         world.Remove(KEY);
      }
   }

   /// <summary>Sets the value of one elevation.</summary>
   public static void set_base(JsonObject world, int elevation, int value)
   {
      JsonArray bases = rule(world).array(BASE) ?? [];

      if (elevation < 0 || elevation >= bases.Count)
      {
         throw new DocumentError($"elevation is 0-{bases.Count - 1}");
      }

      bases[elevation] = (long)value;
      set(world, BASE, bases);
   }

   /// <summary>Goes back to the default rule.</summary>
   public static void reset(JsonObject world) => world.Remove(KEY);

   /// <summary>Sorts sprites, the front one first.</summary>
   public static List<OrderedSprite> order(JsonObject rule, IEnumerable<OrderedSprite> sprites)
   {
      DrawOrderRule compiled = check(rule);
      return sprites.Select(s => s with { sub = sub_priority(compiled, s.bottom, s.elevation) }).OrderBy(s => s.key)
                    .ThenByDescending(s => s.bottom).ToList();
   }

   /// <summary>The sprite priority of a level.</summary>
   public static int level_priority(JsonObject world, int elevation)
   {
      return ElevationLevels.rows(world).ElementAtOrDefault(elevation)?.priority is long priority ? (int)priority : 0;
   }

   private static DrawOrderRule check(JsonObject raw)
   {
      return Edits.refuse(() => WorldSettings.draw_order(new JsonObject { [KEY] = raw }))!;
   }

   private static int sub_priority(DrawOrderRule rule, int bottom, int elevation)
   {
      int row = ((bottom + rule.bias) & rule.mask) >> rule.row_shift;
      return (rule.elevation_base[elevation % rule.elevation_base.Count] + (rule.rows - row) * rule.row_step +
              rule.add) & SUB_MASK;
   }
}
