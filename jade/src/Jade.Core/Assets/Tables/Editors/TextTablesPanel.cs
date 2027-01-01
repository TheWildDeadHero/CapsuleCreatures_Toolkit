using Jade.Core.Assets.Boxes;
using Jade.Core.Assets.Editors;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Tables.Editors;

/// <summary>
/// The text tables of the manifest: their texts with markup, how each fits its table's box, a preview in a text box
/// style, and the same texts in the other languages.
/// </summary>
internal sealed class TextTablesPanel(AssetsPage page) : AssetPanel(page)
{
   private const int BOX_MAX = 4095;
   private const int LIST_WEIGHT = 2;
   private const int EDITOR_WEIGHT = 4;
   private const int PREVIEW_WEIGHT = 3;
   private const int TEXT_WEIGHT = 2;
   private const int ZOOM = 2;
   private const double NUMBER_WIDTH = 70;
   private const double FIELD_WIDTH = 140;
   private const string BOX_FONT = "(the box's font)";
   private const string BARE_BOX = "(the bare box)";
   private const string EVERY_LANGUAGE = "(every language)";
   private const string NEW_KEY = "text:NEW";

   private readonly TableLanguages languages = new();
   private string? table_path;
   private string? key;
   private string filter = "";
   private string? style_key;
   private int wait;
   private (string text, int request) insertion = ("", 0);
   private AssetSession? read_for;
   private List<TableRef> tables = [];
   private TextMarkup? markup;
   private TableFit? table_fit;

   /// <summary>What <see cref="table_fit"/> was counted for.</summary>
   private (Document table, int revision)? counted;

   public override string id => "text_tables";

   public override string title => "Text tables";

   public override Document? undo_document => page.session is null ? null : table;

   private Document? table
   {
      get
      {
         try
         {
            return table_path is null ? null : session.table(table_path);
         }
         catch (DocumentError)
         {
            return null;
         }
      }
   }

   public override void documents_changed()
   {
      read_for = null;
      refresh();
   }

   protected override Node content()
   {
      look();

      if (table_path is null)
      {
         return new Label("Save the manifest and list text tables in it (Manifest panel) to edit them here.");
      }

      if (table is not Document shown)
      {
         return new Column(table_choice(), new Label(problem_of_table(), TextStyle.Error));
      }

      List<TextRow> rows = shown_rows(shown);
      key = rows.Any(row => row.key == key) ? key : rows.FirstOrDefault()?.key;
      TextRow? row = rows.FirstOrDefault(r => r.key == key);
      TextFit? fit = row is null ? null : TextFit.of(session.text, shown, row);
      return new Split(true, list_view(shown, rows) with { weight = LIST_WEIGHT },
                       editor_view(shown, row, fit) with { weight = EDITOR_WEIGHT },
                       preview(shown, fit) with { weight = PREVIEW_WEIGHT });
   }

   /// <summary>Reads what depends on files again after something changed.</summary>
   private void look()
   {
      if (read_for != session)
      {
         read_for = session;
         tables = AssetTables.table_set(manifest);
         markup = new TextMarkup(session.text);
      }

      if (tables.All(t => t.path != table_path))
      {
         table_path = tables.FirstOrDefault()?.path;
         key = null;
      }

      if (table is Document current && counted != (current, current.revision))
      {
         table_fit = TableFit.of(session.text, current);
         counted = (current, current.revision);
      }
   }

   private string problem_of_table()
   {
      try
      {
         session.table(table_path!);
         return "";
      }
      catch (DocumentError e)
      {
         return e.Message;
      }
   }

   private void change(Action set)
   {
      set();
      refresh();
   }

   private void edit_table(string label, Action change)
   {
      if (table is Document current)
      {
         attempt(() => current.edit(label, change));
      }
   }

   // -- the texts -------------------------------------------------------------------------------------------------

   private List<TextRow> shown_rows(Document from)
   {
      string wanted = filter.Trim();
      return TextTables.rows(from).Where(row => row.key.Contains(wanted, StringComparison.OrdinalIgnoreCase) ||
                                                row.text.Contains(wanted, StringComparison.OrdinalIgnoreCase)).ToList();
   }

   private Choice table_choice()
   {
      return new Choice("Table", tables.Select(t => $"{t.label} [{t.language}]").ToList(),
                        tables.FindIndex(t => t.path == table_path), i => change(() =>
      {
         (table_path, key) = (tables[i].path, null);
      }));
   }

   private Column list_view(Document shown, List<TextRow> rows)
   {
      HashSet<string> bad = table_fit?.problems.Select(fit => fit.key).ToHashSet() ?? [];
      return new Column(
         table_choice(),
         new TextField(null, filter, text => change(() => filter = text))
         {
            key = "filter", live = true, placeholder = "Filter keys and texts",
         },
         new EntryList(rows.Select(row => new ListEntry(row.key, bad.Contains(row.key) ? $"! {row.key}" : row.key)
                       {
                          style = bad.Contains(row.key) ? TextStyle.Error : TextStyle.Normal,
                       }).ToList(), key, chosen => change(() => (key, wait) = (chosen, 0)))
         {
            key = "texts", weight = 1,
         },
         new Row(new Button("Add...", () => attempt(() => add(shown))),
                 new Button("Rename...", () => attempt(() => rename(shown))) { enabled = key is not null },
                 new Button("Remove", () => edit_table("Remove text", () => TextTables.remove(shown, key!)))
                 {
                    enabled = key is not null,
                 }));
   }

   private async Task add(Document to)
   {
      if (await ask_name("New text", "Key:", NEW_KEY) is not string name)
      {
         return;
      }

      List<string> taken = other_keys(to);
      to.edit("New text", () => TextTables.add(to, name, taken));
      key = name;
   }

   private async Task rename(Document of)
   {
      if (key is not string old || await ask_name("Rename text", "Key:", old) is not string name || name == old)
      {
         return;
      }

      List<string> taken = other_keys(of);
      of.edit("Rename text", () => TextTables.rename(of, old, name, taken));
      key = name;
   }

   /// <summary>The keys of the other tables a build reads together with this one.</summary>
   private List<string> other_keys(Document mine)
   {
      string language = mine.data.text("language") ?? "";
      List<string> found = [];

      foreach (TableRef other in tables.Where(t => t.is_listed && t.path != table_path &&
                                                   (language.Length == 0 || t.language.Length == 0 ||
                                                    t.language == language)))
      {
         try
         {
            found.AddRange(session.table(other.path).data.child("texts")?.Keys ?? Enumerable.Empty<string>());
         }
         catch (DocumentError)
         {
            // The Manifest tab names a table that cannot be read.
         }
      }

      return found;
   }

   // -- the text shown -------------------------------------------------------------------------------------------

   private Split editor_view(Document shown, TextRow? row, TextFit? fit)
   {
      return new Split(false, text_view(shown, row, fit) with { weight = TEXT_WEIGHT },
                       box_view(shown, fit) with { weight = TEXT_WEIGHT },
                       languages.view(session, tables, shown, key, table_language(shown), refresh,
                                      name => change(() => (key, filter) = (name, ""))) with { weight = TEXT_WEIGHT });
   }

   private Column text_view(Document shown, TextRow? row, TextFit? fit)
   {
      List<string> fonts = [BOX_FONT, .. TextTables.fonts(shown)];
      string name = row?.key ?? "";
      return new Column(
         new Row(Choice.of("Wrap", TextTables.wrap_modes, row?.wrap,
                           mode => edit_table("Wrap", () => TextTables.set_wrap(shown, name, mode))) with
                 {
                    enabled = row is not null,
                    tip = "original: the authored breaks stay and each line must fit the box; auto: broken to the " +
                          "box at spaces, a new page after the box's lines",
                 },
                 Choice.of("Font", fonts, row?.font ?? BOX_FONT, font => edit_table(
                              "Font", () => TextTables.set_font(shown, name, font == BOX_FONT ? null : font))) with
                 {
                    enabled = row is not null, weight = 1,
                 },
                 new MenuButton("Insert", markup!.menu(insert))
                 {
                    enabled = row is not null,
                    tip = "Insert a control code, a placeholder, a term or a named glyph at the cursor",
                 }),
         new CodeField(row?.text ?? "", text => edit_table("Edit text", () =>
                       {
                          if (TextTables.entry(shown, name).text != text)
                          {
                             TextTables.set_text(shown, name, text);
                          }
                       }), markup.spans)
         {
            key = $"text:{name}", weight = 1, read_only = row is null, insert_text = insertion.text,
            insert_request = insertion.request, help = markup.help,
         },
         verdict(fit));
   }

   private void insert(string text)
   {
      insertion = (text, insertion.request + 1);
      refresh();
   }

   private static Label verdict(TextFit? fit)
   {
      if (fit?.error is string error)
      {
         return new Label($"Does not compile: {error}", TextStyle.Error) { key = "verdict", selectable = true };
      }

      if (fit?.over.MaxBy(line => line.width) is LineFit worst)
      {
         return new Label($"{fit.over.Count} line(s) wider than the box ({fit.box_width} px): line {worst.number} is " +
                          $"{worst.width} px", TextStyle.Error) { key = "verdict" };
      }

      string text = fit is null ? ""
         : fit.lines.Count > 0 ? "Fits the box."
         : fit.box_width > 0 ? "Broken to the box at spaces (auto)." : "No box to fit.";
      return new Label(text) { key = "verdict" };
   }

   private Column box_view(Document shown, TextFit? fit)
   {
      TableBox box = TextTables.box(shown) ?? new TableBox(null, 0, 0);
      List<string> fonts = ["", .. TextTables.fonts(shown)];

      void set(TableBox wanted)
      {
         if (wanted != box)
         {
            edit_table("Box", () => TextTables.set_box(shown, wanted.font, wanted.width > 0 ? wanted.width : null,
                                                       wanted.lines > 0 ? wanted.lines : null));
         }
      }

      return new Column(
         new Table([new TableColumn("Line") { width = NUMBER_WIDTH }, new TableColumn("Width") { width = NUMBER_WIDTH },
                    new TableColumn("Text")],
                   fit?.lines.Select(line_cells).ToList() ?? [])
         {
            key = "lines", weight = 1,
         },
         new Row(Choice.of("Box font", fonts, box.font ?? "",
                           font => set(box with { font = font.Length > 0 ? font : null })),
                 new NumberField("Width", box.width, 0, BOX_MAX, value => set(box with { width = (int)value }))
                 {
                    width = FIELD_WIDTH, tip = "Pixels in a line; 0: nothing is fitted", key = "box_width",
                 },
                 new NumberField("Lines", box.lines, 0, BOX_MAX, value => set(box with { lines = (int)value }))
                 {
                    width = FIELD_WIDTH, tip = "Lines in a page", key = "box_lines",
                 }) { wraps = true },
         new Label(summary()) { key = "fit_summary" });
   }

   private static IReadOnlyList<TableCell> line_cells(LineFit line)
   {
      TextStyle style = line.is_over ? TextStyle.Error : TextStyle.Normal;
      string? tip = line.is_over ? $"{line.width - line.box} pixels wider than the box"
         : line.is_open ? "a placeholder counts nothing here: the game's text may be longer" : null;
      return
      [
         new TableCell($"{line.number}") { style = style },
         new TableCell($"{line.width}/{line.box}")
         {
            style = !line.is_over && line.is_open ? TextStyle.Warning : style, tip = tip,
         },
         new TableCell(line.text) { style = style },
      ];
   }

   private string summary()
   {
      return table_fit is not TableFit fit ? ""
         : $"{fit.texts} authored texts checked against the box: {fit.over} lines wider ({fit.open} lines with " +
           $"placeholders measured without them), {fit.problems.Count} texts with problems" +
           (session.text_problem is string problem ? $"; {problem}" : "");
   }

   private TextField table_language(Document shown)
   {
      return new TextField("This table's language", shown.data.text("language") ?? EVERY_LANGUAGE, text =>
      {
         string? wanted = text.Trim() is { Length: > 0 } given && given != EVERY_LANGUAGE ? given : null;

         if (wanted != shown.data.text("language"))
         {
            edit_table("Table language", () => TextTables.set_language(shown, wanted));
         }
      })
      {
         suggestions = [EVERY_LANGUAGE, .. AssetTables.languages(manifest, session.tables)], weight = 1,
         tip = "The table's \"language\" (a table without one is in every language of the manifest); the build " +
               "language and its fallback are set in the Manifest panel",
      };
   }

   // -- the preview -----------------------------------------------------------------------------------------------

   private Column preview(Document shown, TextFit? fit)
   {
      List<string> styles = [BARE_BOX, .. manifest.assets(TextBoxFonts.KIND).Select(s => s.text("key") ?? "")];
      style_key = style_key is not null && styles.Contains(style_key) ? style_key : styles[^1] == BARE_BOX ? BARE_BOX
         : styles[1];
      (PixelImage? picture, int waits, string? problem) = draw(shown, fit);
      return new Column(
         new Row(Choice.of("Style", styles, style_key, name => change(() => style_key = name)) with { weight = 1 },
                 new NumberField("Wait", Math.Min(wait, waits - 1), 0, Math.Max(0, waits - 1),
                                 value => change(() => wait = (int)value))
                 {
                    width = FIELD_WIDTH, tip = "Which wait of the text the preview shows",
                 },
                 new Label($"of {waits}") { key = "waits" }) { wraps = true },
         problem is null ? null : new Label(problem, TextStyle.Error),
         picture is null ? null
            : new Scroll(show(picture, ZOOM, (counted, key, style_key, wait, manifest.revision), "preview"))
            {
               weight = 1,
            });
   }

   /// <returns>The picture or null, how often the text waits, and what went wrong.</returns>
   private (PixelImage?, int, string?) draw(Document shown, TextFit? fit)
   {
      if (fit is not { error: null, font: string path })
      {
         return (null, 1, null);
      }

      try
      {
         CompiledFont font = session.text.font(path);

         if (manifest.assets(TextBoxFonts.KIND).FirstOrDefault(s => s.text("key") == style_key) is { } style)
         {
            // Typed as the engine types it in the style, in the table's font, with a press at each wait.
            TypingRun run = TypingRun.of(BoxStyle.settings(style, manifest.folder), font, fit.codes, TypingRun.ADVANCE,
                                         new Dictionary<int, CompiledFont>(), session.text.placeholder_codes());
            List<int> waits = run.wait_frames;
            byte[] frame = run.frame_at(waits[Math.Min(wait, waits.Count - 1)]);
            return (BoxPicture.draw(style, manifest.folder, run.width, run.height, frame), waits.Count, null);
         }

         int lines = TextTables.box(shown)?.lines is int given and > 0 ? given : 1;
         List<List<int>> screens = BoxScreens.of(fit.codes, lines, session.text.placeholder_codes());
         return (BoxScreens.draw(font, screens[Math.Min(wait, screens.Count - 1)], fit.box_width, lines), screens.Count,
                 null);
      }
      catch (DocumentError e)
      {
         return (null, 1, e.Message);
      }
   }
}
