using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Text;

namespace Jade.Core.Assets.Texts;

/// <summary>How a line stands to its column.</summary>
public enum LineAlign
{
   /// <summary>Starts at it.</summary>
   Left,

   /// <summary>Has its middle there.</summary>
   Center,

   /// <summary>Ends there.</summary>
   Right,
}

/// <summary>A game's code page with the glyphs it shows.</summary>
/// <param name="page">The code page.</param>
/// <param name="glyphs">64 pixels of each code.</param>
public sealed record PageFont(CodePage page, IReadOnlyDictionary<int, byte[]> glyphs)
{
   private static PageFont? engine;

   /// <summary>The engine's own characters; none when there is no engine or its font file cannot be read.</summary>
   public static PageFont ENGINE
   {
      get
      {
         try
         {
            return engine ??= new PageFont(CodePage.DEFAULT, CellFont.glyphs(CodePage.DEFAULT));
         }
         catch (DocumentError)
         {
            return new PageFont(CodePage.DEFAULT, new Dictionary<int, byte[]>());
         }
      }
   }
}

/// <summary>Draws texts in 8 x 8 cells the way the game's screen shows them.</summary>
public sealed class ScreenPicture
{
   /// <summary>Pixels across the screen.</summary>
   public const int WIDTH = 240;

   /// <summary>Pixels down the screen.</summary>
   public const int HEIGHT = 160;

   private const int CELL = CellFont.CELL;
   private const int LAYER_COLUMNS = 32;
   private const int HEADING_ROW = 14;
   private const int NAMES_ROW = 16;
   private const int CENTER_COLUMN = 15;
   private const int TEXT_INSET = 2;
   private const string FALLBACK = "?";

   private static readonly Color5[] inks = [new(31, 31, 31), new(31, 28, 8), new(12, 28, 31), new(31, 16, 24)];
   private static readonly Color5 shadow = new(2, 3, 8);
   private static readonly Color5 box_fill = new(3, 5, 12);
   private static readonly Color5 box_frame = new(26, 28, 31);
   private static readonly (int x, int y, int w, int h) message_box = (0, 14, 30, 6);

   private readonly PageFont font;

   private ScreenPicture(PageFont font)
   {
      this.font = font;
      fill(0, 0, WIDTH, HEIGHT, new Color5(0, 0, 0));
   }

   /// <summary>The pixels.</summary>
   public PixelImage image { get; } = new(WIDTH, HEIGHT);

   /// <summary>A page of the credits: a heading and names below it.</summary>
   public static PixelImage credits_page(string heading, string names, PageFont? font = null)
   {
      ScreenPicture screen = new(font ?? PageFont.ENGINE);
      screen.draw(CENTER_COLUMN, HEADING_ROW, heading, LineAlign.Center, 1);
      screen.draw(CENTER_COLUMN, NAMES_ROW, names, LineAlign.Center);
      return screen.image;
   }

   /// <summary>A text in the box at the bottom of the screen.</summary>
   public static PixelImage text_box(string text, PageFont? font = null)
   {
      ScreenPicture screen = new(font ?? PageFont.ENGINE);
      (int x, int y, int w, int h) = message_box;
      screen.draw_box(x, y, w, h);
      screen.draw(x + TEXT_INSET, y + 1, text, LineAlign.Left, 0, true, x + w - 1);
      return screen.image;
   }

   /// <summary>A text on a layer.</summary>
   public static PixelImage text_layer(string text, int column, int row, LineAlign align = LineAlign.Left,
                                       PageFont? font = null)
   {
      ScreenPicture screen = new(font ?? PageFont.ENGINE);
      screen.draw(column, row, text, align);
      return screen.image;
   }

   private void draw(int column, int row, string text, LineAlign align, int style = 0, bool is_opaque = false,
                     int end = LAYER_COLUMNS)
   {
      const int HALF = 2;
      int? fallback = font.page.table.TryGetValue(FALLBACK, out int[]? codes) ? codes[0] : null;

      foreach (string line in text.Split('\n'))
      {
         List<int?> cells = PageText.cells(font.page, line);
         int start = Math.Max(0, align switch
         {
            LineAlign.Center => column - cells.Count / HALF,
            LineAlign.Right => column - cells.Count + 1,
            _ => column,
         });

         for (int i = 0; i < cells.Count && start + i < end; i++)
         {
            draw_cell(start + i, row, cells[i] ?? fallback, inks[style], is_opaque);
         }

         row++;
      }
   }

   private void draw_cell(int column, int row, int? code, Color5 ink, bool is_opaque)
   {
      if (code is null || !font.glyphs.TryGetValue(code.Value, out byte[]? cell))
      {
         return;
      }

      for (int i = 0; i < cell.Length; i++)
      {
         if (cell[i] != 0 || is_opaque)
         {
            put(column * CELL + i % CELL, row * CELL + i / CELL, cell[i] switch
            {
               CellFont.INK => ink,
               CellFont.SHADOW => shadow,
               _ => box_fill,
            });
         }
      }
   }

   private void draw_box(int x, int y, int w, int h)
   {
      fill(x * CELL, y * CELL, w * CELL, h * CELL, box_frame);
      fill(x * CELL + 1, y * CELL + 1, w * CELL - 1 - 1, h * CELL - 1 - 1, box_fill);
   }

   private void fill(int left, int top, int w, int h, Color5 color)
   {
      for (int y = top; y < top + h; y++)
      {
         for (int x = left; x < left + w; x++)
         {
            put(x, y, color);
         }
      }
   }

   private void put(int x, int y, Color5 color)
   {
      if (x is >= 0 and < WIDTH && y is >= 0 and < HEIGHT)
      {
         image.set(y * WIDTH + x, color.expanded());
      }
   }
}
