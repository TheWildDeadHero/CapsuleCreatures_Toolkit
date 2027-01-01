using System.Buffers.Binary;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;

namespace Jade.Core.Assets.Screens;

/// <summary>Tiles as the GBA stores them and as indices, 64 a tile.</summary>
public static class ScreenTiles
{
   /// <summary>Bits per pixel of tiles that use one bank.</summary>
   public const int BPP_4 = 4;

   /// <summary>Bits per pixel of tiles that use the whole palette.</summary>
   public const int BPP_8 = 8;

   private const int NIBBLE_MASK = 0xF;
   private const int PIXELS_PER_BYTE = 2;

   /// <summary>Bytes of a tile.</summary>
   public static int bytes_of(int bpp) => bpp == BPP_8 ? ScreenAssetCompiler.TILE_BYTES_8BPP
      : ScreenAssetCompiler.TILE_BYTES_4BPP;

   /// <summary>The bytes of compiled tiles.</summary>
   public static byte[] bytes_of(CompiledTiles tiles)
   {
      byte[] bytes = new byte[tiles.words.Length * TilePacking.WORD_BYTES];

      for (int i = 0; i < tiles.words.Length; i++)
      {
         BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(i * TilePacking.WORD_BYTES), tiles.words[i]);
      }

      return bytes;
   }

   /// <summary>The tiles of compiled ones.</summary>
   public static List<byte[]> decode(CompiledTiles tiles)
   {
      byte[] bytes = bytes_of(tiles);
      int size = bytes_of(tiles.bpp);
      return Enumerable.Range(0, bytes.Length / size).Select(i =>
                                                             decode(bytes.AsSpan(i * size, size), tiles.bpp)).ToList();
   }

   /// <summary>The indices of one tile's bytes.</summary>
   public static byte[] decode(ReadOnlySpan<byte> bytes, int bpp)
   {
      if (bpp == BPP_8)
      {
         return bytes.ToArray();
      }

      byte[] tile = new byte[Tile.PIXELS];

      for (int i = 0; i < tile.Length; i++)
      {
         tile[i] = (byte)(bytes[i / PIXELS_PER_BYTE] >> (BPP_4 * (i % PIXELS_PER_BYTE)) & NIBBLE_MASK);
      }

      return tile;
   }

   /// <summary>The bytes of tiles.</summary>
   public static byte[] encode(IEnumerable<byte[]> tiles, int bpp)
   {
      return bytes_of(new CompiledTiles("", TilePacking.pack(tiles, bpp == BPP_8), 0, bpp, 0));
   }
}
