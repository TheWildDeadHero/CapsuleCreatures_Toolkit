using Jade.Core.Json;

namespace Jade.Core.Compilers.Assets;

/// <summary>Where an asset manifest's compiler finds its files, and the checks its parts share.</summary>
/// <param name="folder">The manifest's folder; paths are relative to it.</param>
/// <param name="unsaved">Imported pictures no file holds yet, by manifest path.</param>
/// <param name="files">Collects the files read, or null.</param>
public sealed class AssetInput(string folder, IReadOnlyDictionary<string, PixelImage>? unsaved = null,
                               ICollection<string>? files = null)
{
   /// <summary>Entries of a palette with 4 bits per pixel; entry 0 is clear.</summary>
   public const int PALETTE_ENTRIES = 16;

   /// <summary>Highest color of a pixel with 4 bits.</summary>
   public const int MAX_PIXEL = PALETTE_ENTRIES - 1;

   private const char WINDOWS_SEPARATOR = '\\';

   private readonly Dictionary<string, IndexedImage> sheets = [];

   /// <summary>The manifest's folder.</summary>
   public string folder { get; } = folder;

   /// <summary>The full path of a manifest path, noted as read.</summary>
   public string file(string relative)
   {
      string full = Path.GetFullPath(Path.Combine(folder, relative));
      files?.Add(full);
      return full;
   }

   /// <summary>Whether a value is a relative path with "/" between its parts.</summary>
   public static bool is_relative_path(object? value)
   {
      return value is string { Length: > 0 } path && !Manifests.is_absolute(path) && !path.Contains(WINDOWS_SEPARATOR);
   }

   /// <summary>A picture in full color that must have a size.</summary>
   public PixelImage picture(object? path, int w, int h, string where)
   {
      if (path is not string { Length: > 0 } relative)
      {
         throw new ManifestError($"{where}: image must be a file path");
      }

      if (!is_relative_path(relative))
      {
         throw not_relative(path, where);
      }

      PixelImage image = unsaved?.TryGetValue(relative, out PixelImage? imported) == true
         ? imported
         : at(where, () => PngFile.read(file(relative)));
      return image.w == w && image.h == h ? image : throw new ManifestError(
         $"{where}: {relative} is {image.w}x{image.h}, the sprite is {w}x{h}");
   }

   /// <summary>A picture as its palette indices.</summary>
   public IndexedImage indices(string relative, string where)
   {
      string full = Path.GetFullPath(Path.Combine(folder, relative));

      if (!sheets.TryGetValue(full, out IndexedImage? sheet))
      {
         file(relative);
         sheets[full] = sheet = at(where, () => PngFile.read_indices(full));
      }

      return sheet;
   }

   /// <summary>The refusal of a path that is not relative.</summary>
   public static ManifestError not_relative(object? path, string where)
   {
      return new ManifestError($"{where}: image paths are relative, with '/' separators: {JsonText.repr(path)}");
   }

   /// <summary>An asset's 16 colors: up to 15 given ones, or a palette the manifest names.</summary>
   public static int[] palette(object? given, JsonObject named, string where)
   {
      if (given is string name && !named.TryGetValue(name, out given))
      {
         throw new ManifestError($"{where}: unknown palette {JsonText.repr(name)}");
      }

      if (given is not JsonArray { Count: >= 1 and <= Quantizer.MAX_COLORS } listed)
      {
         throw new ManifestError($"{where}: palette needs 1-15 colors (entries 1-15)");
      }

      int[] colors = new int[PALETTE_ENTRIES];

      for (int i = 0; i < listed.Count; i++)
      {
         colors[i + 1] = Color5.parse(listed[i], where).bgr555;
      }

      return colors;
   }

   /// <summary>The hash of an asset's key, "namespace:Name" ("$item": the current entry of a list).</summary>
   public static uint key_of(object? reference, string where)
   {
      const string CURRENT = "$item";
      const uint CURRENT_KEY = 0xFFFFFFFF;

      if (reference is CURRENT)
      {
         return CURRENT_KEY;
      }

      return reference is string text && text.IndexOf(':') is int colon and >= 0
         ? Manifests.asset_key(text[..colon], text[(colon + 1)..], where)
         : throw new ManifestError(
            $"{where}: asset reference must be 'namespace:NAME', got {JsonText.repr(reference)}");
   }

   /// <summary>Whether a value is a whole number in a range.</summary>
   public static bool is_number(object? value, long lowest, long highest)
   {
      return value is long number && number >= lowest && number <= highest;
   }

   /// <summary>The numbers of a list, all in a range, or null when the value is something else.</summary>
   public static List<int>? numbers(object? value, long lowest, long highest)
   {
      return value is JsonArray list && list.All(v => is_number(v, lowest, highest))
         ? list.Select(v => (int)(long)v!).ToList()
         : null;
   }

   /// <summary>A setting's number, or its default.</summary>
   /// <param name="from">The settings.</param>
   /// <param name="key">The setting.</param>
   /// <param name="lowest">Smallest number taken.</param>
   /// <param name="highest">Largest number taken.</param>
   /// <param name="missing">The default.</param>
   /// <param name="refusal">What to say about another value.</param>
   public static int number(JsonObject from, string key, long lowest, long highest, long missing, string refusal)
   {
      object? value = from.get(key, missing);
      return is_number(value, lowest, highest) ? (int)(long)value! : throw new ManifestError(refusal);
   }

   /// <summary>The entries of a list. Like the engine's tools it takes an empty text or object for an empty list.
   /// </summary>
   public static JsonArray entries(object? value, string refusal)
   {
      return value switch
      {
         JsonArray list => list,
         "" or JsonObject { Count: 0 } => [],
         _ => throw new ManifestError(refusal),
      };
   }

   /// <summary>Runs a step whose refusals get the place in front.</summary>
   public static T at<T>(string where, Func<T> step)
   {
      try
      {
         return step();
      }
      catch (ManifestError e)
      {
         throw new ManifestError($"{where}: {e.Message}");
      }
   }

   /// <summary>Draws shapes onto a picture of one color.</summary>
   public static IndexedImage draw(int w, int h, int fill, object? shapes, int colors, string where)
   {
      ShapeCanvas canvas = new(w, h);
      Array.Fill(canvas.image.indices, (byte)fill);
      JsonArray listed = entries(shapes, $"{where}: shapes must be a list");

      for (int i = 0; i < listed.Count; i++)
      {
         canvas.draw(listed[i], colors, $"{where} shape {i}");
      }

      return canvas.image;
   }
}
