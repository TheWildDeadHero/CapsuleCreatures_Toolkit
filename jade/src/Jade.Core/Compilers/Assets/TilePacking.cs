namespace Jade.Core.Compilers.Assets;

/// <summary>Cuts pictures into tiles and packs them as the GBA reads them.</summary>
public static class TilePacking
{
   /// <summary>32-bit words of a tile with 4 bits per pixel.</summary>
   public const int WORDS_4BPP = 8;

   /// <summary>Bytes of a 32-bit word.</summary>
   public const int WORD_BYTES = 4;

   private const int PIXEL_BITS_4BPP = 4;
   private const int PIXEL_BITS_8BPP = 8;

   /// <summary>One tile of a picture.</summary>
   public static byte[] cut(IndexedImage image, int column, int row)
   {
      byte[] tile = new byte[Tile.PIXELS];

      for (int y = 0; y < Tile.SIZE; y++)
      {
         Array.Copy(image.indices, (row * Tile.SIZE + y) * image.w + column * Tile.SIZE, tile, y * Tile.SIZE,
                    Tile.SIZE);
      }

      return tile;
   }

   /// <summary>Every tile of a picture, in reading order.</summary>
   public static IEnumerable<byte[]> cut_all(IndexedImage image)
   {
      for (int row = 0; row < image.h / Tile.SIZE; row++)
      {
         for (int column = 0; column < image.w / Tile.SIZE; column++)
         {
            yield return cut(image, column, row);
         }
      }
   }

   /// <summary>Tiles as 32-bit words, the leftmost pixel in the lowest bits.</summary>
   /// <param name="tiles">The tiles' pixels.</param>
   /// <param name="is_8bpp">Whether a pixel has 8 bits instead of 4.</param>
   public static uint[] pack(IEnumerable<byte[]> tiles, bool is_8bpp = false)
   {
      int bits = is_8bpp ? PIXEL_BITS_8BPP : PIXEL_BITS_4BPP;
      int per_word = WORD_BYTES * PIXEL_BITS_8BPP / bits;
      List<uint> words = [];

      foreach (byte[] tile in tiles)
      {
         for (int start = 0; start < tile.Length; start += per_word)
         {
            uint word = 0;

            for (int i = 0; i < per_word; i++)
            {
               word |= (uint)tile[start + i] << (bits * i);
            }

            words.Add(word);
         }
      }

      return words.ToArray();
   }

   /// <summary>The pixels of tiles with 4 bits each, one byte per pixel.</summary>
   public static byte[] unpack(ReadOnlySpan<uint> words)
   {
      const uint PIXEL_MASK = 0xF;
      byte[] pixels = new byte[words.Length * Tile.SIZE];

      for (int i = 0; i < pixels.Length; i++)
      {
         pixels[i] = (byte)(words[i / Tile.SIZE] >> (PIXEL_BITS_4BPP * (i % Tile.SIZE)) & PIXEL_MASK);
      }

      return pixels;
   }
}
