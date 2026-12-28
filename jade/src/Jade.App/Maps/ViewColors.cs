using Windows.UI;

namespace Jade.App.Maps;

/// <summary>The colors the map views draw with, the Python editor's.</summary>
internal static class ViewColors
{
   public static readonly Color BACKGROUND = Color.FromArgb(255, 30, 30, 36);
   public static readonly Color BORDER_SHADE = Color.FromArgb(120, 0, 0, 0);
   public static readonly Color STROKE_SHADE = Color.FromArgb(70, 255, 255, 255);
   public static readonly Color GRID = Color.FromArgb(60, 0, 0, 0);
   public static readonly Color CHUNK_LINE = Color.FromArgb(140, 255, 220, 0);
   public static readonly Color PICK_AREA = Color.FromArgb(255, 80, 200, 255);
   public static readonly Color HOVER = Color.FromArgb(255, 255, 255, 255);
   public static readonly Color TEXT = Color.FromArgb(255, 255, 255, 255);
   public static readonly Color TEXT_SHADE = Color.FromArgb(200, 0, 0, 0);
   public static readonly Color BLOCKED = Color.FromArgb(110, 255, 40, 40);
   public static readonly Color ENCOUNTER = Color.FromArgb(110, 40, 220, 80);
   public static readonly Color PICKED = Color.FromArgb(60, 255, 255, 255);

   /// <summary>Tints of behaviors by the map's behavior index; they repeat past the list.</summary>
   public static readonly Color[] BEHAVIORS =
   [
      Color.FromArgb(110, 230, 230, 50), Color.FromArgb(110, 50, 230, 110), Color.FromArgb(110, 50, 170, 230),
      Color.FromArgb(110, 230, 110, 50), Color.FromArgb(110, 80, 50, 230), Color.FromArgb(110, 110, 230, 50),
      Color.FromArgb(110, 50, 230, 200), Color.FromArgb(110, 50, 80, 230),
   ];

   /// <summary>A manifest color ("#rrggbb"); black when it is broken.</summary>
   public static Color parse(string? text)
   {
      return Core.Compilers.Color5.parse_rgb(text) is (byte r, byte g, byte b)
         ? Color.FromArgb(byte.MaxValue, r, g, b)
         : Microsoft.UI.Colors.Black;
   }
}
