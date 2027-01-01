using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>Text assets: the text, what of it does not fit or encode, and how it looks on the screen.</summary>
public sealed class TextPanel(AssetsPage page) : AssetPanel(page)
{
   private const int BOX_COLUMNS = 27;
   private const int CENTER_COLUMN = 15;
   private const int CENTER_ROW = 8;
   private const int ZOOM = 2;
   private const int LIST_WEIGHT = 2;
   private const int EDITOR_WEIGHT = 4;

   private static readonly (string name, int columns, Func<string, PageFont, PixelImage> draw)[] layouts =
   [
      ("Text box (cutscene)", BOX_COLUMNS, ScreenPicture.text_box),
      ("Layer, left", TextChecks.SCREEN_COLUMNS - 1, (text, font) => ScreenPicture.text_layer(text, 1, 1, font: font)),
      ("Layer, centred", TextChecks.SCREEN_COLUMNS,
       (text, font) => ScreenPicture.text_layer(text, CENTER_COLUMN, CENTER_ROW, LineAlign.Center, font)),
   ];

   private string? key;
   private int layout;

   /// <inheritdoc/>
   public override string id => "text";

   /// <inheritdoc/>
   public override string title => "Text";

   /// <inheritdoc/>
   protected override Node content()
   {
      List<string> keys = manifest.assets("text").Select(a => PythonValues.text_of(a.get("key")))
                                  .Where(name => !CreditsText.is_credits_key(name)).ToList();
      key = key is not null && keys.Contains(key) ? key : keys.FirstOrDefault();
      string text = manifest.find_asset(key)?.text("text") ?? "";
      return new Split(true, list_view(keys), editor(text), preview(text));
   }

   private Column list_view(List<string> keys)
   {
      return new Column(
         new Label("Texts"),
         new EntryList(keys.Select(name => new ListEntry(name, name)).ToList(), key, name =>
         {
            key = name;
            refresh();
         }) { key = "texts", weight = 1 },
         new Row(new Button("New...", () => attempt(create)), new Button("Rename...", () => attempt(rename)),
                 new Button("Delete", delete)) { wraps = true }) { weight = LIST_WEIGHT };
   }

   private Column editor(string text)
   {
      (_, int columns, _) = layouts[layout];
      List<string> messages = TextChecks.check(text, columns, null, session.font.page);
      string? name = key;
      return new Column(
         new CodeField(text, given => set_text(name, given), given => TextColors.unmapped(session.font.page, given))
         {
            key = $"text {key}", weight = 1, enabled = key is not null,
         },
         new Label(messages.Count > 0 ? string.Join('\n', messages) : "Fits.",
                   style_of(messages.Any(m => m.StartsWith(TextChecks.ERROR)))) { key = "checks" })
      {
         weight = EDITOR_WEIGHT,
      };
   }

   private Column preview(string text)
   {
      return new Column(
         new Choice(null, layouts.Select(l => l.name).ToList(), layout, i =>
         {
            layout = i;
            refresh();
         }) { key = "layout" },
         missing_font(),
         key is null ? null : show(layouts[layout].draw(text, session.font), ZOOM, (text, layout), "preview"))
      {
         weight = EDITOR_WEIGHT,
      };
   }

   private void set_text(string? name, string text)
   {
      if (manifest.find_asset(name) is JsonObject asset && asset.text("text") != text)
      {
         edit("Edit text", () => TextChecks.set_text(manifest, name!, text));
      }
   }

   private async Task create()
   {
      if (await ask_name("New text", "Key:", "text:NEW TEXT") is string name &&
          edit("New text", () =>
               manifest.add_asset(new JsonObject { ["key"] = name, ["kind"] = "text", ["text"] = "" })))
      {
         key = name;
      }
   }

   private async Task rename()
   {
      if (key is string old && await ask_name("Rename text", "Key:", old) is string name && name != old &&
          edit("Rename text", () => manifest.rename_asset(old, name)))
      {
         key = name;
      }
   }

   private void delete()
   {
      if (key is string name)
      {
         edit("Delete text", () => manifest.remove_asset(name));
      }
   }
}
