using System.Globalization;
using System.Numerics;
using System.Text;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Scripts;

/// <summary>A source, or the manifest, breaks a rule at a place.</summary>
internal sealed class ScriptError(string message, string file = "", int line = 0, int column = 0) : Exception(message)
{
   public string file { get; } = file;

   public int line { get; } = line;

   public int column { get; } = column;

   /// <summary>The place and the rule.</summary>
   public string full_text => ScriptPlace.text(file, line, column) + ": " + Message;
}

/// <summary>Writes places as the compiler's messages do.</summary>
internal static class ScriptPlace
{
   public static string text(string file, int line, int column)
   {
      string where = file.Length > 0 ? file : "manifest";
      return line != 0 ? $"{where}:{line}:{column}" : where;
   }
}

/// <summary>Kinds of tokens.</summary>
internal enum TokenKind
{
   Text,
   Reference,
   Number,
   Name,
   Symbol,
   End,
}

/// <summary>A token of a source.</summary>
/// <param name="kind">Its kind.</param>
/// <param name="text">Its text; of a quoted one, what it stands for.</param>
/// <param name="line">Its line, from 1.</param>
/// <param name="column">Its column in characters, from 1.</param>
/// <param name="start">Its place in the source.</param>
internal sealed record ScriptToken(TokenKind kind, string text, int line, int column, int start = 0)
{
   /// <summary>What a message calls it.</summary>
   public string shown => JsonText.repr(text.Length > 0 ? text : "end of file");
}

/// <summary>A remark or token as it stands in a source, for coloring it.</summary>
internal readonly record struct RawToken(TokenKind? kind, int start, int length);

/// <summary>Splits a source into tokens.</summary>
internal sealed class ScriptLexer(string text, string file, IReadOnlySet<string> keywords)
{
   private const string SINGLE_SYMBOLS = "{}()[];,:=<>!";
   private const string REFERENCE_MARKS = "_.'-";

   private int position;

   /// <summary>The tokens, the end of the file last.</summary>
   /// <exception cref="ScriptError">A character fits nowhere.</exception>
   public List<ScriptToken> tokens()
   {
      List<ScriptToken> found = [];
      int line = 1;
      int line_start = 0;

      while (position < text.Length)
      {
         int start = position;
         int column = column_of(line_start, start);

         if (next() is not RawToken raw)
         {
            string shown = char.IsSurrogatePair(text, start) ? text.Substring(start, 2) : text[start].ToString();
            throw new ScriptError($"unexpected character {JsonText.repr(shown)}", file, line, column);
         }

         ReadOnlySpan<char> value = text.AsSpan(raw.start, raw.length);

         if (raw.kind is TokenKind kind)
         {
            found.Add(new ScriptToken(kind, meaning(kind, value.ToString(), line, column), line, column, start));
         }

         int newlines = value.Count('\n');

         if (newlines > 0)
         {
            line += newlines;
            line_start = start + value.LastIndexOf('\n') + 1;
         }
      }

      found.Add(new ScriptToken(TokenKind.End, "", line, column_of(line_start, position), position));
      return found;
   }

   /// <summary>The tokens and remarks as they stand, for coloring; what fits nowhere is left out.</summary>
   public IEnumerable<RawToken> raw_tokens()
   {
      while (position < text.Length)
      {
         if (next() is RawToken token)
         {
            yield return token;
         }
         else
         {
            position++;
         }
      }
   }

   private int column_of(int line_start, int place)
   {
      // Characters beyond the 16-bit range count as one.
      int pairs = 0;

      foreach (char c in text.AsSpan(line_start, place - line_start))
      {
         pairs += char.IsLowSurrogate(c) ? 1 : 0;
      }

      return place - line_start - pairs + 1;
   }

   private RawToken? next()
   {
      int start = position;
      (TokenKind? kind, int end) = scan(start);
      position = Math.Max(end, start);
      return end > start ? new RawToken(kind, start, end - start) : null;
   }

   private (TokenKind? kind, int end) scan(int start)
   {
      char c = text[start];

      if (c is ' ' or '\t' or '\r' or '\n')
      {
         return (null, run_end(start, d => d is ' ' or '\t' or '\r' or '\n'));
      }

      if (starts_with(start, "//"))
      {
         return (null, run_end(start, d => d != '\n'));
      }

      if (starts_with(start, "/*") && text.IndexOf("*/", start + 2, StringComparison.Ordinal) is int close and >= 0)
      {
         return (null, close + 2);
      }

      if (c == '"')
      {
         return (TokenKind.Text, text_end(start));
      }

      if (is_word_start(c))
      {
         int end = run_end(start, is_word);
         return reference_end(start, end) is int whole and > 0 ? (TokenKind.Reference, whole) : (TokenKind.Name, end);
      }

      int digits = c == '-' ? start + 1 : start;

      if (digits < text.Length && char.IsAsciiDigit(text[digits]))
      {
         bool is_hex = text[digits] == '0' && digits + 2 < text.Length && text[digits + 1] is ('x' or 'X') &&
                       char.IsAsciiHexDigit(text[digits + 2]);
         return (TokenKind.Number, is_hex ? run_end(digits + 2, char.IsAsciiHexDigit) :
                                      run_end(digits, char.IsAsciiDigit));
      }

      return (TokenKind.Symbol, start + symbol_length(start));
   }

   private int symbol_length(int start)
   {
      if (start + 1 < text.Length)
      {
         string pair = text.Substring(start, 2);

         if (pair is "->" or "==" or "!=" or "<=" or ">=" or "+=" or "-=" or "*=" or "/=" or "%=" or "|=" or "&=" or
             "&&" or "||" or "..")
         {
            return 2;
         }
      }

      return SINGLE_SYMBOLS.Contains(text[start]) ? 1 : 0;
   }

   /// <summary>The end of `space:name`, or 0. A word of the language is neither the space nor the name.</summary>
   private int reference_end(int start, int space_end)
   {
      if (space_end + 1 >= text.Length || text[space_end] != ':' || keywords.Contains(text[start..space_end]))
      {
         return 0;
      }

      int name = space_end + 1;

      if (text[name] == '"')
      {
         int quoted = text_end(name);
         return quoted > name ? quoted : 0;
      }

      if (!is_word(text[name]))
      {
         return 0;
      }

      int end = run_end(name, c => is_word(c) || REFERENCE_MARKS.Contains(c));
      return keywords.Contains(text[name..end]) ? 0 : end;
   }

   /// <summary>The end of a quoted text, or its start when it is not closed.</summary>
   private int text_end(int start)
   {
      for (int i = start + 1; i < text.Length; i++)
      {
         switch (text[i])
         {
            case '"':
               return i + 1;

            case '\\':
               i++;
               break;

            case '\n':
               return start;
         }
      }

      return start;
   }

   private bool starts_with(int start, string mark) => string.CompareOrdinal(text, start, mark, 0, mark.Length) == 0;

   private int run_end(int start, Func<char, bool> belongs)
   {
      int end = start;

      while (end < text.Length && belongs(text[end]))
      {
         end++;
      }

      return end;
   }

   private string meaning(TokenKind kind, string value, int line, int column)
   {
      if (kind == TokenKind.Text)
      {
         return unescaped(value[1..^1], line, column);
      }

      if (kind == TokenKind.Reference && value.EndsWith('"'))
      {
         int mark = value.IndexOf(':');
         return value[..(mark + 1)] + unescaped(value[(mark + 2)..^1], line, column);
      }

      return value;
   }

   private string unescaped(string body, int line, int column)
   {
      StringBuilder found = new();

      for (int i = 0; i < body.Length; i++)
      {
         if (body[i] != '\\')
         {
            found.Append(body[i]);
            continue;
         }

         i++;
         found.Append(body[i] switch
         {
            'n' => '\n',
            '"' or '\\' => body[i],
            _ => throw new ScriptError($"unknown escape \\{whole_character(body, i)} in a string", file, line, column),
         });
      }

      return found.ToString();
   }

   private static string whole_character(string body, int i)
   {
      return char.IsSurrogatePair(body, i) ? body.Substring(i, 2) : body[i].ToString();
   }

   private static bool is_word_start(char c) => char.IsAsciiLetter(c) || c == '_';

   private static bool is_word(char c) => char.IsAsciiLetterOrDigit(c) || c == '_';

   /// <summary>The value of a number token.</summary>
   public static BigInteger number(string text)
   {
      bool is_negative = text.StartsWith('-');
      string body = is_negative ? text[1..] : text;

      // The leading zero keeps a hexadecimal number positive.
      BigInteger value = body.StartsWith("0x", StringComparison.OrdinalIgnoreCase)
         ? BigInteger.Parse("0" + body[2..], NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture)
         : BigInteger.Parse(body, CultureInfo.InvariantCulture);
      return is_negative ? -value : value;
   }
}
