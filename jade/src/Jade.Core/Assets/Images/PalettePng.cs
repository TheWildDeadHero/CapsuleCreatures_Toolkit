using System.Buffers.Binary;
using System.Text;
using Jade.Core.Compilers;
using Jade.Core.Documents;

namespace Jade.Core.Assets.Images;

/// <summary>Palette PNG files whose indices are the data: read, and written with the palette they had.</summary>
public static class PalettePng
{
   private const int SIGNATURE_BYTES = 8;
   private const int WORD = 4;
   private const int CHUNK_HEADER = WORD + WORD;
   private const int CHUNK_EXTRA = CHUNK_HEADER + WORD;
   private const int RGB_BYTES = 3;

   /// <summary>The palette of a PNG file: its colors and, when it has one, its transparency.</summary>
   public static (byte[] colors, byte[]? alphas) palette_of(string path)
   {
      byte[] file = File.ReadAllBytes(path);

      if (!file.AsSpan().StartsWith(PngFile.signature))
      {
         throw new DocumentError($"{Path.GetFileName(path)}: not a PNG file");
      }

      byte[]? colors = null;
      byte[]? alphas = null;
      int at = SIGNATURE_BYTES;

      while (at + CHUNK_HEADER <= file.Length)
      {
         int length = BinaryPrimitives.ReadInt32BigEndian(file.AsSpan(at));
         int start = at + CHUNK_HEADER;

         if (length < 0 || start + length > file.Length)
         {
            break;
         }

         byte[] body = file[start..(start + length)];

         switch (Encoding.ASCII.GetString(file, at + WORD, WORD))
         {
            case "PLTE":
               colors = body;
               break;

            case "tRNS":
               alphas = body;
               break;
         }

         at += CHUNK_EXTRA + length;
      }

      return colors is null ? throw new DocumentError($"{Path.GetFileName(path)}: not a palette PNG (no PLTE)")
                            : (colors, alphas);
   }

   /// <summary>Writes indices as an 8-bit palette PNG.</summary>
   public static void write(string path, IndexedImage image, byte[] colors, byte[]? alphas = null)
   {
      if (image.indices.Length != image.w * image.h)
      {
         throw new DocumentError($"{image.indices.Length} indices for a {image.w}x{image.h} image");
      }

      if (image.indices.Length > 0 && image.indices.Max() >= colors.Length / RGB_BYTES)
      {
         throw new DocumentError("an index past the palette");
      }

      Directory.CreateDirectory(Path.GetDirectoryName(path)!);
      PngFile.write(path, image, colors, alphas);
   }

   /// <summary>Reads a palette PNG's indices.</summary>
   public static IndexedImage read(string path)
   {
      try
      {
         return PngFile.read_indices(path);
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         throw new DocumentError(e.Message);
      }
   }
}
