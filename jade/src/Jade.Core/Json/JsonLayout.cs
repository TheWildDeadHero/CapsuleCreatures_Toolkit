using System.Text;

namespace Jade.Core.Json;

/// <summary>
/// The layout Python's json module writes a file in. A file a tool wrote this way (text tables, fonts) keeps it, so an
/// edit changes only the lines it touches.
/// </summary>
/// <param name="indent">Spaces per level, or null for everything on one line.</param>
/// <param name="ascii_only">Whether characters beyond ASCII are written as escapes.</param>
public sealed record JsonLayout(int? indent, bool ascii_only)
{
   private const char LAST_ASCII = '\x7f';

   private static readonly int?[] tried_indents = [1, 2, 3, 4, null];

   /// <summary>The layout a text was written in, or null when it is none of Python's own.</summary>
   /// <param name="text">The file's text.</param>
   /// <param name="value">What it holds.</param>
   public static JsonLayout? detect(string text, object? value)
   {
      return tried_indents.SelectMany(indent => new[] { new JsonLayout(indent, false), new JsonLayout(indent, true) })
                          .FirstOrDefault(layout => layout.format(value) + "\n" == text);
   }

   /// <summary>Formats a value (no trailing newline).</summary>
   public string format(object? value)
   {
      StringBuilder text = new();
      write(text, value, 0);
      return ascii_only ? escaped(text.ToString()) : text.ToString();
   }

   private static string escaped(string text)
   {
      StringBuilder shown = new();

      foreach (char c in text)
      {
         // The delete character is the last one in ASCII, and Python leaves it alone.
         shown.Append(c > LAST_ASCII ? $"\\u{(int)c:x4}" : c.ToString());
      }

      return shown.ToString();
   }

   private void write(StringBuilder text, object? value, int level)
   {
      switch (value)
      {
         case JsonObject { Count: > 0 } entries:
            write_all(text, entries, level, '{', '}', entry =>
            {
               JsonText.write_string(text, entry.Key);
               text.Append(": ");
               write(text, entry.Value, level + 1);
            });
            break;

         case JsonArray { Count: > 0 } list:
            write_all(text, list, level, '[', ']', entry => write(text, entry, level + 1));
            break;

         default:
            text.Append(JsonText.format_flat(value));
            break;
      }
   }

   private void write_all<T>(StringBuilder text, IEnumerable<T> entries, int level, char open, char close,
                             Action<T> write_entry)
   {
      text.Append(open);
      bool first = true;

      foreach (T entry in entries)
      {
         // On one line Python puts a space after the comma, on several none.
         text.Append(first ? "" : indent is null ? ", " : ",");
         first = false;
         start_line(text, level + 1);
         write_entry(entry);
      }

      start_line(text, level);
      text.Append(close);
   }

   private void start_line(StringBuilder text, int level)
   {
      if (indent is int spaces)
      {
         text.Append('\n').Append(' ', spaces * level);
      }
   }
}
