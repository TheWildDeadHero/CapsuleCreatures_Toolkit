using System.Buffers.Binary;
using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Assets;

/// <summary>Compiles what a full screen loads: tiles, maps and colors.</summary>
public static class ScreenAssetCompiler
{
   /// <summary>Bytes of a tile with 4 bits per pixel.</summary>
   public const int TILE_BYTES_4BPP = 32;

   /// <summary>Bytes of a tile with 8 bits per pixel.</summary>
   public const int TILE_BYTES_8BPP = 64;

   /// <summary>Entries per row of a map that doesn't say.</summary>
   public const int DEFAULT_COLUMNS = 32;

   /// <summary>Most entries per row.</summary>
   public const int MAX_COLUMNS = 255;

   private const int BPP_4 = 4;
   private const int BPP_8 = 8;
   private const int MAX_INDEX_8BPP = 255;
   private const int MAX_COUNT = 0xFFFF;
   private const int MAX_ENTRY = 0xFFFF;
   private const int MAX_AFFINE_ENTRY = 0xFF;
   private const int ENTRY_BYTES = 2;
   private const int MAX_COLORS = 512;
   private const int MAX_BGR555 = 0x7FFF;

   /// <summary>The keys of a block of tiles.</summary>
   internal static readonly FrozenSet<string> TILES_KEYS =
      ["key", "kind", "data", "bpp", "shapes", "width", "height", "fill", "block", "columns"];

   /// <summary>The keys of a map.</summary>
   internal static readonly FrozenSet<string> TILEMAP_KEYS = ["key", "kind", "data", "cells", "affine", "columns"];

   /// <summary>The keys of a palette.</summary>
   internal static readonly FrozenSet<string> PALETTE_KEYS = ["key", "kind", "colors"];

   private static readonly string[] shape_keys = ["width", "height", "fill", "block"];

   /// <summary>Compiles a block of tiles.</summary>
   public static CompiledTiles compile_tiles(JsonObject asset, AssetInput input, string where)
   {
      if (asset.get("bpp", (long)BPP_4) is not long bpp || bpp is not (BPP_4 or BPP_8))
      {
         throw new ManifestError($"{where}: bpp must be 4 or 8");
      }

      bool is_8bpp = bpp == BPP_8;
      int columns = setting(asset, "columns", 0, MAX_COLUMNS, 0, where);

      if (asset.ContainsKey("data") == asset.ContainsKey("shapes"))
      {
         throw new ManifestError($"{where}: tiles take \"data\" (raw tile bytes) or \"shapes\", one of them");
      }

      uint[] words = asset.ContainsKey("data") ? raw_tiles(asset, is_8bpp, input, where)
                                               : drawn_tiles(asset, is_8bpp, where);
      int count = words.Length * TilePacking.WORD_BYTES / tile_bytes(is_8bpp);
      return count <= MAX_COUNT
         ? new CompiledTiles(PythonValues.text_of(asset.get("key")), words, count, (int)bpp, columns)
         : throw new ManifestError($"{where}: {count} tiles (at most {MAX_COUNT})");
   }

   /// <summary>Compiles a map.</summary>
   public static CompiledTilemap compile_tilemap(JsonObject asset, AssetInput input, string where)
   {
      if (asset.get("affine", false) is not bool is_affine)
      {
         throw new ManifestError($"{where}: affine is true or false");
      }

      int columns = setting(asset, "columns", 1, MAX_COLUMNS, DEFAULT_COLUMNS, where);

      if (asset.ContainsKey("data") == asset.ContainsKey("cells"))
      {
         throw new ManifestError($"{where}: a tilemap takes \"data\" (a raw file) or \"cells\", one of them");
      }

      int highest = is_affine ? MAX_AFFINE_ENTRY : MAX_ENTRY;
      List<int> cells = asset.ContainsKey("data")
         ? raw_cells(asset, is_affine, input, where)
         : AssetInput.numbers(asset.get("cells"), 0, highest) ??
           throw new ManifestError($"{where}: cells are entries 0-{highest}");
      return cells.Count is >= 1 and <= MAX_COUNT
         ? new CompiledTilemap(PythonValues.text_of(asset.get("key")), cells, is_affine, columns)
         : throw new ManifestError($"{where}: a tilemap has 1-{MAX_COUNT} entries");
   }

   /// <summary>Compiles a palette, whose colors are "#rrggbb" or numbers.</summary>
   public static CompiledPalette compile_palette(JsonObject asset, string where)
   {
      if (asset.get("colors") is not JsonArray { Count: >= 1 and <= MAX_COLORS } colors)
      {
         throw new ManifestError($"{where}: colors lists 1-{MAX_COLORS} colours");
      }

      return new CompiledPalette(PythonValues.text_of(asset.get("key")), colors.Select((color, i) => color switch
      {
         long number and >= 0 and <= MAX_BGR555 => (int)number,
         long => throw new ManifestError($"{where}: colour {i} is a BGR555 value 0-{MAX_BGR555}"),
         _ => Color5.parse(color, $"{where} colour {i}").bgr555,
      }).ToList());
   }

   private static int tile_bytes(bool is_8bpp) => is_8bpp ? TILE_BYTES_8BPP : TILE_BYTES_4BPP;

   private static int setting(JsonObject asset, string key, int lowest, int highest, int missing, string where)
   {
      return AssetInput.number(asset, key, lowest, highest, missing, $"{where}: {key} must be {lowest}-{highest}");
   }

   private static byte[] read(object? value, AssetInput input, string where)
   {
      if (!AssetInput.is_relative_path(value))
      {
         throw new ManifestError($"{where}: data paths are relative, with '/' separators: {JsonText.repr(value)}");
      }

      try
      {
         return File.ReadAllBytes(input.file((string)value!));
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{where}: {value}: {FileProblems.brief(e)}");
      }
   }

   private static uint[] raw_tiles(JsonObject asset, bool is_8bpp, AssetInput input, string where)
   {
      if (shape_keys.FirstOrDefault(asset.ContainsKey) is string key)
      {
         throw new ManifestError($"{where}: {key} belongs to shapes");
      }

      byte[] bytes = read(asset.get("data"), input, where);

      if (bytes.Length == 0 || bytes.Length % tile_bytes(is_8bpp) != 0)
      {
         throw new ManifestError($"{where}: {asset.text("data")} is {bytes.Length} bytes, not whole " +
                                 $"{(is_8bpp ? BPP_8 : BPP_4)}bpp tiles");
      }

      uint[] words = new uint[bytes.Length / TilePacking.WORD_BYTES];

      for (int i = 0; i < words.Length; i++)
      {
         words[i] = BinaryPrimitives.ReadUInt32LittleEndian(bytes.AsSpan(i * TilePacking.WORD_BYTES));
      }

      return words;
   }

   private static List<int> raw_cells(JsonObject asset, bool is_affine, AssetInput input, string where)
   {
      byte[] bytes = read(asset.get("data"), input, where);

      if (is_affine)
      {
         return bytes.Select(b => (int)b).ToList();
      }

      return bytes.Length % ENTRY_BYTES == 0
         ? Enumerable.Range(0, bytes.Length / ENTRY_BYTES)
                     .Select(i => (int)BinaryPrimitives.ReadUInt16LittleEndian(bytes.AsSpan(i * ENTRY_BYTES))).ToList()
         : throw new ManifestError($"{where}: {asset.text("data")} is {bytes.Length} bytes, not whole 16-bit entries");
   }

   private static uint[] drawn_tiles(JsonObject asset, bool is_8bpp, string where)
   {
      if (asset.get("width") is not (long and > 0 and <= int.MaxValue and long w) || w % Tile.SIZE != 0 ||
          asset.get("height") is not (long and > 0 and <= int.MaxValue and long h) || h % Tile.SIZE != 0)
      {
         throw new ManifestError($"{where}: width and height are positive multiples of 8 pixels");
      }

      int highest = is_8bpp ? MAX_INDEX_8BPP : AssetInput.MAX_PIXEL;
      int fill = setting(asset, "fill", 0, highest, 0, where);

      if (asset.get("shapes") is not JsonArray shapes)
      {
         throw new ManifestError($"{where}: shapes is a list");
      }

      IndexedImage image = AssetInput.draw((int)w, (int)h, fill, shapes, highest, where);
      (int across, int down) = ((int)w / Tile.SIZE, (int)h / Tile.SIZE);
      object? given = asset.get("block", new JsonArray([(long)across, (long)down]));

      if (AssetInput.numbers(given, 1, int.MaxValue) is not [int block_w, int block_h] || across % block_w != 0 ||
          down % block_h != 0)
      {
         throw new ManifestError($"{where}: block is [columns, rows] of tiles that divide the canvas");
      }

      List<byte[]> tiles = [];

      // The tiles of each block stay together, as an object's do.
      for (int block = 0; block < across / block_w * (down / block_h); block++)
      {
         (int row, int column) = Math.DivRem(block, across / block_w);

         for (int i = 0; i < block_w * block_h; i++)
         {
            tiles.Add(TilePacking.cut(image, column * block_w + i % block_w, row * block_h + i / block_w));
         }
      }

      return TilePacking.pack(tiles, is_8bpp);
   }
}
