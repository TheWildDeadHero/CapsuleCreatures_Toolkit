using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Text;

namespace Jade.Core.Assets.Tables;

/// <summary>A text in a box without a frame: what the box shows each time the text waits, and at its end.</summary>
internal static class BoxScreens
{
   private const int MARGIN = 4;

   private static readonly IReadOnlyList<string> kept_controls =
      ["color", "highlight", "shadow", "colors", "min_spacing"];

   /// <summary>The codes on show at each wait, as lines.</summary>
   /// <param name="codes">The text.</param>
   /// <param name="lines">The box's lines.</param>
   /// <param name="placeholders">What stands for placeholders.</param>
   public static List<List<int>> of(IReadOnlyList<int> codes, int lines,
                                    IReadOnlyDictionary<int, IReadOnlyList<int>> placeholders)
   {
      Box box = new(Math.Max(1, lines));

      for (int i = 0; i < codes.Count && codes[i] != TextCodes.END; i += TableTextCompiler.length_at(codes, i))
      {
         switch (codes[i])
         {
            case TextCodes.NEWLINE:
               box.next_line();
               break;

            case TextCodes.PAGE_BREAK:
               box.keep();
               box.clear();
               break;

            case TextCodes.PROMPT:
               box.keep();
               break;

            case TextCodes.PLACEHOLDER when i + 1 < codes.Count:
               box.add(placeholders.GetValueOrDefault(codes[i + 1]) ?? [], false);
               break;

            case TextCodes.CONTROL when i + 1 < codes.Count:
               control(box, codes.Skip(i).Take(TextCodes.control_length(codes, i)).ToList());
               break;

            default:
               box.add([codes[i]], false);
               break;
         }
      }

      box.keep();
      return box.screens;
   }

   /// <summary>Draws one of the screens.</summary>
   /// <param name="font">The font.</param>
   /// <param name="screen">The codes of the screen.</param>
   /// <param name="width">The box's width in pixels.</param>
   /// <param name="lines">The box's lines.</param>
   public static PixelImage draw(CompiledFont font, IReadOnlyList<int> screen, int width, int lines)
   {
      TextPens pens = TextPens.preview();
      PixelImage text = TextPicture.render(font, screen, pens, MARGIN);
      PixelImage picture = new(Math.Max(width, 1) + MARGIN + MARGIN, (lines * font.line_height) + MARGIN + MARGIN);
      Rgb back = pens.color(pens.background);

      for (int y = 0; y < picture.h; y++)
      {
         for (int x = 0; x < picture.w; x++)
         {
            int from = ((y * text.w) + x) * PixelImage.RGBA_BYTES;
            bool is_text = x < text.w && y < text.h;
            picture.set((y * picture.w) + x, is_text
                           ? (text.rgba[from], text.rgba[from + PixelImage.GREEN], text.rgba[from + PixelImage.BLUE])
                           : (back.r, back.g, back.b));
         }
      }

      return picture;
   }

   private static void control(Box box, List<int> escape)
   {
      string? name = TextCodes.CONTROLS.Where(known => known.Value.code == escape[1]).Select(known => known.Key)
                              .FirstOrDefault();

      switch (name)
      {
         case "fill":
            box.clear();
            break;

         case "scroll":
            box.keep();
            box.next_line();
            break;

         case "wait_button":
            box.keep();
            break;

         default:
            box.add(escape, name is not null && kept_controls.Contains(name));
            break;
      }
   }

   private sealed class Box(int height)
   {
      private readonly List<List<(IReadOnlyList<int> codes, bool stays)>> shown = [[]];

      public List<List<int>> screens { get; } = [];

      public void add(IReadOnlyList<int> codes, bool stays) => shown[^1].Add((codes, stays));

      public void keep()
      {
         List<int> screen = [];

         for (int i = 0; i < shown.Count; i++)
         {
            screen.AddRange([.. i > 0 ? [TextCodes.NEWLINE] : Array.Empty<int>(),
                             .. shown[i].SelectMany(part => part.codes)]);
         }

         screens.Add(screen);
      }

      public void next_line()
      {
         if (shown.Count == height)
         {
            // What scrolls away was there first; its colors still hold.
            keep();
            var kept = shown[0].Where(part => part.stays).ToList();
            shown.RemoveAt(0);

            if (shown.Count == 0)
            {
               shown.Add(kept);
               return;
            }

            shown[0].InsertRange(0, kept);
         }

         shown.Add([]);
      }

      public void clear()
      {
         var kept = shown.SelectMany(line => line).Where(part => part.stays).ToList();
         shown.Clear();
         shown.Add(kept);
      }
   }
}
