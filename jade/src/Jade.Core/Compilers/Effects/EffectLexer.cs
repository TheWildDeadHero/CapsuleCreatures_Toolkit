using System.Numerics;
using System.Text;
using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Effects;

/// <summary>What a token is.</summary>
internal enum EffectTokenKind
{
   Comment, Text, Decimal, Number, Name, Symbol, End,
}

/// <summary>A token of effect source.</summary>
/// <param name="kind">What it is.</param>
/// <param name="text">Its text; of a string the contents, of a comment the text after its sign.</param>
/// <param name="line">Its line, counted from 1.</param>
/// <param name="column">Its column, counted from 1.</param>
/// <param name="trailing">Whether a comment stands behind something on its line.</param>
internal sealed record EffectToken(EffectTokenKind kind, string text, int line, int column, bool trailing = false);

/// <summary>Splits effect source into tokens.</summary>
internal static partial class EffectLexer
{
   private static readonly IReadOnlyList<EffectTokenKind> kinds =
   [
      EffectTokenKind.Comment, EffectTokenKind.Text, EffectTokenKind.Decimal, EffectTokenKind.Number,
      EffectTokenKind.Name, EffectTokenKind.Symbol,
   ];

   /// <summary>The tokens of a source, with one for its end.</summary>
   public static List<EffectToken> tokens_of(string text, string file)
   {
      List<EffectToken> tokens = [];
      int at = 0;
      int line = 1;
      int line_start = 0;
      int last_line = 0;

      while (at < text.Length)
      {
         Match match = token().Match(text, at);
         int column = Columns.count(text, line_start, at) + 1;

         if (!match.Success)
         {
            throw new EffectError($"unexpected character {JsonText.repr(character(text, at))}", file, line, column);
         }

         foreach (EffectTokenKind kind in kinds.Where(kind => match.Groups[kind.ToString()].Success))
         {
            tokens.Add(token_of(kind, match.Value, file, line, column, last_line == line));
            last_line = kind == EffectTokenKind.Comment ? last_line : line;
         }

         int newlines = match.Value.Count(c => c == '\n');

         if (newlines > 0)
         {
            line += newlines;
            line_start = at + match.Value.LastIndexOf('\n') + 1;
         }

         at += match.Length;
      }

      tokens.Add(new EffectToken(EffectTokenKind.End, "", line, Columns.count(text, line_start, at) + 1));
      return tokens;
   }

   /// <summary>The number a token stands for, as the syntax tree holds it.</summary>
   public static object number_of(string text)
   {
      BigInteger value = text.StartsWith("0x", StringComparison.OrdinalIgnoreCase)
         ? BigInteger.Parse("0" + text[2..], System.Globalization.NumberStyles.HexNumber)
         : BigInteger.Parse(text);
      return EffectNumbers.value(value);
   }

   private static EffectToken token_of(EffectTokenKind kind, string value, string file, int line, int column,
                                       bool trailing)
   {
      return kind switch
      {
         EffectTokenKind.Comment => new EffectToken(kind, comment(value), line, column, trailing),
         EffectTokenKind.Text => new EffectToken(kind, unescape(value[1..^1], file, line, column), line, column),
         _ => new EffectToken(kind, value, line, column),
      };
   }

   private static string comment(string value)
   {
      return (value.Length > 1 && value[1] == ' ' ? value[2..] : value[1..]).TrimEnd();
   }

   private static string unescape(string body, string file, int line, int column)
   {
      StringBuilder text = new();

      for (int i = 0; i < body.Length; i++)
      {
         if (body[i] != '\\')
         {
            text.Append(body[i]);
            continue;
         }

         i++;
         text.Append(body[i] switch
         {
            'n' => '\n',
            '"' or '\\' => body[i],
            _ => throw new EffectError($"unknown escape \\{character(body, i)} in a string", file, line, column),
         });
      }

      return text.ToString();
   }

   private static string character(string text, int at)
   {
      return char.IsHighSurrogate(text[at]) && at + 1 < text.Length ? text.Substring(at, 2) : text[at].ToString();
   }

   [GeneratedRegex("""
                   \G(?:[ \t\r\n]+|(?<Comment>\#[^\n]*)|(?<Text>"(?:[^"\\\n]|\\.)*")|(?<Decimal>[0-9]+\.[0-9]+)|
                   (?<Number>0[xX][0-9A-Fa-f]+|[0-9]+)|(?<Name>[A-Za-z_][A-Za-z0-9_]*)|
                   (?<Symbol><<|>>|==|!=|<=|>=|\+=|-=|[{}()\[\];,.=<>+\-*/%]))
                   """, RegexOptions.IgnorePatternWhitespace | RegexOptions.CultureInvariant)]
   private static partial Regex token();

   /// <summary>Counts columns in whole characters.</summary>
   private static class Columns
   {
      public static int count(string text, int from, int to)
      {
         int columns = 0;

         for (int i = from; i < to; i++)
         {
            columns += char.IsLowSurrogate(text[i]) ? 0 : 1;
         }

         return columns;
      }
   }
}
