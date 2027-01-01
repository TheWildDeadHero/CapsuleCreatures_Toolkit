using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Fonts;

/// <summary>One glyph of a font's list.</summary>
/// <param name="key">Its character, or "#name".</param>
/// <param name="code">Its code in the game's page, or null when the page has none.</param>
/// <param name="width">Pixels the pen moves.</param>
/// <param name="rows">Its rows of pixel digits.</param>
public sealed record GlyphRow(string key, int? code, int width, IReadOnlyList<string> rows);

/// <summary>Reads and edits proportional fonts (capsule.font/2); each change runs inside the document's edit.</summary>
public static class FontEdits
{
   /// <summary>The metric that cuts off a cell's lower rows.</summary>
   public const string GLYPH_HEIGHT = "glyph_height";

   private static readonly string[] metrics = ["line_height", "letter_spacing", GLYPH_HEIGHT];

   /// <summary>Compiles the font as it is in the editor.</summary>
   public static CompiledFont compile(Document font, CodePage page)
   {
      try
      {
         return FontCompiler.compile(font.data, Path.GetFileName(font.path), page);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>Why the font does not compile, or null.</summary>
   public static string? problem(Document font, CodePage page)
   {
      try
      {
         compile(font, page);
         return null;
      }
      catch (DocumentError e)
      {
         return e.Message;
      }
   }

   /// <summary>The size of a cell.</summary>
   public static (int w, int h) cell(Document font)
   {
      return font.data.array("cell") is [long w, long h, ..] ? ((int)w, (int)h) : (0, 0);
   }

   /// <summary>The glyphs, by code; those without one last.</summary>
   public static List<GlyphRow> glyph_rows(Document font, CodePage page)
   {
      return (font.data.child("glyphs") ?? []).Select(entry => row_of(font, entry.Key, page))
                                              .OrderBy(row => row.code ?? int.MaxValue).ToList();
   }

   /// <summary>One glyph.</summary>
   public static GlyphRow row_of(Document font, string key, CodePage page)
   {
      JsonObject glyph = font.data.child("glyphs")?.child(key) ?? [];
      return new GlyphRow(key, FontCompiler.code_of(key, page), (int)glyph.integer("width", cell(font).w),
                          (glyph.array("rows") ?? []).Select(PythonValues.text_of).ToList());
   }

   /// <summary>The characters of the page the font has no glyph for, by code.</summary>
   public static List<string> missing_characters(Document font, CodePage page)
   {
      JsonObject glyphs = font.data.child("glyphs") ?? [];
      return page.characters.OrderBy(entry => entry.Key).Select(entry => entry.Value)
                 .Where(character => !glyphs.ContainsKey(character)).ToList();
   }

   /// <summary>Sets how far a glyph moves the pen.</summary>
   public static void set_width(Document font, string key, int width)
   {
      check_metric(width, "a width");
      glyph(font, key)["width"] = (long)width;
   }

   /// <summary>Sets a glyph's pixels.</summary>
   public static void set_rows(Document font, string key, IReadOnlyList<string> rows)
   {
      (int w, int h) = cell(font);

      if (rows.Count != h || rows.Any(r => r.Length != w || r.Any(c => !FontCompiler.PIXEL_DIGITS.Contains(c))))
      {
         throw new DocumentError($"a glyph is {h} rows of {w} pixel digits");
      }

      glyph(font, key)["rows"] = new JsonArray(rows);
   }

   /// <summary>Sets one pixel of a glyph.</summary>
   public static void set_pixel(Document font, string key, int x, int y, int value)
   {
      (int w, int h) = cell(font);

      if (x < 0 || x >= w || y < 0 || y >= h)
      {
         throw new DocumentError($"({x}, {y}) is off the {w}x{h} cell");
      }

      if (value < 0 || value >= FontCompiler.PIXEL_DIGITS.Length)
      {
         throw new DocumentError($"a pixel is one of {string.Join(", ", FontCompiler.PIXEL_DIGITS.ToCharArray())}");
      }

      JsonObject changed = glyph(font, key);
      List<string> rows = (changed.array("rows") ?? []).Select(PythonValues.text_of).ToList();
      rows[y] = with_pixel(rows[y], x, value);
      changed["rows"] = new JsonArray(rows);
   }

   /// <summary>A row with one pixel changed.</summary>
   public static string with_pixel(string row, int x, int value)
   {
      return row[..x] + FontCompiler.PIXEL_DIGITS[value] + row[(x + 1)..];
   }

   /// <summary>Adds an empty glyph.</summary>
   public static void add_glyph(Document font, string key, int? width = null)
   {
      JsonObject glyphs = font.data.child_or_new("glyphs");

      if (key.Length == 0)
      {
         throw new DocumentError("a glyph is keyed by its character or #name");
      }

      if (glyphs.ContainsKey(key))
      {
         throw new DocumentError($"the font has a glyph {JsonText.repr(key)} already");
      }

      (int w, int h) = cell(font);
      check_metric(width ?? w, "a width");
      glyphs[key] = new JsonObject
      {
         ["width"] = (long)(width ?? w), ["rows"] = JsonArray.repeat(blank(w), h),
      };
   }

   /// <summary>Removes a glyph.</summary>
   public static void remove_glyph(Document font, string key)
   {
      glyph(font, key);
      font.data.child("glyphs")!.Remove(key);
   }

   /// <summary>The set glyph height, 0 for the whole cell.</summary>
   public static int glyph_height(Document font) => (int)font.data.integer(GLYPH_HEIGHT, 0);

   /// <summary>The rows of a glyph that are drawn.</summary>
   public static int drawn_rows(Document font)
   {
      int height = cell(font).h;
      return glyph_height(font) is int drawn && drawn > 0 && drawn < height ? drawn : height;
   }

   /// <summary>Sets the line height, letter spacing or glyph height.</summary>
   public static void set_metric(Document font, string name, int value)
   {
      if (!metrics.Contains(name))
      {
         throw new DocumentError($"{JsonText.repr(name)} is not a font metric ({string.Join(", ", metrics)})");
      }

      if (name != GLYPH_HEIGHT)
      {
         check_metric(value, name);
         font.data[name] = (long)value;
         return;
      }

      int height = cell(font).h;

      if (value < 0 || value > height)
      {
         throw new DocumentError($"glyph_height is 0-{height} (0: the whole cell)");
      }

      if (value == 0)
      {
         font.data.Remove(name);
      }
      else
      {
         font.data[name] = (long)value;
      }
   }

   /// <summary>Sets the size of the cells; glyphs are cut or filled up at the right and below.</summary>
   public static void set_cell(Document font, int w, int h)
   {
      if (w is <= 0 or > FontCompiler.MAX_CELL || h is <= 0 or > FontCompiler.MAX_CELL ||
          w % FontCompiler.CELL_WIDTH_STEP != 0)
      {
         throw new DocumentError($"a cell is 1-{FontCompiler.MAX_CELL} pixels each way, its width a multiple of " +
                                 $"{FontCompiler.CELL_WIDTH_STEP}");
      }

      foreach (JsonObject glyph in (font.data.child("glyphs") ?? []).Values.OfType<JsonObject>())
      {
         IEnumerable<string> rows = (glyph.array("rows") ?? []).Select(r => (PythonValues.text_of(r) + blank(w))[..w]);
         glyph["rows"] = new JsonArray(rows.Concat(Enumerable.Repeat(blank(w), h)).Take(h));
      }

      font.data["cell"] = new JsonArray([(long)w, (long)h]);

      if (glyph_height(font) > h)
      {
         font.data[GLYPH_HEIGHT] = (long)h;
      }
   }

   private static string blank(int w) => new(FontCompiler.PIXEL_DIGITS[0], w);

   private static JsonObject glyph(Document font, string key)
   {
      return font.data.child("glyphs")?.child(key) ??
             throw new DocumentError($"the font has no glyph {JsonText.repr(key)}");
   }

   private static void check_metric(int value, string what)
   {
      if (value is < 0 or > FontCompiler.MAX_METRIC)
      {
         throw new DocumentError($"{what} is 0-{FontCompiler.MAX_METRIC}");
      }
   }
}
