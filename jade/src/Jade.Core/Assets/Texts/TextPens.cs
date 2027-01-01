using System.Globalization;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Texts;

/// <summary>A color of the previews.</summary>
/// <param name="r">Red, 0-255.</param>
/// <param name="g">Green, 0-255.</param>
/// <param name="b">Blue, 0-255.</param>
public readonly record struct Rgb(byte r, byte g, byte b)
{
   private const int DIGITS = 6;
   private const int GREEN_AT = 8;
   private const int RED_AT = 16;

   /// <summary>Reads "#rrggbb".</summary>
   public static Rgb parse(string text)
   {
      string digits = text.Trim().TrimStart('#');

      if (digits.Length != DIGITS || !int.TryParse(digits, NumberStyles.AllowHexSpecifier,
                                                   CultureInfo.InvariantCulture, out int value))
      {
         throw new DocumentError($"{JsonText.repr(text)} is not a colour (#rrggbb)");
      }

      return new Rgb((byte)(value >> RED_AT), (byte)(value >> GREEN_AT), (byte)value);
   }

   /// <summary>"#rrggbb".</summary>
   public override string ToString() => $"#{r:x2}{g:x2}{b:x2}";
}

/// <summary>The palette entries a text is drawn with, and the colors behind them.</summary>
/// <param name="ink">The letters' entry.</param>
/// <param name="shadow">The shadows' entry.</param>
/// <param name="background">The background's entry; 0 leaves it clear.</param>
/// <param name="colors">The palette's colors.</param>
public sealed record TextPens(int ink, int shadow, int background, IReadOnlyList<Rgb> colors)
{
   /// <summary>Entries of a palette.</summary>
   public const int BANK_COLORS = 16;

   private const int PREVIEW_INK = 2;
   private const int PREVIEW_SHADOW = 3;

   private static readonly Rgb[] first_colors =
      [new(40, 48, 64), new(248, 248, 248), new(96, 96, 96), new(208, 208, 200), new(48, 64, 96), new(144, 176, 216)];

   /// <summary>The colors of a style that has none of its own.</summary>
   public static List<Rgb> default_colors()
   {
      return first_colors.Concat(Enumerable.Repeat(default(Rgb), BANK_COLORS - first_colors.Length)).ToList();
   }

   /// <summary>Dark letters on white, for the font preview.</summary>
   public static TextPens preview() => new(PREVIEW_INK, PREVIEW_SHADOW, 1, default_colors());

   /// <summary>The color of a palette entry.</summary>
   public Rgb color(int entry) => entry >= 0 && entry < colors.Count ? colors[entry] : default;
}
