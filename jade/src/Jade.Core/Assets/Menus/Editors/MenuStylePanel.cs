using Jade.Core.Assets.Animation.Editors;
using Jade.Core.Assets.Boxes;
using Jade.Core.Assets.Boxes.Editors;
using Jade.Core.Assets.Editors;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Menus.Editors;

/// <summary>The menus of text box styles, tried with options and keys.</summary>
public sealed class MenuStylePanel : AssetPanel
{
   private const int ZOOM = 2;
   private const int LIST_WEIGHT = 1;
   private const int FORM_WEIGHT = 2;
   private const int PREVIEW_WEIGHT = 3;
   private const int SETTINGS_PER_ROW = 2;
   private const int KEYS_PER_ROW = 6;
   private const int ITEM_LINES = 6;
   private const string MENU_MARK = "  (menu)";
   private const string HOLD_DOWN = "down*60";

   private static readonly (string label, string word)[] pad =
      [("Up", "up"), ("Down", "down"), ("Left", "left"), ("Right", "right"), ("A", "a"), ("B", "b"),
       ("Start", "start")];

   private readonly FrameBar bar;
   private string? key;
   private string? items_text;
   private bool is_stale = true;
   private CompiledFont? font;
   private MenuRun? run;
   private string? problem;

   /// <summary>Makes the panel.</summary>
   public MenuStylePanel(AssetsPage page) : base(page)
   {
      bar = new FrameBar(this, refresh);
   }

   /// <inheritdoc/>
   public override string id => "menu_styles";

   /// <inheritdoc/>
   public override string title => "Menu styles";

   private IEnumerable<JsonObject> styles => manifest.assets(TextBoxFonts.KIND);

   private JsonObject? style => styles.FirstOrDefault(s => s.text("key") == key);

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void documents_changed()
   {
      (is_stale, items_text) = (true, null);
      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      if (style is null)
      {
         key = (styles.FirstOrDefault(MenuStyles.has_menu) ?? styles.FirstOrDefault())?.text("key");
         is_stale = true;
      }

      try_menu();
      return new Split(true, list_view(), new Scroll(form()) { weight = FORM_WEIGHT }, preview());
   }

   private Column list_view()
   {
      return new Column(
         new Label("Text box styles"),
         new EntryList(styles.Select(s => new ListEntry(
                                        s.text("key") ?? "", $"{s.text("key")}{(MenuStyles.has_menu(s) ? MENU_MARK : "")}"))
                             .ToList(), key, name =>
         {
            (key, is_stale, items_text) = (name, true, null);
            refresh();
         }) { key = "styles", weight = 1 },
         new Button("Give menu", () => change("Menu", () => MenuStyles.set_menu(manifest, key!, true)))
         {
            tip = "The style gets a menu (every setting at its default)",
         },
         new Button("Remove menu", () => change("Remove menu", () => MenuStyles.set_menu(manifest, key!, false)))
         {
            tip = "The style's menu is taken out",
         }) { weight = LIST_WEIGHT };
   }

   private bool change(string label, Action edits) => key is not null && edit(label, edits);

   // -- settings ----------------------------------------------------------------------------------------------------

   private Column form()
   {
      JsonObject shown = style ?? [];
      bool on = MenuStyles.has_menu(shown);
      Dictionary<string, string> remarks = MenuStyles.remarks();
      List<Node?> fields = MenuStyles.ALL.Where(s => s.kind != MenuSettingKind.Keys)
                                     .Select(s => field(shown, s,
                                                        remarks.GetValueOrDefault(s.name)) with { enabled = on })
                                     .ToList<Node?>();
      List<string> problems = !on ? [] : BoxChecks.check(run?.style ?? shown, manifest.folder, font);
      string text = style is null ? "No style: add one on the Text boxes tab."
         : !on ? "This style has no menu: Give menu."
         : problems.Count > 0 ? string.Join('\n', problems) : "The engine draws this menu as shown.";
      return new Column(
         new Group("Menu (ui::MenuStyle)", new Column(
                      [.. rows_of(fields, SETTINGS_PER_ROW), cancel_keys(shown, on, remarks)])),
         new Label(text, style_of(problems.Any(p => p.StartsWith(BoxChecks.ERROR)))) { key = "checks" });
   }

   private Node field(JsonObject shown, MenuSetting setting, string? remark)
   {
      string tip = $"menu.{setting.name}{(string.IsNullOrEmpty(remark) ? "" : $": {remark}")}";
      object? value = MenuStyles.value(shown, setting.name);
      void set(object? given)
      {
         if (!JsonValues.same(given, value))
         {
            change($"menu {setting.name}", () => MenuStyles.set_value(manifest, key!, setting.name, given));
         }
      }

      return setting.kind switch
      {
         MenuSettingKind.Word => Choice.of(setting.name, setting.words, value as string ?? "", set) with
         {
            tip = tip, weight = 1,
         },
         MenuSettingKind.Sprite => new TextField(setting.name, value as string ?? "",
                                                 text => set(text.Trim() is { Length: > 0 } name ? name : null))
         {
            tip = $"{tip} (a sprite asset: sprite:NAME)", placeholder = "(none: no arrows)", weight = 1,
         },
         _ => new NumberField(setting.name, value as long?, setting.lowest, setting.highest, number =>
                              set((long)number))
         {
            tip = $"{tip} ({setting.lowest}-{setting.highest})", weight = 1,
            placeholder = setting.missing is null ? "(none)" : null,
            clear = setting.missing is null ? () => set(null) : null,
         },
      };
   }

   private Group cancel_keys(JsonObject shown, bool on, Dictionary<string, string> remarks)
   {
      MenuSetting setting = MenuStyles.of(MenuStyles.CANCEL_KEYS)!;
      List<string> chosen = (MenuStyles.value(shown, setting.name) as JsonArray ?? []).OfType<string>().ToList();
      List<Node?> boxes = setting.words.Select(name => (Node?)new Check(name, chosen.Contains(name), is_on =>
      {
         JsonArray changed = new(setting.words.Where(k => k == name ? is_on : chosen.Contains(k)));
         change($"menu {setting.name}", () => MenuStyles.set_value(manifest, key!, setting.name, changed));
      }) { key = $"cancel {name}", enabled = on }).ToList();
      return new Group($"{setting.name}: {remarks.GetValueOrDefault(setting.name)}",
                       new Column(rows_of(boxes, KEYS_PER_ROW).ToArray()));
   }

   private static IEnumerable<Node?> rows_of(List<Node?> nodes, int across) =>
      nodes.Chunk(across).Select(row => new Row(row));

   // -- the preview -------------------------------------------------------------------------------------------------

   private void set_preview(string name, object? value)
   {
      change($"Menu preview {name}", () => MenuPreview.set(manifest, key!, name, value));
   }

   private Column preview()
   {
      JsonObject shown = style ?? [];
      bool on = MenuStyles.has_menu(shown);
      MenuPreview given = MenuPreview.of(shown);
      string text = items_text ?? string.Join('\n', given.items);
      Node number(string label, int value, int lowest, string name)
      {
         return new NumberField(label, value, lowest, byte.MaxValue, n => set_preview(name, (long)n)) { enabled = on };
      }

      return new Column(
         new Row(
            Choice.of("Kind", MenuPreview.KINDS, given.kind, name => set_preview("kind", name)) with { enabled = on },
            number("Columns", given.columns, 1, "columns"), number("Rows shown", given.shown, 0, "shown"),
            number("Cursor", given.cursor, 0, "cursor"),
            new Check("cancel answers", given.cancel, is_on => set_preview("cancel", is_on)) { enabled = on },
            new Check("fit window", given.fit, is_on => set_preview("fit", is_on))
            {
               enabled = on, tip = "Size the window to the options (a game sizes a menu box per menu); off: the style's",
            }) { wraps = true },
         new Row(
            new TextField(null, text, changed => items_text = changed)
            {
               key = "items", lines = ITEM_LINES, weight = 1, read_only = !on,
               placeholder = "one option per line; text:KEY shows a text of the manifest's tables",
               tip = "The menu's options (the caller's, ui::Options::items): a line is a text, or text:KEY for that " +
                     "text of the manifest's tables",
            },
            new Button("Set options", () => set_items(items_text ?? text)) { enabled = on }),
         keys_view(given, on), key_buttons(given), bar.view(),
         new Label(summary(on)) { key = "summary" },
         new Label(run is null ? "" : $"cursor {run.cursors[run.nearest(bar.frame)]}") { key = "cursor at" },
         run is null ? null
            : new Scroll(show(run.draw(bar.frame, manifest.folder), ZOOM, (run, bar.frame), "picture")) { weight = 1 })
      {
         weight = PREVIEW_WEIGHT,
      };
   }

   private Row keys_view(MenuPreview given, bool on)
   {
      (int start, int every) = given.repeat;
      void set(long first, long then) => set_preview("repeat", new JsonArray([first, then]));
      return new Row(
         new NumberField("Repeat (start, every)", start, 0, byte.MaxValue, n => set((long)n, every))
         {
            key = "repeat start", enabled = on,
            tip = "ui::Repeat::start: frames the same keys are held before the first repeat (0: none)",
         },
         new NumberField(null, every, 0, byte.MaxValue, n => set(start, (long)n))
         {
            key = "repeat every", enabled = on, tip = "ui::Repeat::every: frames between repeats after that",
         },
         new TextField("Keys", given.script, script => set_preview("script", script))
         {
            weight = 1, enabled = on,
            tip = "Keys, one word per press: up, down, left, right, a, b, start, select, l, r; KEY*n holds it n frames; " +
                  "wait n waits; KEY+KEY together",
         }) { wraps = true };
   }

   private Row key_buttons(MenuPreview given)
   {
      void press(string word) => set_preview("script", $"{given.script} {word}".Trim());
      return new Row(
      [
         .. pad.Select(k => new Button(k.label, () => press(k.word))
         {
            tip = $"Press {k.label} (adds `{k.word}` to the keys)",
         }),
         new Button("Hold down", () => press(HOLD_DOWN)) { tip = "Hold Down long enough to see the repeat" },
         new Button("Clear", () => set_preview("script", "")),
      ]) { wraps = true };
   }

   private string summary(bool on)
   {
      return !on ? "" : problem ?? run?.ToString() ?? "No preview: the style's font is no font of this manifest.";
   }

   private void set_items(string text)
   {
      List<string> items = text.Split('\n').Select(line => line.Trim()).Where(line => line.Length > 0).ToList();
      set_preview("items", new JsonArray(items));
   }

   /// <summary>Runs the menu again after a change, and shows how it ends.</summary>
   private void try_menu()
   {
      if (!is_stale)
      {
         return;
      }

      (is_stale, run, font, problem) = (false, null, null, null);

      if (style is JsonObject shown && MenuStyles.has_menu(shown))
      {
         StyleTexts texts = new(session);
         font = texts.font(shown.text("font"), out problem);

         if (font is not null)
         {
            try
            {
               MenuPreview given = MenuPreview.of(shown);
               IReadOnlyList<string> items = given is { kind: MenuPreview.YES_NO, items.Count: 0 }
                  ? MenuPreview.YES_NO_ITEMS
                  : given.items;
               run = MenuRun.of(shown, font, items.Select(texts.option).ToList(), manifest.folder);
            }
            catch (DocumentError e)
            {
               problem = e.Message;
            }
         }
      }

      int last = Math.Max(0, (run?.frames.Count ?? 1) - 1);
      bar.set_range(0, last, last);
   }
}
