namespace Jade.Core.Assets.Images;

/// <summary>A part of a JPEG's colors: the brightness, or one of the color differences, which can be smaller.</summary>
/// <param name="name">Its number in the file.</param>
/// <param name="across">Its blocks side by side in a unit.</param>
/// <param name="down">Its blocks one below the other in a unit.</param>
/// <param name="step_table">The table its values are multiplied with.</param>
internal sealed class JpegPart(int name, int across, int down, int step_table)
{
   private short[] values = [];

   /// <summary>Its number in the file.</summary>
   public int name { get; } = name;

   /// <summary>Its blocks side by side in a unit.</summary>
   public int across { get; } = across;

   /// <summary>Its blocks one below the other in a unit.</summary>
   public int down { get; } = down;

   /// <summary>The table its values are multiplied with.</summary>
   public int step_table { get; } = step_table;

   /// <summary>Its pixels in a row.</summary>
   public int w { get; private set; }

   /// <summary>Its rows of pixels.</summary>
   public int h { get; private set; }

   /// <summary>Its blocks in a row.</summary>
   public int columns { get; private set; }

   /// <summary>Its rows of blocks.</summary>
   public int rows { get; private set; }

   /// <summary>Its blocks in a row with those that fill up the last unit.</summary>
   public int stored_columns { get; private set; }

   /// <summary>Its rows of blocks with those that fill up the last unit.</summary>
   public int stored_rows { get; private set; }

   /// <summary>What its values are multiplied with.</summary>
   public int[]? steps;

   /// <summary>The codes of each block's coarsest value, for the scan being read.</summary>
   public JpegCodes? coarse;

   /// <summary>The codes of the other values.</summary>
   public JpegCodes? fine;

   /// <summary>The coarsest value of the block before.</summary>
   public int level;

   /// <summary>Makes room for a picture's blocks.</summary>
   public void make_room(int picture_w, int picture_h, int widest, int highest)
   {
      w = divided(picture_w * across, widest);
      h = divided(picture_h * down, highest);
      columns = divided(w, JpegBlock.SIDE);
      rows = divided(h, JpegBlock.SIDE);
      stored_columns = divided(picture_w, widest * JpegBlock.SIDE) * across;
      stored_rows = divided(picture_h, highest * JpegBlock.SIDE) * down;
      values = new short[stored_columns * stored_rows * JpegBlock.SIZE];
   }

   /// <summary>The values of a block.</summary>
   public Span<short> block(int column, int row)
   {
      return values.AsSpan((row * stored_columns + column) * JpegBlock.SIZE, JpegBlock.SIZE);
   }

   /// <summary>Its pixels, as large as the picture.</summary>
   public byte[] plane(int picture_w, int picture_h, int widest, int highest)
   {
      int stride = stored_columns * JpegBlock.SIDE;
      byte[] own = new byte[stride * stored_rows * JpegBlock.SIDE];

      if (steps is not null)
      {
         for (int i = 0; i < stored_columns * stored_rows; i++)
         {
            (int row, int column) = Math.DivRem(i, stored_columns);
            JpegBlock.draw(block(column, row), steps, own, (row * stride + column) * JpegBlock.SIDE, stride);
         }
      }

      int wider = widest / across;
      int higher = highest / down;
      byte[] made = new byte[picture_w * picture_h];
      int[] sums = new int[w];
      bool is_smooth = (wider, higher) is (1, 2) || ((wider, higher) is (2, 1) or (2, 2) && w > 2);

      for (int y = 0; y < picture_h; y++)
      {
         int row = y / higher;
         ReadOnlySpan<byte> near = own.AsSpan(row * stride, w);
         Span<byte> target = made.AsSpan(y * picture_w, picture_w);

         if (!is_smooth)
         {
            for (int x = 0; x < picture_w; x++)
            {
               target[x] = near[x / wider];
            }

            continue;
         }

         // Three parts of the nearer pixel and one of the farther, in each direction that is made larger.
         bool is_upper = y % 2 == 0;
         int other = Math.Clamp(row + (is_upper ? -1 : 1), 0, h - 1);
         ReadOnlySpan<byte> far = own.AsSpan(other * stride, w);

         for (int x = 0; x < w; x++)
         {
            sums[x] = higher == 1 ? near[x] : near[x] * 3 + far[x];
         }

         stretch(sums, target, wider, higher, is_upper);
      }

      return made;
   }

   private static void stretch(int[] sums, Span<byte> target, int wider, int higher, bool is_upper)
   {
      if (wider == 1)
      {
         int round = is_upper ? 1 : 2;

         for (int x = 0; x < target.Length; x++)
         {
            target[x] = (byte)((sums[x] + round) >> 2);
         }

         return;
      }

      (int left_round, int right_round, int shift) = higher == 1 ? (1, 2, 2) : (8, 7, 4);

      for (int x = 0; x < target.Length; x++)
      {
         int at = x / 2;
         bool is_left = x % 2 == 0;
         int far = Math.Clamp(at + (is_left ? -1 : 1), 0, sums.Length - 1);
         target[x] = (byte)((sums[at] * 3 + sums[far] + (is_left ? left_round : right_round)) >> shift);
      }
   }

   private static int divided(int value, int by) => (value + by - 1) / by;
}
