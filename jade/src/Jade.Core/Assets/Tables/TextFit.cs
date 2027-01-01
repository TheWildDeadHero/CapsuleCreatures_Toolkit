using Jade.Core.Assets.Texts;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Tables;

/// <summary>An authored line against its box.</summary>
/// <param name="number">Its number, from 1.</param>
/// <param name="width">Its width in the font, in pixels; a placeholder counts what the game's word takes, or nothing.
/// </param>
/// <param name="box">The box's width.</param>
/// <param name="is_open">Whether a placeholder counts nothing, so the game's text may be longer.</param>
/// <param name="text">Its text, or "" when the authored lines are not the measured ones.</param>
internal sealed record LineFit(int number, int width, int box, bool is_open, string text)
{
   /// <summary>Whether it is wider than the box.</summary>
   public bool is_over => width > box;
}

/// <summary>What a text compiles to and whether it fits its table's box.</summary>
/// <param name="key">Its key.</param>
internal sealed record TextFit(string key)
{
   private const int USUAL_LINES = 2;

   /// <summary>Why it does not compile, or null.</summary>
   public string? error { get; private init; }

   /// <summary>Its codes, broken to the box when the text asks for it.</summary>
   public IReadOnlyList<int> codes { get; private init; } = [];

   /// <summary>The authored lines measured; none without a box, or when they are broken to it.</summary>
   public IReadOnlyList<LineFit> lines { get; private init; } = [];

   /// <summary>The box's width, or 0 when nothing is fitted.</summary>
   public int box_width { get; private init; }

   /// <summary>The font's file, or null.</summary>
   public string? font { get; private init; }

   /// <summary>The lines wider than the box.</summary>
   public List<LineFit> over => lines.Where(line => line.is_over).ToList();

   /// <summary>Compiles a text and measures it.</summary>
   /// <param name="game">What the game's texts are written with.</param>
   /// <param name="table">The table.</param>
   /// <param name="row">The text.</param>
   public static TextFit of(GameText game, Document table, TextRow row)
   {
      string where = $"{Path.GetFileName(table.path)}: {row.key}";
      TextFit fit = new(row.key);

      try
      {
         fit = fit with { codes = game.encode(row.text, where) };
      }
      catch (DocumentError e)
      {
         return fit with { error = e.Message };
      }

      TableBox? box = TextTables.box(table);
      string? name = row.font ?? box?.font;

      if (box is null || TextTables.font_path(table, name) is not string path)
      {
         return fit;
      }

      fit = fit with { font = path };
      CompiledFont font;

      try
      {
         font = game.font(path);
      }
      catch (DocumentError e)
      {
         return fit with { error = $"{where}: {e.Message}" };
      }

      List<int> missing = TableTextCompiler.glyphs_of(fit.codes).Where(code => !font.codes.Contains(code)).Distinct()
                                           .Order().ToList();

      if (missing.Count > 0)
      {
         IEnumerable<string> shown = missing.Select(
            code => game.page.decode([code]) is { Length: > 0 } text ? text : $"0x{code:X2}");
         return fit with
         {
            error = $"{where}: the font {JsonText.repr(name)} has no glyph for {string.Join(", ", shown)}",
         };
      }

      fit = fit with { box_width = box.width };
      return box.width <= 0 ? fit
         : row.wrap == TextTables.AUTO ? fit with { codes = wrapped(table, fit.codes, font, box) }
         : fit with { lines = measured(row.text, fit.codes, font, game, box.width) };
   }

   /// <summary>The lines of a text as its author broke them.</summary>
   public static string[] authored_lines(string text) => text.Split(["\n", "{prompt}", "{page}", "{scroll}"],
                                                                    StringSplitOptions.None);

   private static List<int> wrapped(Document table, IReadOnlyList<int> codes, CompiledFont font, TableBox box)
   {
      bool names_lines = table.data.child("box")!.ContainsKey("lines");
      return TableTextCompiler.wrap(codes, font, box.width, names_lines ? box.lines : USUAL_LINES);
   }

   private static List<LineFit> measured(string text, IReadOnlyList<int> codes, CompiledFont font, GameText game,
                                         int width)
   {
      List<(int width, bool is_open)> lines = TableTextCompiler.measure(codes, font, game.field);
      string[] texts = authored_lines(text);
      return lines.Select((line, i) => new LineFit(i + 1, line.width, width, line.is_open,
                                                   texts.Length == lines.Count ? texts[i] : "")).ToList();
   }
}

/// <summary>How a table's texts fit its box.</summary>
/// <param name="texts">Authored texts that were checked.</param>
/// <param name="over">Lines wider than the box.</param>
/// <param name="open">Lines measured without the text of a placeholder.</param>
/// <param name="problems">The texts that do not fit or do not compile.</param>
internal sealed record TableFit(int texts, int over, int open, IReadOnlyList<TextFit> problems)
{
   /// <summary>Checks every text of a table.</summary>
   public static TableFit of(GameText game, Document table)
   {
      List<TextFit> fits = TextTables.rows(table).Select(row => TextFit.of(game, table, row)).ToList();
      return new TableFit(fits.Count(fit => fit.lines.Count > 0), fits.Sum(fit => fit.over.Count),
                          fits.Sum(fit => fit.lines.Count(line => line.is_open)),
                          fits.Where(fit => fit.error is not null || fit.over.Count > 0).ToList());
   }
}
