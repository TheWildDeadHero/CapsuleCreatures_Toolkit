using System.Buffers.Binary;
using System.IO.Compression;
using System.IO.Hashing;
using System.Text;

namespace Jade.Core.Compilers;

/// <summary>
/// Reads and writes the PNG files the tools use. Pixels are read exactly as stored (no color management), and palette
/// images can be read as their indices, which the system's own decoders do not offer.
/// </summary>
public static class PngFile
{
   private const int GRAY = 0;
   private const int RGB = 2;
   private const int PALETTE = 3;
   private const int GRAY_ALPHA = 4;
   private const int RGBA = 6;

   private const byte FILTER_NONE = 0;
   private const byte FILTER_LEFT = 1;
   private const byte FILTER_UP = 2;
   private const byte FILTER_AVERAGE = 3;
   private const byte FILTER_PAETH = 4;

   private const int BITS_PER_BYTE = 8;
   private const int WIDE_DEPTH = 16;
   private const int CHANNEL_MAX = 255;

   /// <summary>Bytes of a palette entry.</summary>
   private const int RGB_BYTES = 3;

   /// <summary>Bytes of a chunk's length and type.</summary>
   private const int CHUNK_HEADER = 8;

   /// <summary>Bytes of a chunk's length, a chunk's type and a chunk's checksum, each.</summary>
   private const int WORD = 4;

   /// <summary>Bytes of the header chunk's body.</summary>
   private const int HEADER_BYTES = 13;

   internal static readonly byte[] signature = [0x89, (byte)'P', (byte)'N', (byte)'G', (byte)'\r', (byte)'\n', 0x1A,
                                              (byte)'\n'];

   /// <summary>Channels per color type.</summary>
   private static readonly Dictionary<int, int> channels_of =
      new() { [GRAY] = 1, [RGB] = 3, [PALETTE] = 1, [GRAY_ALPHA] = 2, [RGBA] = 4 };

   /// <summary>A PNG file's parts, its pixel rows unfiltered.</summary>
   private sealed record Contents(int w, int h, int depth, int color, byte[]? palette, byte[]? transparency,
                                  byte[] rows, int row_bytes);

   // -- reading ---------------------------------------------------------------------------------------------------

   /// <summary>Reads a PNG file as RGBA pixels.</summary>
   public static PixelImage read(string path)
   {
      Contents png = read_contents(path);
      PixelImage image = new(png.w, png.h);

      for (int y = 0; y < png.h; y++)
      {
         for (int x = 0; x < png.w; x++)
         {
            (byte r, byte g, byte b, byte a) = pixel(png, x, y, path);
            int at = (y * png.w + x) * PixelImage.RGBA_BYTES;
            (image.rgba[at], image.rgba[at + PixelImage.GREEN]) = (r, g);
            (image.rgba[at + PixelImage.BLUE], image.rgba[at + PixelImage.ALPHA]) = (b, a);
         }
      }

      return image;
   }

   /// <summary>Reads a palette PNG as its indices: no color is matched, so imported graphics stay exact.</summary>
   public static IndexedImage read_indices(string path)
   {
      Contents png = read_contents(path);

      if (png.color != PALETTE || png.palette is null)
      {
         throw new ManifestError($"{path}: an indexed sheet needs a palette PNG (color type {PALETTE})");
      }

      byte[] indices = new byte[png.w * png.h];

      for (int i = 0; i < indices.Length; i++)
      {
         indices[i] = (byte)sample(png, i % png.w, i / png.w, 0);
      }

      return new IndexedImage(png.w, png.h, indices);
   }

   private static Contents read_contents(string path)
   {
      byte[] file;

      try
      {
         file = File.ReadAllBytes(path);
      }
      catch (Exception e) when (e is FileNotFoundException or DirectoryNotFoundException)
      {
         throw new ManifestError($"{path}: No such file or directory");
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new ManifestError($"{path}: {e.Message}");
      }

      if (!file.AsSpan().StartsWith(signature))
      {
         throw new ManifestError($"{path}: not a PNG file");
      }

      byte[]? header = null;
      byte[]? palette = null;
      byte[]? transparency = null;
      using MemoryStream packed = new();
      int at = signature.Length;
      string type = "";

      // Each chunk is a length, a type, a body and a checksum (which is not checked).
      while (at + CHUNK_HEADER <= file.Length && type != "IEND")
      {
         int length = BinaryPrimitives.ReadInt32BigEndian(file.AsSpan(at));
         type = Encoding.ASCII.GetString(file, at + WORD, WORD);
         at += CHUNK_HEADER;

         if (length < 0 || length > file.Length - at)
         {
            throw new ManifestError($"{path}: image data is truncated");
         }

         ReadOnlySpan<byte> body = file.AsSpan(at, length);
         at += length + WORD;

         switch (type)
         {
            case "IHDR":
               header = body.ToArray();
               break;

            case "PLTE":
               palette = body.ToArray();
               break;

            case "tRNS":
               transparency = body.ToArray();
               break;

            case "IDAT":
               packed.Write(body);
               break;
         }
      }

      return unpack(path, header, palette, transparency, packed);
   }

   private static Contents unpack(string path, byte[]? header, byte[]? palette, byte[]? transparency,
                                  MemoryStream packed)
   {
      if (header is not { Length: HEADER_BYTES })
      {
         throw new ManifestError($"{path}: missing IHDR");
      }

      int w = BinaryPrimitives.ReadInt32BigEndian(header);
      int h = BinaryPrimitives.ReadInt32BigEndian(header.AsSpan(WORD));

      if (header.AsSpan(CHUNK_HEADER) is not [byte depth, byte color, _, _, byte interlace])
      {
         throw new ManifestError($"{path}: missing IHDR");
      }

      if (interlace != 0)
      {
         throw new ManifestError($"{path}: interlaced PNGs are not supported; save without interlacing");
      }

      if (!channels_of.TryGetValue(color, out int channels))
      {
         throw new ManifestError($"{path}: unknown PNG color type {color}");
      }

      if (depth == WIDE_DEPTH)
      {
         throw new ManifestError($"{path}: 16-bit PNGs are not supported; save as 8-bit");
      }

      if (depth != BITS_PER_BYTE && !(color is GRAY or PALETTE && depth is 1 or 2 or 4))
      {
         throw new ManifestError($"{path}: unsupported bit depth {depth} for color type {color}");
      }

      if (color == PALETTE && palette is null)
      {
         throw new ManifestError($"{path}: palette image without a palette");
      }

      int row_bytes = (w * channels * depth + BITS_PER_BYTE - 1) / BITS_PER_BYTE;
      byte[] rows = new byte[row_bytes * h];

      try
      {
         packed.Position = 0;
         using ZLibStream data = new(packed, CompressionMode.Decompress);
         unfilter(data, rows, row_bytes, Math.Max(1, channels * depth / BITS_PER_BYTE));
      }
      catch (EndOfStreamException)
      {
         throw new ManifestError("image data is truncated");
      }
      catch (InvalidDataException e)
      {
         throw new ManifestError($"{path}: damaged image data ({e.Message})");
      }

      return new Contents(w, h, depth, color, palette, transparency, rows, row_bytes);
   }

   /// <summary>Undoes the filter each row was stored with.</summary>
   private static void unfilter(Stream data, byte[] rows, int row_bytes, int pixel_bytes)
   {
      byte[] filter = new byte[1];

      for (int start = 0; start < rows.Length; start += row_bytes)
      {
         data.ReadExactly(filter);
         data.ReadExactly(rows, start, row_bytes);

         for (int i = 0; i < row_bytes; i++)
         {
            int left = i >= pixel_bytes ? rows[start + i - pixel_bytes] : 0;
            int up = start > 0 ? rows[start + i - row_bytes] : 0;
            int up_left = start > 0 && i >= pixel_bytes ? rows[start + i - row_bytes - pixel_bytes] : 0;

            rows[start + i] += (byte)(filter[0] switch
            {
               FILTER_NONE => 0,
               FILTER_LEFT => left,
               FILTER_UP => up,
               FILTER_AVERAGE => (left + up) >> 1,
               FILTER_PAETH => paeth(left, up, up_left),
               _ => throw new ManifestError($"unknown PNG filter {filter[0]}"),
            });
         }
      }
   }

   private static int paeth(int left, int up, int up_left)
   {
      int guess = left + up - up_left;
      int from_left = Math.Abs(guess - left);
      int from_up = Math.Abs(guess - up);
      int from_corner = Math.Abs(guess - up_left);

      if (from_left <= from_up && from_left <= from_corner)
      {
         return left;
      }

      return from_up <= from_corner ? up : up_left;
   }

   /// <summary>One stored sample of a pixel; small depths are packed, high bits first.</summary>
   private static int sample(Contents png, int x, int y, int channel)
   {
      int row = y * png.row_bytes;

      if (png.depth == BITS_PER_BYTE)
      {
         return png.rows[row + x * channels_of[png.color] + channel];
      }

      int per_byte = BITS_PER_BYTE / png.depth;
      int shift = BITS_PER_BYTE - png.depth * (x % per_byte + 1);
      return (png.rows[row + x / per_byte] >> shift) & ((1 << png.depth) - 1);
   }

   private static (byte r, byte g, byte b, byte a) pixel(Contents png, int x, int y, string path)
   {
      int first = sample(png, x, y, 0);

      switch (png.color)
      {
         case PALETTE:
            int entry = first * RGB_BYTES;

            if (entry + RGB_BYTES > png.palette!.Length)
            {
               throw new ManifestError($"{path}: palette index {first} out of range");
            }

            byte alpha = png.transparency is byte[] alphas && first < alphas.Length ? alphas[first]
                                                                                    : PixelImage.OPAQUE;
            return (png.palette[entry], png.palette[entry + 1], png.palette[entry + 2], alpha);

         case GRAY:
            byte level = (byte)(first * CHANNEL_MAX / ((1 << png.depth) - 1));
            return (level, level, level, key_alpha(png, first));

         case GRAY_ALPHA:
            return ((byte)first, (byte)first, (byte)first, (byte)sample(png, x, y, 1));

         default:
            int green = sample(png, x, y, PixelImage.GREEN);
            int blue = sample(png, x, y, PixelImage.BLUE);
            byte opacity = png.color == RGBA ? (byte)sample(png, x, y, PixelImage.ALPHA)
                                             : key_alpha(png, first, green, blue);
            return ((byte)first, (byte)green, (byte)blue, opacity);
      }
   }

   /// <summary>Gray and RGB images name one transparent color (16-bit samples).</summary>
   private static byte key_alpha(Contents png, params ReadOnlySpan<int> samples)
   {
      const int SAMPLE_BYTES = 2;

      if (png.transparency is not byte[] key || key.Length < samples.Length * SAMPLE_BYTES)
      {
         return PixelImage.OPAQUE;
      }

      for (int i = 0; i < samples.Length; i++)
      {
         if (BinaryPrimitives.ReadUInt16BigEndian(key.AsSpan(i * SAMPLE_BYTES)) != samples[i])
         {
            return PixelImage.OPAQUE;
         }
      }

      return 0;
   }

   // -- writing ---------------------------------------------------------------------------------------------------

   /// <summary>Writes an RGBA image as a PNG file. The same pixels always give the same bytes.</summary>
   public static void write(string path, PixelImage image)
   {
      write(path, image.w, image.h, RGBA, image.rgba, []);
   }

   /// <summary>Writes palette indices as an 8-bit PNG file.</summary>
   /// <param name="path">The file.</param>
   /// <param name="image">The indices.</param>
   /// <param name="colors">The palette, three bytes a color.</param>
   /// <param name="alphas">The entries' alpha, or null when all are opaque.</param>
   public static void write(string path, IndexedImage image, byte[] colors, byte[]? alphas = null)
   {
      List<(string, byte[])> tables = [("PLTE", colors)];

      if (alphas is not null)
      {
         tables.Add(("tRNS", alphas));
      }

      write(path, image.w, image.h, PALETTE, image.indices, tables);
   }

   private static void write(string path, int w, int h, byte color, byte[] pixels,
                             IReadOnlyList<(string type, byte[] body)> tables)
   {
      byte[] header = new byte[HEADER_BYTES];
      BinaryPrimitives.WriteInt32BigEndian(header, w);
      BinaryPrimitives.WriteInt32BigEndian(header.AsSpan(WORD), h);
      header[CHUNK_HEADER] = BITS_PER_BYTE;
      header[CHUNK_HEADER + 1] = color;

      using MemoryStream packed = new();

      using (ZLibStream data = new(packed, CompressionLevel.SmallestSize, true))
      {
         int row_bytes = w * channels_of[color];

         for (int y = 0; y < h; y++)
         {
            data.WriteByte(FILTER_NONE);
            data.Write(pixels, y * row_bytes, row_bytes);
         }
      }

      using FileStream file = File.Create(path);
      file.Write(signature);
      write_chunk(file, "IHDR", header);

      foreach ((string type, byte[] body) in tables)
      {
         write_chunk(file, type, body);
      }

      write_chunk(file, "IDAT", packed.ToArray());
      write_chunk(file, "IEND", []);
   }

   private static void write_chunk(Stream file, string type, byte[] body)
   {
      byte[] content = [.. Encoding.ASCII.GetBytes(type), .. body];
      byte[] word = new byte[WORD];
      BinaryPrimitives.WriteInt32BigEndian(word, body.Length);
      file.Write(word);
      file.Write(content);
      BinaryPrimitives.WriteUInt32BigEndian(word, Crc32.HashToUInt32(content));
      file.Write(word);
   }
}
