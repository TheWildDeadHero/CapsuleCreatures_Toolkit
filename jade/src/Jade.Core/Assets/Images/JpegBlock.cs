namespace Jade.Core.Assets.Images;

/// <summary>The sums of a JPEG's block of 8x8 pixels, in whole numbers as libjpeg does them.</summary>
internal static class JpegBlock
{
   /// <summary>Pixels of a side.</summary>
   public const int SIDE = 8;

   /// <summary>Pixels of a block.</summary>
   public const int SIZE = SIDE * SIDE;

   private const int MIDDLE = 128;
   private const int FACTOR_BITS = 13;
   private const int EXTRA_BITS = 2;
   private const int SIDE_BITS = 3;
   private const int COLOR_BITS = 16;
   private const int COLOR_HALF = 1 << (COLOR_BITS - 1);
   private const int RED = 91881;
   private const int GREEN_BLUE = 22554;
   private const int GREEN_RED = 46802;
   private const int BLUE = 116130;

   // Sines and cosines, times two to the power of FACTOR_BITS.
   private const int F_0_298631336 = 2446;
   private const int F_0_390180644 = 3196;
   private const int F_0_541196100 = 4433;
   private const int F_0_765366865 = 6270;
   private const int F_0_899976223 = 7373;
   private const int F_1_175875602 = 9633;
   private const int F_1_501321110 = 12299;
   private const int F_1_847759065 = 15137;
   private const int F_1_961570560 = 16069;
   private const int F_2_053119869 = 16819;
   private const int F_2_562915447 = 20995;
   private const int F_3_072711026 = 25172;

   /// <summary>Where each value of a file belongs in a block: from the coarse ones to the fine, in zigzag.</summary>
   public static readonly int[] ORDER =
   [
      0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21,
      28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61,
      54, 47, 55, 62, 63,
   ];

   /// <summary>Makes a block's pixels.</summary>
   /// <param name="values">The block's values from the file.</param>
   /// <param name="steps">What each is multiplied with.</param>
   /// <param name="pixels">Gets the pixels.</param>
   /// <param name="at">Where its first one goes.</param>
   /// <param name="stride">How far rows are apart there.</param>
   public static void draw(ReadOnlySpan<short> values, int[] steps, byte[] pixels, int at, int stride)
   {
      Span<int> work = stackalloc int[SIZE];
      Span<int> line = stackalloc int[SIDE];

      for (int x = 0; x < SIDE; x++)
      {
         for (int y = 0; y < SIDE; y++)
         {
            line[y] = values[y * SIDE + x] * steps[y * SIDE + x];
         }

         turn(line, FACTOR_BITS - EXTRA_BITS);

         for (int y = 0; y < SIDE; y++)
         {
            work[y * SIDE + x] = line[y];
         }
      }

      for (int y = 0; y < SIDE; y++)
      {
         Span<int> row = work.Slice(y * SIDE, SIDE);
         turn(row, FACTOR_BITS + EXTRA_BITS + SIDE_BITS);

         for (int x = 0; x < SIDE; x++)
         {
            pixels[at + y * stride + x] = clamp(row[x] + MIDDLE);
         }
      }
   }

   /// <summary>The color of a brightness and two color differences.</summary>
   public static (byte r, byte g, byte b) color_of(int brightness, int blue, int red)
   {
      blue -= MIDDLE;
      red -= MIDDLE;
      return (clamp(brightness + ((RED * red + COLOR_HALF) >> COLOR_BITS)),
              clamp(brightness + ((-GREEN_BLUE * blue - GREEN_RED * red + COLOR_HALF) >> COLOR_BITS)),
              clamp(brightness + ((BLUE * blue + COLOR_HALF) >> COLOR_BITS)));
   }

   private static byte clamp(int value) => (byte)Math.Clamp(value, byte.MinValue, byte.MaxValue);

   /// <summary>Turns eight frequencies into eight values (Loeffler, Ligtenberg and Moschytz).</summary>
   private static void turn(Span<int> v, int shift)
   {
      int half = 1 << (shift - 1);
      int middle = (v[2] + v[6]) * F_0_541196100;
      int two = middle - v[6] * F_1_847759065;
      int three = middle + v[2] * F_0_765366865;
      int zero = (v[0] + v[4]) << FACTOR_BITS;
      int one = (v[0] - v[4]) << FACTOR_BITS;
      (int a, int d, int b, int c) = (zero + three, zero - three, one + two, one - two);
      int z1 = (v[7] + v[1]) * -F_0_899976223;
      int z2 = (v[5] + v[3]) * -F_2_562915447;
      int z3 = v[7] + v[3];
      int z4 = v[5] + v[1];
      int z5 = (z3 + z4) * F_1_175875602;
      z3 = z3 * -F_1_961570560 + z5;
      z4 = z4 * -F_0_390180644 + z5;
      int e = v[7] * F_0_298631336 + z1 + z3;
      int f = v[5] * F_2_053119869 + z2 + z4;
      int g = v[3] * F_3_072711026 + z2 + z3;
      int i = v[1] * F_1_501321110 + z1 + z4;
      v[0] = (a + i + half) >> shift;
      v[7] = (a - i + half) >> shift;
      v[1] = (b + g + half) >> shift;
      v[6] = (b - g + half) >> shift;
      v[2] = (c + f + half) >> shift;
      v[5] = (c - f + half) >> shift;
      v[3] = (d + e + half) >> shift;
      v[4] = (d - e + half) >> shift;
   }
}
