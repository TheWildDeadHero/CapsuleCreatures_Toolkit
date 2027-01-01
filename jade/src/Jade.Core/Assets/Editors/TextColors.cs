using Jade.Core.Assets.Texts;
using Jade.Core.Panels;
using Jade.Core.Text;

namespace Jade.Core.Assets.Editors;

/// <summary>Marks what a game's code page lacks in a text field.</summary>
public static class TextColors
{
   /// <summary>The characters of a text the page has no code for.</summary>
   public static IReadOnlyList<TextSpan> unmapped(CodePage page, string text)
   {
      List<TextSpan> spans = [];
      int start = 0;

      foreach (string line in text.Split('\n'))
      {
         if (line.IsNormalized())
         {
            int at = start;

            foreach ((string part, int[]? codes) in PageText.pieces(page, line))
            {
               if (codes is null)
               {
                  spans.Add(new TextSpan(at, part.Length, SpanKind.Error));
               }

               at += part.Length;
            }
         }
         else
         {
            // Typed combining marks move the places: each character that does not encode is marked.
            string bad = string.Concat(PageText.unmapped(page, line));
            spans.AddRange(Enumerable.Range(0, line.Length).Where(i => bad.Contains(line[i]))
                                     .Select(i => new TextSpan(start + i, 1, SpanKind.Error)));
         }

         start += line.Length + 1;
      }

      return spans;
   }
}
