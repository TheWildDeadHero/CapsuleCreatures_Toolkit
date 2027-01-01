using Jade.Core.Assets.Animation.Editors;
using Jade.Core.Assets.Editors;
using Jade.Core.Assets.Tables;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Boxes.Editors;

/// <summary>Text box styles: the window, its frame and colors, and how a text types in it.</summary>
public sealed partial class TextBoxPanel : AssetPanel
{
   private const int ZOOM = 2;
   private const int STRIP_ZOOM = 4;
   private const int LIST_WEIGHT = 1;
   private const int FORM_WEIGHT = 3;
   private const int PREVIEW_WEIGHT = 3;
   private const int SETTINGS_PER_ROW = 2;
   private const int COLORS_PER_ROW = 4;
   private const string SAMPLE_TEXT = "The quick brown fox\\njumps over the lazy dog.";

   private static readonly TableColumn[] font_columns = [new("Control"), new("Font")];

   private readonly FrameBar bar;
   private string? key;
   private int control_row = -1;
   private int control_number;
   private string? control_font;
   private string? table_path;
   private string shown_text = SAMPLE_TEXT;
   private string keys = TypingRun.ADVANCE;
   private int wait;
   private bool is_stale = true;
   private StyleTexts? texts;
   private TypingRun? run;
   private CompiledFont? font;
   private string? text_problem;

   /// <summary>Makes the panel.</summary>
   public TextBoxPanel(AssetsPage page) : base(page)
   {
      bar = new FrameBar(this, refresh);
   }

   /// <inheritdoc/>
   public override string id => "text_boxes";

   /// <inheritdoc/>
   public override string title => "Text boxes";

   private JsonObject? style => manifest.assets(TextBoxFonts.KIND).FirstOrDefault(s => s.text("key") == key);

   private StyleTexts found_texts => texts ??= new StyleTexts(session);

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void documents_changed()
   {
      (is_stale, texts) = (true, null);
      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      List<string> all = manifest.assets(TextBoxFonts.KIND).Select(s => PythonValues.text_of(s.get("key"))).ToList();

      if (key is null || !all.Contains(key))
      {
         (key, is_stale) = (all.FirstOrDefault(), true);
      }

      if (!found_texts.tables.Any(t => t.path == table_path))
      {
         table_path = found_texts.tables.FirstOrDefault()?.path;
      }

      type();
      return new Split(true, list_view(all),
                       new Scroll(style is JsonObject shown ? form(shown) : new Label("No style: Add one."))
                       {
                          weight = FORM_WEIGHT,
                       }, preview());
   }

   private Column list_view(List<string> all)
   {
      int old = BoxStyles.old_styles(manifest).Count;
      return new Column(
         new Label("Styles (text_box assets)"),
         new EntryList(all.Select(name => new ListEntry(name, name)).ToList(), key, name =>
         {
            key = name;
            show_again();
         }) { key = "styles", weight = 1 },
         new Button("Add...", () => attempt(() => add(null))), new Button("Copy...", () => attempt(() => add(key))),
         new Button("Rename...", () => attempt(rename)), new Button("Remove", remove) { key = "remove style" },
         old == 0 ? null : new Button($"Make {old} editor-data styles assets", move_old)
         {
            key = "move old", tip = "Older studios kept styles as the manifest's editor data; the engine now reads " +
                                    "text_box assets",
         }) { weight = LIST_WEIGHT };
   }

   // -- the preview -------------------------------------------------------------------------------------------------

   private Column preview()
   {
      List<string> keys_of_table = [SAMPLE_TEXT, .. found_texts.keys(table_path)];
      List<int> waits = run?.wait_frames ?? [0];
      string summary = text_problem ?? run?.ToString() ?? "No text to type (a font and a text are needed).";
      return new Column(
         new Row(
            new TextField("Text", shown_text, text =>
            {
               shown_text = text;
               show_again();
            }) { suggestions = keys_of_table, weight = 1 },
            Choice.of("Keys", TypingRun.KEYS, keys, name =>
            {
               keys = name;
               show_again();
            }) with
            {
               tip = "none: no key (the text stops at its first wait); advance: a press at each wait; hold: " +
                     "Accept held (a press while it types, then held: the speed-up)",
            },
            new NumberField("Wait", Math.Min(wait, waits.Count - 1), 0, waits.Count - 1, number =>
            {
               wait = (int)number;
               bar.go_to(waits[wait]);
               refresh();
            }), new Label($"of {waits.Count}") { key = "waits" }) { wraps = true },
         bar.view(),
         new Label(style is null ? "" : summary) { key = "summary" },
         style is not JsonObject shown ? null
            : new Scroll(show(run is null ? BoxPicture.draw(shown, manifest.folder)
                                 : BoxPicture.draw(shown, manifest.folder, run.width, run.height,
                                                   run.frame_at(bar.frame)),
                              ZOOM, (manifest.revision, key, run, bar.frame), "picture")) { weight = 1 })
      {
         weight = PREVIEW_WEIGHT,
      };
   }

   private void show_again()
   {
      is_stale = true;
      refresh();
   }

   /// <summary>Types the text again after a change.</summary>
   private void type()
   {
      if (!is_stale)
      {
         return;
      }

      (is_stale, run, font, text_problem) = (false, null, null, null);

      if (style is not JsonObject shown)
      {
         bar.set_range(0, 0);
         return;
      }

      font = found_texts.font(shown.text("font"), out text_problem);

      if (font is not null)
      {
         try
         {
            string text = found_texts.find(shown_text, t => t.path == table_path) ?? shown_text.Replace("\\n", "\n");
            List<int> codes = session.text.encode(text, "preview");
            Dictionary<int, CompiledFont> fonts = [];

            foreach ((int number, string name) in TextBoxFonts.control_fonts(shown))
            {
               if (found_texts.font(name, out _) is CompiledFont other)
               {
                  fonts[number] = other;
               }
            }

            run = codes.Count == 0 ? null
               : TypingRun.of(BoxStyle.settings(shown, manifest.folder), font, codes, keys, fonts,
                              session.text.placeholder_codes());
         }
         catch (DocumentError e)
         {
            text_problem = e.Message;
         }
      }

      List<int> waits = run?.wait_frames ?? [0];
      bar.set_range(0, Math.Max(0, (run?.frames.Count ?? 1) - 1), waits[Math.Min(wait, waits.Count - 1)]);
   }

   // -- edits of the list -------------------------------------------------------------------------------------------

   private async Task add(string? like)
   {
      bool is_copy = like is not null;

      if (await host.ask_text(is_copy ? "Copy text box style" : "New text box style", "Key:",
                              is_copy ? $"{like}_COPY" : "text_box:MESSAGE") is not string name)
      {
         return;
      }

      string? added = null;
      string? first_font = is_copy ? null : TextBoxFonts.known(manifest).FirstOrDefault();

      if (edit("Add text box", () => added = BoxStyles.add(manifest, name, first_font, like)))
      {
         key = added;
         show_again();
      }
   }

   private async Task rename()
   {
      if (key is string old && await host.ask_text("Rename text box style", "Key:", old) is string name &&
          edit("Rename text box", () => BoxStyles.rename(manifest, old, name)))
      {
         key = BoxStyles.full_key(name);
         show_again();
      }
   }

   private void remove()
   {
      if (key is string removed)
      {
         edit("Remove text box", () => BoxStyles.remove(manifest, removed));
      }
   }

   private void move_old()
   {
      List<MovedStyle> moved = [];

      if (!edit("Text box assets", () => moved = BoxStyles.move_old_styles(manifest)))
      {
         return;
      }

      string dropped = string.Join("; ", moved.Where(m => m.dropped.Count > 0)
                                              .Select(m => $"{m.name}: {string.Join(", ", m.dropped)}"));
      key = moved.FirstOrDefault()?.key ?? key;
      show_again();
      say($"{moved.Count} styles are text_box assets{(dropped.Length > 0 ? $" (left out: {dropped})" : "")}");
   }

   private void apply_to_table()
   {
      if (style is not JsonObject shown || table_path is not string path)
      {
         return;
      }

      attempt(() =>
      {
         Document table = session.table(path);
         table.edit("Box from style", () => BoxStyles.fit_table(table, shown));
      });
   }

   private static string name_of(TableRef table) => StyleTexts.name_of(table);
}
