namespace Jade.Core.Compilers.Audio;

/// <summary>
/// The compressed samples: blocks of 64 levels in 33 bytes, the first level whole, then a step of 4 bits per level.
/// </summary>
public static class Dpcm
{
   /// <summary>Levels of a block.</summary>
   public const int BLOCK_SAMPLES = 64;

   /// <summary>Bytes of a block.</summary>
   public const int BLOCK_BYTES = 33;

   /// <summary>Fewest levels looked at to choose a step.</summary>
   public const int LOOKAHEAD_MIN = 1;

   /// <summary>Most levels looked at.</summary>
   public const int LOOKAHEAD_MAX = 8;

   /// <summary>Levels looked at unless told otherwise.</summary>
   public const int LOOKAHEAD_DEFAULT = 3;

   private const double SCALE = 128;
   private const int LEVELS = 256;
   private const int STEP_BITS = 4;
   private const int STEP_MASK = 0xF;
   private const int STEPS_PER_BYTE = 2;
   private const long NO_ERROR = 1L << 62;

   /// <summary>The step of each number.</summary>
   public static readonly IReadOnlyList<int> STEPS = [0, 1, 4, 9, 16, 25, 36, 49, -64, -49, -36, -25, -16, -9, -4, -1];

   private static readonly int[] steps = [.. STEPS];
   private static readonly Lazy<byte[]> single_choices = new(() =>
   {
      byte[] table = new byte[LEVELS * LEVELS];

      for (int i = 0; i < table.Length; i++)
      {
         table[i] = (byte)search([i % LEVELS + sbyte.MinValue], i / LEVELS + sbyte.MinValue).step;
      }

      return table;
   });

   /// <summary>A sample from -1 to 1 as a level.</summary>
   public static int quantize(double value)
   {
      return (int)Math.Clamp(Math.Floor(value * SCALE), sbyte.MinValue, sbyte.MaxValue);
   }

   /// <summary>Compresses levels.</summary>
   /// <param name="levels">The levels, -128 to 127.</param>
   /// <param name="lookahead">How many levels are looked at to choose a step.</param>
   /// <param name="pad">Whether the last block is filled with silence.</param>
   public static byte[] encode(IReadOnlyList<int> levels, int lookahead = LOOKAHEAD_DEFAULT, bool pad = true)
   {
      int depth = Math.Clamp(lookahead, LOOKAHEAD_MIN, LOOKAHEAD_MAX);
      List<byte> made = [];

      for (int start = 0; start < levels.Count; start += BLOCK_SAMPLES)
      {
         int count = Math.Min(BLOCK_SAMPLES, levels.Count - start);
         int[] block = new int[BLOCK_SAMPLES];

         for (int i = 0; i < count; i++)
         {
            block[i] = levels[start + i];
         }

         encode_block(block, pad ? BLOCK_SAMPLES : count, depth, made);
      }

      return [.. made];
   }

   /// <summary>The levels of compressed bytes.</summary>
   /// <param name="data">The bytes.</param>
   /// <param name="count">How many levels.</param>
   /// <exception cref="ManifestError">There are fewer.</exception>
   public static List<int> decode(byte[] data, int count)
   {
      List<int> levels = [];
      int level = 0;

      for (int i = 0; i < count; i++)
      {
         (int block, int within) = Math.DivRem(i, BLOCK_SAMPLES);
         int at = block * BLOCK_BYTES + (within == 0 ? 0 : 1 + within / STEPS_PER_BYTE);

         if (at >= data.Length)
         {
            throw new ManifestError($"DPCM data ends before sample {i}");
         }

         if (within == 0)
         {
            level = (sbyte)data[at];
         }
         else
         {
            int step = within % STEPS_PER_BYTE == 0 ? data[at] >> STEP_BITS : data[at] & STEP_MASK;
            level = (sbyte)(level + steps[step]);
         }

         levels.Add(level);
      }

      return levels;
   }

   /// <summary>Bytes the player reads of a compressed sample.</summary>
   public static long bytes_read(long length) => (length / BLOCK_SAMPLES + 1) * BLOCK_BYTES;

   private static void encode_block(int[] block, int limit, int depth, List<byte> made)
   {
      int level = block[0];
      made.Add((byte)level);
      int high = 0;

      // The low half of a byte completes it: the first has no high half, and one left at the end is dropped.
      for (int i = 1; i < limit; i++)
      {
         int step = depth == 1
            ? single_choices.Value[(level - sbyte.MinValue) * LEVELS + (block[i] - sbyte.MinValue)]
            : search(block.AsSpan(i, Math.Min(depth, BLOCK_SAMPLES - i)), level).step;
         level += steps[step];

         if (i % STEPS_PER_BYTE == 0)
         {
            high = step << STEP_BITS;
         }
         else
         {
            made.Add((byte)(high | step));
         }
      }
   }

   private static (long error, int step) search(ReadOnlySpan<int> window, int previous)
   {
      if (window.IsEmpty)
      {
         return (0, 0);
      }

      long best = NO_ERROR;
      int chosen = steps.Length;

      for (int i = 0; i < steps.Length; i++)
      {
         int level = previous + steps[i];
         long error = (long)(window[0] - level) * (window[0] - level);

         if (error >= best)
         {
            // What follows can only add to it.
            continue;
         }

         error += search(window[1..], level).error;

         if (error < best && level is >= sbyte.MinValue and <= sbyte.MaxValue)
         {
            best = error;
            chosen = i;
         }
      }

      return (best, chosen);
   }
}
