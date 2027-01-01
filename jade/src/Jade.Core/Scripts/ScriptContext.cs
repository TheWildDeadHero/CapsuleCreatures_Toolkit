namespace Jade.Core.Scripts;

/// <summary>Where in a script source a cursor is.</summary>
internal enum ScriptPlaceKind
{
   /// <summary>Outside of any block.</summary>
   Top,

   /// <summary>In a script.</summary>
   Script,

   /// <summary>In the steps of a move route.</summary>
   Route,

   /// <summary>In a map's table of scripts.</summary>
   MapScripts,

   /// <summary>In the list of a mart.</summary>
   Mart,
}

/// <summary>What stands before the cursor in a script source.</summary>
/// <param name="kind">The block the cursor is in.</param>
/// <param name="words">The words of the statement before the one that is typed.</param>
/// <param name="partial">The part of a word that is typed already.</param>
internal sealed record ScriptContext(ScriptPlaceKind kind, IReadOnlyList<string> words, string partial)
{
   private const int ESCAPE_LENGTH = 2;
   private static readonly HashSet<string> pairs = ["->", "==", "!=", "<=", ">=", "&&", "||", "+=", "-="];

   /// <summary>Finds out where the end of a text is.</summary>
   /// <param name="text">The source up to the cursor.</param>
   public static ScriptContext at_end(string text)
   {
      Stack<ScriptPlaceKind> blocks = [];
      List<string> words = [];
      int i = 0;

      while (i < text.Length)
      {
         char c = text[i];

         if (string.CompareOrdinal(text, i, "//", 0, 2) == 0)
         {
            i = after(text, "\n", i, false);
         }
         else if (string.CompareOrdinal(text, i, "/*", 0, 2) == 0)
         {
            i = after(text, "*/", i + 2, true);
         }
         else if (c == '"')
         {
            i = after_text(text, i);
            words.Add("\"\"");
         }
         else if (is_word(c))
         {
            int start = i;

            // A word ends where the ones the language has do; what starts with another letter is taken whole.
            Func<char, bool> belongs = char.IsAsciiLetter(c) || c == '_' ? is_ascii_word : is_word;

            while (i < text.Length && belongs(text[i]))
            {
               i++;
            }

            words.Add(text[start..i]);
         }
         else if (c is '{' or '}' or ';')
         {
            enter_or_leave(c, blocks, words);
            words.Clear();
            i++;
         }
         else if (char.IsWhiteSpace(c))
         {
            i++;
         }
         else
         {
            string mark = i + 1 < text.Length && pairs.Contains(text.Substring(i, 2)) ? text.Substring(i, 2)
               : c.ToString();
            words.Add(mark);
            i += mark.Length;
         }
      }

      string partial = "";

      if (words.Count > 0 && text.Length > 0 && is_word(text[^1]) && is_name(words[^1]))
      {
         partial = words[^1];
         words.RemoveAt(words.Count - 1);
      }

      return new ScriptContext(blocks.TryPeek(out ScriptPlaceKind inner) ? inner : ScriptPlaceKind.Top, words, partial);
   }

   /// <summary>Whether a text is one word a script may use as a name.</summary>
   /// <param name="word">The text.</param>
   public static bool is_name(string word)
   {
      return word.Length > 0 && !char.IsAsciiDigit(word[0]) && word.All(is_ascii_word);
   }

   private static bool is_ascii_word(char c) => char.IsAsciiLetterOrDigit(c) || c == '_';

   private static bool is_word(char c) => char.IsLetterOrDigit(c) || c == '_';

   private static void enter_or_leave(char mark, Stack<ScriptPlaceKind> blocks, List<string> words)
   {
      switch (mark)
      {
         case '{':
            blocks.Push(block_kind(blocks.TryPeek(out ScriptPlaceKind outer) ? outer : ScriptPlaceKind.Top,
                                   words.FirstOrDefault() ?? ""));
            break;

         case '}':
            blocks.TryPop(out _);
            break;
      }
   }

   private static ScriptPlaceKind block_kind(ScriptPlaceKind outer, string first)
   {
      return (outer, first) switch
      {
         (_, "route") or (ScriptPlaceKind.Top, "movement") => ScriptPlaceKind.Route,
         (ScriptPlaceKind.Top, "map_scripts") => ScriptPlaceKind.MapScripts,
         (ScriptPlaceKind.Top, "mart") => ScriptPlaceKind.Mart,
         (ScriptPlaceKind.Top, "script") => ScriptPlaceKind.Script,
         _ => outer,
      };
   }

   private static int after(string text, string mark, int from, bool is_inclusive)
   {
      int end = text.IndexOf(mark, from, StringComparison.Ordinal);
      return end < 0 ? text.Length : is_inclusive ? end + mark.Length : end;
   }

   private static int after_text(string text, int start)
   {
      int i = start + 1;

      while (i < text.Length && text[i] != '"')
      {
         i += text[i] == '\\' ? ESCAPE_LENGTH : 1;
      }

      return i + 1;
   }
}
