using System.Text;
using System.Text.RegularExpressions;

namespace Jade.Core.Builds;

/// <summary>Command lines as a person types them in a shell.</summary>
internal static partial class CommandText
{
   /// <summary>A command as one line; words with spaces and signs are quoted.</summary>
   public static string join(IEnumerable<string> words)
   {
      return string.Join(' ', words.Select(word => word.Length > 0 && !unsafe_sign().IsMatch(word)
                                             ? word
                                             : $"'{word.Replace("'", "'\"'\"'")}'"));
   }

   /// <summary>The words of a line. Quotes keep spaces in a word; a backslash takes the next sign as it is.</summary>
   public static List<string> split(string line)
   {
      List<string> words = [];
      StringBuilder? word = null;
      char quote = '\0';

      for (int i = 0; i < line.Length; i++)
      {
         char c = line[i];

         if (quote == '\0' && char.IsWhiteSpace(c))
         {
            if (word is not null)
            {
               words.Add(word.ToString());
               word = null;
            }

            continue;
         }

         word ??= new StringBuilder();

         if (c == quote)
         {
            quote = '\0';
         }
         else if (quote == '\0' && c is '"' or '\'' && quote == '\0')
         {
            quote = c;
         }
         else if (c == '\\' && quote != '\'' && i + 1 < line.Length &&
                  (quote == '\0' || line[i + 1] is '"' or '\\'))
         {
            word.Append(line[++i]);
         }
         else
         {
            word.Append(c);
         }
      }

      if (word is not null)
      {
         words.Add(word.ToString());
      }

      return words;
   }

   [GeneratedRegex(@"[^\w@%+=:,./-]", RegexOptions.ECMAScript)]
   private static partial Regex unsafe_sign();
}
