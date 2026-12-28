using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <summary>
/// A map's tile layers. A layer is addressed by its position in the manifest's "layers", which is also the position of
/// its grid in every chunk. Functions that change a map belong inside its document's edit().
/// </summary>
public static class MapLayers
{
   /// <summary>A map's tile layers (the manifest's own objects).</summary>
   public static List<JsonObject> of(JsonObject map) => map.array("layers")?.objects().ToList() ?? [];

   /// <summary>The background a layer is drawn on.</summary>
   public static int bg(JsonObject layer) => (int)layer.integer("bg", 0);

   /// <summary>A layer's draw priority (0 is the front); without one it is the background's number.</summary>
   public static int priority(JsonObject layer) => (int)layer.integer("priority", bg(layer));

   /// <summary>A layer's purpose.</summary>
   public static string purpose(JsonObject layer) => layer.text("purpose") ?? DEFAULT_PURPOSE;

   /// <summary>
   /// Layer indices back to front, the way the GBA stacks them: higher priority numbers behind, and on a tie the
   /// higher background behind.
   /// </summary>
   public static List<int> draw_order(JsonObject map)
   {
      List<JsonObject> layers = of(map);
      return Enumerable.Range(0, layers.Count)
                       .OrderByDescending(i => priority(layers[i]))
                       .ThenByDescending(i => bg(layers[i]))
                       .ToList();
   }

   /// <summary>Backgrounds no tile layer uses yet.</summary>
   public static List<int> free_bgs(JsonObject map)
   {
      return Enumerable.Range(0, MAX_LAYERS).Except(of(map).Select(bg)).ToList();
   }

   /// <summary>A short name for a layer, like "BG2 terrain (priority 2)".</summary>
   public static string label(JsonObject layer) => $"BG{bg(layer)} {purpose(layer)} (priority {priority(layer)})";

   /// <summary>Adds an empty tile layer.</summary>
   /// <returns>Its index.</returns>
   public static int add(JsonObject map, int new_bg)
   {
      check_free(map, new_bg);
      MapBorder border = MapBorder.of(map);
      JsonArray layers = map.array_or_new("layers");

      layers.Add(new JsonObject
      {
         ["bg"] = (long)new_bg,
         ["priority"] = (long)new_bg,
         ["content"] = LAYER_CONTENT,
         ["purpose"] = DEFAULT_PURPOSE,
      });

      foreach (JsonObject chunk in MapCells.chunks(map))
      {
         MapCells.grid(chunk, layers.Count - 1, layers.Count);
      }

      border.patterns.Add(new int?[border.w * border.h]);
      border.store(map);
      return layers.Count - 1;
   }

   /// <summary>Removes a tile layer and everything painted on it.</summary>
   public static void remove(JsonObject map, int layer)
   {
      check_layer(map, layer);
      MapBorder border = MapBorder.of(map);
      map.array("layers")!.RemoveAt(layer);

      foreach (JsonObject chunk in MapCells.chunks(map))
      {
         if (chunk.array("layers") is JsonArray grids && layer < grids.Count)
         {
            grids.RemoveAt(layer);
         }
      }

      border.patterns.RemoveAt(layer);
      border.store(map);
      MapDictionary.compact(map);
   }

   /// <summary>Changes a tile layer's background, priority and purpose.</summary>
   public static void set(JsonObject map, int layer, int new_bg, int new_priority, string new_purpose)
   {
      check_layer(map, layer);
      JsonObject changed = of(map)[layer];

      if (new_bg != bg(changed))
      {
         check_free(map, new_bg);
         changed["bg"] = (long)new_bg;
      }

      if (new_priority is < 0 or > MAX_PRIORITY)
      {
         throw new DocumentError($"priority is 0-{MAX_PRIORITY}");
      }

      if (!PURPOSES.Contains(new_purpose))
      {
         throw new DocumentError($"purpose is one of {string.Join(", ", PURPOSES)}");
      }

      changed["priority"] = (long)new_priority;
      changed["purpose"] = new_purpose;
   }

   /// <summary>Whether something is painted on a layer.</summary>
   public static bool is_used(JsonObject map, int layer)
   {
      return MapCells.chunks(map)
                     .Select(chunk => chunk.array("layers"))
                     .Where(grids => grids is not null && layer < grids.Count)
                     .Select(grids => grids![layer] as JsonArray)
                     .Any(grid => grid is not null && grid.OfType<JsonArray>().Any(row => row.Any(v => v is not null)));
   }

   /// <summary>Refuses a layer index the map does not have.</summary>
   internal static void check_layer(JsonObject map, int layer)
   {
      if (layer < 0 || layer >= of(map).Count)
      {
         throw new DocumentError($"the map has no layer {layer}");
      }
   }

   private static void check_free(JsonObject map, int new_bg)
   {
      if (new_bg is < 0 or > MAX_BG)
      {
         throw new DocumentError($"backgrounds are BG0-BG{MAX_BG}");
      }

      if (!free_bgs(map).Contains(new_bg))
      {
         throw new DocumentError($"BG{new_bg} already holds a layer");
      }
   }
}
