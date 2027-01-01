using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>Pictures of 17 x 9 pixels: red, with a green box, which the GIF says is see-through.</summary>
public sealed class ImageFileTests : IDisposable
{
   private const string GIF =
      "R0lGODlhEQAJAIEAAArcPMgeKAAAAAAAACH5BAEAAAAALAAAAAARAAkAAAgjAAMIHEiwoMGDCBMqDACgoUMACh86jC" +
      "gRYsKKFhFipCixYEAAOw==";

   private const string PROGRESSIVE_JPEG =
      "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAA0JCgsKCA0LCgsODg0PEyAVExISEyccHhcgLikxMC4pLSwzOko+MzZGNy" +
      "wtQFdBRkxOUlNSMj5aYVpQYEpRUk//2wBDAQ4ODhMREyYVFSZPNS01T09PT09PT09PT09PT09PT09PT09PT09PT09P" +
      "T09PT09PT09PT09PT09PT09PT09PT0//wgARCAAJABEDASIAAhEBAxEB/8QAFwAAAwEAAAAAAAAAAAAAAAAAAAEEAv" +
      "/EABcBAAMBAAAAAAAAAAAAAAAAAAIDBAX/2gAMAwEAAhADEAAAAZW9TOnALS//xAAZEAACAwEAAAAAAAAAAAAAAAAB" +
      "AgMQEjL/2gAIAQEAAQUCQaLrmoupa//EABsRAAEEAwAAAAAAAAAAAAAAAAIBAxARFCHh/9oACAEDAQE/ASdPNQL1yP" +
      "/EABURAQEAAAAAAAAAAAAAAAAAABBB/9oACAECAQE/Aaf/xAAWEAADAAAAAAAAAAAAAAAAAAABECD/2gAIAQEABj8C" +
      "gL//xAAbEAABBAMAAAAAAAAAAAAAAAARAAEQMSFxwf/aAAgBAQABPyFkLmk2AOYs0u8f/9oADAMBAAIAAwAAABBwD/" +
      "/EABgRAQADAQAAAAAAAAAAAAAAAAEQITGB/9oACAEDAQE/EBDtM6j/xAAXEQADAQAAAAAAAAAAAAAAAAABEBEh/9oA" +
      "CAECAQE/EKcr/8QAHBAAAQUAAwAAAAAAAAAAAAAAAQAQESGBobHw/9oACAEBAAE/EDw4ASpWeVpnG53sL0xv/9k=";

   private const string BASELINE_JPEG =
      "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAA0JCgsKCA0LCgsODg0PEyAVExISEyccHhcgLikxMC4pLSwzOko+MzZGNy" +
      "wtQFdBRkxOUlNSMj5aYVpQYEpRUk//2wBDAQ4ODhMREyYVFSZPNS01T09PT09PT09PT09PT09PT09PT09PT09PT09P" +
      "T09PT09PT09PT09PT09PT09PT09PT0//wAARCAAJABEDASEAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAw" +
      "QFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkK" +
      "FhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmq" +
      "KjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEB" +
      "AQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRob" +
      "HBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOE" +
      "hYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+P" +
      "n6/90ABAAB/9oADAMBAAIRAxEAPwDLsoEuJijlgAueKffWqW2zYWO7Oc/hXncz5rHqzzKrHNI4NJcrXnfZvvbp2P/Q" +
      "w6K4T7A//9GhpX/Hy3+4f5ipNX/5Y/8AAv6V5j/iGlX/AJKCHp/7az//0sOiuE+wP//Z";

   private const int WIDTH = 17;
   private const int HEIGHT = 9;
   private const int IN_BOX = 6 * WIDTH + 8;
   private const int DAMAGES = 400;

   private readonly string path = Path.GetTempFileName();

   public void Dispose() => File.Delete(path);

   [Theory]
   [InlineData(GIF, 200, 30, 40, 0, 0, 0, 0)]
   [InlineData(PROGRESSIVE_JPEG, 159, 44, 41, 0, 224, 64, 255)]
   [InlineData(BASELINE_JPEG, 165, 41, 43, 28, 208, 61, 255)]
   public void pictures_have_the_pixels_of_other_programs(string file, int r, int g, int b, int box_r, int box_g,
                                                          int box_b, int box_alpha)
   {
      PixelImage picture = read(Convert.FromBase64String(file));
      Assert.Equal((WIDTH, HEIGHT), (picture.w, picture.h));
      Assert.Equal([(byte)r, (byte)g, (byte)b, PixelImage.OPAQUE], picture.rgba[..PixelImage.RGBA_BYTES]);
      Assert.Equal([(byte)box_r, (byte)box_g, (byte)box_b, (byte)box_alpha],
                   picture.rgba.AsSpan(IN_BOX * PixelImage.RGBA_BYTES, PixelImage.RGBA_BYTES).ToArray());
   }

   [Fact]
   public void a_ppm_is_read_as_text()
   {
      PixelImage picture = read("P3 # two pixels\n2 1 15\n15 0 0  0 5 15\n"u8.ToArray());
      Assert.Equal([255, 0, 0, 255, 0, 85, 255, 255], picture.rgba);
   }

   [Theory]
   [InlineData(GIF)]
   [InlineData(PROGRESSIVE_JPEG)]
   [InlineData(BASELINE_JPEG)]
   public void damaged_files_are_read_or_refused(string file)
   {
      Random random = new(1);
      byte[] whole = Convert.FromBase64String(file);

      for (int i = 0; i < DAMAGES; i++)
      {
         byte[] damaged = i % 2 == 0 ? whole[..random.Next(whole.Length)] : [.. whole];

         if (damaged.Length > 0)
         {
            damaged[random.Next(damaged.Length)] = (byte)random.Next(byte.MaxValue + 1);
         }

         // Any other exception fails the test.
         Exception? refusal = Record.Exception(() => read(damaged));
         Assert.True(refusal is null or DocumentError, refusal?.ToString());
      }
   }

   private PixelImage read(byte[] file)
   {
      File.WriteAllBytes(path, file);
      return ImageFiles.read(path);
   }
}
