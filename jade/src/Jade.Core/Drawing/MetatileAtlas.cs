using Jade.Core.Compilers;
using Jade.Core.Worlds;

namespace Jade.Core.Drawing;

/// <summary>
/// The pictures of metatiles on one sheet, which a canvas uploads once and draws every cell from. Slot 0 is a magenta
/// square: what a metatile without a picture shows.
/// </summary>
public sealed class MetatileAtlas
{
   /// <summary>Pixels per side of a metatile.</summary>
   public const int METATILE = Tile.SIZE + Tile.SIZE;

   /// <summary>Metatiles per row of the sheet.</summary>
   public const int COLUMNS = 64;

   private static readonly (byte r, byte g, byte b) missing_color = (255, 0, 255);

   private readonly Dictionary<string, int> slots = [];

   /// <summary>Draws the sheet.</summary>
   /// <param name="pictures">Metatile names with the compiled map to draw each from, and its id there.</param>
   public MetatileAtlas(IReadOnlyCollection<(string name, CompiledMap source, int id)> pictures)
   {
      int rows = (pictures.Count + COLUMNS) / COLUMNS;
      image = new PixelImage(COLUMNS * METATILE, rows * METATILE);

      foreach (Cell pixel in new CellArea(0, 0, METATILE, METATILE).cells())
      {
         image.set(pixel.y * image.w + pixel.x, missing_color);
      }

      foreach ((string name, CompiledMap source, int id) in pictures)
      {
         if (slots.TryAdd(name, slots.Count + 1))
         {
            (int x, int y) = corner(slots[name]);
            MapPicture.draw_metatile(image, x, y, source, source.metatiles[id]);
         }
      }
   }

   /// <summary>The sheet: transparent where a metatile shows nothing.</summary>
   public PixelImage image { get; }

   /// <summary>Whether a metatile has a picture.</summary>
   public bool contains(string name) => slots.ContainsKey(name);

   /// <summary>The top-left pixel of a metatile's picture (without one: the magenta square's).</summary>
   public (int x, int y) corner_of(string? name) => corner(name is null ? 0 : slots.GetValueOrDefault(name));

   private static (int x, int y) corner(int slot) => (slot % COLUMNS * METATILE, slot / COLUMNS * METATILE);
}
