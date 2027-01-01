using System.Text.RegularExpressions;
using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens;

/// <summary>Palette PNG files that become tiles, maps and palettes, and tiles that become one.</summary>
public static partial class ScreenImages
{
   private const string DATA_FOLDER = "screen";
   private const string SUFFIX_4BPP = ".4bpp";
   private const string SUFFIX_8BPP = ".8bpp";
   private const string UNNAMED = "graphics";
   private const int NIBBLE_BITS = 4;
   private const int NIBBLE_MASK = 0xF;
   private const int WIDE_SCREENS = 2;
   private const int RGB_BYTES = 3;

   private static readonly MapEntry[] ways = [new(0), new(0, 0, true), new(0, 0, false, true), new(0, 0, true, true)];

   /// <summary>Cuts a picture into tiles and the map that shows it again.</summary>
   /// <param name="image">The picture's indices.</param>
   /// <param name="bpp">Bits per pixel of the tiles.</param>
   /// <param name="is_sharing">Whether tiles that look the same are stored once.</param>
   /// <param name="is_flipping">Whether mirrored ones count as the same.</param>
   /// <exception cref="DocumentError">The picture does not cut into tiles.</exception>
   public static (List<byte[]> tiles, List<int> entries) cut(IndexedImage image, int bpp = ScreenTiles.BPP_4,
                                                             bool is_sharing = true, bool is_flipping = true)
   {
      if (image.w % Tile.SIZE != 0 || image.h % Tile.SIZE != 0 || image.w == 0 || image.h == 0)
      {
         throw new DocumentError($"{image.w} x {image.h}: an image of tiles is a multiple of 8 pixels each way");
      }

      List<byte[]> tiles = [];
      List<int> entries = [];
      Dictionary<Tile, int> seen = [];

      for (int i = 0; i < image.w * image.h / Tile.PIXELS; i++)
      {
         (int row, int column) = Math.DivRem(i, image.w / Tile.SIZE);
         byte[] pixels = TilePacking.cut(image, column, row);
         int bank = bpp == ScreenTiles.BPP_4 ? take_bank(pixels, column, row) : 0;
         MapEntry? found = is_sharing ? find(pixels, seen, is_flipping) : null;

         if (found is null)
         {
            if (tiles.Count > MapEntry.MAX_TILE)
            {
               throw new DocumentError($"more than {MapEntry.MAX_TILE + 1} tiles");
            }

            found = new MapEntry(tiles.Count);
            seen.TryAdd(new Tile(pixels), tiles.Count);
            tiles.Add(pixels);
         }

         entries.Add((found.Value with { bank = bank }).number);
      }

      return (tiles, entries);
   }

   /// <summary>A picture's entries in the order a layer's map stores them: whole screens of 32 cells a row.</summary>
   /// <exception cref="DocumentError">The picture is wider than a layer.</exception>
   public static List<int> screen_order(IReadOnlyList<int> entries, int columns, int rows)
   {
      const int CELLS = ScreenGraphics.ROW_CELLS;

      if (columns > WIDE_SCREENS * CELLS)
      {
         throw new DocumentError($"{columns} tiles across: a layer's map is at most {WIDE_SCREENS * CELLS} cells wide");
      }

      int at(int column, int row) => column < columns && row < rows ? entries[row * columns + column] : 0;
      IEnumerable<int> screen(int left, int top, int height)
      {
         return Enumerable.Range(0, height * CELLS).Select(i => at(left + i % CELLS, top + i / CELLS));
      }

      return columns <= CELLS ? screen(0, 0, rows).ToList()
         : Enumerable.Range(0, (rows + CELLS - 1) / CELLS)
                     .SelectMany(n => screen(0, n * CELLS, CELLS).Concat(screen(CELLS, n * CELLS, CELLS))).ToList();
   }

   /// <summary>Makes tiles (a file beside the manifest), a map and a palette of a palette PNG.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="name">The assets' name.</param>
   /// <param name="path">The picture.</param>
   /// <param name="is_screen">Whether it is a background; otherwise its tiles stay in reading order without a
   /// map.</param>
   /// <param name="bpp">Bits per pixel of the tiles.</param>
   /// <returns>The keys added.</returns>
   public static List<string> import(Document manifest, string name, string path, bool is_screen = true,
                                     int bpp = ScreenTiles.BPP_4)
   {
      if (manifest.folder is null)
      {
         throw new DocumentError("save the manifest first: the tiles file is written next to it");
      }

      IndexedImage image = PalettePng.read(path);
      (List<byte[]> tiles, List<int> entries) = cut(image, bpp, is_screen);
      string stem = ScreenGraphics.stem(name);
      string slug = unusual().Replace(stem.ToLowerInvariant(), "_").Trim('_');
      string file = $"{DATA_FOLDER}/{(slug.Length > 0 ? slug : UNNAMED)}" +
                    $"{(bpp == ScreenTiles.BPP_8 ? SUFFIX_8BPP : SUFFIX_4BPP)}";

      foreach (string kind in ScreenGraphics.KINDS.Where(k => is_screen || k != ScreenGraphics.TILEMAP))
      {
         manifest.check_new_key(ScreenGraphics.full_key(kind, stem));
      }

      Directory.CreateDirectory(Path.Combine(manifest.folder, DATA_FOLDER));
      File.WriteAllBytes(Path.Combine(manifest.folder, file), ScreenTiles.encode(tiles, bpp));
      JsonObject added = asset_of(ScreenGraphics.TILES, stem, ("data", file), ("bpp", (long)bpp));

      if (!is_screen)
      {
         added["columns"] = (long)(image.w / Tile.SIZE);
      }

      List<string> keys = [ScreenGraphics.add(manifest, added)];

      if (is_screen)
      {
         JsonArray cells = new(screen_order(entries, image.w / Tile.SIZE, image.h / Tile.SIZE).Select(e =>
            (object?)(long)e));
         keys.Add(ScreenGraphics.add(manifest, asset_of(ScreenGraphics.TILEMAP, stem, ("cells", cells))));
      }

      keys.Add(ScreenGraphics.add(manifest,
                                  asset_of(ScreenGraphics.PALETTE, stem, ("colors", colors_of(path, image)))));
      return keys;
   }

   /// <summary>Writes tiles as a palette PNG in a palette.</summary>
   public static void export(Document manifest, string key, string path, string? palette_key = null, int bank = 0)
   {
      JsonObject asset = manifest.asset(key);

      if (asset.text("kind") != ScreenGraphics.TILES)
      {
         throw new DocumentError($"{key} is not tiles");
      }

      CompiledTiles compiled = ScreenGraphics.compile(manifest, asset).tiles[0];
      List<byte[]> tiles = ScreenTiles.decode(compiled);
      int columns = ScreenPictures.columns_of(asset, compiled);
      int first = compiled.bpp == ScreenTiles.BPP_8 ? 0 : bank * ScreenColors.BANK_SIZE;
      IndexedImage image = new(columns * Tile.SIZE, Math.Max(1, (tiles.Count + columns - 1) / columns) * Tile.SIZE,
                               new byte[columns * Math.Max(1, (tiles.Count + columns - 1) / columns) * Tile.PIXELS]);

      for (int i = 0; i < tiles.Count * Tile.PIXELS; i++)
      {
         (int tile, int pixel) = Math.DivRem(i, Tile.PIXELS);
         int y = tile / columns * Tile.SIZE + pixel / Tile.SIZE;
         image.indices[y * image.w + tile % columns * Tile.SIZE + pixel % Tile.SIZE] = (byte)(first +
                                                                                              tiles[tile][pixel]);
      }

      IReadOnlyList<int> colors = ScreenColors.of(manifest, palette_key);
      int entries = Math.Max(colors.Count, image.indices.Max() + 1);
      PalettePng.write(path, image, Enumerable.Range(0, entries).SelectMany(i =>
      {
         (byte r, byte g, byte b) = ScreenColors.shown(colors, i);
         return new[] { r, g, b };
      }).ToArray());
   }

   /// <summary>The one bank a tile's pixels use; it is taken out of them.</summary>
   private static int take_bank(byte[] pixels, int column, int row)
   {
      List<int> banks = pixels.Where(p => (p & NIBBLE_MASK) != 0).Select(p =>
                                                                         p >> NIBBLE_BITS).Distinct().Order().ToList();

      if (banks.Count > 1)
      {
         throw new DocumentError($"tile {column},{row} mixes palette banks [{string.Join(", ", banks)}]; a 4bpp tile uses " +
                                 "one bank of 16");
      }

      for (int i = 0; i < pixels.Length; i++)
      {
         pixels[i] &= NIBBLE_MASK;
      }

      return banks.FirstOrDefault();
   }

   private static MapEntry? find(byte[] pixels, Dictionary<Tile, int> seen, bool is_flipping)
   {
      foreach (MapEntry way in is_flipping ? ways : ways[..1])
      {
         byte[] turned = new byte[Tile.PIXELS];

         for (int i = 0; i < turned.Length; i++)
         {
            int from = i ^ (way.is_flipped_h ? Tile.SIZE - 1 : 0) ^ (way.is_flipped_v ? Tile.PIXELS - Tile.SIZE : 0);
            turned[i] = pixels[from];
         }

         if (seen.TryGetValue(new Tile(turned), out int tile))
         {
            return way with { tile = tile };
         }
      }

      return null;
   }

   private static JsonObject asset_of(string kind, string stem, params (string name, object value)[] fields)
   {
      JsonObject asset = new() { ["key"] = ScreenGraphics.full_key(kind, stem), ["kind"] = kind };

      foreach ((string name, object value) in fields)
      {
         asset[name] = value;
      }

      return asset;
   }

   /// <summary>A picture's colors up to its last index, filled up to whole banks.</summary>
   private static JsonArray colors_of(string path, IndexedImage image)
   {
      byte[] colors = PalettePng.palette_of(path).colors;
      int used = image.indices.Max() + 1;
      int wanted = (used + ScreenColors.BANK_SIZE - 1) / ScreenColors.BANK_SIZE * ScreenColors.BANK_SIZE;
      return new JsonArray(Enumerable.Range(0, wanted).Select(i =>
      {
         ReadOnlySpan<byte> color = colors.AsSpan().Slice(Math.Min(i * RGB_BYTES, colors.Length));
         return $"#{Convert.ToHexStringLower(color.Length < RGB_BYTES ? new byte[RGB_BYTES] : color[..RGB_BYTES])}";
      }));
   }

   [GeneratedRegex("[^a-z0-9_]+")]
   private static partial Regex unusual();
}
