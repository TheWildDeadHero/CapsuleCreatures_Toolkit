using System.Buffers.Binary;
using Jade.Core.Compilers;

namespace Jade.Core.Assets.Images;

/// <summary>
/// Reads JPEG files, baseline and progressive, with the sums of the usual library (libjpeg), so the pixels are the same
/// as in other programs.
/// </summary>
internal sealed class JpegFile
{
   private const byte MARK = 0xFF;
   private const byte START = 0xD8;
   private const byte END = 0xD9;
   private const byte SCAN = 0xDA;
   private const byte STEPS = 0xDB;
   private const byte CODES = 0xC4;
   private const byte ARITHMETIC_CODES = 0xCC;
   private const byte FRAME_FIRST = 0xC0;
   private const byte FRAME_LAST = 0xCF;
   private const byte FRAME_WIDER = 0xC1;
   private const byte FRAME_PROGRESSIVE = 0xC2;
   private const byte RESERVED = 0xC8;
   private const byte INTERVAL = 0xDD;
   private const byte JFIF = 0xE0;
   private const byte ADOBE = 0xEE;
   private const byte RESTART_FIRST = 0xD0;
   private const byte RESTART_LAST = 0xD7;
   private const int ADOBE_KIND = 11;
   private const int LARGEST = 1 << 27;
   private const int TABLES = 4;
   private const int NIBBLE = 4;
   private const int NIBBLE_MASK = 15;
   private const int INKS = 4;

   private readonly byte[] file;
   private readonly int[][] steps = new int[TABLES][];
   private readonly JpegCodes?[] coarse = new JpegCodes?[TABLES];
   private readonly JpegCodes?[] fine = new JpegCodes?[TABLES];
   private JpegPart[] parts = [];
   private int w;
   private int h;
   private int widest = 1;
   private int highest = 1;
   private int restart_interval;
   private bool is_progressive;
   private bool has_jfif;
   private int adobe_kind = -1;

   private JpegFile(byte[] file)
   {
      this.file = file;
   }

   /// <summary>Whether a file starts as a JPEG does.</summary>
   public static bool is_one(ReadOnlySpan<byte> file) => file.StartsWith((ReadOnlySpan<byte>)[MARK, START, MARK]);

   /// <summary>Reads the picture.</summary>
   /// <exception cref="ArgumentException">The file is damaged, or of a rare kind.</exception>
   public static PixelImage read(byte[] file)
   {
      JpegFile picture = new(file);
      picture.read_segments();
      return picture.parts.Length > 0 ? picture.paint() : throw new ArgumentException("a JPEG without a picture");
   }

   private void read_segments()
   {
      int at = 2;

      while (at + 1 < file.Length)
      {
         byte mark = file[at++] == MARK ? file[at] : (byte)0;

         if (mark is 0 or MARK)
         {
            continue;
         }

         at++;

         if (mark == END)
         {
            return;
         }

         if (mark is >= RESTART_FIRST and <= RESTART_LAST)
         {
            continue;
         }

         int size = BinaryPrimitives.ReadUInt16BigEndian(file.AsSpan(at));
         ReadOnlySpan<byte> body = file.AsSpan(at + sizeof(ushort), size - sizeof(ushort));
         at += size;

         switch (mark)
         {
            case STEPS:
               read_steps(body);
               break;

            case CODES:
               read_codes(body);
               break;

            case INTERVAL:
               restart_interval = BinaryPrimitives.ReadUInt16BigEndian(body);
               break;

            case JFIF when body.StartsWith("JFIF\0"u8):
               has_jfif = true;
               break;

            case ADOBE when body.StartsWith("Adobe"u8) && body.Length > ADOBE_KIND:
               adobe_kind = body[ADOBE_KIND];
               break;

            case SCAN:
               at = read_scan(body, at);
               break;

            case >= FRAME_FIRST and <= FRAME_LAST and not (RESERVED or ARITHMETIC_CODES):
               read_frame(mark, body);
               break;
         }
      }
   }

   private void read_steps(ReadOnlySpan<byte> body)
   {
      while (body.Length > 0)
      {
         bool is_wide = body[0] >> NIBBLE != 0;
         int[] table = new int[JpegBlock.SIZE];
         int table_number = body[0] & NIBBLE_MASK;
         body = body[1..];

         for (int i = 0; i < table.Length; i++)
         {
            table[JpegBlock.ORDER[i]] = is_wide ? BinaryPrimitives.ReadUInt16BigEndian(body[(i * 2)..]) : body[i];
         }

         steps[table_number] = table;
         body = body[(table.Length * (is_wide ? sizeof(ushort) : 1))..];
      }
   }

   private void read_codes(ReadOnlySpan<byte> body)
   {
      while (body.Length > 0)
      {
         JpegCodes codes = new(body[1..], out int size);
         (body[0] >> NIBBLE == 0 ? coarse : fine)[body[0] & NIBBLE_MASK] = codes;
         body = body[(1 + size)..];
      }
   }

   private void read_frame(byte mark, ReadOnlySpan<byte> body)
   {
      const int BIT_DEPTH = 8;
      const int HEIGHT_AT = 1;
      const int WIDTH_AT = 3;
      const int COUNT_AT = 5;
      const int PARTS_AT = 6;
      const int PART_BYTES = 3;
      const int MOST_SAMPLES = 4;

      if (mark is not (FRAME_FIRST or FRAME_WIDER or FRAME_PROGRESSIVE) || body[0] != BIT_DEPTH || parts.Length > 0)
      {
         throw new ArgumentException("a JPEG of a rare kind");
      }

      is_progressive = mark == FRAME_PROGRESSIVE;
      h = BinaryPrimitives.ReadUInt16BigEndian(body[HEIGHT_AT..]);
      w = BinaryPrimitives.ReadUInt16BigEndian(body[WIDTH_AT..]);
      JpegPart[] found = new JpegPart[body[COUNT_AT]];

      if (w == 0 || h == 0 || (long)w * h > LARGEST || found.Length is not (1 or 3 or INKS))
      {
         throw new ArgumentException("a JPEG with a wrong size");
      }

      for (int i = 0; i < found.Length; i++)
      {
         ReadOnlySpan<byte> part = body.Slice(PARTS_AT + i * PART_BYTES, PART_BYTES);
         found[i] = new JpegPart(part[0], part[1] >> NIBBLE, part[1] & NIBBLE_MASK, part[2]);

         if (found[i].across is < 1 or > MOST_SAMPLES || found[i].down is < 1 or > MOST_SAMPLES)
         {
            throw new ArgumentException("a JPEG with wrong sampling");
         }
      }

      widest = found.Max(part => part.across);
      highest = found.Max(part => part.down);

      foreach (JpegPart part in found)
      {
         if (widest % part.across != 0 || highest % part.down != 0)
         {
            throw new ArgumentException("a JPEG with unusual sampling");
         }

         part.make_room(w, h, widest, highest);
      }

      parts = found;
   }

   private int read_scan(ReadOnlySpan<byte> body, int at)
   {
      int count = body[0];
      JpegPart[] shown = new JpegPart[count];

      for (int i = 0; i < count; i++)
      {
         int name = body[1 + i * 2];
         int tables = body[2 + i * 2];
         shown[i] = Array.Find(parts, part => part.name == name) ??
                    throw new ArgumentException("a JPEG with a wrong scan");
         shown[i].coarse = coarse[tables >> NIBBLE];
         shown[i].fine = fine[tables & NIBBLE_MASK];
         shown[i].steps ??= steps[shown[i].step_table];
      }

      ReadOnlySpan<byte> range = body[(1 + count * 2)..];
      JpegScan scan = new(file, at)
      {
         first = is_progressive ? range[0] : 0, last = is_progressive ? range[1] : JpegBlock.SIZE - 1,
         high = is_progressive ? range[2] >> NIBBLE : 0, low = is_progressive ? range[2] & NIBBLE_MASK : 0,
         is_progressive = is_progressive,
      };

      if (scan.last >= JpegBlock.SIZE || (scan.first > 0 && count > 1))
      {
         throw new ArgumentException("a JPEG with a wrong scan");
      }

      // One part alone is stored without the blocks that only fill up; several take turns, a few blocks each.
      bool is_alone = count == 1;
      int columns = is_alone ? shown[0].columns : parts[0].stored_columns / parts[0].across;
      int rows = is_alone ? shown[0].rows : parts[0].stored_rows / parts[0].down;

      for (int unit = 0; unit < columns * rows; unit++)
      {
         if (restart_interval > 0 && unit > 0 && unit % restart_interval == 0)
         {
            scan.restart(shown);
         }

         foreach (JpegPart part in shown)
         {
            int across = is_alone ? 1 : part.across;
            int down = is_alone ? 1 : part.down;

            for (int i = 0; i < across * down; i++)
            {
               int column = unit % columns * across + i % across;
               int row = unit / columns * down + i / across;
               scan.read_block(part, part.block(column, row));
            }
         }
      }

      foreach (JpegPart part in shown)
      {
         part.level = 0;
      }

      return scan.end;
   }

   private PixelImage paint()
   {
      byte[][] planes = [.. parts.Select(part => part.plane(w, h, widest, highest))];
      PixelImage picture = new(w, h);
      bool has_colors = parts.Length > 1 && is_brightness_first();

      for (int i = 0; i < w * h; i++)
      {
         if (planes.Length == 1)
         {
            picture.set(i, (planes[0][i], planes[0][i], planes[0][i]));
            continue;
         }

         (byte r, byte g, byte b) color = (planes[0][i], planes[1][i], planes[2][i]);
         color = has_colors ? JpegBlock.color_of(color.r, color.g, color.b) : color;

         if (planes.Length == INKS)
         {
            // Four inks: these files hold how much of the paper shows, except where brightness comes first.
            int black = planes[^1][i];
            byte ink(byte value) => (byte)((has_colors ? byte.MaxValue - value : value) * black / byte.MaxValue);
            color = (ink(color.r), ink(color.g), ink(color.b));
         }

         picture.set(i, color);
      }

      return picture;
   }

   // Most files hold a brightness and two color differences; some hold red, green and blue themselves.
   private bool is_brightness_first()
   {
      const int ADOBE_PLAIN = 0;
      const int ADOBE_FOUR = 2;

      if (parts.Length == INKS)
      {
         return adobe_kind == ADOBE_FOUR;
      }

      return has_jfif || (adobe_kind >= 0 ? adobe_kind != ADOBE_PLAIN
         : !(parts[0].name == 'R' && parts[1].name == 'G' && parts[2].name == 'B'));
   }
}
