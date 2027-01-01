using System.Collections.Frozen;
using System.Text.Json;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Assets;

/// <summary>Compiles proportional fonts (capsule.font/2).</summary>
public static class FontCompiler
{
   /// <summary>The schema of a font file.</summary>
   public const string SCHEMA = "capsule.font/2";

   /// <summary>The digits of a glyph's rows: clear, ink, shadow and a third color.</summary>
   public const string PIXEL_DIGITS = "0123";

   /// <summary>Most pixels of a cell each way.</summary>
   public const int MAX_CELL = 32;

   /// <summary>A cell's width is a multiple of this.</summary>
   public const int CELL_WIDTH_STEP = 4;

   /// <summary>Largest width, line height or spacing.</summary>
   public const int MAX_METRIC = 255;

   /// <summary>What a glyph's key starts with when it names a picture instead of a character.</summary>
   public const char NAME_MARK = '#';

   private const int PIXEL_BITS = 2;

   private static readonly FrozenSet<string> keys =
      ["schema", "name", "cell", "line_height", "letter_spacing", "glyph_height", "glyphs", "editor"];

   /// <summary>Compiles a font file.</summary>
   public static CompiledFont compile(string path, CodePage page)
   {
      string where = Path.GetFileName(path);

      try
      {
         return compile(JsonText.parse(File.ReadAllText(path)), where, page);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         throw new ManifestError($"{where}: cannot read the font ({FileProblems.reason(e, path)})");
      }
   }

   /// <summary>Compiles a font.</summary>
   /// <param name="value">The file's content.</param>
   /// <param name="where">The file's name, for refusals.</param>
   /// <param name="page">The game's code page.</param>
   public static CompiledFont compile(object? value, string where, CodePage page)
   {
      if (value is not JsonObject data || data.text("schema") != SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be '{SCHEMA}'");
      }

      List<object?> unknown = data.Keys.Where(k => !keys.Contains(k)).Order(PythonText.order).ToList<object?>();

      if (unknown.Count > 0)
      {
         throw new ManifestError($"{where}: unknown keys {JsonText.repr(new JsonArray(unknown))}");
      }

      if (AssetInput.numbers(data.get("cell"), 1, MAX_CELL) is not [int w, int h] || w % CELL_WIDTH_STEP != 0)
      {
         throw new ManifestError($"{where}: cell is [width, height], 1-{MAX_CELL} pixels, the width a multiple of " +
                                 $"{CELL_WIDTH_STEP}");
      }

      int metric(string key, int highest, int missing, string remark = "")
      {
         return AssetInput.number(data, key, 0, highest, missing, $"{where}: {key} is 0-{highest}{remark}");
      }

      int line_height = metric("line_height", MAX_METRIC, h);
      int letter_spacing = metric("letter_spacing", MAX_METRIC, 0);
      int glyph_height = metric("glyph_height", h, 0, " (0: the whole cell)");

      if (data.child("glyphs") is not { Count: > 0 } glyphs)
      {
         throw new ManifestError($"{where}: glyphs is an object of character -> glyph");
      }

      SortedDictionary<int, (int width, byte[] pixels)> found = [];

      foreach ((string key, object? glyph) in glyphs)
      {
         string at = $"{where}: glyph {JsonText.repr(key)}";
         int code = code_of(key, page) ?? throw new ManifestError(
            $"{at}: not a character (or one-code named glyph) of the code page {JsonText.repr(page.id)}");
         found[code] = compile_glyph(glyph, w, h, at);
      }

      int first = found.Keys.First();
      List<int> codes = Enumerable.Range(first, found.Keys.Last() - first + 1).ToList();
      byte[] blank = new byte[w * h / CELL_WIDTH_STEP];
      return new CompiledFont(first, w, h, line_height, letter_spacing, glyph_height,
                              codes.Select(c => found.TryGetValue(c, out (int width, byte[]) g) ? g.width : 0).ToList(),
                              codes.Select(c => found.TryGetValue(c, out (int, byte[] pixels) g) ? g.pixels : blank)
                                   .ToList(), found.Keys.ToHashSet());
   }

   /// <summary>The code of a glyph's key, or null when the code page has none (or several) for it.</summary>
   public static int? code_of(string key, CodePage page)
   {
      int[]? codes = key.StartsWith(NAME_MARK) && page.names.TryGetValue(key[1..], out int[]? named)
         ? named
         : page.table.GetValueOrDefault(key);
      return codes is [int code] ? code : null;
   }

   private static (int width, byte[] pixels) compile_glyph(object? value, int w, int h, string where)
   {
      if (value is not JsonObject glyph || glyph.array("rows") is not JsonArray rows || rows.Count != h)
      {
         throw new ManifestError($"{where}: rows are {h} strings of {w} pixel digits");
      }

      int width = AssetInput.number(glyph, "width", 0, MAX_METRIC, w, $"{where}: width is 0-{MAX_METRIC}");
      List<byte> pixels = [];

      foreach (object? row in rows)
      {
         if (row is not string text || text.Length != w || text.Any(c => !PIXEL_DIGITS.Contains(c)))
         {
            throw new ManifestError($"{where}: row {JsonText.repr(row)} is {w} of {PIXEL_DIGITS}");
         }

         for (int x = 0; x < w; x += CELL_WIDTH_STEP)
         {
            int packed = 0;

            for (int i = 0; i < CELL_WIDTH_STEP; i++)
            {
               packed |= (text[x + i] - PIXEL_DIGITS[0]) << (PIXEL_BITS * i);
            }

            pixels.Add((byte)packed);
         }
      }

      return (width, pixels.ToArray());
   }
}
