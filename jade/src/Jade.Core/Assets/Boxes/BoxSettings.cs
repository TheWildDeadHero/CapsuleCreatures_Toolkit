using Jade.Core.Compilers.Assets;
using Jade.Core.Engine;

namespace Jade.Core.Assets.Boxes;

/// <summary>A setting of a text box's window or frame.</summary>
/// <param name="group">"window" or "frame".</param>
/// <param name="name">Its name.</param>
/// <param name="missing">Its value when the style leaves it out: a number, a word, or null for "left out".</param>
/// <param name="lowest">The lowest number.</param>
/// <param name="highest">The highest one.</param>
public sealed record BoxSetting(string group, string name, object? missing, int lowest, int highest)
{
   /// <summary>The words it is one of, or none for a number.</summary>
   public IReadOnlyList<string> words { get; init; } = [];

   /// <summary>Whether leaving it out means something no number says.</summary>
   public bool is_optional => missing is null;
}

/// <summary>The settings of text boxes, in the engine's order.</summary>
public static class BoxSettings
{
   /// <summary>The window's group.</summary>
   public const string WINDOW = "window";

   /// <summary>The frame's group.</summary>
   public const string FRAME = "frame";

   /// <summary>A window that says no character block takes its layer's; the engine's number for that.</summary>
   public const int LAYER_CHAR_BLOCK = 0xFF;

   private const string HEADER = "capsule/text/window.h";
   private const long DEFAULT_INK = 1;
   private const long DEFAULT_SHADOW = 2;

   /// <summary>Every setting, the window's first.</summary>
   public static readonly IReadOnlyList<BoxSetting> ALL =
   [
      window("bg", 0L), window("char_block", null), window("first_tile", 0L), window("palette_bank", 0L),
         window("x", 0L),
      window("y", 0L), window("width", 0L), window("height", 0L), window("left", 0L), window("top", 0L),
      window("lines", 1L), window("ink", DEFAULT_INK), window("shadow", DEFAULT_SHADOW), window("background", 0L),
      window("frames_per_char", 1L), window("scroll_speed", 1L), window("arrow", null),
      words("typing", TextBoxCompiler.TYPING), window("char_delay", 0L), words("speedup", TextBoxCompiler.SPEEDUP),
      window("lead_frames", 0L),
      .. new[] { "first_tile", "palette_bank", "pad_left", "pad_top", "pad_right", "pad_bottom" }.Select(
         name => new BoxSetting(FRAME, name, 0L, TextBoxCompiler.FRAME[name].lowest,
                                TextBoxCompiler.FRAME[name].highest)),
   ];

   /// <summary>The setting with a name, or null.</summary>
   public static BoxSetting? of(string group, string name) =>
      ALL.FirstOrDefault(s => s.group == group && s.name == name);

   /// <summary>What the engine's header says about each setting of a group.</summary>
   public static Dictionary<string, string> remarks(string group)
   {
      return EngineHeader.remarks(HEADER, group == WINDOW ? "Config" : "Frame");
   }

   private static BoxSetting window(string name, long? missing)
   {
      (int lowest, int highest) = TextBoxCompiler.WINDOW[name];
      return new BoxSetting(WINDOW, name, missing, lowest, highest);
   }

   private static BoxSetting words(string name, IReadOnlyList<string> words)
   {
      return new BoxSetting(WINDOW, name, words[0], 0, words.Count - 1) { words = words };
   }
}

/// <summary>What the console has room for.</summary>
public static class BoxLimits
{
   /// <summary>Most tiles of a window.</summary>
   public const int MAX_TILES = 256;

   /// <summary>Background layers.</summary>
   public const int LAYERS = 4;

   /// <summary>Pixels per side of a tile.</summary>
   public const int TILE = 8;

   /// <summary>Tiles across the screen.</summary>
   public const int SCREEN_COLUMNS = 30;

   /// <summary>Tiles down the screen.</summary>
   public const int SCREEN_ROWS = 20;

   /// <summary>Cells per side of a layer's map.</summary>
   public const int MAP_CELLS = 32;

   /// <summary>Palette banks a map cell can name.</summary>
   public const int BANKS = 16;

   /// <summary>The last tile a map cell can name.</summary>
   public const int LAST_TILE = 0x3FF;

   /// <summary>Parts across a frame.</summary>
   public const int FRAME_COLUMNS = 3;

   /// <summary>Parts of a frame.</summary>
   public const int FRAME_PARTS = 9;
}
