using System.Globalization;
using Jade.Core.Json;

namespace Jade.Core.Compilers;

/// <summary>A color with 5 bits per channel, as the GBA shows it.</summary>
/// <param name="r">Red, 0-31.</param>
/// <param name="g">Green, 0-31.</param>
/// <param name="b">Blue, 0-31.</param>
public readonly record struct Color5(int r, int g, int b) : IComparable<Color5>
{
   /// <summary>Bits an 8-bit channel loses.</summary>
   private const int DROPPED_BITS = 3;

   /// <summary>Shift that repeats a channel's top bits below it when it is made 8 bits wide.</summary>
   private const int REPEAT_SHIFT = 2;

   /// <summary>Position of green in a BGR555 number.</summary>
   private const int GREEN_SHIFT = 5;

   /// <summary>Position of blue in a BGR555 number.</summary>
   private const int BLUE_SHIFT = 10;

   /// <summary>Bits of a channel.</summary>
   private const int CHANNEL_MASK = 31;

   /// <summary>Length of a "#rrggbb" text.</summary>
   private const int HEX_LENGTH = 7;

   /// <summary>The color a palette bank the map lacks is drawn in (magenta).</summary>
   public static readonly Color5 MISSING = new(CHANNEL_MASK, 0, CHANNEL_MASK);

   /// <summary>The color as one BGR555 number.</summary>
   public int bgr555 => r | g << GREEN_SHIFT | b << BLUE_SHIFT;

   /// <summary>A color from 8-bit channels.</summary>
   public static Color5 from_rgb(int red, int green, int blue)
   {
      return new Color5(red >> DROPPED_BITS, green >> DROPPED_BITS, blue >> DROPPED_BITS);
   }

   /// <summary>A color from its BGR555 number.</summary>
   public static Color5 from_bgr555(int number)
   {
      return new Color5(number & CHANNEL_MASK, number >> GREEN_SHIFT & CHANNEL_MASK,
                        number >> BLUE_SHIFT & CHANNEL_MASK);
   }

   /// <summary>A manifest color ("#rrggbb"), or null when the value is something else.</summary>
   public static (byte r, byte g, byte b)? parse_rgb(object? value)
   {
      if (value is not string { Length: HEX_LENGTH } text || text[0] != '#' ||
          !int.TryParse(text.AsSpan(1), NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture, out int rgb))
      {
         return null;
      }

      byte[] channels = BitConverter.GetBytes(rgb);
      return BitConverter.IsLittleEndian ? (channels[2], channels[1], channels[0])
                                         : (channels[1], channels[2], channels[3]);
   }

   /// <summary>A manifest color, checked.</summary>
   public static Color5 parse(object? value, string where)
   {
      if (value is not string { Length: HEX_LENGTH } text || text[0] != '#')
      {
         throw new ManifestError($"{where}: colors are strings like '#336699', got {JsonText.repr(value)}");
      }

      return parse_rgb(value) is (byte r, byte g, byte b)
         ? from_rgb(r, g, b)
         : throw new ManifestError($"{where}: bad color {JsonText.repr(value)}");
   }

   /// <summary>The color with 8-bit channels, as the GBA's screen shows it.</summary>
   public (byte r, byte g, byte b) expanded()
   {
      static byte widen(int channel) => (byte)((channel << DROPPED_BITS) | (channel >> REPEAT_SHIFT));
      return (widen(r), widen(g), widen(b));
   }

   /// <summary>Squared distance to another color.</summary>
   public int distance(Color5 other)
   {
      (int dr, int dg, int db) = (r - other.r, g - other.g, b - other.b);
      return dr * dr + dg * dg + db * db;
   }

   /// <summary>Orders colors by red, green, then blue.</summary>
   public int CompareTo(Color5 other) => (r, g, b).CompareTo((other.r, other.g, other.b));
}
