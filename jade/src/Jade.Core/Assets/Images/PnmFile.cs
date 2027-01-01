using Jade.Core.Compilers;

namespace Jade.Core.Assets.Images;

/// <summary>Reads PBM, PGM and PPM files, as text or as bytes.</summary>
internal static class PnmFile
{
   private const int BITS = 8;
   private const int CHANNELS = 3;
   private const int LARGEST = 1 << 27;

   /// <summary>Whether a file starts as one of them does.</summary>
   public static bool is_one(ReadOnlySpan<byte> file)
   {
      return file.Length > 2 && file[0] == 'P' && file[1] is >= (byte)'1' and <= (byte)'6' &&
             (char.IsWhiteSpace((char)file[2]) || file[2] == '#');
   }

   /// <summary>Reads the picture.</summary>
   /// <exception cref="ArgumentException">The file is damaged.</exception>
   public static PixelImage read(byte[] file)
   {
      int form = file[1] - '0';
      int at = 2;
      bool is_text = form <= CHANNELS;
      int kind = is_text ? form : form - CHANNELS;
      int w = number();
      int h = number();
      int most = kind == 1 ? 1 : number();
      at++;

      if (w <= 0 || h <= 0 || (long)w * h > LARGEST || most is <= 0 or > ushort.MaxValue)
      {
         throw new ArgumentException("a PPM with a wrong size");
      }

      PixelImage picture = new(w, h);

      for (int i = 0; i < w * h; i++)
      {
         byte level = kind == CHANNELS ? (byte)0 : value(i);
         picture.set(i, kind == CHANNELS ? (value(i), value(i), value(i)) : (level, level, level));
      }

      return picture;

      byte value(int pixel)
      {
         if (kind == 1)
         {
            // One is black. As bytes each row starts with a byte of its own.
            bool is_black = is_text ? digit() == 1
               : (file[at + pixel / w * ((w + BITS - 1) / BITS) + pixel % w / BITS] >>
                  (BITS - 1 - pixel % w % BITS) & 1) != 0;
            return is_black ? byte.MinValue : byte.MaxValue;
         }

         int given = is_text ? number() : file[at++];

         if (!is_text && most > byte.MaxValue)
         {
            given = given << BITS | file[at++];
         }

         return (byte)(Math.Min(given, most) * byte.MaxValue / most);
      }

      void skip()
      {
         while (char.IsWhiteSpace((char)file[at]) || file[at] == '#')
         {
            if (file[at++] == '#')
            {
               while (file[at] != '\n')
               {
                  at++;
               }
            }
         }
      }

      int digit()
      {
         skip();
         return file[at++] - '0';
      }

      int number()
      {
         skip();
         int start = at;
         int found = 0;

         while (at < file.Length && char.IsAsciiDigit((char)file[at]))
         {
            found = checked(found * 10 + file[at++] - '0');
         }

         return at > start ? found : throw new ArgumentException("a PPM with a wrong number");
      }
   }
}
