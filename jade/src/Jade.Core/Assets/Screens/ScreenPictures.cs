using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens;

/// <summary>Pictures of the graphics a screen loads.</summary>
public static class ScreenPictures
{
   /// <summary>Pixels of a color's square.</summary>
   public const int SWATCH = 12;

   /// <summary>Tiles per row of a sheet that doesn't say.</summary>
   public const int SHEET_COLUMNS = 16;

   private const int BLOCK_SIZES = 2;

   /// <summary>Draws a tile; index 0 stays see-through.</summary>
   /// <param name="image">Where.</param>
   /// <param name="x">Its left edge.</param>
   /// <param name="y">Its top edge.</param>
   /// <param name="tile">The tile's indices.</param>
   /// <param name="colors">The palette.</param>
   /// <param name="first_color">The palette's entry that index 0 stands for.</param>
   /// <param name="entry">The flips.</param>
   public static void draw_tile(PixelImage image, int x, int y, byte[] tile, IReadOnlyList<int> colors, int first_color,
                                MapEntry entry = default)
   {
      for (int i = 0; i < Tile.PIXELS; i++)
      {
         (int down, int across) = Math.DivRem(i, Tile.SIZE);
         int from = (entry.is_flipped_v ? Tile.SIZE - 1 - down : down) * Tile.SIZE +
                    (entry.is_flipped_h ? Tile.SIZE - 1 - across : across);
         (int px, int py) = (x + across, y + down);

         if (tile[from] != 0 && px >= 0 && px < image.w && py >= 0 && py < image.h)
         {
            image.set(py * image.w + px, ScreenColors.shown(colors, first_color + tile[from]));
         }
      }
   }

   /// <summary>A sheet of tiles in reading order.</summary>
   public static PixelImage sheet(IReadOnlyList<byte[]> tiles, IReadOnlyList<int> colors, int bank, int bpp,
                                  int columns = SHEET_COLUMNS)
   {
      columns = Math.Max(1, columns);
      return sheet(tiles, colors, bank, bpp, columns, i => (i % columns, i / columns));
   }

   /// <summary>A map drawn with tiles.</summary>
   /// <param name="map">The map.</param>
   /// <param name="tiles">The tiles.</param>
   /// <param name="colors">The palette.</param>
   /// <param name="bpp">The tiles' bits per pixel.</param>
   /// <param name="first_tile">The number the first tile has in the map.</param>
   public static PixelImage map(CompiledTilemap map, IReadOnlyList<byte[]> tiles, IReadOnlyList<int> colors, int bpp,
                                int first_tile = 0)
   {
      PixelImage image = new(map.columns * Tile.SIZE, Math.Max(1, rows(map.cells.Count, map.columns)) * Tile.SIZE);

      for (int i = 0; i < map.cells.Count; i++)
      {
         MapEntry entry = map.is_affine ? new MapEntry(map.cells[i]) : MapEntry.of(map.cells[i]);
         int tile = entry.tile - first_tile;

         if (tile >= 0 && tile < tiles.Count)
         {
            int first_color = map.is_affine || bpp == ScreenTiles.BPP_8 ? 0 : entry.bank * ScreenColors.BANK_SIZE;
            draw_tile(image, i % map.columns * Tile.SIZE, i / map.columns * Tile.SIZE, tiles[tile], colors, first_color,
                      entry);
         }
      }

      return image;
   }

   /// <summary>A palette as squares, a bank per row.</summary>
   public static PixelImage palette(IReadOnlyList<int> colors)
   {
      PixelImage image = new(ScreenColors.BANK_SIZE * SWATCH,
                             Math.Max(1, rows(colors.Count, ScreenColors.BANK_SIZE)) * SWATCH);

      for (int pixel = 0; pixel < image.count; pixel++)
      {
         int color = pixel / image.w / SWATCH * ScreenColors.BANK_SIZE + pixel % image.w / SWATCH;

         if (color < colors.Count)
         {
            image.set(pixel, Color5.from_bgr555(colors[color]).expanded());
         }
      }

      return image;
   }

   /// <summary>The tiles per row an asset's sheet is shown with.</summary>
   public static int columns_of(JsonObject asset, CompiledTiles tiles)
   {
      return tiles.columns > 0 ? tiles.columns
         : asset.get("width") is long width && !asset.ContainsKey("block") ? Math.Max(1, (int)width / Tile.SIZE)
         : SHEET_COLUMNS;
   }

   /// <summary>An asset as a game would show it.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">The asset.</param>
   /// <param name="palette_key">The palette, or null for grays.</param>
   /// <param name="bank">The palette's bank, for tiles.</param>
   /// <param name="tiles_key">The tiles, for a map.</param>
   /// <param name="first_tile">The number the first tile has in the map.</param>
   /// <exception cref="DocumentError">The asset does not compile.</exception>
   public static PixelImage preview(Document manifest, string key, string? palette_key = null, int bank = 0,
                                    string? tiles_key = null, int first_tile = 0)
   {
      JsonObject asset = manifest.asset(key);
      CompiledAssets compiled = ScreenGraphics.compile(manifest, asset);

      if (compiled.palettes is [CompiledPalette own])
      {
         return palette(own.colors);
      }

      IReadOnlyList<int> colors = ScreenColors.of(manifest, palette_key);

      if (compiled.tiles is [CompiledTiles tiles])
      {
         return own_sheet(asset, tiles, colors, bank);
      }

      JsonObject? source = manifest.find_asset(tiles_key);
      CompiledTiles? shown = source?.text("kind") == ScreenGraphics.TILES
         ? ScreenGraphics.compile(manifest, source).tiles[0]
         : null;
      return map(compiled.tilemaps[0], shown is null ? [] : ScreenTiles.decode(shown), colors,
                 shown?.bpp ?? ScreenTiles.BPP_4, first_tile);
   }

   private static PixelImage own_sheet(JsonObject asset, CompiledTiles tiles, IReadOnlyList<int> colors, int bank)
   {
      List<byte[]> sheet_tiles = ScreenTiles.decode(tiles);

      if (asset.array("block") is not { Count: BLOCK_SIZES } block || asset.get("width") is not long width)
      {
         return sheet(sheet_tiles, colors, bank, tiles.bpp, columns_of(asset, tiles));
      }

      (int w, int h) = ((int)(long)block[0]!, (int)(long)block[1]!);
      int across = (int)width / Tile.SIZE;
      int per_row = Math.Max(1, across / w);
      return sheet(sheet_tiles, colors, bank, tiles.bpp, across, i =>
      {
         (int number, int tile) = Math.DivRem(i, w * h);
         return (number % per_row * w + tile % w, number / per_row * h + tile / w);
      });
   }

   private static PixelImage sheet(IReadOnlyList<byte[]> tiles, IReadOnlyList<int> colors, int bank, int bpp,
                                   int columns,
                                   Func<int, (int column, int row)> place)
   {
      int last_row = Enumerable.Range(0, tiles.Count).Select(i => place(i).row).DefaultIfEmpty(0).Max();
      PixelImage image = new(columns * Tile.SIZE, (last_row + 1) * Tile.SIZE);

      for (int i = 0; i < tiles.Count; i++)
      {
         (int column, int row) = place(i);
         draw_tile(image, column * Tile.SIZE, row * Tile.SIZE, tiles[i], colors,
                   bpp == ScreenTiles.BPP_8 ? 0 : bank * ScreenColors.BANK_SIZE);
      }

      return image;
   }

   private static int rows(int count, int columns) => (count + columns - 1) / columns;
}
