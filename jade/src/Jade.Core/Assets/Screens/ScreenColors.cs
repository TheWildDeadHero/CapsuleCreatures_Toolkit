using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens;

/// <summary>Colors of the palettes a screen loads.</summary>
public static class ScreenColors
{
   /// <summary>Colors of a bank, the see-through one included.</summary>
   public const int BANK_SIZE = 16;

   /// <summary>Most colors of a palette asset.</summary>
   public const int MAX_COLORS = 512;

   private const int MAX_BGR555 = 0x7FFF;
   private const int GRAY_STEP = 2;
   private const int BRIGHTEST = 31;
   private const int DROPPED_BITS = 3;

   /// <summary>A bank's worth of grays, for each bank.</summary>
   public static List<string> gray_ramp(int banks = 1)
   {
      return Enumerable.Range(0, banks * BANK_SIZE).Select(i =>
      {
         int gray = Math.Min(BRIGHTEST, i % BANK_SIZE * GRAY_STEP);
         return hex_of(new Color5(gray, gray, gray).bgr555);
      }).ToList();
   }

   /// <summary>A manifest's color as the GBA's number.</summary>
   /// <exception cref="DocumentError">It is neither "#rrggbb" nor such a number.</exception>
   public static int number_of(object? value)
   {
      return value switch
      {
         long number and >= 0 and <= MAX_BGR555 => (int)number,
         long => throw new DocumentError($"{value} is not a BGR555 colour (0-{MAX_BGR555})"),
         _ => Color5.parse_rgb(value) is (byte r, byte g, byte b)
            ? Color5.from_rgb(r, g, b).bgr555
            : throw new DocumentError($"colours are '#rrggbb' or a BGR555 number, got {JsonText.repr(value)}"),
      };
   }

   /// <summary>A color as "#rrggbb", its five bits per channel at the top.</summary>
   public static string hex_of(int number)
   {
      Color5 color = Color5.from_bgr555(number);
      return $"#{color.r << DROPPED_BITS:x2}{color.g << DROPPED_BITS:x2}{color.b << DROPPED_BITS:x2}";
   }

   /// <summary>The colors of a palette asset; grays when it is missing or does not compile.</summary>
   public static IReadOnlyList<int> of(Document manifest, string? key)
   {
      return manifest.find_asset(key) is JsonObject asset && asset.text("kind") == ScreenGraphics.PALETTE &&
             manifest.compile_asset(asset).compiled?.palettes.FirstOrDefault() is { } palette
         ? palette.colors
         : gray_ramp().Select(number_of).ToList();
   }

   /// <summary>A color of a palette; one that stands out when the palette ends before it.</summary>
   public static (byte r, byte g, byte b) shown(IReadOnlyList<int> colors, int index)
   {
      return (index < colors.Count ? Color5.from_bgr555(colors[index]) : Color5.MISSING).expanded();
   }
}
