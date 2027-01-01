using System.Security.Cryptography;
using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The picture files a user imports.</summary>
internal static class ImageProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("images.read", request =>
      {
         PixelImage picture = ImageFiles.read(request.text("path")!);
         return new JsonArray(
            [(long)picture.w, (long)picture.h, Convert.ToHexStringLower(SHA256.HashData(picture.rgba))]);
      });
   }
}
