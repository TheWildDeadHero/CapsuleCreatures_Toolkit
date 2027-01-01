using Jade.Core.Assets.Screens.Plans;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Screens.Editors;

/// <summary>Names a plan's items and shows their fields.</summary>
internal static class PlanItemForm
{
   private const string NO_ASSET = "(none)";

   /// <summary>The sections' titles.</summary>
   public static readonly IReadOnlyDictionary<string, string> TITLES = new Dictionary<string, string>
   {
      [PlanFields.LAYERS] = "Layers", [PlanFields.PALETTES] = "Palettes", [PlanFields.WINDOWS] = "Windows",
      [PlanFields.SHEETS] = "Sprite sheets", [PlanFields.SPRITES] = "Sprites",
   };

   /// <summary>An item in one line.</summary>
   public static string label_of(string section, JsonObject item)
   {
      switch (section)
      {
         case PlanFields.LAYERS:
            PlanLayer layer = new(item, 0);
            string loads = string.Join(' ', new[] { layer.tiles, layer.tilemap }.Where(key => key.Length > 0));
            return $"BG{layer.bg}{(layer.is_later ? " (later)" : "")}: char {layer.char_block}, screen {layer.screen_block}" +
                   (loads.Length > 0 ? $"  {loads}" : "");

         case PlanFields.PALETTES:
            PlanPalette palette = new(item);
            return $"{(palette.palette.Length > 0 ? palette.palette : NO_ASSET)} -> " +
                   (palette.is_for_sprites ? $"OBJ tag {palette.tag}" : $"BG bank {palette.bank}");

         case PlanFields.WINDOWS:
            PlanWindow window = new(item);
            return $"{window.name}: BG{window.bg} {window.w}x{window.h} at {window.x},{window.y}, {window.storage.tiles} tiles " +
                   $"{window.storage.bytes} B";

         case PlanFields.SHEETS:
            PlanSheet sheet = new(item);
            return $"tag {sheet.tag}: {(sheet.tiles.Length > 0 ? sheet.tiles : $"{sheet.reserve} reserved tiles")}";

         default:
            PlanSprite sprite = new(item);
            return $"{sprite.name}: sheet {sprite.sheet} at {sprite.x},{sprite.y}";
      }
   }

   /// <summary>An item's fields.</summary>
   /// <param name="section">Its section.</param>
   /// <param name="item">The item.</param>
   /// <param name="manifest">The assets offered, or null when they cannot be read.</param>
   /// <param name="set">Sets a field.</param>
   public static Column view(string section, JsonObject item, Document? manifest, Action<string, object> set)
   {
      return new Column(PlanFields.of(section).Select(field =>
                                                      (Node?)(field_of(section, item, field, manifest, set) with
      {
         tip = field.help,
      })).ToArray());
   }

   private static Node field_of(string section, JsonObject item, PlanField field, Document? manifest,
                                Action<string, object> set)
   {
      string name = field.key;

      switch (field.kind)
      {
         case PlanFieldKind.Number:
            return new NumberField(name, PlanFields.number(item, section, name), field.lowest, field.highest,
                                   n => set(name, (long)n));

         case PlanFieldKind.Switch:
            return new Check(name, PlanFields.is_on(item, section, name), on => set(name, on));

         case PlanFieldKind.Word:
            return Choice.of(name, field.words!().ToList(), PlanFields.text(item, section, name), word =>
                             set(name, word));

         case PlanFieldKind.Asset:
            return asset_choice(name, PlanFields.text(item, section, name), manifest?.graphics_keys(field.asset_kind) ??
                                [], set);

         default:
            return new TextField(name, PlanFields.text(item, section, name), text => set(name, text.Trim()));
      }
   }

   private static Choice asset_choice(string name, string current, List<string> keys, Action<string, object> set)
   {
      List<string> values = ["", .. keys];
      List<string> shown = [NO_ASSET, .. keys];

      if (!values.Contains(current))
      {
         values.Add(current);
         shown.Add($"{current} (missing)");
      }

      return new Choice(name, shown, values.IndexOf(current), i => set(name, values[i]));
   }
}
