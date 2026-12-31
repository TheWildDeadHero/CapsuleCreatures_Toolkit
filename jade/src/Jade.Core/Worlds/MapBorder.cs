using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <summary>
/// A map's border: one repeating pattern per tile layer, shown wherever the map is unpainted. This is a copy to work
/// on; <see cref="store"/> writes it back.
/// </summary>
public sealed class MapBorder
{
   private MapBorder(int w, int h, int phase_x, int phase_y, List<int?[]> patterns)
   {
      this.w = w;
      this.h = h;
      this.phase_x = phase_x;
      this.phase_y = phase_y;
      this.patterns = patterns;
   }

   /// <summary>Pattern width, metatiles.</summary>
   public int w { get; }

   /// <summary>Pattern height, metatiles.</summary>
   public int h { get; }

   /// <summary>Columns the pattern is shifted by.</summary>
   public int phase_x { get; }

   /// <summary>Rows the pattern is shifted by.</summary>
   public int phase_y { get; }

   /// <summary>Per tile layer, w * h dictionary indices, rows first (null: the layer shows nothing there).</summary>
   public List<int?[]> patterns { get; }

   /// <summary>The border's cells.</summary>
   public CellArea area => new(0, 0, w, h);

   /// <summary>Reads a map's border.</summary>
   public static MapBorder of(JsonObject map)
   {
      JsonObject? border = map.child("border");
      (int w, int h) = pair(border?.array("size"), 1);
      (int phase_x, int phase_y) = pair(border?.array("phase"), 0);
      JsonArray? stored = border?.array("layers");
      List<int?[]> patterns = [];

      for (int layer = 0; layer < MapLayers.of(map).Count; layer++)
      {
         int?[] pattern = new int?[w * h];
         JsonArray? cells = stored is not null && layer < stored.Count ? stored[layer] as JsonArray : null;

         for (int i = 0; i < Math.Min(pattern.Length, cells?.Count ?? 0); i++)
         {
            pattern[i] = MapCells.index(cells![i]);
         }

         patterns.Add(pattern);
      }

      return new MapBorder(w, h, phase_x, phase_y, patterns);
   }

   /// <summary>The position in a pattern that a map cell shows.</summary>
   public int position_at(int x, int y)
   {
      return Stamp.wrap(y + phase_y, h) * w + Stamp.wrap(x + phase_x, w);
   }

   /// <summary>Writes the border into a map.</summary>
   public void store(JsonObject map)
   {
      JsonObject border = new()
      {
         ["size"] = new JsonArray([(long)w, (long)h]),
         ["layers"] = new JsonArray(patterns.Select(p => new JsonArray(p.Select(MapCells.value)))),
      };

      // A smaller border may wrap the phase to nothing, which is not written.
      (int x, int y) = (Stamp.wrap(phase_x, w), Stamp.wrap(phase_y, h));

      if ((x, y) != (0, 0))
      {
         border["phase"] = new JsonArray([(long)x, (long)y]);
      }

      map["border"] = border;
   }

   /// <summary>Changes the border's size, keeping the cells that still fit; new cells are empty.</summary>
   public static void resize(JsonObject map, int new_w, int new_h)
   {
      if (new_w is < 1 or > MAX_BORDER_SIZE || new_h is < 1 or > MAX_BORDER_SIZE)
      {
         throw new DocumentError($"the border is 1-{MAX_BORDER_SIZE} x 1-{MAX_BORDER_SIZE} metatiles");
      }

      MapBorder old = of(map);

      int?[] resized(int?[] pattern)
      {
         return new CellArea(0, 0, new_w, new_h).cells()
            .Select(c => old.area.contains(c) ? pattern[c.y * old.w + c.x] : null)
            .ToArray();
      }

      new MapBorder(new_w, new_h, old.phase_x, old.phase_y, old.patterns.Select(resized).ToList()).store(map);
      MapDictionary.compact(map);
   }

   /// <summary>Paints border cells of a layer from a stamp repeated from an anchor (its empty entries paint nothing).
   /// Cells outside the pattern are left out.</summary>
   public static void paint(JsonObject map, int layer, IEnumerable<Cell> cells, Stamp stamp, Cell anchor,
                            MetatileNames names)
   {
      change(map, layer, cells, (cell, old) =>
      {
         string? name = stamp.at(anchor, cell);
         return name is null ? old : MapDictionary.index_of(map, name, names);
      });
   }

   /// <summary>Clears border cells of a layer.</summary>
   public static void clear(JsonObject map, int layer, IEnumerable<Cell> cells)
   {
      change(map, layer, cells, (_, _) => null);
   }

   private static void change(JsonObject map, int layer, IEnumerable<Cell> cells, Func<Cell, int?, int?> entry)
   {
      MapLayers.check_layer(map, layer);
      MapBorder border = of(map);

      foreach (Cell cell in cells.Where(border.area.contains))
      {
         int position = cell.y * border.w + cell.x;
         border.patterns[layer][position] = entry(cell, border.patterns[layer][position]);
      }

      border.store(map);
      MapDictionary.compact(map);
   }

   private static (int first, int second) pair(JsonArray? values, int missing)
   {
      return values is [long first, long second, ..] ? ((int)first, (int)second) : (missing, missing);
   }
}
