using System.Text;
using Jade.Core.Compilers;
using Jade.Core.Json;

namespace Jade.Core.Documents;

/// <summary>The image files a manifest names: an asset manifest's frames, grids and doors, a tileset's sheets.</summary>
public static class DocumentImages
{
   private const string ASSETS_SCHEMA = "capsule.assets/1";
   private const string TILESET_SCHEMA = "capsule.tileset/2";
   private const string FALLBACK_NAME = "frame";

   /// <summary>The image paths the manifest names, each once, in order.</summary>
   public static List<string> paths(Document document)
   {
      IEnumerable<object?> sources = document.schema switch
      {
         ASSETS_SCHEMA => asset_sources(document.data),
         TILESET_SCHEMA => document.data.array("sheets") ?? [],
         _ => [],
      };
      return sources.OfType<JsonObject>().Select(source => source.text("image")).OfType<string>().Distinct().ToList();
   }

   /// <summary>An image the manifest names: the unsaved import, or the file. Null when it can't be read.</summary>
   public static PixelImage? read(Document document, string relative)
   {
      if (document.pending.TryGetValue(relative, out PixelImage? imported))
      {
         return imported;
      }

      try
      {
         return PngFile.read(Path.Combine(document.folder, relative));
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         return null;
      }
   }

   /// <summary>A path for a new image that nothing uses yet: "folder/stem.png", numbered when needed.</summary>
   public static string unique_path(Document document, string folder, string stem)
   {
      string safe = safe_name(stem);
      List<string> used = paths(document);

      for (int n = 0;; n++)
      {
         string name = n == 0 ? $"{folder}/{safe}.png" : $"{folder}/{safe}_{n}.png";

         if (!document.pending.ContainsKey(name) && !used.Contains(name) &&
             !Path.Exists(Path.Combine(document.folder, name)))
         {
            return name;
         }
      }
   }

   private static string safe_name(string stem)
   {
      StringBuilder kept = new();

      foreach (Rune c in stem.ToLowerInvariant().EnumerateRunes())
      {
         kept.Append(Rune.IsLetterOrDigit(c) || c.Value is '-' or '_' ? c.ToString() : "_");
      }

      string trimmed = kept.ToString().Trim('_');
      return trimmed.Length > 0 ? trimmed : FALLBACK_NAME;
   }

   private static IEnumerable<object?> asset_sources(JsonObject data)
   {
      List<JsonObject> assets = data.array("assets")?.objects().ToList() ?? [];
      List<JsonObject> sprites = assets.Where(asset => asset.text("kind") == "sprite").ToList();
      return sprites.SelectMany(sprite => sprite.array("frames") ?? [])
                    .Concat(sprites.Select(sprite => sprite.get("grid")))
                    .Concat(assets.Where(asset => asset.text("kind") == "door").Select(door => door.get("sheet")))
                    .Concat(sprites.SelectMany(sprite => sprite.array("grid") ?? []).OfType<JsonArray>()
                                   .SelectMany(row => row));
   }
}
