using Jade.Core.Assets.Tables;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Cli.Probes;

/// <summary>The probes of text tables.</summary>
internal static class TextTableProbes
{
   private static readonly Dictionary<string, EditOperation> edits = new()
   {
      ["set_text"] = (table, a) => EditRun.nothing(() => TextTables.set_text(table, text(a, 0), text(a, 1))),
      ["set_wrap"] = (table, a) => EditRun.nothing(() => TextTables.set_wrap(table, text(a, 0), text(a, 1))),
      ["set_font"] = (table, a) => EditRun.nothing(() => TextTables.set_font(table, text(a, 0), a[1] as string)),
      ["add"] = (table, a) => EditRun.nothing(() => TextTables.add(table, text(a, 0), EditRun.texts(a[1])!)),
      ["remove"] = (table, a) => EditRun.nothing(() => TextTables.remove(table, text(a, 0))),
      ["rename"] = (table, a) => EditRun.nothing(
         () => TextTables.rename(table, text(a, 0), text(a, 1), EditRun.texts(a[2])!)),
      ["set_box"] = (table, a) => EditRun.nothing(
         () => TextTables.set_box(table, a[0] as string, a[1] as long?, a[2] as long?)),
      ["set_language"] = (table, a) => EditRun.nothing(() => TextTables.set_language(table, a[0] as string)),
      ["rows"] = (table, _) => new JsonArray(TextTables.rows(table).Select(
         row => new JsonArray { row.key, row.text, row.wrap, row.font, row.is_explicit })),
      ["fit"] = (table, a) => fit(table, text(a, 0)),
   };

   public static void add(ProbeTable table)
   {
      table.add("text_tables.edit", request => EditRun.run(request, edits));
      table.add("text_tables.names", request =>
      {
         TextMarkup markup = new(GameText.for_manifest(request.text("path")!));
         return new JsonArray
         {
            new JsonArray(TextMarkup.controls.Select(control => new JsonArray
            {
               control.name, control.code, EditRun.numbers(control.widths), control.description, control.markup,
            })),
            new JsonArray(markup.names),
         };
      });
      table.add("text_tables.screens", request =>
      {
         GameText game = GameText.for_manifest(request.text("path")!);
         CompiledFont font = game.font(request.text("font")!);
         int lines = (int)request.integer("lines", 1);
         List<int> codes = game.encode(request.text("text")!, "text");
         return new JsonArray(BoxScreens.of(codes, lines, game.placeholder_codes()).Select(
            screen => EditRun.digest(BoxScreens.draw(font, screen, (int)request.integer("width", 0), lines))));
      });
   }

   private static string text(JsonArray arguments, int at) => EditRun.text(arguments, at);

   /// <summary>A text's fit, and the whole table's with the game's own settings.</summary>
   private static JsonArray fit(Document table, string key)
   {
      GameText game = GameText.for_manifest(table.path);
      TableFit all = TableFit.of(game, table);
      return
      [
         shown(TextFit.of(game, table, TextTables.entry(table, key))),
         new JsonArray { all.texts, all.over, all.open, new JsonArray(all.problems.Select(shown)) },
      ];
   }

   private static JsonArray shown(TextFit fit)
   {
      return
      [
         fit.key, fit.error, EditRun.numbers(fit.codes),
         new JsonArray(fit.lines.Select(line => new JsonArray { line.number, line.width, line.box, line.is_open,
                                                                line.text })), fit.box_width, fit.font,
      ];
   }
}
