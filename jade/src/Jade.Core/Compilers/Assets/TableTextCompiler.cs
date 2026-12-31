using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Assets;

/// <summary>Encodes the texts of text tables, breaks their lines and checks that they fit their box.</summary>
public static class TableTextCompiler
{
   private const int DEFAULT_LINES = 2;

   /// <summary>Encodes texts.</summary>
   /// <param name="texts">The texts of the build's language.</param>
   /// <param name="page">The game's code page.</param>
   /// <param name="field">The game's placeholders, or null.</param>
   /// <param name="fit">Gets what does not fit.</param>
   /// <param name="files">Collects the files read, or null.</param>
   public static List<(string key, List<int> codes)> compile(IReadOnlyList<TableText> texts, CodePage page,
                                                             FieldText? field, FitReport fit,
                                                             ICollection<string>? files)
   {
      Dictionary<string, CompiledFont> fonts = [];
      List<(string, List<int>)> compiled = [];

      foreach (TableText text in texts)
      {
         string where = $"{text.table}: {text.key}";
         List<int> codes = encode(text.text, where, page, field);

         if (text.box is JsonObject box && text.font is string name)
         {
            string path = text.fonts[name];

            if (!fonts.TryGetValue(path, out CompiledFont? font))
            {
               fonts[path] = font = AssetInput.at(where, () => FontCompiler.compile(path, page));
               files?.Add(path);
            }

            check_glyphs(codes, font, name, page, where);
            codes = fitted(codes, text, box, font, field, fit, where);
         }

         compiled.Add((text.key, codes));
      }

      return compiled;
   }

   /// <summary>A text's codes: a field text when the game declares placeholders, else with plain braces.</summary>
   public static List<int> encode(object? text, string where, CodePage page, FieldText? field)
   {
      return field is not null ? field.encode(text, where) : page.encode(text, where, new TextRules { markup = false });
   }

   /// <summary>Each line's width in pixels, and whether it holds placeholders that were not measured.</summary>
   public static List<(int width, bool is_open)> measure(IReadOnlyList<int> codes, CompiledFont font, FieldText? field)
   {
      int scroll = TextCodes.CONTROLS["scroll"].code;
      List<(int, bool)> lines = [];
      (int width, bool is_open) = (0, false);

      for (int i = 0; i < codes.Count && codes[i] != TextCodes.END;)
      {
         int code = codes[i];
         bool is_scroll = code == TextCodes.CONTROL && i + 1 < codes.Count && codes[i + 1] == scroll;

         if (code is TextCodes.NEWLINE or TextCodes.PAGE_BREAK or TextCodes.PROMPT || is_scroll)
         {
            lines.Add((width, is_open));
            (width, is_open) = (0, false);
         }
         else if (code == TextCodes.PLACEHOLDER && i + 1 < codes.Count)
         {
            if (field?.term_codes.TryGetValue(codes[i + 1], out IReadOnlyList<int>? term) == true)
            {
               width += term.Sum(font.advance);
            }
            else
            {
               is_open = true;
            }
         }
         else if (code != TextCodes.CONTROL)
         {
            width += font.advance(code);
         }

         i += length_at(codes, i);
      }

      lines.Add((width, is_open));
      return lines;
   }

   /// <summary>Breaks lines at spaces, and starts a new page after a number of lines.</summary>
   public static List<int> wrap(IReadOnlyList<int> codes, CompiledFont font, long width, long lines)
   {
      List<int> wrapped = codes.ToList();
      long line_width = 0;
      long line = 1;
      int last_space = -1;
      int i = 0;

      while (i < wrapped.Count && wrapped[i] != TextCodes.END)
      {
         int code = wrapped[i];

         if (code is TextCodes.NEWLINE or TextCodes.PAGE_BREAK)
         {
            (line_width, last_space) = (0, -1);
            line = code == TextCodes.PAGE_BREAK ? 1 : line + 1;
            i++;
            continue;
         }

         if (code is TextCodes.CONTROL or TextCodes.PLACEHOLDER)
         {
            i += code == TextCodes.CONTROL ? TextCodes.control_length(wrapped, i) : TextCodes.PLACEHOLDER_CODES;
            continue;
         }

         last_space = code == TextCodes.SPACE ? i : last_space;
         line_width += font.advance(code);

         if (line_width > width && last_space >= 0)
         {
            bool is_full = ++line > lines;
            wrapped[last_space] = is_full ? TextCodes.PAGE_BREAK : TextCodes.NEWLINE;
            line = is_full ? 1 : line;
            i = last_space;
            (line_width, last_space) = (0, -1);
         }

         i++;
      }

      return wrapped;
   }

   /// <summary>The glyph codes of a text, without controls and placeholders.</summary>
   public static IEnumerable<int> glyphs_of(IReadOnlyList<int> codes)
   {
      for (int i = 0; i < codes.Count && codes[i] != TextCodes.END; i += length_at(codes, i))
      {
         if (codes[i] <= TextCodes.MAX_GLYPH)
         {
            yield return codes[i];
         }
      }
   }

   /// <summary>How many codes the thing at a position takes.</summary>
   public static int length_at(IReadOnlyList<int> codes, int position)
   {
      return codes[position] switch
      {
         TextCodes.CONTROL => TextCodes.control_length(codes, position),
         TextCodes.PLACEHOLDER => TextCodes.PLACEHOLDER_CODES,
         _ => 1,
      };
   }

   private static void check_glyphs(List<int> codes, CompiledFont font, string name, CodePage page, string where)
   {
      List<int> missing = glyphs_of(codes).Where(code => !font.codes.Contains(code)).Distinct().Order().ToList();

      if (missing.Count > 0)
      {
         IEnumerable<string> shown = missing.Select(
            code => page.decode([code]) is { Length: > 0 } text ? text : $"0x{code:X2}");
         throw new ManifestError($"{where}: the font {JsonText.repr(name)} has no glyph for " +
                                 string.Join(", ", shown));
      }
   }

   private static List<int> fitted(List<int> codes, TableText text, JsonObject box, CompiledFont font,
                                   FieldText? field, FitReport fit, string where)
   {
      long width = box_number(box, "width", 0, where);

      if (width <= 0)
      {
         return codes;
      }

      if (text.is_wrapped)
      {
         return wrap(codes, font, width, box_number(box, "lines", DEFAULT_LINES, where));
      }

      fit.is_checked++;
      List<(int width, bool is_open)> lines = measure(codes, font, field);

      for (int n = 0; n < lines.Count; n++)
      {
         fit.with_placeholders += lines[n].is_open ? 1 : 0;

         if (lines[n].width > width)
         {
            fit.over++;

            if (fit.lines.Count < FitReport.MAX_LISTED)
            {
               fit.lines.Add(new WideLine(text.key, n + 1, lines[n].width, (int)width, lines[n].is_open));
            }
         }
      }

      return codes;
   }

   private static long box_number(JsonObject box, string key, long missing, string where)
   {
      return box.get(key, missing) switch
      {
         long number => number,
         bool flag => flag ? 1 : 0,
         double number => (long)number,
         string text when PythonText.parse_integer(text) is System.Numerics.BigInteger number => (long)number,
         object other => throw new ManifestError($"{where}: box {key} must be a number, got {JsonText.repr(other)}"),
         null => throw new ManifestError($"{where}: box {key} must be a number, got None"),
      };
   }
}
