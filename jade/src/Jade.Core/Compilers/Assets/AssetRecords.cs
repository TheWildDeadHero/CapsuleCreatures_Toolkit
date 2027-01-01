namespace Jade.Core.Compilers.Assets;

/// <summary>What an asset is, with the numbers of the engine's asset::Kind.</summary>
public enum AssetKind
{
   /// <summary>A picture for a whole layer.</summary>
   Background,

   /// <summary>Frames of one object size, with animations.</summary>
   Sprite,

   /// <summary>A text in the game's code page.</summary>
   Text,

   /// <summary>Keys in an order.</summary>
   List,

   /// <summary>A proportional font.</summary>
   Font,

   /// <summary>A door's animation.</summary>
   Door,

   /// <summary>A text box style.</summary>
   TextBox,

   /// <summary>A block of tiles a screen loads.</summary>
   Tiles,

   /// <summary>A block of map entries a screen loads.</summary>
   Tilemap,

   /// <summary>Colors a screen loads.</summary>
   Palette,
}

/// <summary>A row of the asset table.</summary>
/// <param name="key">The key's hash.</param>
/// <param name="kind">What the asset is.</param>
/// <param name="index">Its place among the assets of its kind.</param>
/// <param name="name">Its key as written.</param>
public sealed record AssetEntry(uint key, AssetKind kind, int index, string name);

/// <summary>One form of a background.</summary>
/// <param name="tiles">The tiles, packed into 32-bit words.</param>
/// <param name="count">How many tiles.</param>
/// <param name="map">The map, one entry per cell.</param>
/// <param name="palette">Its 16 colors.</param>
/// <param name="cells">Cells per side.</param>
/// <param name="is_affine">Whether it is for a layer that turns and scales.</param>
/// <param name="priority">Its place between the layers; 0 is the front.</param>
public sealed record CompiledBackground(uint[] tiles, int count, int[] map, int[] palette, int cells, bool is_affine,
                                        int priority)
{
   /// <summary>The place of the asset's other form, or null when it has one form.</summary>
   public int? other { get; init; }
}

/// <summary>An animation of a sprite.</summary>
/// <param name="frames">The frames, in the order they show.</param>
/// <param name="period">Display frames each one shows, or 0 when they have their own times.</param>
/// <param name="loops">Whether it starts again.</param>
/// <param name="durations">Each one's display frames, or null.</param>
/// <param name="flips">Each one's mirroring, or null.</param>
public sealed record CompiledAnimation(IReadOnlyList<int> frames, int period, bool loops,
                                       IReadOnlyList<int>? durations, IReadOnlyList<int>? flips);

/// <summary>What a direction grid is made of.</summary>
/// <param name="rows">The rows' names.</param>
/// <param name="columns">Its columns, 3 when right mirrors left.</param>
/// <param name="saved">Bytes the shared and mirrored frames save.</param>
public sealed record CompiledGrid(IReadOnlyList<string> rows, int columns, int saved);

/// <summary>A sprite.</summary>
/// <param name="w">Its width in pixels.</param>
/// <param name="h">Its height in pixels.</param>
/// <param name="shape">The number of its object shape.</param>
/// <param name="size">The number of its object size.</param>
/// <param name="tiles">The frames' tiles, packed into 32-bit words.</param>
/// <param name="palette">Its 16 colors.</param>
/// <param name="frames">How many frames.</param>
/// <param name="tiles_total">Tiles it needs in video memory.</param>
/// <param name="animations">Its animations.</param>
/// <param name="streams">Whether only the shown frame is in video memory.</param>
/// <param name="steps">The walk animations' step table, or null.</param>
public sealed record CompiledSprite(int w, int h, int shape, int size, uint[] tiles, int[] palette, int frames,
                                    int tiles_total, IReadOnlyList<CompiledAnimation> animations, bool streams,
                                    IReadOnlyList<int>? steps)
{
   /// <summary>The direction grid it came from, or null.</summary>
   public CompiledGrid? grid { get; init; }
}

/// <summary>A list of assets.</summary>
/// <param name="keys">The keys' hashes.</param>
/// <param name="names">The keys as written.</param>
public sealed record CompiledList(IReadOnlyList<uint> keys, IReadOnlyList<string> names);

/// <summary>A step of a door's animation.</summary>
/// <param name="frame">The frame, or <see cref="DoorCompiler.CLOSED"/>.</param>
/// <param name="ticks">Display frames it shows.</param>
public readonly record struct DoorStep(int frame, int ticks);

/// <summary>A door's animation.</summary>
public sealed record CompiledDoor
{
   /// <summary>Its key as written.</summary>
   public required string key { get; init; }

   /// <summary>Whether its frames are map entries instead of tiles.</summary>
   public required bool is_override { get; init; }

   /// <summary>The tiles of its frames, packed into 32-bit words.</summary>
   public required uint[] tiles { get; init; }

   /// <summary>The map entries of its cells.</summary>
   public required IReadOnlyList<int> entries { get; init; }

   /// <summary>How it opens.</summary>
   public required IReadOnlyList<DoorStep> open { get; init; }

   /// <summary>How it closes.</summary>
   public required IReadOnlyList<DoorStep> close { get; init; }

   /// <summary>The keys of its sounds, opening and closing; 0 for none.</summary>
   public required (uint open, uint close) sounds { get; init; }

   /// <summary>The first map tile its tiles load into.</summary>
   public required int load_at { get; init; }

   /// <summary>How many frames.</summary>
   public required int frames { get; init; }

   /// <summary>Tiles of a frame.</summary>
   public required int frame_tiles { get; init; }

   /// <summary>Metatiles across.</summary>
   public required int width { get; init; }

   /// <summary>Metatiles down.</summary>
   public required int height { get; init; }

   /// <summary>Map layers it draws.</summary>
   public required int layers { get; init; }

   /// <summary>Frames its map entries are given for.</summary>
   public required int entry_frames { get; init; }

   /// <summary>The number of the direction a walker leaves in.</summary>
   public required int exit { get; init; }
}

/// <summary>A proportional font.</summary>
/// <param name="first">The first glyph's code.</param>
/// <param name="cell_w">Width of a glyph's cell in pixels.</param>
/// <param name="cell_h">Height of a glyph's cell in pixels.</param>
/// <param name="line_height">Pixels from line to line.</param>
/// <param name="letter_spacing">Pixels between glyphs.</param>
/// <param name="glyph_height">Rows of a glyph that a window draws; 0: all.</param>
/// <param name="widths">Each code's width, from the first on.</param>
/// <param name="glyphs">Each code's pixels, 2 bits each.</param>
/// <param name="codes">The codes the font has.</param>
public sealed record CompiledFont(int first, int cell_w, int cell_h, int line_height, int letter_spacing,
                                  int glyph_height, IReadOnlyList<int> widths, IReadOnlyList<byte[]> glyphs,
                                  IReadOnlySet<int> codes)
{
   /// <summary>Codes from the first to the last.</summary>
   public int count => widths.Count;

   /// <summary>Pixels a code moves the pen, or only the spacing when the font lacks it.</summary>
   public int advance(int code)
   {
      return (code >= first && code < first + count ? widths[code - first] : 0) + letter_spacing;
   }
}

/// <summary>The picture of a text box's arrow.</summary>
/// <param name="rows">Each row's pixels in a 32-bit word.</param>
/// <param name="height">Rows shown at a time.</param>
/// <param name="steps">The first row of each step.</param>
/// <param name="delay">Display frames per step.</param>
public sealed record CompiledArrow(IReadOnlyList<uint> rows, int height, IReadOnlyList<int> steps, int delay);

/// <summary>A text box style.</summary>
public sealed record CompiledTextBox
{
   /// <summary>Its key as written.</summary>
   public required string key { get; init; }

   /// <summary>The key of its font.</summary>
   public required uint font { get; init; }

   /// <summary>The keys of the fonts the Font control picks, by number.</summary>
   public required IReadOnlyDictionary<int, uint> fonts { get; init; }

   /// <summary>The window's settings the style gives; words are numbers here.</summary>
   public required IReadOnlyDictionary<string, int> window { get; init; }

   /// <summary>The frame's settings the style gives.</summary>
   public required IReadOnlyDictionary<string, int> frame { get; init; }

   /// <summary>The arrow's picture, or null.</summary>
   public CompiledArrow? arrow { get; init; }

   /// <summary>The menu's settings as C++ values, or null.</summary>
   public IReadOnlyDictionary<string, string>? menu { get; init; }

   /// <summary>The window's colors, or null.</summary>
   public int[]? palette { get; init; }

   /// <summary>The frame's colors, or null.</summary>
   public int[]? frame_palette { get; init; }

   /// <summary>The frame's nine tiles, or null.</summary>
   public uint[]? frame_tiles { get; init; }
}

/// <summary>Tiles a screen loads.</summary>
/// <param name="key">The asset's key as written.</param>
/// <param name="words">The tiles as 32-bit words.</param>
/// <param name="count">How many tiles.</param>
/// <param name="bpp">Bits per pixel, 4 or 8.</param>
/// <param name="columns">Tiles per row of the sheet; 0: no sheet.</param>
public sealed record CompiledTiles(string key, uint[] words, int count, int bpp, int columns);

/// <summary>Map entries a screen loads.</summary>
/// <param name="key">The asset's key as written.</param>
/// <param name="cells">The entries.</param>
/// <param name="is_affine">Whether they are for a layer that turns and scales.</param>
/// <param name="columns">Entries per row.</param>
public sealed record CompiledTilemap(string key, IReadOnlyList<int> cells, bool is_affine, int columns);

/// <summary>Colors a screen loads.</summary>
/// <param name="key">The asset's key as written.</param>
/// <param name="colors">The colors.</param>
public sealed record CompiledPalette(string key, IReadOnlyList<int> colors);

/// <summary>A line of a text that is wider than its box.</summary>
/// <param name="key">The text's key.</param>
/// <param name="line">The line, from 1.</param>
/// <param name="width">Its width in pixels.</param>
/// <param name="box">The box's width in pixels.</param>
/// <param name="has_placeholders">Whether it holds placeholders, whose width isn't counted.</param>
public sealed record WideLine(string key, int line, int width, int box, bool has_placeholders);

/// <summary>How the texts with their own line breaks fit their boxes.</summary>
public sealed class FitReport
{
   /// <summary>Most lines listed.</summary>
   public const int MAX_LISTED = 500;

   /// <summary>Texts checked.</summary>
   public int is_checked { get; internal set; }

   /// <summary>Lines that are too wide.</summary>
   public int over { get; internal set; }

   /// <summary>Lines whose placeholders were not measured.</summary>
   public int with_placeholders { get; internal set; }

   /// <summary>The first lines that are too wide.</summary>
   public List<WideLine> lines { get; } = [];
}

/// <summary>A compiled asset manifest.</summary>
public sealed class CompiledAssets
{
   /// <summary>The table, in the order of the keys' hashes.</summary>
   public List<AssetEntry> entries { get; } = [];

   /// <summary>The backgrounds; one with both forms has two.</summary>
   public List<CompiledBackground> backgrounds { get; } = [];

   /// <summary>The sprites.</summary>
   public List<CompiledSprite> sprites { get; } = [];

   /// <summary>The texts' codes.</summary>
   public List<IReadOnlyList<int>> texts { get; } = [];

   /// <summary>The lists.</summary>
   public List<CompiledList> lists { get; } = [];

   /// <summary>The fonts.</summary>
   public List<CompiledFont> fonts { get; } = [];

   /// <summary>The doors.</summary>
   public List<CompiledDoor> doors { get; } = [];

   /// <summary>The text box styles.</summary>
   public List<CompiledTextBox> text_boxes { get; } = [];

   /// <summary>The screens' tiles.</summary>
   public List<CompiledTiles> tiles { get; } = [];

   /// <summary>The screens' maps.</summary>
   public List<CompiledTilemap> tilemaps { get; } = [];

   /// <summary>The screens' colors.</summary>
   public List<CompiledPalette> palettes { get; } = [];

   /// <summary>How the texts fit their boxes.</summary>
   public FitReport fit { get; } = new();

   /// <summary>The place of each font by its key's hash.</summary>
   public Dictionary<uint, int> font_places()
   {
      return entries.Where(e => e.kind == AssetKind.Font).ToDictionary(e => e.key, e => e.index);
   }
}
