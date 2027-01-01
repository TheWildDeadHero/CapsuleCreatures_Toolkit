using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>Pictures of one size in rows, of which one is picked: metatiles, sprites.</summary>
/// <param name="side">Pixels per side of a picture.</param>
/// <param name="columns">Pictures per row.</param>
public sealed class PictureGrid(int side, int columns)
{
   private const int GAP = 2;
   private static readonly (byte, byte, byte) picked_color = (255, 220, 0);

   /// <summary>The grid's node.</summary>
   /// <param name="key">Its key.</param>
   /// <param name="revision">What the pictures depend on.</param>
   /// <param name="names">The pictures' names.</param>
   /// <param name="picture">Draws a picture.</param>
   /// <param name="picked">The name picked, or null.</param>
   /// <param name="pick">Called with a name.</param>
   public Canvas view(string key, object? revision, IReadOnlyList<string> names, Func<int, PixelImage?> picture,
                      string? picked, Action<string> pick)
   {
      int step = side + GAP;
      int rows = Math.Max(1, (names.Count + columns - 1) / columns);

      int? at(int x, int y)
      {
         int index = y / step * columns + x / step;
         return x >= 0 && y >= 0 && x < columns * step && index < names.Count ? index : null;
      }

      return new Canvas(columns * step + GAP, rows * step + GAP, (revision, picked, names.Count), () =>
      {
         PixelImage image = new(columns * step + GAP, rows * step + GAP);

         for (int i = 0; i < names.Count; i++)
         {
            (int x, int y) = (i % columns * step, i / columns * step);

            if (names[i] == picked)
            {
               image.fill(new CellArea(x, y, step + GAP, step + GAP), picked_color);
               image.fill(new CellArea(x + GAP, y + GAP, side, side), (0, 0, 0));
            }

            if (picture(i) is PixelImage drawn)
            {
               image.draw(drawn, x + GAP, y + GAP);
            }
         }

         return image;
      })
      {
         key = key,
         pointer = input =>
         {
            if (input.phase == PointerPhase.Press && at(input.x, input.y) is int index)
            {
               pick(names[index]);
            }
         },
      };
   }
}
