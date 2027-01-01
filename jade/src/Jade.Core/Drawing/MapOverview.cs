using Jade.Core.Compilers;
using Jade.Core.Worlds;

namespace Jade.Core.Drawing;

/// <summary>Draws a whole map small: a pixel per cell, in the average color of what the cell shows.</summary>
public static class MapOverview
{
   /// <summary>Draws a map.</summary>
   /// <param name="map">The compiled map.</param>
   public static PixelImage draw(CompiledMap map)
   {
      CellArea area = map.area;
      PixelImage image = new(area.w, area.h);
      image.fill(new CellArea(0, 0, area.w, area.h), map.backdrop.expanded());
      List<int> order = MapPicture.back_to_front(map);
      Dictionary<int, ((byte, byte, byte) color, int strength)> averages = [];

      foreach (Cell cell in area.cells())
      {
         foreach (int id in order.Select(layer => map.metatile_at(layer, cell)).Where(id => id >= 0 &&
                                                                                      id < map.metatiles.Count))
         {
            if (!averages.TryGetValue(id, out var average))
            {
               averages[id] = average = average_of(map, map.metatiles[id]);
            }

            image.blend(cell.x - area.x, cell.y - area.y, average.color, average.strength);
         }
      }

      return image;
   }

   /// <summary>The average color of a metatile's opaque pixels, and how much of it they cover.</summary>
   private static ((byte, byte, byte) color, int strength) average_of(CompiledMap map, int[] entries)
   {
      PixelImage picture = new(MetatileAtlas.METATILE, MetatileAtlas.METATILE);
      MapPicture.draw_metatile(picture, 0, 0, map, entries);
      (int r, int g, int b, int opaque) = (0, 0, 0, 0);

      for (int at = 0; at < picture.rgba.Length; at += PixelImage.RGBA_BYTES)
      {
         if (picture.rgba[at + PixelImage.ALPHA] != 0)
         {
            r += picture.rgba[at];
            g += picture.rgba[at + PixelImage.GREEN];
            b += picture.rgba[at + PixelImage.BLUE];
            opaque++;
         }
      }

      if (opaque == 0)
      {
         return ((0, 0, 0), 0);
      }

      return (((byte)(r / opaque), (byte)(g / opaque), (byte)(b / opaque)), opaque * PixelImage.OPAQUE / picture.count);
   }
}
