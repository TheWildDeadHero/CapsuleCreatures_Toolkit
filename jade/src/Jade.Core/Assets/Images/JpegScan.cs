namespace Jade.Core.Assets.Images;

/// <summary>A JPEG's table of codes: short ones for values that are frequent.</summary>
internal sealed class JpegCodes
{
   private const int LONGEST = 16;
   private readonly int[] first_code = new int[LONGEST + 1];
   private readonly int[] first_value = new int[LONGEST + 1];
   private readonly int[] counts = new int[LONGEST + 1];
   private readonly byte[] values;

   /// <summary>Reads a table.</summary>
   /// <param name="body">Its bytes.</param>
   /// <param name="size">How many it has.</param>
   public JpegCodes(ReadOnlySpan<byte> body, out int size)
   {
      int code = 0;
      int total = 0;

      for (int length = 1; length <= LONGEST; length++)
      {
         counts[length] = body[length - 1];
         first_code[length] = code;
         first_value[length] = total;
         code = (code + counts[length]) << 1;
         total += counts[length];
      }

      values = body.Slice(LONGEST, total).ToArray();
      size = LONGEST + total;
   }

   /// <summary>Reads a value; a wrong code gives 0, as in other programs.</summary>
   public int read(JpegScan scan)
   {
      int code = 0;

      for (int length = 1; length <= LONGEST; length++)
      {
         code = code << 1 | scan.bit();
         int place = code - first_code[length];

         if (place >= 0 && place < counts[length])
         {
            return values[first_value[length] + place];
         }
      }

      return 0;
   }
}

/// <summary>Reads one scan of a JPEG: all values of its blocks, or in a progressive file a range or one more bit of
/// them.</summary>
/// <param name="file">The file.</param>
/// <param name="at">Where the scan's bits start.</param>
internal sealed class JpegScan(byte[] file, int at)
{
   private const byte MARK = 0xFF;
   private const byte RESTART_FIRST = 0xD0;
   private const byte RESTART_LAST = 0xD7;
   private const int BITS = 8;
   private const int RUN_BITS = 4;
   private const int SIZE_MASK = 15;
   private const int LONG_RUN = 15;

   private int at = at;
   private int held;
   private int held_bits;
   private int empty_blocks;

   /// <summary>The first of the values it has.</summary>
   public int first { get; init; }

   /// <summary>The last of them.</summary>
   public int last { get; init; }

   /// <summary>The bit that the scan before ended with; 0 when the values are new.</summary>
   public int high { get; init; }

   /// <summary>The bit that it ends with.</summary>
   public int low { get; init; }

   /// <summary>Whether the file is progressive.</summary>
   public bool is_progressive { get; init; }

   /// <summary>Where its bits end.</summary>
   public int end => at;

   /// <summary>The next bit; 0 after the end.</summary>
   public int bit()
   {
      if (held_bits == 0)
      {
         held = 0;

         if (at < file.Length && file[at] != MARK)
         {
            held = file[at++];
         }
         else if (at + 1 < file.Length && file[at + 1] == 0)
         {
            held = MARK;
            at += 2;
         }

         held_bits = BITS;
      }

      return held >> --held_bits & 1;
   }

   /// <summary>Starts anew after a mark, which files have so that damage does not spread.</summary>
   public void restart(IEnumerable<JpegPart> parts)
   {
      held_bits = 0;
      empty_blocks = 0;

      while (at + 1 < file.Length && !(file[at] == MARK && file[at + 1] is not (0 or MARK)))
      {
         at++;
      }

      if (at + 1 < file.Length && file[at + 1] is >= RESTART_FIRST and <= RESTART_LAST)
      {
         at += 2;
      }

      foreach (JpegPart part in parts)
      {
         part.level = 0;
      }
   }

   /// <summary>Reads what the scan has for a block.</summary>
   public void read_block(JpegPart part, Span<short> block)
   {
      if (first == 0)
      {
         read_coarsest(part, block);
      }

      if (last == 0)
      {
         return;
      }

      JpegCodes codes = part.fine ?? throw new ArgumentException("a JPEG without a table");

      if (high == 0)
      {
         read_values(codes, block);
      }
      else
      {
         refine_values(codes, block);
      }
   }

   private void read_coarsest(JpegPart part, Span<short> block)
   {
      if (high > 0)
      {
         block[0] |= (short)(bit() << low);
         return;
      }

      JpegCodes codes = part.coarse ?? throw new ArgumentException("a JPEG without a table");
      part.level += number(codes.read(this) & SIZE_MASK);
      block[0] = (short)(part.level << low);
   }

   private void read_values(JpegCodes codes, Span<short> block)
   {
      if (empty_blocks > 0)
      {
         empty_blocks--;
         return;
      }

      for (int i = Math.Max(first, 1); i <= last; i++)
      {
         int code = codes.read(this);
         int run = code >> RUN_BITS;
         int size = code & SIZE_MASK;

         if (size == 0)
         {
            if (run < LONG_RUN)
            {
               empty_blocks = is_progressive ? (1 << run) + bits(run) - 1 : 0;
               return;
            }

            i += LONG_RUN;
            continue;
         }

         i += run;
         int value = number(size);

         if (i < block.Length)
         {
            block[JpegBlock.ORDER[i]] = (short)(value << low);
         }
      }
   }

   /// <summary>Adds a bit to the values that are not 0, and puts new ones between them.</summary>
   private void refine_values(JpegCodes codes, Span<short> block)
   {
      int i = Math.Max(first, 1);

      while (empty_blocks == 0 && i <= last)
      {
         int code = codes.read(this);
         int run = code >> RUN_BITS;
         int value = 0;

         if ((code & SIZE_MASK) != 0)
         {
            value = bit() != 0 ? 1 << low : -1 << low;
         }
         else if (run < LONG_RUN)
         {
            // This block is one of them.
            empty_blocks = (1 << run) + bits(run);
            break;
         }

         for (; i <= last; i++)
         {
            ref short old = ref block[JpegBlock.ORDER[i]];

            if (old != 0)
            {
               refine(ref old);
            }
            else if (--run < 0)
            {
               old = (short)value;
               i++;
               break;
            }
         }
      }

      if (empty_blocks > 0)
      {
         for (; i <= last; i++)
         {
            refine(ref block[JpegBlock.ORDER[i]]);
         }

         empty_blocks--;
      }
   }

   private void refine(ref short value)
   {
      if (value != 0 && bit() != 0 && (value & 1 << low) == 0)
      {
         value += (short)(value > 0 ? 1 << low : -1 << low);
      }
   }

   private int bits(int count)
   {
      int found = 0;

      for (int i = 0; i < count; i++)
      {
         found = found << 1 | bit();
      }

      return found;
   }

   // A number of so many bits; those that start with 0 are negative.
   private int number(int size)
   {
      int found = bits(size);
      return size > 0 && found < 1 << (size - 1) ? found - (1 << size) + 1 : found;
   }
}
