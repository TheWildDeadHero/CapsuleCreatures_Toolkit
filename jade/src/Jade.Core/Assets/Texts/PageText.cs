using System.Text;
using Jade.Core.Text;

namespace Jade.Core.Assets.Texts;

/// <summary>Finds what a code page has for the characters of a text.</summary>
public static class PageText
{
   /// <summary>A text in the parts the page maps: each with its codes, or null when the page lacks it.</summary>
   public static List<(string text, int[]? codes)> pieces(CodePage page, string text)
   {
      string normal = text.Normalize(NormalizationForm.FormC);
      int longest = page.table.Keys.Max(key => key.Length);
      List<(string, int[]?)> found = [];

      for (int i = 0; i < normal.Length;)
      {
         (string part, int[]? codes) = piece(page, normal, i, longest);
         found.Add((part, codes));
         i += part.Length;
      }

      return found;
   }

   /// <summary>The codes of one line, null for each character the page lacks.</summary>
   public static List<int?> cells(CodePage page, string line)
   {
      return pieces(page, line).SelectMany(piece => piece.codes?.Select(c => (int?)c) ?? [null]).ToList();
   }

   /// <summary>The characters of a text the page lacks, each once.</summary>
   public static List<string> unmapped(CodePage page, string text)
   {
      return text.Split('\n').SelectMany(line => pieces(page, line)).Where(piece => piece.codes is null)
                 .Select(piece => piece.text).Distinct().ToList();
   }

   private static (string, int[]?) piece(CodePage page, string text, int at, int longest)
   {
      for (int length = Math.Min(longest, text.Length - at); length > 0; length--)
      {
         if (page.table.TryGetValue(text.Substring(at, length), out int[]? codes))
         {
            return (text.Substring(at, length), codes);
         }
      }

      int end = at + (char.IsHighSurrogate(text[at]) && at + 1 < text.Length ? 1 : 0) + 1;

      while (end < text.Length && PythonText.is_combining(text, end))
      {
         end += char.IsHighSurrogate(text[end]) ? 1 : 0;
         end++;
      }

      return (text[at..Math.Min(end, text.Length)], null);
   }
}
