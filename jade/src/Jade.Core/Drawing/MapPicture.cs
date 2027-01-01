using Jade.Core.Compilers;
using Jade.Core.Worlds;

namespace Jade.Core.Drawing;

/// <summary>What cells of layers show instead of the map's own metatiles: four map entries, or none.</summary>
public sealed class CellPictures : Dictionary<(Cell cell, int layer), int[]>;

/// <summary>Draws compiled maps the way the engine shows them.</summary>
public static class MapPicture
{
   /// <summary>Draws a rectangle of a map, border included.</summary>
   /// <param name="map">The compiled map.</param>
   /// <param name="area">The cells to draw.</param>
   /// <param name="shown">Cells that show something else, or null.</param>
   /// <param name="tiles">The tiles loaded when they are not the map's own, or null.</param>
   public static PixelImage render(CompiledMap map, CellArea area, CellPictures? shown = null,
                                   IReadOnlyList<Tile>? tiles = null)
   {
      PixelImage image = new(area.w * MetatileAtlas.METATILE, area.h * MetatileAtlas.METATILE);
      (byte r, byte g, byte b) backdrop = map.backdrop.expanded();

      for (int pixel = 0; pixel < image.count; pixel++)
      {
         image.set(pixel, backdrop);
      }

      List<int> order = back_to_front(map);

      foreach (Cell cell in area.cells())
      {
         foreach (int layer in order)
         {
            int id = map.metatile_at(layer, cell);
            int[] entries = shown?.GetValueOrDefault((cell, layer)) ??
                            (id < map.metatiles.Count ? map.metatiles[id] : []);
            draw_metatile(image, (cell.x - area.x) * MetatileAtlas.METATILE, (cell.y - area.y) * MetatileAtlas.METATILE,
                          tiles ?? map.tiles, map.palettes, entries);
         }
      }

      return image;
   }

   /// <summary>The layers from the one behind: higher priority numbers, on a tie the higher background.</summary>
   internal static List<int> back_to_front(CompiledMap map)
   {
      return Enumerable.Range(0, map.layers.Count).OrderByDescending(i => map.layers[i].priority)
                                                  .ThenByDescending(i => map.layers[i].bg).ToList();
   }

   /// <summary>Draws a metatile's four tiles, leaving pixels it does not cover as they are.</summary>
   internal static void draw_metatile(PixelImage image, int left, int top, CompiledMap map, int[] entries)
   {
      draw_metatile(image, left, top, map.tiles, map.palettes, entries);
   }

   /// <summary>Draws four map entries with tiles and palette banks.</summary>
   internal static void draw_metatile(PixelImage image, int left, int top, IReadOnlyList<Tile> tiles,
                                      IReadOnlyList<Color5[]> palettes, int[] entries)
   {
      const int TILES_PER_SIDE = 2;

      for (int i = 0; i < entries.Length; i++)
      {
         draw_entry(image, left + i % TILES_PER_SIDE * Tile.SIZE, top + i / TILES_PER_SIDE * Tile.SIZE, tiles,
                    palettes, entries[i]);
      }
   }

   /// <summary>Draws one map entry's tile.</summary>
   internal static void draw_entry(PixelImage image, int left, int top, CompiledMap map, int entry)
   {
      draw_entry(image, left, top, map.tiles, map.palettes, entry);
   }

   private static void draw_entry(PixelImage image, int left, int top, IReadOnlyList<Tile> tiles,
                                  IReadOnlyList<Color5[]> palettes, int entry)
   {
      int index = entry & CompiledMap.ENTRY_TILE_MASK;
      int bank = entry >> CompiledMap.ENTRY_BANK_SHIFT;

      // An entry may name a tile no tileset of the map places: VRAM is blank there.
      if (index >= tiles.Count)
      {
         return;
      }

      Tile tile = tiles[index];

      for (int y = 0; y < Tile.SIZE; y++)
      {
         for (int x = 0; x < Tile.SIZE; x++)
         {
            int color = tile.pixel(x, y, entry);

            if (color != 0)
            {
               Color5 shown = bank < palettes.Count ? palettes[bank][color - 1] : Color5.MISSING;
               image.set((top + y) * image.w + left + x, shown.expanded());
            }
         }
      }
   }
}
