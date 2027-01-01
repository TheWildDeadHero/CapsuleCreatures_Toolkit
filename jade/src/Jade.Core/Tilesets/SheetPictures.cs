using Jade.Core.Compilers;
using Jade.Core.Drawing;

namespace Jade.Core.Tilesets;

/// <summary>Pictures of a compiled tileset's tiles and sheets.</summary>
public static class SheetPictures
{
   private const int GRAY_STEP = 2;

   /// <summary>The 15 colors a sheet is shown in.</summary>
   /// <param name="tileset">The tileset.</param>
   /// <param name="sheet">The sheet.</param>
   /// <param name="bank">The palette bank, for a fixed tileset; one without colors shows grays.</param>
   public static Color5[] colors(Tileset tileset, string sheet, int bank)
   {
      if (tileset.palettes.TryGetValue(tileset.sheets[sheet].group, out Color5[]? own))
      {
         return own;
      }

      int listed = bank - (tileset.place?.palette ?? 0);
      return listed >= 0 && listed < tileset.bank_colors.Count
         ? tileset.bank_colors[listed]
         : Enumerable.Range(1, Quantizer.MAX_COLORS)
                     .Select(i => new Color5(GRAY_STEP * i, GRAY_STEP * i, GRAY_STEP * i)).ToArray();
   }

   /// <summary>A sheet's picture; its first color is transparent.</summary>
   public static PixelImage sheet(Tileset tileset, string name, int bank)
   {
      Sheet sheet = tileset.sheets[name];
      Color5[] palette = colors(tileset, name, bank);
      return tiles(Enumerable.Range(0, sheet.tile_count).Select(i => sheet.tile(i, name)).ToList(), sheet.w, palette);
   }

   /// <summary>A picture of tiles in rows.</summary>
   /// <param name="list">The tiles.</param>
   /// <param name="across">Tiles per row.</param>
   /// <param name="palette">Their colors.</param>
   public static PixelImage tiles(IReadOnlyList<Tile> list, int across, IReadOnlyList<Color5> palette)
   {
      PixelImage image = new(across * Tile.SIZE, (list.Count + across - 1) / across * Tile.SIZE);

      for (int i = 0; i < list.Count; i++)
      {
         draw(image, i % across * Tile.SIZE, i / across * Tile.SIZE, list[i], palette, 0);
      }

      return image;
   }

   /// <summary>Draws a tile, leaving what lies under its transparent pixels.</summary>
   public static void draw(PixelImage image, int left, int top, Tile tile, IReadOnlyList<Color5> palette, int flips)
   {
      for (int i = 0; i < Tile.PIXELS; i++)
      {
         int color = tile.pixel(i % Tile.SIZE, i / Tile.SIZE, flips);

         if (color != 0)
         {
            image.set((top + i / Tile.SIZE) * image.w + left + i % Tile.SIZE, palette[color - 1].expanded());
         }
      }
   }

   /// <summary>A metatile of a compiled map without what lies behind it.</summary>
   public static PixelImage metatile(CompiledMap map, int index)
   {
      PixelImage image = new(MetatileAtlas.METATILE, MetatileAtlas.METATILE);

      if (index >= 0 && index < map.metatiles.Count)
      {
         MapPicture.draw_metatile(image, 0, 0, map, map.metatiles[index]);
      }

      return image;
   }

   /// <summary>The frames an animation's targets show, beside each other with a gap.</summary>
   /// <param name="animation">The compiled animation.</param>
   /// <param name="frames">The frame of each target.</param>
   /// <param name="palette">The colors.</param>
   public static PixelImage targets(TileAnimation animation, IReadOnlyList<int> frames, IReadOnlyList<Color5> palette)
   {
      const int GAP = 4;
      const int PER_ROW = 8;
      (byte, byte, byte) back = (40, 40, 48);
      int across = animation.count == TileText.SIDE * TileText.SIDE ? TileText.SIDE : animation.count;
      List<PixelImage> pictures = frames.Select(f => tiles(animation.frames[f], across, palette)).ToList();
      (int w, int h) = (pictures[0].w + GAP, pictures[0].h + GAP);
      int columns = Math.Min(PER_ROW, pictures.Count);
      PixelImage image = new(columns * w + GAP, (pictures.Count + columns - 1) / columns * h + GAP);

      for (int k = 0; k < pictures.Count; k++)
      {
         for (int i = 0; i < pictures[k].count; i++)
         {
            int x = GAP + k % columns * w + i % pictures[k].w;
            int y = GAP + k / columns * h + i / pictures[k].w;
            image.set(y * image.w + x, pictures[k].color_at(i)?.expanded() ?? back);
         }
      }

      return image;
   }
}
