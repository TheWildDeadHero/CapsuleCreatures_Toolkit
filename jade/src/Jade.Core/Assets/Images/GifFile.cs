using System.Buffers.Binary;
using Jade.Core.Compilers;

namespace Jade.Core.Assets.Images;

/// <summary>Reads the first picture of a GIF file.</summary>
internal static class GifFile
{
   private const int SCREEN_AT = 6;
   private const int SCREEN_BYTES = 7;
   private const int FRAME_BYTES = 9;
   private const int FLAGS_IN_SCREEN = 4;
   private const int FLAGS_IN_FRAME = 8;
   private const int HAS_COLORS = 0x80;
   private const int IS_INTERLACED = 0x40;
   private const int COLOR_BITS = 7;
   private const int RGB_BYTES = 3;
   private const byte EXTENSION = 0x21;
   private const byte GRAPHIC_CONTROL = 0xF9;
   private const byte FRAME = 0x2C;
   private const int CONTROL_FLAGS = 3;
   private const int CONTROL_COLOR = 6;
   private const int MOST_BITS = 12;
   private const int LARGEST = 1 << 27;

   /// <summary>The rows of an interlaced picture: where each pass starts, and how far its rows are apart.</summary>
   private static readonly (int first, int step)[] passes = [(0, 8), (4, 8), (2, 4), (1, 2)];

   /// <summary>Whether a file starts as a GIF does.</summary>
   public static bool is_one(ReadOnlySpan<byte> file) => file.StartsWith("GIF8"u8);

   /// <summary>Reads the first picture; what it does not cover is see-through.</summary>
   /// <exception cref="ArgumentException">The file is damaged.</exception>
   public static PixelImage read(byte[] file)
   {
      int w = word(file, SCREEN_AT);
      int h = word(file, SCREEN_AT + sizeof(ushort));
      int flags = file[SCREEN_AT + FLAGS_IN_SCREEN];
      int at = SCREEN_AT + SCREEN_BYTES;
      int colors = at;
      int count = color_count(flags);
      at += count * RGB_BYTES;
      int clear = -1;

      while (file[at] != FRAME)
      {
         if (file[at] != EXTENSION)
         {
            throw new ArgumentException("a GIF without a picture");
         }

         if (file[at + 1] == GRAPHIC_CONTROL)
         {
            clear = (file[at + CONTROL_FLAGS] & 1) != 0 ? file[at + CONTROL_COLOR] : -1;
         }

         at = after_blocks(file, at + sizeof(ushort));
      }

      at++;
      int left = word(file, at);
      int top = word(file, at + sizeof(ushort));
      int frame_w = word(file, at + sizeof(uint));
      int frame_h = word(file, at + sizeof(uint) + sizeof(ushort));
      flags = file[at + FLAGS_IN_FRAME];
      at += FRAME_BYTES;

      if ((flags & HAS_COLORS) != 0)
      {
         count = color_count(flags);
         colors = at;
         at += count * RGB_BYTES;
      }

      // Some programs write no size of the whole.
      w = w == 0 ? left + frame_w : w;
      h = h == 0 ? top + frame_h : h;

      if (w == 0 || h == 0 || (long)w * h > LARGEST || (long)frame_w * frame_h > LARGEST)
      {
         throw new ArgumentException("a GIF without a size, or too large");
      }

      byte[] pixels = unpack(file, at, frame_w * frame_h, out int read);
      int[] rows = rows_of(frame_h, (flags & IS_INTERLACED) != 0);
      PixelImage picture = new(w, h);

      for (int i = 0; i < read; i++)
      {
         int x = left + i % frame_w;
         int y = top + rows[i / frame_w];

         if (pixels[i] != clear && x < w && y < h)
         {
            int color = colors + pixels[i] * RGB_BYTES;
            picture.set(y * w + x, pixels[i] < count ? (file[color], file[color + 1], file[color + 1 + 1])
                                                     : ((byte)0, (byte)0, (byte)0));
         }
      }

      return picture;
   }

   private static int word(byte[] file, int at) => BinaryPrimitives.ReadUInt16LittleEndian(file.AsSpan(at));

   private static int color_count(int flags)
   {
      return (flags & HAS_COLORS) != 0 ? 1 << ((flags & COLOR_BITS) + 1) : 0;
   }

   private static int after_blocks(byte[] file, int at)
   {
      while (file[at] != 0)
      {
         at += file[at] + 1;
      }

      return at + 1;
   }

   private static int[] rows_of(int h, bool is_interlaced)
   {
      return is_interlaced
         ? [.. passes.SelectMany(p => Enumerable.Range(0, h).Where(y => y % p.step == p.first))]
         : [.. Enumerable.Range(0, h)];
   }

   /// <summary>Unpacks the pixels' color numbers. A file that ends early gives those it has.</summary>
   private static byte[] unpack(byte[] file, int at, int wanted, out int made)
   {
      int first_bits = file[at++];

      if (first_bits is < 1 or >= MOST_BITS)
      {
         throw new ArgumentException("a GIF with a wrong code size");
      }

      int clear = 1 << first_bits;
      int end = clear + 1;
      int[] before = new int[1 << MOST_BITS];
      byte[] last = new byte[1 << MOST_BITS];
      byte[] turned = new byte[(1 << MOST_BITS) + 1];
      byte[] pixels = new byte[wanted];
      int bits = first_bits + 1;
      int next = end + 1;
      int previous = -1;
      byte first = 0;
      uint held = 0;
      int held_bits = 0;
      int block = 0;
      made = 0;

      for (int i = 0; i < clear; i++)
      {
         last[i] = (byte)i;
      }

      while (made < wanted)
      {
         while (held_bits < bits)
         {
            if (block == 0)
            {
               block = at < file.Length ? file[at++] : 0;

               if (block == 0)
               {
                  return pixels;
               }
            }

            if (at >= file.Length)
            {
               return pixels;
            }

            held |= (uint)file[at++] << held_bits;
            held_bits += 8;
            block--;
         }

         int code = (int)(held & ((1u << bits) - 1));
         held >>= bits;
         held_bits -= bits;

         if (code == clear)
         {
            (bits, next, previous) = (first_bits + 1, end + 1, -1);
            continue;
         }

         if (code == end || code > next || (previous < 0 && code > end))
         {
            return pixels;
         }

         int length = 0;
         int from = code;

         if (code == next)
         {
            // The entry that this very code makes: the one before with its own first pixel again.
            turned[length++] = first;
            from = previous;
         }

         for (; from > end; from = before[from])
         {
            turned[length++] = last[from];
         }

         first = last[from];
         turned[length++] = first;

         while (length > 0 && made < wanted)
         {
            pixels[made++] = turned[--length];
         }

         if (previous >= 0 && next < 1 << MOST_BITS)
         {
            before[next] = previous;
            last[next++] = first;
            bits += next == 1 << bits && bits < MOST_BITS ? 1 : 0;
         }

         previous = code;
      }

      return pixels;
   }
}
