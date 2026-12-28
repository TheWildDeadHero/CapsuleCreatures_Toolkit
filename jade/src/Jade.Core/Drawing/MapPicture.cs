using Jade.Core.Compilers;
using Jade.Core.Worlds;

namespace Jade.Core.Drawing;

/// <summary>Draws compiled maps the way the engine shows them.</summary>
public static class MapPicture
{
   /// <summary>Draws a rectangle of a map, border included.</summary>
   /// <param name="map">The compiled map.</param>
   /// <param name="area">The cells to draw.</param>
   public static PixelImage render(CompiledMap map, CellArea area)
   {
      PixelImage image = new(area.w * MetatileAtlas.METATILE, area.h * MetatileAtlas.METATILE);
      (byte r, byte g, byte b) backdrop = map.backdrop.expanded();

      for (int pixel = 0; pixel < image.count; pixel++)
      {
         image.set(pixel, backdrop);
      }

      // Back to front: higher priority numbers behind, on a tie the higher background behind.
      List<int> order = Enumerable.Range(0, map.layers.Count)
                                  .OrderByDescending(i => map.layers[i].priority)
                                  .ThenByDescending(i => map.layers[i].bg)
                                  .ToList();

      foreach (Cell cell in area.cells())
      {
         foreach (int id in order.Select(layer => map.metatile_at(layer, cell)).Where(id => id < map.metatiles.Count))
         {
            draw_metatile(image, (cell.x - area.x) * MetatileAtlas.METATILE, (cell.y - area.y) * MetatileAtlas.METATILE,
                          map, map.metatiles[id]);
         }
      }

      return image;
   }

   /// <summary>Draws a metatile's four tiles, leaving pixels it does not cover as they are.</summary>
   internal static void draw_metatile(PixelImage image, int left, int top, CompiledMap map, int[] entries)
   {
      const int TILES_PER_SIDE = 2;

      for (int i = 0; i < entries.Length; i++)
      {
         draw_entry(image, left + i % TILES_PER_SIDE * Tile.SIZE, top + i / TILES_PER_SIDE * Tile.SIZE, map,
                    entries[i]);
      }
   }

   private static void draw_entry(PixelImage image, int left, int top, CompiledMap map, int entry)
   {
      int index = entry & CompiledMap.ENTRY_TILE_MASK;
      int bank = entry >> CompiledMap.ENTRY_BANK_SHIFT;

      // An entry may name a tile no tileset of the map places: VRAM is blank there.
      if (index >= map.tiles.Count)
      {
         return;
      }

      Tile tile = map.tiles[index];

      for (int y = 0; y < Tile.SIZE; y++)
      {
         for (int x = 0; x < Tile.SIZE; x++)
         {
            int color = tile.pixel(x, y, entry);

            if (color != 0)
            {
               Color5 shown = bank < map.palettes.Count ? map.palettes[bank][color - 1] : Color5.MISSING;
               image.set((top + y) * image.w + left + x, shown.expanded());
            }
         }
      }
   }
}
