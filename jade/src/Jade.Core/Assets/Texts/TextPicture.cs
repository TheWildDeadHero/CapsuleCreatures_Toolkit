using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Text;

namespace Jade.Core.Assets.Texts;

/// <summary>Draws texts in proportional fonts, with the effects of their control codes.</summary>
public static class TextPicture
{
   private const int INK = 1;
   private const int SHADOW = 2;
   private const int PIXELS_PER_BYTE = 4;
   private const int BITS_PER_PIXEL = 2;
   private const int PIXEL_MASK = 3;

   private enum ItemKind
   {
      Glyph, Ink, Shadow, Background, MinSpacing, MoveX, MoveY, Clear, ClearTo,
   }

   private readonly record struct Item(ItemKind kind, int value)
   {
      /// <summary>Whether it still holds on the next line.</summary>
      public bool stays => kind is ItemKind.Ink or ItemKind.Shadow or ItemKind.Background or ItemKind.MinSpacing;
   }

   /// <summary>Pixels of a glyph, without letter spacing.</summary>
   public static int glyph_width(CompiledFont font, int code)
   {
      return code >= font.first && code < font.first + font.count ? font.widths[code - font.first] : 0;
   }

   /// <summary>Pixels a glyph moves the pen in a window: nothing for a code outside the font.</summary>
   public static int advance(CompiledFont font, int code)
   {
      return code >= font.first && code < font.first + font.count ? font.advance(code) : 0;
   }

   /// <summary>Rows of a glyph that are drawn.</summary>
   public static int glyph_rows(CompiledFont font)
   {
      return font.glyph_height > 0 && font.glyph_height < font.cell_h ? font.glyph_height : font.cell_h;
   }

   /// <summary>How far a glyph moves the pen.</summary>
   public static int pen_after(CompiledFont font, int code, int min_spacing)
   {
      return min_spacing == 0 ? advance(font, code) : Math.Max(glyph_width(font, code), min_spacing);
   }

   /// <summary>A glyph's pixels that are drawn: rows of 0 clear, 1 ink, 2 shadow, 3 fill.</summary>
   public static int[][] drawn_pixels(CompiledFont font, int code)
   {
      if (code < font.first || code >= font.first + font.glyphs.Count)
      {
         return [];
      }

      byte[] packed = font.glyphs[code - font.first];
      int row_bytes = font.cell_w / PIXELS_PER_BYTE;
      int columns = Math.Min(glyph_width(font, code), font.cell_w);
      return Enumerable.Range(0, glyph_rows(font)).Select(y => Enumerable.Range(0, columns).Select(
         x => packed[y * row_bytes + x / PIXELS_PER_BYTE] >> (x % PIXELS_PER_BYTE * BITS_PER_PIXEL) & PIXEL_MASK)
                                                                         .ToArray()).ToArray();
   }

   /// <summary>The palette entry of a glyph's pixel.</summary>
   public static int glyph_entry(int pixel, int ink, int shadow, int background)
   {
      return pixel switch
      {
         INK => ink,
         SHADOW => shadow,
         _ => background,
      };
   }

   /// <summary>What stands for a placeholder: its name in capitals, as far as the page has the letters.</summary>
   public static List<int> stand_in(string name, CodePage page)
   {
      return name.Split(':')[0].ToUpperInvariant()
                 .SelectMany(c => page.table.GetValueOrDefault(c.ToString()) ?? []).ToList();
   }

   /// <summary>Draws a whole text on lines below each other.</summary>
   /// <param name="font">The font.</param>
   /// <param name="codes">The text.</param>
   /// <param name="pens">Its colors.</param>
   /// <param name="margin">Pixels around it.</param>
   /// <param name="placeholders">What stands for placeholders, or null.</param>
   public static PixelImage render(CompiledFont font, IReadOnlyList<int> codes, TextPens pens, int margin = 0,
                                   IReadOnlyDictionary<int, IReadOnlyList<int>>? placeholders = null)
   {
      List<List<Item>> lines = lines_of(codes, placeholders ?? new Dictionary<int, IReadOnlyList<int>>());
      int w = Math.Max(1, lines.Max(line => new Measuring(font).width(line)));
      int h = Math.Max(lines.Count * font.line_height, new Measuring(font).height(lines));
      PixelImage picture = new(w + margin + margin, h + margin + margin);
      Rgb back = pens.color(pens.background);

      for (int i = 0; i < picture.count; i++)
      {
         picture.set(i, (back.r, back.g, back.b));
      }

      new Drawing(font, picture, pens, margin).walk(lines);
      return picture;
   }

   /// <summary>Splits a text into the lines on show at its end; page breaks and waits only break lines.</summary>
   private static List<List<Item>> lines_of(IReadOnlyList<int> codes,
                                            IReadOnlyDictionary<int, IReadOnlyList<int>> placeholders)
   {
      List<List<Item>> lines = [[]];

      for (int i = 0; i < codes.Count && codes[i] != TextCodes.END; i += TableTextCompiler.length_at(codes, i))
      {
         int code = codes[i];

         if (code is TextCodes.NEWLINE or TextCodes.PAGE_BREAK or TextCodes.PROMPT)
         {
            lines.Add([]);
         }
         else if (code == TextCodes.PLACEHOLDER && i + 1 < codes.Count)
         {
            lines[^1].AddRange((placeholders.GetValueOrDefault(codes[i + 1]) ?? [])
                                  .Select(c => new Item(ItemKind.Glyph, c)));
         }
         else if (code == TextCodes.CONTROL)
         {
            string? name = i + 1 < codes.Count ? name_of(codes[i + 1]) : null;
            int end = Math.Min(codes.Count, i + TextCodes.control_length(codes, i));
            apply(name, codes.Skip(i + TextCodes.CONTROL_HEAD).Take(end - i - TextCodes.CONTROL_HEAD).ToList(), lines);
         }
         else
         {
            lines[^1].Add(new Item(ItemKind.Glyph, code));
         }
      }

      return lines;
   }

   private static string? name_of(int code)
   {
      return TextCodes.CONTROLS.Where(entry => entry.Value.code == code).Select(entry => entry.Key).FirstOrDefault();
   }

   private static void apply(string? name, List<int> given, List<List<Item>> lines)
   {
      switch (name)
      {
         case "fill":
            // The window is cleared and the pen starts over; the colors still hold.
            List<Item> kept = lines.SelectMany(line => line).Where(item => item.stays).ToList();
            lines.Clear();
            lines.Add(kept);
            return;

         case "scroll":
            lines.Add([]);
            return;

         case "colors" when given is [int ink, int background, int shadow]:
            lines[^1].AddRange([new Item(ItemKind.Ink, ink), new Item(ItemKind.Background, background),
                                new Item(ItemKind.Shadow, shadow)]);
            return;
      }

      ItemKind? kind = name switch
      {
         "color" => ItemKind.Ink,
         "highlight" => ItemKind.Background,
         "shadow" => ItemKind.Shadow,
         "shift_right" or "skip_to" => ItemKind.MoveX,
         "shift_down" => ItemKind.MoveY,
         "clear" => ItemKind.Clear,
         "clear_to" => ItemKind.ClearTo,
         "min_spacing" => ItemKind.MinSpacing,
         _ => null,
      };

      if (kind is ItemKind found && given.Count > 0)
      {
         lines[^1].Add(new Item(found, given[0]));
      }
   }

   /// <summary>Moves a pen over lines the way the engine's window does.</summary>
   private abstract class Walk(CompiledFont font)
   {
      protected CompiledFont font { get; } = font;

      protected abstract void glyph(int code, int x, int y);

      protected abstract void clear(int x, int y, int width);

      protected virtual void set_pen(ItemKind kind, int entry)
      {
      }

      public void walk(IReadOnlyList<List<Item>> lines)
      {
         (int x, int y, int min_spacing) = (0, 0, 0);

         for (int n = 0; n < lines.Count; n++)
         {
            (x, y) = n > 0 ? (0, y + font.line_height) : (x, y);

            foreach (Item item in lines[n])
            {
               switch (item.kind)
               {
                  case ItemKind.Glyph:
                     glyph(item.value, x, y);
                     x += pen_after(font, item.value, min_spacing);

                     if (min_spacing - glyph_width(font, item.value) is int gap and > 0 && min_spacing > 0)
                     {
                        clear(x - gap, y, gap);
                     }

                     break;

                  case ItemKind.MoveX:
                     x = item.value;
                     break;

                  case ItemKind.MoveY:
                     y = item.value;
                     break;

                  case ItemKind.Clear when item.value > 0:
                     clear(x, y, item.value);
                     x += item.value;
                     break;

                  case ItemKind.ClearTo when item.value > x:
                     clear(x, y, item.value - x);
                     x = item.value;
                     break;

                  case ItemKind.MinSpacing:
                     min_spacing = item.value;
                     break;

                  default:
                     set_pen(item.kind, item.value);
                     break;
               }
            }
         }
      }
   }

   private sealed class Measuring(CompiledFont font) : Walk(font)
   {
      private int right;
      private int bottom;

      public int width(List<Item> line)
      {
         right = 0;
         walk([line]);
         return right;
      }

      public int height(IReadOnlyList<List<Item>> lines)
      {
         bottom = 0;
         walk(lines);
         return bottom;
      }

      protected override void glyph(int code, int x, int y)
      {
         right = Math.Max(right, x + advance(font, code));
         bottom = Math.Max(bottom, y + font.line_height);
      }

      protected override void clear(int x, int y, int width) => right = Math.Max(right, x + width);
   }

   private sealed class Drawing(CompiledFont font, PixelImage picture, TextPens start, int margin) : Walk(font)
   {
      private TextPens pens = start;

      protected override void set_pen(ItemKind kind, int entry)
      {
         pens = kind switch
         {
            ItemKind.Ink => pens with { ink = entry },
            ItemKind.Shadow => pens with { shadow = entry },
            ItemKind.Background => pens with { background = entry },
            _ => pens,
         };
      }

      protected override void glyph(int code, int x, int y)
      {
         int[][] rows = drawn_pixels(font, code);

         for (int row = 0; row < rows.Length; row++)
         {
            for (int column = 0; column < rows[row].Length; column++)
            {
               put(x + column, y + row, glyph_entry(rows[row][column], pens.ink, pens.shadow, pens.background));
            }
         }
      }

      protected override void clear(int x, int y, int width)
      {
         for (int row = 0; row < glyph_rows(font); row++)
         {
            for (int column = 0; column < width; column++)
            {
               put(x + column, y + row, pens.background);
            }
         }
      }

      private void put(int x, int y, int entry)
      {
         (x, y) = (x + margin, y + margin);

         if (entry != 0 && x >= 0 && x < picture.w && y >= 0 && y < picture.h)
         {
            Rgb color = pens.color(entry);
            picture.set(y * picture.w + x, (color.r, color.g, color.b));
         }
      }
   }
}
