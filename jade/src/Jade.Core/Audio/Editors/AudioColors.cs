using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>The colors of the Audio page's pictures, and their zoom.</summary>
internal static class AudioColors
{
   /// <summary>The largest width of a picture; longer songs are drawn narrower.</summary>
   public const int WIDEST = 12000;

   /// <summary>The widths at which a song or chart is shown whole.</summary>
   public const int FIT_WIDTH = 900;

   private const int FULL = 255;
   private const int FAINT = 60;
   private const int PERCENT = 100;
   private const double ZOOM_STEPS = 4;
   private const int LOWEST_ZOOM = -12;
   private const int HIGHEST_ZOOM = 16;

   public static readonly (byte r, byte g, byte b) BACKGROUND = (28, 30, 36);
   public static readonly (byte r, byte g, byte b) GRID = (58, 62, 72);
   public static readonly (byte r, byte g, byte b) TEXT = (200, 204, 212);
   public static readonly (byte r, byte g, byte b) PLAYHEAD = (255, 255, 255);
   public static readonly (byte r, byte g, byte b) LOOP = (255, 180, 60);
   public static readonly (byte r, byte g, byte b) OTHER = (150, 150, 150);
   public static readonly (byte r, byte g, byte b) STEAL = (255, 60, 60);

   private static readonly (byte r, byte g, byte b)[] tracks =
   [
      (90, 170, 255), (255, 150, 70), (120, 210, 120), (230, 110, 200), (240, 220, 90), (120, 220, 220),
         (200, 140, 255),
      (255, 110, 110), (170, 190, 120), (150, 150, 255), (255, 190, 160), (140, 255, 180), (210, 170, 120),
      (180, 120, 160), (120, 160, 200), (220, 220, 220),
   ];

   /// <summary>The color of a track.</summary>
   public static (byte r, byte g, byte b) of_track(long track) => tracks[(int)(track % tracks.Length)];

   /// <summary>A color that shines through a little only.</summary>
   public static (byte r, byte g, byte b) faint((byte r, byte g, byte b) color, int strength = FAINT)
   {
      byte mixed(byte own, byte back) => (byte)((own * strength + back * (FULL - strength)) / FULL);
      return (mixed(color.r, BACKGROUND.r), mixed(color.g, BACKGROUND.g), mixed(color.b, BACKGROUND.b));
   }

   /// <summary>A color made darker; 100 leaves it as it is, 200 halves it.</summary>
   public static (byte r, byte g, byte b) darker((byte r, byte g, byte b) color, int percent)
   {
      byte less(byte own) => (byte)(own * PERCENT / percent);
      return (less(color.r), less(color.g), less(color.b));
   }

   /// <summary>How large a zoom slider's position shows things.</summary>
   public static double zoom_of(int position) => Math.Pow(2, position / ZOOM_STEPS);

   /// <summary>The slider's position that shows something about so large.</summary>
   public static int position_of(double zoom)
   {
      return (int)Math.Clamp(Math.Floor(Math.Log2(Math.Max(zoom, double.Epsilon)) * ZOOM_STEPS), LOWEST_ZOOM,
                             HIGHEST_ZOOM);
   }

   /// <summary>A zoom slider.</summary>
   public static Slider zoom_slider(int position, Action<int> set)
   {
      return new Slider(null, position, LOWEST_ZOOM, HIGHEST_ZOOM, set) { key = "zoom", tip = "Zoom" };
   }
}
