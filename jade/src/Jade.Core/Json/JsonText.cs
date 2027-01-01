using System.Globalization;
using System.Numerics;
using System.Text;
using System.Text.Json;

namespace Jade.Core.Json;

/// <summary>
/// Reads and writes manifest files in the Python editor's layout: any object or array that fits on one line stays on
/// one line, the rest is indented. A file saved by either editor is byte for byte the same.
/// </summary>
public static class JsonText
{
   /// <summary>Lines longer than this (in characters) are broken up.</summary>
   public const int LINE_WIDTH = 110;

   /// <summary>Indent per level.</summary>
   public const string INDENT = "  ";

   /// <summary>Deepest nesting read (the reader refuses more, so a damaged file cannot exhaust the stack).</summary>
   private const int MAX_DEPTH = 256;

   /// <summary>Characters below this are written as escapes.</summary>
   private const char FIRST_PRINTABLE = ' ';

   /// <summary>Decimal exponents outside these are written in scientific form, as Python does.</summary>
   private const int MIN_PLAIN_EXPONENT = -4;

   /// <summary>First decimal exponent written in scientific form.</summary>
   private const int MAX_PLAIN_EXPONENT = 16;

   /// <summary>UTF-8 without a byte order mark.</summary>
   private static readonly UTF8Encoding utf8 = new(false, true);

   // -- reading ---------------------------------------------------------------------------------------------------

   /// <summary>Parses JSON text.</summary>
   /// <exception cref="JsonException">The text is not JSON.</exception>
   public static object? parse(string text)
   {
      JsonReaderOptions options = new() { MaxDepth = MAX_DEPTH };
      Utf8JsonReader reader = new(utf8.GetBytes(text), options);
      reader.Read();
      object? value = read_value(ref reader);

      // A second value after the first one is an error the reader reports here.
      reader.Read();
      return value;
   }

   /// <summary>Reads a manifest file, which must hold an object.</summary>
   public static JsonObject load(string path)
   {
      return parse(File.ReadAllText(path, utf8)) as JsonObject ??
             throw new JsonException($"{path}: expected an object");
   }

   private static object? read_value(ref Utf8JsonReader reader)
   {
      switch (reader.TokenType)
      {
         case JsonTokenType.StartObject:
            JsonObject found = [];

            while (reader.Read() && reader.TokenType != JsonTokenType.EndObject)
            {
               string key = reader.GetString()!;
               reader.Read();
               found[key] = read_value(ref reader);
            }

            return found;

         case JsonTokenType.StartArray:
            JsonArray list = [];

            while (reader.Read() && reader.TokenType != JsonTokenType.EndArray)
            {
               list.Add(read_value(ref reader));
            }

            return list;

         case JsonTokenType.String:
            return reader.GetString();

         case JsonTokenType.Number:
            return read_number(utf8.GetString(reader.ValueSpan));

         case JsonTokenType.True:
            return true;

         case JsonTokenType.False:
            return false;

         default:
            return null;
      }
   }

   private static object read_number(string token)
   {
      // A fraction or an exponent makes a decimal; anything else is a whole number of any size.
      if (token.AsSpan().IndexOfAny('.', 'e', 'E') >= 0)
      {
         return double.Parse(token, NumberStyles.Float, CultureInfo.InvariantCulture);
      }

      // Without the cast both sides would become a BigInteger.
      return long.TryParse(token, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out long small)
         ? (object)small
         : BigInteger.Parse(token, CultureInfo.InvariantCulture);
   }

   // -- writing ---------------------------------------------------------------------------------------------------

   /// <summary>Formats a value in the compact layout (no trailing newline).</summary>
   public static string format(object? value)
   {
      StringBuilder text = new();
      write_layout(text, value, 0);
      return text.ToString();
   }

   /// <summary>Formats a value on one line.</summary>
   public static string format_flat(object? value)
   {
      StringBuilder text = new();
      write_flat(text, value);
      return text.ToString();
   }

   /// <summary>
   /// Writes a manifest file through a temporary one, so a failed write never leaves half a manifest behind.
   /// Missing folders are created. Lines end with LF on every system, as the repositories store them.
   /// </summary>
   /// <param name="path">The file.</param>
   /// <param name="value">What it holds.</param>
   /// <param name="layout">The layout of a file another tool wrote, or null for the compact one.</param>
   public static void save(string path, object? value, JsonLayout? layout = null)
   {
      Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
      string temporary = path + ".tmp";
      File.WriteAllText(temporary, (layout?.format(value) ?? format(value)) + "\n", utf8);
      File.Move(temporary, path, true);
   }

   private static void write_layout(StringBuilder text, object? value, int level)
   {
      string flat = format_flat(value);
      bool container = value is JsonObject or JsonArray;

      if (!container || character_count(flat) + INDENT.Length * level <= LINE_WIDTH)
      {
         text.Append(flat);
         return;
      }

      bool is_object = value is JsonObject;
      text.Append(is_object ? "{\n" : "[\n");
      bool first = true;

      void start_entry()
      {
         if (!first)
         {
            text.Append(",\n");
         }

         first = false;
         indent(text, level + 1);
      }

      if (value is JsonObject entries)
      {
         foreach ((string key, object? entry) in entries)
         {
            start_entry();
            write_string(text, key);
            text.Append(": ");
            write_layout(text, entry, level + 1);
         }
      }
      else
      {
         foreach (object? entry in (JsonArray)value!)
         {
            start_entry();
            write_layout(text, entry, level + 1);
         }
      }

      text.Append('\n');
      indent(text, level);
      text.Append(is_object ? '}' : ']');
   }

   private static void indent(StringBuilder text, int level)
   {
      for (int i = 0; i < level; i++)
      {
         text.Append(INDENT);
      }
   }

   /// <summary>Characters as Python counts them: a surrogate pair is one.</summary>
   private static int character_count(string text) => text.Length - text.Count(char.IsLowSurrogate);

   private static void write_flat(StringBuilder text, object? value)
   {
      bool first = true;

      switch (value)
      {
         case JsonObject entries:
            text.Append('{');

            foreach ((string key, object? entry) in entries)
            {
               text.Append(first ? "" : ", ");
               first = false;
               write_string(text, key);
               text.Append(": ");
               write_flat(text, entry);
            }

            text.Append('}');
            break;

         case JsonArray list:
            text.Append('[');

            foreach (object? entry in list)
            {
               text.Append(first ? "" : ", ");
               first = false;
               write_flat(text, entry);
            }

            text.Append(']');
            break;

         case string words:
            write_string(text, words);
            break;

         case bool flag:
            text.Append(flag ? "true" : "false");
            break;

         case null:
            text.Append("null");
            break;

         default:
            text.Append(number_text(value));
            break;
      }
   }

   internal static void write_string(StringBuilder text, string value)
   {
      text.Append('"');

      foreach (char c in value)
      {
         text.Append(c switch
         {
            '"' => "\\\"",
            '\\' => @"\\",
            '\n' => "\\n",
            '\r' => "\\r",
            '\t' => "\\t",
            '\f' => "\\f",
            '\b' => "\\b",
            < FIRST_PRINTABLE => $"\\u{(int)c:x4}",
            _ => c.ToString(),
         });
      }

      text.Append('"');
   }

   /// <summary>A number as Python writes it (the shortest text that reads back the same).</summary>
   public static string number_text(object value)
   {
      if (value is not double number)
      {
         return Convert.ToString(value, CultureInfo.InvariantCulture)!;
      }

      if (number == 0)
      {
         return double.IsNegative(number) ? "-0.0" : "0.0";
      }

      // The shortest digits that read back the same, laid out again by Python's rules.
      string shortest = Math.Abs(number).ToString("R", CultureInfo.InvariantCulture);
      string sign = number < 0 ? "-" : "";
      int mark = shortest.IndexOf('E');
      int scale = mark < 0 ? 0 : int.Parse(shortest.AsSpan(mark + 1), NumberStyles.AllowLeadingSign,
                                           CultureInfo.InvariantCulture);
      string mantissa = mark < 0 ? shortest : shortest[..mark];
      int point = mantissa.Contains('.') ? mantissa.IndexOf('.') : mantissa.Length;
      string all_digits = mantissa.Replace(".", "");
      string significant = all_digits.TrimStart('0');

      // The decimal exponent of the first digit that is not zero.
      int exponent = scale + point - 1 - (all_digits.Length - significant.Length);
      string digits = significant.TrimEnd('0');

      if (exponent is < MIN_PLAIN_EXPONENT or >= MAX_PLAIN_EXPONENT)
      {
         string fraction = digits.Length > 1 ? "." + digits[1..] : "";
         return $"{sign}{digits[0]}{fraction}e{(exponent < 0 ? '-' : '+')}{Math.Abs(exponent):00}";
      }

      if (exponent < 0)
      {
         return sign + "0." + new string('0', -exponent - 1) + digits;
      }

      string whole = digits.PadRight(exponent + 1, '0');
      string rest = whole[(exponent + 1)..];
      return sign + whole[..(exponent + 1)] + "." + (rest.Length > 0 ? rest : "0");
   }

   /// <summary>
   /// A value as Python's repr() shows it. The compilers' messages quote values this way, so both editors report a
   /// broken manifest in the same words.
   /// </summary>
   public static string repr(object? value)
   {
      return value switch
      {
         null => "None",
         bool flag => flag ? "True" : "False",
         string text => repr_string(text),
         JsonArray list => "[" + string.Join(", ", list.Select(repr)) + "]",
         JsonObject entries => "{" + string.Join(", ", entries.Select(e => $"{repr(e.Key)}: {repr(e.Value)}")) + "}",
         _ => number_text(value),
      };
   }

   private static string repr_string(string text)
   {
      char quote = text.Contains('\'') && !text.Contains('"') ? '"' : '\'';
      StringBuilder shown = new();
      shown.Append(quote);

      foreach (char c in text)
      {
         shown.Append(c switch
         {
            '\\' => @"\\",
            '\n' => "\\n",
            '\r' => "\\r",
            '\t' => "\\t",
            _ when c == quote => "\\" + c,
            < FIRST_PRINTABLE => $"\\x{(int)c:x2}",
            _ => c.ToString(),
         });
      }

      return shown.Append(quote).ToString();
   }
}
