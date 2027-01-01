using Jade.Core.Compilers.Scripts;
using Jade.Core.Panels;

namespace Jade.Core.Scripts;

/// <summary>The colors of a script source.</summary>
/// <param name="keywords">The words of the language (<see cref="ScriptWords.keywords"/>).</param>
internal sealed class ScriptColors(IReadOnlyCollection<string> keywords)
{
   private static readonly HashSet<string> type_words =
      ["u8", "u16", "u32", "permanent", "daily", "area", "map", "session", "yes", "no", "true", "false"];

   private readonly HashSet<string> words = [.. keywords];

   /// <summary>The colored parts of a source, with its problems underlined.</summary>
   /// <param name="text">The source.</param>
   /// <param name="problems">What the check says of it.</param>
   public List<TextSpan> spans(string text, IEnumerable<ScriptMessage> problems)
   {
      List<TextSpan> found = [];
      int end = 0;

      foreach (RawToken token in new ScriptLexer(text, "", words).raw_tokens())
      {
         if (is_open_comment(text, end, token.start))
         {
            break;
         }

         end = token.start + token.length;

         if (kind_of(text, token) is SpanKind kind)
         {
            found.Add(new TextSpan(token.start, token.length, kind));
         }
      }

      if (is_open_comment(text, end, text.Length))
      {
         found.Add(new TextSpan(end, text.Length - end, SpanKind.Comment));
      }

      found.AddRange(problems.Select(problem => span_of(text, problem)).OfType<TextSpan>());
      return found;
   }

   /// <summary>Where a line and column of a source are, or null when it has no such line.</summary>
   /// <param name="text">The source.</param>
   /// <param name="line">The line, from 1.</param>
   /// <param name="column">The column, from 1.</param>
   public static int? place_of(string text, int line, int column)
   {
      int start = 0;

      for (int i = 1; i < line; i++)
      {
         start = text.IndexOf('\n', start) + 1;

         if (start == 0)
         {
            return null;
         }
      }

      return Math.Min(start + Math.Max(column - 1, 0), line_end(text, start));
   }

   /// <summary>The word at a place of a text: where it starts and how long it is.</summary>
   /// <param name="text">The text.</param>
   /// <param name="place">The place.</param>
   public static (int start, int length) word_at(string text, int place)
   {
      int start = Math.Clamp(place, 0, text.Length);
      int end = start;

      while (start > 0 && is_word(text[start - 1]))
      {
         start--;
      }

      while (end < text.Length && is_word(text[end]))
      {
         end++;
      }

      return (start, end - start);
   }

   private static bool is_word(char c) => char.IsLetterOrDigit(c) || c == '_';

   private static int line_end(string text, int start) =>
      text.IndexOf('\n', start) is int end and >= 0 ? end : text.Length;

   private static bool is_open_comment(string text, int start, int end)
   {
      return end > start && string.CompareOrdinal(text, start, "/*", 0, 2) == 0;
   }

   private static TextSpan? span_of(string text, ScriptMessage problem)
   {
      if (problem.line < 1 || place_of(text, problem.line, problem.column) is not int start)
      {
         return null;
      }

      int length = word_at(text, start) is (int first, int whole) && first + whole > start ? first + whole - start : 0;
      length = length > 0 ? length : line_end(text, start) - start;
      return length > 0 ? new TextSpan(start, length, SpanKind.Error) : null;
   }

   private SpanKind? kind_of(string text, RawToken token)
   {
      return token.kind switch
      {
         null when text[token.start] == '/' => SpanKind.Comment,
         TokenKind.Text => SpanKind.Text,
         TokenKind.Number => SpanKind.Number,
         TokenKind.Reference => SpanKind.Name,
         TokenKind.Name when type_words.Contains(text.Substring(token.start, token.length)) => SpanKind.Command,
         TokenKind.Name when words.Contains(text.Substring(token.start, token.length)) => SpanKind.Keyword,
         _ => null,
      };
   }
}
