using System.Buffers.Binary;
using Jade.Core.Compilers;
using Jade.Core.Documents;

namespace Jade.Core.Assets.Images;

/// <summary>Reads the picture files a user imports: PNG, uncompressed BMP, GIF (its first picture), JPEG and PPM.</summary>
public static class ImageFiles
{
   private const int BMP_HEADER = 54;
   private const int PIXELS_AT = 10;
   private const int INFO_AT = 14;
   private const int WIDTH_AT = 18;
   private const int HEIGHT_AT = 22;
   private const int DEPTH_AT = 28;
   private const int PACKING_AT = 30;
   private const int COLORS_AT = 46;
   private const int BIT_FIELDS = 3;
   private const int WIDE = 32;
   private const int TRUE_COLOR = 24;
   private const int BITS = 8;
   private const int ENTRY_BYTES = 4;

   /// <summary>The extensions of the files it reads.</summary>
   public static IReadOnlyList<string> EXTENSIONS { get; } = [".png", ".bmp", ".gif", ".jpg", ".jpeg", ".ppm"];

   /// <summary>Reads a picture.</summary>
   /// <exception cref="DocumentError">The file is no picture of a known kind.</exception>
   public static PixelImage read(string path)
   {
      try
      {
         byte[] file = File.ReadAllBytes(path);
         return file is [(byte)'B', (byte)'M', ..] && file.Length > BMP_HEADER ? read_bmp(file)
            : GifFile.is_one(file) ? GifFile.read(file)
            : JpegFile.is_one(file) ? JpegFile.read(file)
            : PnmFile.is_one(file) ? PnmFile.read(file)
            : PngFile.read(path);
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException or
                                     IndexOutOfRangeException or ArgumentException or OverflowException)
      {
         throw new DocumentError(e is ManifestError ? e.Message : $"{path}: not an image the Studio can read");
      }
   }

   private static PixelImage read_bmp(byte[] file)
   {
      int number(int at) => BinaryPrimitives.ReadInt32LittleEndian(file.AsSpan(at));
      int w = number(WIDTH_AT);
      int stored_h = number(HEIGHT_AT);
      int h = Math.Abs(stored_h);
      int depth = BinaryPrimitives.ReadInt16LittleEndian(file.AsSpan(DEPTH_AT));

      if (w <= 0 || h == 0 || number(PACKING_AT) is not (0 or BIT_FIELDS) ||
          depth is not (1 or 4 or 8 or TRUE_COLOR or WIDE))
      {
         throw new ArgumentException("an unusual BMP");
      }

      int row_bytes = (w * depth + WIDE - 1) / WIDE * ENTRY_BYTES;
      int palette = INFO_AT + number(INFO_AT);
      int colors = number(COLORS_AT) is int given and > 0 ? given : 1 << Math.Min(depth, BITS);
      PixelImage picture = new(w, h);

      for (int y = 0; y < h; y++)
      {
         // Rows are stored from the bottom unless the height is negative.
         int row = number(PIXELS_AT) + (stored_h > 0 ? h - 1 - y : y) * row_bytes;

         for (int x = 0; x < w; x++)
         {
            int at = row + x * depth / BITS;

            if (depth <= BITS)
            {
               int entry = file[at] >> (BITS - depth - x * depth % BITS) & ((1 << depth) - 1);
               at = palette + Math.Min(entry, colors - 1) * ENTRY_BYTES;
            }

            picture.set(y * w + x, (file[at + 1 + 1], file[at + 1], file[at]));
         }
      }

      return picture;
   }

   /// <summary>Compares file names with their numbers as numbers: "walk_2" before "walk_10".</summary>
   public static int compare_names(string a, string b)
   {
      string[] left = parts(a);
      string[] right = parts(b);

      for (int i = 0; i < Math.Min(left.Length, right.Length); i++)
      {
         int order = long.TryParse(left[i], out long x) && long.TryParse(right[i], out long y)
            ? x.CompareTo(y) : string.CompareOrdinal(left[i].ToLowerInvariant(), right[i].ToLowerInvariant());

         if (order != 0)
         {
            return order;
         }
      }

      return left.Length.CompareTo(right.Length);
   }

   /// <summary>The name in runs of digits and of other characters.</summary>
   private static string[] parts(string path)
   {
      List<string> found = [];

      foreach (char c in Path.GetFileName(path))
      {
         if (found.Count > 0 && char.IsAsciiDigit(found[^1][^1]) == char.IsAsciiDigit(c))
         {
            found[^1] += c;
         }
         else
         {
            found.Add(c.ToString());
         }
      }

      return found.ToArray();
   }
}
