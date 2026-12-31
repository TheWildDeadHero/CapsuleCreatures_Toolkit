using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using Jade.Core.Worlds;

namespace Jade.Core.Tilesets;

/// <summary>Edits of a tileset's tile animations and their targets.</summary>
public static class TileAnimations
{
   /// <summary>What a map shift does to an animation that says nothing.</summary>
   public const string KEEP = "keep";

   /// <summary>The animations.</summary>
   public static List<JsonObject> of(JsonObject tileset) => tileset.array("animations")?.objects().ToList() ?? [];

   /// <summary>The key of an animation's first tile: "at" in a fixed tileset, else "tiles".</summary>
   public static string first_key(JsonObject tileset) => FixedTilesets.is_fixed(tileset) ? "at" : "tiles";

   /// <summary>An animation's targets, empty when it names its tiles itself.</summary>
   public static List<JsonObject> targets(JsonObject animation)
   {
      return animation.array("targets")?.objects().ToList() ?? [];
   }

   /// <summary>An animation's period.</summary>
   public static long period(JsonObject animation)
   {
      return animation.integer("period", TilesetCompiler.DEFAULT_ANIMATION_PERIOD);
   }

   // -- animations ------------------------------------------------------------------------------------------------

   /// <summary>Adds an animation.</summary>
   /// <param name="tileset">The tileset.</param>
   /// <param name="name">Its name.</param>
   /// <param name="frames">The sheet its frames are on.</param>
   /// <param name="first">The first tile it replaces ("sheet:index"), or null in a fixed tileset.</param>
   public static void add(JsonObject tileset, string name, string frames, string? first)
   {
      JsonObject animation = new() { ["name"] = name, ["frames"] = frames };

      if (first is not null)
      {
         animation["tiles"] = first;
      }

      if (FixedTilesets.is_fixed(tileset))
      {
         animation["at"] = 0L;
      }
      else if (first is null)
      {
         throw new DocumentError("an animation names its first tile (\"tiles\": \"sheet:index\")");
      }

      check(tileset, animation);
      tileset.array_or_new("animations").Add(animation);
   }

   /// <summary>Changes an animation; a null value removes its key.</summary>
   public static void set(JsonObject tileset, int index, JsonObject fields)
   {
      JsonObject animation = JsonValues.copy_object(at(tileset, index));

      foreach ((string key, object? value) in fields)
      {
         if (value is null)
         {
            animation.Remove(key);
         }
         else
         {
            animation[key] = value;
         }
      }

      if (animation.get("from_sheet") is false)
      {
         animation.Remove("from_sheet");
      }

      if (animation.get("on_shift") is KEEP)
      {
         animation.Remove("on_shift");
      }

      check(tileset, animation);
      replace(tileset, index, animation);
   }

   /// <summary>Removes an animation.</summary>
   public static void remove(JsonObject tileset, int index)
   {
      JsonObject gone = at(tileset, index);
      JsonArray list = tileset.array("animations")!;
      list.RemoveAt(list.FindIndex(a => ReferenceEquals(a, gone)));

      if (list.Count == 0)
      {
         tileset.Remove("animations");
      }
   }

   private static JsonObject at(JsonObject tileset, int index)
   {
      List<JsonObject> list = of(tileset);
      return index >= 0 && index < list.Count ? list[index] : throw new DocumentError($"no animation {index}");
   }

   private static void replace(JsonObject tileset, int index, JsonObject animation)
   {
      JsonObject old = at(tileset, index);
      JsonArray list = tileset.array("animations")!;
      list[list.FindIndex(a => ReferenceEquals(a, old))] = animation;
   }

   private static void check(JsonObject tileset, JsonObject animation)
   {
      check_keys(animation, TilesetCompiler.keys_of_animation(FixedTilesets.is_fixed(tileset)),
                 "an animation of this tileset");
      int stays = FixedTilesets.whole(animation.get("period", (long)TilesetCompiler.DEFAULT_ANIMATION_PERIOD), 1,
                                      TilesetCompiler.MAX_ANIMATION_PERIOD, "period");
      FixedTilesets.whole(animation.get("count", 1L), 1, TilesetCompiler.MAX_ANIMATION_TILES, "count");

      if (animation.get("phase") is object phase)
      {
         FixedTilesets.whole(phase, 0, stays - 1, "phase (frames into the period)");
      }

      if (animation.TryGetValue("at", out object? first))
      {
         FixedTilesets.whole(first, 0, MapFormat.MAX_TILES - 1, "at (first tile, counted from the placement's)");
      }

      if (animation.get("from_sheet", false) is not bool)
      {
         throw new DocumentError("from_sheet is true or false");
      }

      if (animation.get("on_shift", KEEP) is not string word || !TilesetCompiler.on_shift_words.Contains(word))
      {
         throw new DocumentError($"on_shift is one of {string.Join(", ", TilesetCompiler.on_shift_words)}");
      }

      if (animation.get("frames") is object frames &&
          !(frames is string sheet && TilesetEdits.names(tileset, "sheets").Contains(sheet)))
      {
         throw new DocumentError($"frames names a sheet of this tileset, not {JsonText.repr(frames)}");
      }
   }

   private static void check_keys(JsonObject given, IReadOnlySet<string> allowed, string what)
   {
      List<string> unknown = given.Keys.Where(k => !allowed.Contains(k)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"{what} has no {string.Join(", ", unknown)} (keys: " +
                                 $"{string.Join(", ", allowed.Order(PythonText.order))})");
      }
   }

   // -- targets ---------------------------------------------------------------------------------------------------

   /// <summary>Sets an animation's targets; null: it names its tiles itself again.</summary>
   public static void set_targets(JsonObject tileset, int index, IReadOnlyList<JsonObject>? items)
   {
      JsonObject animation = JsonValues.copy_object(at(tileset, index));
      string key = first_key(tileset);

      if (items is null)
      {
         if (targets(animation) is not [JsonObject first, ..])
         {
            return;
         }

         if (first.integer("offset", 0) != 0)
         {
            throw new DocumentError("the first target shows the frames from another offset; keep the targets form");
         }

         animation.Remove("targets");
         animation[key] = first.get(key);

         if (first.get("phase") is object phase)
         {
            animation["phase"] = phase;
         }
      }
      else
      {
         List<JsonObject> clean = items.Select(without_defaults).ToList();
         check_targets(tileset, animation, clean);
         animation.Remove(key);
         animation.Remove("phase");
         animation["targets"] = new JsonArray(clean);
      }

      check(tileset, animation);
      replace(tileset, index, animation);
   }

   private static JsonObject without_defaults(JsonObject target)
   {
      JsonObject clean = [];

      foreach ((string key, object? value) in target)
      {
         if (value is not null && !(key == "offset" && value is 0L))
         {
            clean[key] = value;
         }
      }

      return clean;
   }

   private static void check_targets(JsonObject tileset, JsonObject animation, List<JsonObject> items)
   {
      const int MOST = TilesetCompiler.MAX_ANIMATION_TARGETS + 1;

      if (items.Count is < 1 or > MOST)
      {
         throw new DocumentError($"an animation has 1-{MOST} targets");
      }

      string key = first_key(tileset);

      for (int k = 0; k < items.Count; k++)
      {
         check_keys(items[k], TilesetCompiler.keys_of_target(FixedTilesets.is_fixed(tileset)), $"target {k}");

         if (!items[k].ContainsKey(key))
         {
            throw new DocumentError($"target {k} names its first tile ({JsonText.repr(key)})");
         }

         FixedTilesets.whole(items[k].get("offset", 0L), 0, TilesetCompiler.MAX_ANIMATION_FRAMES - 1,
                             $"target {k} offset (a frame index)");

         if (items[k].get("phase") is object phase)
         {
            FixedTilesets.whole(phase, 0, period(animation) - 1, $"target {k} phase (frames into the period)");
         }
      }
   }

   /// <summary>Turns an animation's own tiles into its first target.</summary>
   public static void use_targets(JsonObject tileset, int index)
   {
      JsonObject animation = at(tileset, index);

      if (targets(animation).Count == 0)
      {
         string key = first_key(tileset);
         set_targets(tileset, index, [new JsonObject
         {
            [key] = animation.get(key, key == "at" ? 0L : null), ["phase"] = animation.get("phase"),
         }]);
      }
   }

   /// <summary>Adds a target.</summary>
   /// <param name="tileset">The tileset.</param>
   /// <param name="index">The animation.</param>
   /// <param name="first">Its first tile, or null for the tiles after the last target's.</param>
   /// <param name="offset">Frames it runs ahead.</param>
   public static void add_target(JsonObject tileset, int index, object? first = null, long offset = 0)
   {
      first ??= next_range(tileset, at(tileset, index));
      use_targets(tileset, index);
      set_targets(tileset, index, [.. targets(at(tileset, index)),
                                   new JsonObject { [first_key(tileset)] = first, ["offset"] = offset }]);
   }

   /// <summary>Removes a target; a single one that is left becomes the animation's own tiles.</summary>
   public static void remove_target(JsonObject tileset, int index, int target)
   {
      List<JsonObject> items = targets(at(tileset, index));

      if (target < 0 || target >= items.Count || items.Count == 1)
      {
         throw new DocumentError(items.Count == 1 ? "an animation keeps one target" : $"no target {target}");
      }

      items.RemoveAt(target);
      set_targets(tileset, index, items);

      if (items.Count == 1 && items[0].integer("offset", 0) == 0)
      {
         set_targets(tileset, index, null);
      }
   }

   /// <summary>The first tile after an animation's last target.</summary>
   private static object? next_range(JsonObject tileset, JsonObject animation)
   {
      object? last = (targets(animation).LastOrDefault() ?? animation).get(first_key(tileset));
      long count = animation.integer("count", 1);

      if (FixedTilesets.is_fixed(tileset))
      {
         return (last as long? ?? 0) + count;
      }

      return TileText.parse(last as string) is TileRef tile ? TileText.of(tile.sheet, tile.index + (int)count) : last;
   }

   // -- playing ---------------------------------------------------------------------------------------------------

   /// <summary>The frame each target of a compiled animation shows after some screen frames.</summary>
   public static List<int> frames_at(TileAnimation animation, long time)
   {
      int start = animation.targets[0].phase ?? 0;
      return animation.targets.Select((t, k) => (int)(
         ((time + (k == 0 ? start : t.phase ?? start)) / animation.period + t.offset) % animation.frames.Count))
         .ToList();
   }
}
