using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Assets;

/// <summary>Compiles background assets.</summary>
internal static class BackgroundCompiler
{
   private const int REGULAR_SIZE = 256;
   private const int DEFAULT_AFFINE_SIZE = 128;

   /// <summary>Most different tiles of a layer that turns: its map entries have 8 bits.</summary>
   private const int MAX_AFFINE_TILES = 256;

   private const int BACK_PRIORITY = 3;
   private const string BOTH = "both";

   /// <summary>The keys of a background.</summary>
   public static readonly FrozenSet<string> KEYS =
      ["key", "kind", "palette", "affine", "size", "fill", "priority", "shapes"];

   /// <summary>Compiles a background into its one or two forms.</summary>
   public static List<CompiledBackground> compile(JsonObject asset, JsonObject named, string where)
   {
      int[] palette = AssetInput.palette(asset.get("palette"), named, where);
      object? form = asset.get("affine", false);

      if (form is not (bool or BOTH))
      {
         throw new ManifestError($"{where}: affine must be false, true or \"both\"");
      }

      if (form is not BOTH)
      {
         return [compile_form(asset, size_of(asset, form is true), palette, form is true, where)];
      }

      // The size is the turning form's.
      return [compile_form(asset, (long)REGULAR_SIZE, palette, false, where),
              compile_form(asset, size_of(asset, true), palette, true, where)];
   }

   private static object? size_of(JsonObject asset, bool is_affine)
   {
      return asset.get("size", (long)(is_affine ? DEFAULT_AFFINE_SIZE : REGULAR_SIZE));
   }

   private static CompiledBackground compile_form(JsonObject asset, object? size, int[] palette, bool is_affine,
                                                  string where)
   {
      int priority = AssetInput.number(asset, "priority", 0, BACK_PRIORITY, 0,
                                       $"{where}: priority must be 0 (front) to 3 (back)");

      if (is_affine && size is not ((long)DEFAULT_AFFINE_SIZE or (long)REGULAR_SIZE))
      {
         throw new ManifestError($"{where}: affine size must be 128 or 256");
      }

      if (!is_affine && size is not (long)REGULAR_SIZE)
      {
         throw new ManifestError($"{where}: regular backgrounds are 256x256 (omit 'size')");
      }

      object? fill = asset.get("fill", 0L);

      if (!AssetInput.is_number(fill, 0, Quantizer.MAX_COLORS))
      {
         throw new ManifestError($"{where}: color must be 0 (transparent) or 1-{Quantizer.MAX_COLORS}, " +
                                 $"got {JsonText.repr(fill)}");
      }

      int side = (int)(long)size!;
      int colors = asset.array("palette")?.Count ?? Quantizer.MAX_COLORS;
      IndexedImage image = AssetInput.draw(side, side, (int)(long)fill!, asset.get("shapes", new JsonArray()), colors,
                                           where);
      return is_affine ? turning(image, palette, priority, where) : regular(image, palette, priority);
   }

   /// <summary>A tile that equals an earlier one in any flip reuses it. Tile 0 is empty.</summary>
   private static CompiledBackground regular(IndexedImage image, int[] palette, int priority)
   {
      List<byte[]> tiles = [new byte[Tile.PIXELS]];
      Dictionary<Tile, int> known = new() { [Tile.BLANK] = 0 };
      List<int> map = [];

      foreach (byte[] pixels in TilePacking.cut_all(image))
      {
         Tile tile = new(pixels);

         if (!known.TryGetValue(tile, out int entry))
         {
            foreach ((int flips, Tile turned) in tile.orientations())
            {
               known.TryAdd(turned, tiles.Count | flips);
            }

            tiles.Add(pixels);
            entry = known[tile];
         }

         map.Add(entry);
      }

      return new CompiledBackground(TilePacking.pack(tiles), tiles.Count, map.ToArray(), palette,
                                    image.w / Tile.SIZE, false, priority);
   }

   /// <summary>The map of a layer that turns has no flips, so only equal tiles are shared.</summary>
   private static CompiledBackground turning(IndexedImage image, int[] palette, int priority, string where)
   {
      List<byte[]> tiles = [new byte[Tile.PIXELS]];
      Dictionary<Tile, int> known = new() { [Tile.BLANK] = 0 };
      List<int> map = [];

      foreach (byte[] pixels in TilePacking.cut_all(image))
      {
         if (known.TryAdd(new Tile(pixels), tiles.Count))
         {
            tiles.Add(pixels);
         }

         map.Add(known[new Tile(pixels)]);
      }

      return tiles.Count <= MAX_AFFINE_TILES
         ? new CompiledBackground(TilePacking.pack(tiles, true), tiles.Count, map.ToArray(), palette,
                                  image.w / Tile.SIZE, true, priority)
         : throw new ManifestError($"{where}: {tiles.Count} unique tiles; an affine layer holds at most " +
                                   $"{MAX_AFFINE_TILES}");
   }
}
