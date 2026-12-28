using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Worlds;

/// <summary>
/// The cells of a map: sparse chunks of 8 x 8 metatiles. Each chunk holds an attribute cell per metatile (null:
/// unpainted, the border shows there) and one grid of dictionary indices per tile layer. Functions that change a map
/// belong inside its document's edit().
/// </summary>
public static class MapCells
{
   /// <summary>Most cells one flood fill changes.</summary>
   public const int FILL_LIMIT = 65536;

   /// <summary>The four neighbours a flood fill spreads to.</summary>
   private static readonly (int x, int y)[] neighbours = [(1, 0), (-1, 0), (0, 1), (0, -1)];

   // -- chunks ----------------------------------------------------------------------------------------------------

   /// <summary>A map's chunks (the manifest's own objects).</summary>
   public static IEnumerable<JsonObject> chunks(JsonObject map) => map.array("chunks")?.objects() ?? [];

   /// <summary>A chunk's position, in chunks.</summary>
   public static Cell position(JsonObject chunk)
   {
      return chunk.array("at") is [long x, long y] ? new Cell((int)x, (int)y)
                                                   : throw new DocumentError("a chunk of the map has no position");
   }

   /// <summary>Chunks by position, for views that read many cells.</summary>
   public static Dictionary<Cell, JsonObject> chunk_index(JsonObject map)
   {
      Dictionary<Cell, JsonObject> found = [];

      foreach (JsonObject chunk in chunks(map))
      {
         found[position(chunk)] = chunk;
      }

      return found;
   }

   /// <summary>The position of the chunk holding a cell.</summary>
   public static Cell chunk_of(Cell cell) => new(cell.x >> CHUNK_SHIFT, cell.y >> CHUNK_SHIFT);

   /// <summary>The metatiles covered by every chunk, or null without chunks.</summary>
   public static CellArea? bounds(JsonObject map)
   {
      List<Cell> at = chunks(map).Select(position).ToList();

      if (at.Count == 0)
      {
         return null;
      }

      CellArea span = CellArea.between(new Cell(at.Min(c => c.x), at.Min(c => c.y)),
                                       new Cell(at.Max(c => c.x), at.Max(c => c.y)));
      return new CellArea(span.x * CHUNK, span.y * CHUNK, span.w * CHUNK, span.h * CHUNK);
   }

   /// <summary>Removes the chunks without a painted cell.</summary>
   public static void trim(JsonObject map)
   {
      JsonArray all = map.array_or_new("chunks");
      all.RemoveAll(c => c is JsonObject chunk &&
                         chunk.array("cells")!.OfType<JsonArray>().All(row => row.All(v => v is null)));
   }

   /// <summary>A chunk's grid for a tile layer, created when missing.</summary>
   internal static JsonArray grid(JsonObject chunk, int layer, int layer_count)
   {
      JsonArray grids = chunk.array_or_new("layers");

      while (grids.Count < layer_count)
      {
         grids.Add(empty_grid());
      }

      if (grids[layer] is not JsonArray found)
      {
         // A layer that shows nothing in the chunk may be stored as null.
         grids[layer] = found = empty_grid();
      }

      return found;
   }

   private static JsonArray empty_grid()
   {
      return new JsonArray(Enumerable.Range(0, CHUNK).Select(_ => JsonArray.repeat(null, CHUNK)));
   }

   private static JsonObject? find_chunk(JsonObject map, Cell cell)
   {
      Cell wanted = chunk_of(cell);
      return chunks(map).FirstOrDefault(chunk => position(chunk) == wanted);
   }

   /// <summary>The chunk holding a cell, added empty when missing (chunks stay sorted by row, then column).</summary>
   private static JsonObject chunk_or_new(JsonObject map, Cell cell)
   {
      if (find_chunk(map, cell) is JsonObject found)
      {
         return found;
      }

      Cell at = chunk_of(cell);
      JsonObject made = new()
      {
         ["at"] = new JsonArray([(long)at.x, (long)at.y]),
         ["cells"] = empty_grid(),
         ["layers"] = new JsonArray(MapLayers.of(map).Select(_ => empty_grid())),
      };

      JsonArray all = map.array_or_new("chunks");
      List<object?> sorted = all.Append(made)
                                .OrderBy(c => position((JsonObject)c!).y)
                                .ThenBy(c => position((JsonObject)c!).x)
                                .ToList();
      all.Clear();
      all.AddRange(sorted);
      return made;
   }

   // -- entries ---------------------------------------------------------------------------------------------------

   /// <summary>A dictionary index from its JSON value.</summary>
   public static int? index(object? value) => value is long number ? (int)number : null;

   /// <summary>A dictionary index as a JSON value.</summary>
   internal static object? value(int? index) => index is int number ? (long)number : null;

   /// <summary>The row of a grid holding a cell.</summary>
   private static JsonArray row_of(JsonArray grid, Cell cell) => (JsonArray)grid[cell.y & CHUNK_MASK]!;

   /// <summary>A chunk's attribute cell, or null when unpainted.</summary>
   public static long? attribute_in(JsonObject? chunk, Cell cell)
   {
      return chunk is null ? null : row_of(chunk.array("cells")!, cell)[cell.x & CHUNK_MASK] as long?;
   }

   /// <summary>The dictionary index a chunk shows on a layer, or null for nothing.</summary>
   public static int? tile_in(JsonObject? chunk, int layer, Cell cell)
   {
      JsonArray? grids = chunk?.array("layers");
      return grids is not null && layer < grids.Count && grids[layer] is JsonArray found
         ? index(row_of(found, cell)[cell.x & CHUNK_MASK])
         : null;
   }

   /// <summary>An attribute cell, or null when it is unpainted.</summary>
   public static long? get_attribute(JsonObject map, Cell cell) => attribute_in(find_chunk(map, cell), cell);

   /// <summary>The dictionary index painted on a layer, or null.</summary>
   public static int? get_tile(JsonObject map, int layer, Cell cell) => tile_in(find_chunk(map, cell), layer, cell);

   /// <summary>Whether a cell is painted (elsewhere the border shows, and it is always blocked).</summary>
   public static bool is_painted(JsonObject map, Cell cell) => get_attribute(map, cell) is not null;

   // -- painting --------------------------------------------------------------------------------------------------

   /// <summary>
   /// Paints a dictionary index on a layer, or clears the layer there (null). A tile on an unpainted cell paints the
   /// cell with default attributes; painting outside every chunk adds one.
   /// </summary>
   public static void paint(JsonObject map, int layer, Cell cell, int? tile)
   {
      MapLayers.check_layer(map, layer);
      JsonObject? chunk = tile is null ? find_chunk(map, cell) : chunk_or_new(map, cell);

      if (chunk is not null)
      {
         put_tile(chunk, layer, MapLayers.of(map).Count, cell, tile);
      }
   }

   /// <summary>Paints cells from a pattern of dictionary indices (a null entry leaves its cell alone).</summary>
   public static void paint_all(JsonObject map, int layer, IEnumerable<Cell> cells, Func<Cell, int?> pattern)
   {
      foreach (Cell cell in cells)
      {
         if (pattern(cell) is int tile)
         {
            paint(map, layer, cell, tile);
         }
      }
   }

   /// <summary>Unpaints a cell: its attributes and every layer's tile go, so the border shows.</summary>
   public static void erase(JsonObject map, Cell cell)
   {
      if (find_chunk(map, cell) is not JsonObject chunk)
      {
         return;
      }

      row_of(chunk.array("cells")!, cell)[cell.x & CHUNK_MASK] = null;

      foreach (JsonArray grid in chunk.array("layers")?.OfType<JsonArray>() ?? [])
      {
         row_of(grid, cell)[cell.x & CHUNK_MASK] = null;
      }
   }

   /// <summary>Changes one attribute of a painted cell; unpainted cells stay as they are.</summary>
   public static void set_attribute(JsonObject map, Cell cell, AttributeField field, long new_value)
   {
      if (find_chunk(map, cell) is JsonObject chunk && attribute_in(chunk, cell) is long old)
      {
         row_of(chunk.array("cells")!, cell)[cell.x & CHUNK_MASK] = AttributeCell.with(old, field, new_value);
      }
   }

   private static void put_tile(JsonObject chunk, int layer, int layer_count, Cell cell, int? tile)
   {
      if (tile is not null && attribute_in(chunk, cell) is null)
      {
         row_of(chunk.array("cells")!, cell)[cell.x & CHUNK_MASK] = AttributeCell.DEFAULT;
      }

      row_of(grid(chunk, layer, layer_count), cell)[cell.x & CHUNK_MASK] = value(tile);
   }

   // -- filling ---------------------------------------------------------------------------------------------------

   /// <summary>
   /// Fills the area of cells that show the same thing on a layer as the start does, inside existing chunks. Painted
   /// and unpainted cells are kept apart.
   /// </summary>
   public static void fill(JsonObject map, int layer, Cell start, Func<Cell, int?> pattern, bool single)
   {
      MapLayers.check_layer(map, layer);
      int layer_count = MapLayers.of(map).Count;

      (bool, int?) key(JsonObject chunk, Cell cell) =>
         (attribute_in(chunk, cell) is null, tile_in(chunk, layer, cell));

      // One metatile over an area already showing it changes nothing.
      if (single && find_chunk(map, start) is JsonObject first && key(first, start) == (false, pattern(start)))
      {
         return;
      }

      flood(map, start, key, (chunk, cell) =>
      {
         if (pattern(cell) is int tile)
         {
            put_tile(chunk, layer, layer_count, cell, tile);
         }
      });
   }

   /// <summary>Fills one attribute over the painted cells around the start that have the same value of it.</summary>
   public static void fill_attribute(JsonObject map, Cell start, AttributeField field, long new_value)
   {
      if (get_attribute(map, start) is not long old || AttributeCell.get(old, field) == new_value)
      {
         return;
      }

      flood(map, start,
            (chunk, cell) => attribute_in(chunk, cell) is long found ? AttributeCell.get(found, field) : (long?)null,
            (chunk, cell) => row_of(chunk.array("cells")!, cell)[cell.x & CHUNK_MASK] =
               AttributeCell.with(attribute_in(chunk, cell)!.Value, field, new_value));
   }

   /// <summary>Visits the cells connected to the start whose key equals the start's.</summary>
   private static void flood<TKey>(JsonObject map, Cell start, Func<JsonObject, Cell, TKey> key,
                                   Action<JsonObject, Cell> change)
   {
      Dictionary<Cell, JsonObject> index = chunk_index(map);

      if (!index.TryGetValue(chunk_of(start), out JsonObject? first))
      {
         return;
      }

      TKey wanted = key(first, start);
      HashSet<Cell> seen = [start];
      Stack<Cell> pending = new([start]);
      int changed = 0;

      while (changed < FILL_LIMIT && pending.TryPop(out Cell cell))
      {
         if (!index.TryGetValue(chunk_of(cell), out JsonObject? chunk) ||
             !EqualityComparer<TKey>.Default.Equals(key(chunk, cell), wanted))
         {
            continue;
         }

         change(chunk, cell);
         changed++;

         foreach ((int x, int y) in neighbours)
         {
            Cell next = new(cell.x + x, cell.y + y);

            if (seen.Add(next))
            {
               pending.Push(next);
            }
         }
      }
   }
}
