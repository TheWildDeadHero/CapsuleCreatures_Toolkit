using Jade.Core.Assets.Boxes;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>A background layer of a plan.</summary>
/// <param name="data">The item.</param>
/// <param name="mode">The plan's display mode.</param>
public sealed record PlanLayer(JsonObject data, int mode)
{
   private const int AFFINE_BASE_CELLS = 16;
   private const int CELLS = ScreenGraphics.ROW_CELLS;

   /// <summary>The layer's number.</summary>
   public int bg => number("bg");

   /// <summary>Where its tiles start, in blocks.</summary>
   public int char_block => number("char_block");

   /// <summary>Where its map starts, in blocks.</summary>
   public int screen_block => number("screen_block");

   /// <summary>The map's size, 0-3.</summary>
   public int screen_size => Math.Clamp(number("screen_size"), 0, PlanMemory.MAX_SCREEN_SIZE);

   /// <summary>Its place among the layers; 0 is in front.</summary>
   public int priority => number("priority");

   /// <summary>The tile its loads count from.</summary>
   public int first_tile => number("first_tile");

   /// <summary>The tiles it loads.</summary>
   public string tiles => PlanFields.text(data, PlanFields.LAYERS, "tiles");

   /// <summary>The first tile of the load.</summary>
   public int tiles_offset => number("tiles_offset");

   /// <summary>The map it copies.</summary>
   public string tilemap => PlanFields.text(data, PlanFields.LAYERS, "tilemap");

   /// <summary>The first entry the map writes.</summary>
   public int tilemap_offset => number("tilemap_offset");

   /// <summary>Whether it is shown.</summary>
   public bool is_shown => PlanFields.is_on(data, PlanFields.LAYERS, "shown");

   /// <summary>How far it is scrolled.</summary>
   public (int x, int y) scroll => (number("scroll_x"), number("scroll_y"));

   /// <summary>Whether the screen applies it later itself.</summary>
   public bool is_later => PlanFields.is_on(data, PlanFields.LAYERS, "later");

   /// <summary>Whether it is set to tiles with 8 bits per pixel.</summary>
   public bool is_set_to_8bpp => PlanFields.is_on(data, PlanFields.LAYERS, "bpp8");

   /// <summary>Whether it turns and scales.</summary>
   public bool is_affine => ScreenPlan.is_affine(mode, bg);

   /// <summary>Whether its tiles have 8 bits per pixel.</summary>
   public bool is_8bpp => is_set_to_8bpp || is_affine;

   /// <summary>Bits per pixel of its tiles.</summary>
   public int bpp => is_8bpp ? ScreenTiles.BPP_8 : ScreenTiles.BPP_4;

   /// <summary>Bytes of a tile.</summary>
   public int tile_bytes => ScreenTiles.bytes_of(bpp);

   /// <summary>Its map in cells.</summary>
   public (int w, int h) cells
   {
      get
      {
         int side = AFFINE_BASE_CELLS << screen_size;
         return is_affine ? (side, side)
            : ((screen_size & 1) != 0 ? CELLS + CELLS : CELLS, screen_size > 1 ? CELLS + CELLS : CELLS);
      }
   }

   /// <summary>Bytes of its map.</summary>
   public int map_bytes => cells.w * cells.h * (is_affine ? 1 : PlanMemory.ENTRY_BYTES);

   /// <summary>The place of a cell in its map; the map repeats past its edges.</summary>
   public int cell_at(int x, int y)
   {
      (int w, int h) = cells;
      (x, y) = (wrapped(x, w), wrapped(y, h));
      int screen = y / CELLS * (w / CELLS) + x / CELLS;
      return is_affine ? y * w + x : screen * CELLS * CELLS + y % CELLS * CELLS + x % CELLS;
   }

   /// <summary>A number kept from 0 to below a size, as the GBA repeats a layer.</summary>
   internal static int wrapped(int value, int size) => (value % size + size) % size;

   private int number(string key) => PlanFields.number(data, PlanFields.LAYERS, key);
}

/// <summary>A palette a plan loads.</summary>
/// <param name="data">The item.</param>
public sealed record PlanPalette(JsonObject data)
{
   /// <summary>The target that stands for the sprites' colors.</summary>
   public const string SPRITES = "obj";

   /// <summary>The asset.</summary>
   public string palette => PlanFields.text(data, PlanFields.PALETTES, "palette");

   /// <summary>Whether it is for sprites.</summary>
   public bool is_for_sprites => PlanFields.text(data, PlanFields.PALETTES, "target") == SPRITES;

   /// <summary>The first bank it loads into.</summary>
   public int bank => number("bank");

   /// <summary>Its tag among the sprites' palettes.</summary>
   public int tag => number("tag");

   /// <summary>The asset's first bank loaded.</summary>
   public int from_bank => number("from_bank");

   /// <summary>Banks loaded.</summary>
   public int banks => is_for_sprites ? 1 : number("banks");

   private int number(string key) => PlanFields.number(data, PlanFields.PALETTES, key);
}

/// <summary>A text window of a plan.</summary>
/// <param name="data">The item.</param>
public sealed record PlanWindow(JsonObject data)
{
   /// <summary>Its name.</summary>
   public string name => PlanFields.text(data, PlanFields.WINDOWS, "name");

   /// <summary>Its layer.</summary>
   public int bg => number("bg");

   /// <summary>Its left column.</summary>
   public int x => number("x");

   /// <summary>Its top row.</summary>
   public int y => number("y");

   /// <summary>Its columns.</summary>
   public int w => number("w");

   /// <summary>Its rows.</summary>
   public int h => number("h");

   /// <summary>Its first tile.</summary>
   public int first_tile => number("first_tile");

   /// <summary>Its palette bank.</summary>
   public int palette => number("palette");

   /// <summary>The color index it is cleared to.</summary>
   public int fill => number("fill");

   /// <summary>The tiles its owner gives it.</summary>
   public WindowStorage storage => new(w, h);

   private int number(string key) => PlanFields.number(data, PlanFields.WINDOWS, key);
}

/// <summary>Tiles a plan loads for sprites.</summary>
/// <param name="data">The item.</param>
public sealed record PlanSheet(JsonObject data)
{
   /// <summary>Its tag.</summary>
   public int tag => PlanFields.number(data, PlanFields.SHEETS, "tag");

   /// <summary>The asset.</summary>
   public string tiles => PlanFields.text(data, PlanFields.SHEETS, "tiles");

   /// <summary>Tiles reserved instead.</summary>
   public int reserve => PlanFields.number(data, PlanFields.SHEETS, "reserve");
}

/// <summary>A sprite of a plan.</summary>
/// <param name="data">The item.</param>
public sealed record PlanSprite(JsonObject data)
{
   /// <summary>The highest size.</summary>
   public const int MAX_SIZE = 3;

   /// <summary>The affine word of a sprite that does not turn.</summary>
   public const string PLAIN = "off";

   private const string DOUBLE = "double";
   private const string WINDOW = "window";

   /// <summary>Its name.</summary>
   public string name => text("name");

   /// <summary>Its sheet's tag.</summary>
   public int sheet => number("sheet");

   /// <summary>Its palette's tag.</summary>
   public int palette_tag => number("palette_tag");

   /// <summary>Its shape's word.</summary>
   public string shape => text("shape");

   /// <summary>Its size, 0-3.</summary>
   public int size => number("size");

   /// <summary>Its center across.</summary>
   public int x => number("x");

   /// <summary>Its center down.</summary>
   public int y => number("y");

   /// <summary>Its place among the layers; 0 is in front.</summary>
   public int priority => number("priority");

   /// <summary>Its place among sprites of the same priority.</summary>
   public int subpriority => number("subpriority");

   /// <summary>The tile shown, from its sheet's first.</summary>
   public int frame => number("frame");

   /// <summary>Its flips; one that turns has none.</summary>
   public MapEntry flips
   {
      get
      {
         bool is_plain = text("affine") == PLAIN;
         return new MapEntry(0, 0, is_plain && PlanFields.is_on(data, PlanFields.SPRITES, "hflip"),
                             is_plain && PlanFields.is_on(data, PlanFields.SPRITES, "vflip"));
      }
   }

   /// <summary>Whether it is not drawn but cuts out a window.</summary>
   public bool is_window => text("mode") == WINDOW;

   /// <summary>Its pixels.</summary>
   public (int w, int h) pixels
   {
      get
      {
         (int shape, int size) wanted = (Math.Max(0, PlanWords.shapes.IndexOf(shape)), Math.Clamp(size, 0, MAX_SIZE));
         return SpriteCompiler.OBJECT_SIZES.First(s => s.Value == wanted).Key;
      }
   }

   /// <summary>The box it is drawn in; one that turns may have twice its size.</summary>
   public (int w, int h) box
   {
      get
      {
         (int w, int h) = pixels;
         return text("affine") == DOUBLE ? (w + w, h + h) : (w, h);
      }
   }

   /// <summary>Its tiles.</summary>
   public int tiles => pixels.w * pixels.h / Tile.PIXELS;

   private int number(string key) => PlanFields.number(data, PlanFields.SPRITES, key);

   private string text(string key) => PlanFields.text(data, PlanFields.SPRITES, key);
}
