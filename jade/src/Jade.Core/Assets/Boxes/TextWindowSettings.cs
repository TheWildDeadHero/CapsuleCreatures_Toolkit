using Jade.Core.Compilers.Assets;

namespace Jade.Core.Assets.Boxes;

/// <summary>How a window times its letters.</summary>
public enum TypingMode
{
   /// <summary>A letter every few frames.</summary>
   Interval,

   /// <summary>A counter that runs after every code read.</summary>
   Counter,
}

/// <summary>What a held button does while a window types.</summary>
public enum SpeedupMode
{
   /// <summary>The rest up to the next pause appears at once.</summary>
   Rest,

   /// <summary>A press ends the count, then a letter appears every frame.</summary>
   PerFrame,

   /// <summary>Nothing.</summary>
   None,
}

/// <summary>A text window's settings, as the engine takes them.</summary>
public sealed record TextWindowSettings
{
   /// <summary>Cells across.</summary>
   public int width { get; init; }

   /// <summary>Cells down.</summary>
   public int height { get; init; }

   /// <summary>Pixels from the left edge to a line's start.</summary>
   public int left { get; init; }

   /// <summary>Pixels from the top edge to the first line.</summary>
   public int top { get; init; }

   /// <summary>Lines it shows.</summary>
   public int lines { get; init; } = 1;

   /// <summary>The letters' palette entry.</summary>
   public int ink { get; init; }

   /// <summary>The shadows' palette entry.</summary>
   public int shadow { get; init; }

   /// <summary>The background's palette entry.</summary>
   public int background { get; init; }

   /// <summary>Frames per letter; 0 shows all at once.</summary>
   public int frames_per_char { get; init; } = 1;

   /// <summary>Pixels a scroll moves a frame; 0 moves at once.</summary>
   public int scroll_speed { get; init; } = 1;

   /// <summary>The glyph shown while it waits, or null.</summary>
   public int? arrow { get; init; }

   /// <summary>How it types.</summary>
   public TypingMode typing { get; init; }

   /// <summary>Frames the counter runs after a code.</summary>
   public int char_delay { get; init; }

   /// <summary>What a held button does.</summary>
   public SpeedupMode speedup { get; init; }

   /// <summary>Frames before the first code is read.</summary>
   public int lead_frames { get; init; }

   /// <summary>The picture shown while it waits instead of the glyph, or null.</summary>
   public CompiledArrow? picture { get; init; }
}

/// <summary>The memory a game gives a window for its tiles.</summary>
/// <param name="width">Cells across.</param>
/// <param name="height">Cells down.</param>
public readonly record struct WindowStorage(int width, int height)
{
   private const int BYTES_PER_TILE = 32;

   /// <summary>Its tiles.</summary>
   public long tiles => (long)Math.Max(width, 0) * Math.Max(height, 0);

   /// <summary>Its bytes.</summary>
   public long bytes => tiles * BYTES_PER_TILE;

   /// <summary>Its size and the engine's type for it.</summary>
   public override string ToString()
   {
      return $"{tiles} tiles, {bytes} bytes (TileBuffer<{width}, {height}>)";
   }
}
