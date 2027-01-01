using Jade.Core.Assets.Boxes;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Menus;

/// <summary>What a menu's setting holds.</summary>
public enum MenuSettingKind
{
   /// <summary>A number.</summary>
   Number,

   /// <summary>One of some words.</summary>
   Word,

   /// <summary>Keys of the pad.</summary>
   Keys,

   /// <summary>A sprite asset's key.</summary>
   Sprite,
}

/// <summary>A setting of a menu.</summary>
/// <param name="name">Its name.</param>
/// <param name="kind">What it holds.</param>
/// <param name="lowest">A number's lowest value.</param>
/// <param name="highest">Its highest one.</param>
/// <param name="words">The words or keys it can hold.</param>
/// <param name="missing">Its value when the style leaves it out, or null for "none".</param>
public sealed record MenuSetting(string name, MenuSettingKind kind, int lowest, int highest,
                                 IReadOnlyList<string> words,
                                 object? missing);

/// <summary>The menu settings of text box styles and their edits.</summary>
public static class MenuStyles
{
   /// <summary>The setting that lists the keys that cancel.</summary>
   public const string CANCEL_KEYS = "cancel_keys";

   /// <summary>The setting that names the arrows' sprite.</summary>
   public const string ARROW_SPRITE = "arrow_sprite";

   private const string MENU = "menu";
   private const string CURSOR = "cursor";
   private const string SPRITE_PREFIX = "sprite:";

   /// <summary>Every setting, in the engine's order.</summary>
   public static readonly IReadOnlyList<MenuSetting> ALL = TextBoxCompiler.MENU_ORDER.Select(setting_of).ToList();

   /// <summary>The setting with a name, or null.</summary>
   public static MenuSetting? of(string name) => ALL.FirstOrDefault(s => s.name == name);

   /// <summary>What the engine's header says about each setting.</summary>
   public static Dictionary<string, string> remarks() => EngineHeader.remarks("capsule/ui/menu.h", "MenuStyle");

   /// <summary>Whether a style has a menu.</summary>
   public static bool has_menu(JsonObject style) => style.child(MENU) is not null;

   /// <summary>A setting's value: a number, a word, a list of keys, a sprite's key, or null for none.</summary>
   public static object? value(JsonObject style, string name)
   {
      return style.child(MENU) is JsonObject menu && menu.ContainsKey(name) ? JsonValues.copy(menu.get(name))
         : JsonValues.copy(of(name)?.missing);
   }

   /// <summary>The settings as the engine's numbers; the arrows' sprite counts as 1 when there is one.</summary>
   public static Dictionary<string, int> numbers(JsonObject style)
   {
      return ALL.ToDictionary(s => s.name, s => (s.kind, value(style, s.name)) switch
      {
         (MenuSettingKind.Word, var word) => Math.Max(0, s.words.ToList().IndexOf(word as string ?? "")),
         (MenuSettingKind.Keys, JsonArray keys) => MenuKeys.bits(keys.OfType<string>()),
         (MenuSettingKind.Sprite, var sprite) => sprite is null ? 0 : 1,
         (MenuSettingKind.Number, long number) => (int)Math.Clamp(number, int.MinValue, int.MaxValue),
         (_, _) => s.name == CURSOR ? TextCodes.END : 0,
      });
   }

   /// <summary>Gives a style a menu with every setting left out, or takes its menu away.</summary>
   public static void set_menu(Document manifest, string key, bool on)
   {
      JsonObject style = BoxStyles.style(manifest, key);

      if (!on)
      {
         style.Remove(MENU);
      }
      else if (!style.ContainsKey(MENU))
      {
         style[MENU] = new JsonObject();
      }
   }

   /// <summary>Sets a setting; null leaves it out.</summary>
   public static void set_value(Document manifest, string key, string name, object? value)
   {
      MenuSetting setting = of(name) ??
                            throw new DocumentError($"the engine's menu style has no setting {JsonText.repr(name)}");
      JsonObject menu = BoxStyles.style(manifest, key).child_or_new(MENU);

      if (value is null)
      {
         menu.Remove(name);
         return;
      }

      switch (setting.kind)
      {
         case MenuSettingKind.Number when !AssetInput.is_number(value, setting.lowest, setting.highest):
            throw new DocumentError($"menu {name} is {setting.lowest}-{setting.highest}");

         case MenuSettingKind.Word when !setting.words.Contains(value as string):
            throw new DocumentError($"menu {name} is one of {string.Join(", ", setting.words)}");

         case MenuSettingKind.Keys:
            if (value is not JsonArray keys || keys.Any(k => !setting.words.Contains(k as string)))
            {
               throw new DocumentError($"menu {name} lists keys of {string.Join(", ", setting.words)}");
            }

            // The pad's order, each key once.
            value = new JsonArray(setting.words.Where(keys.Contains));
            break;

         case MenuSettingKind.Sprite when value is not string sprite || !sprite.StartsWith(SPRITE_PREFIX):
            throw new DocumentError($"menu {name} names a sprite asset (sprite:NAME)");
      }

      menu[name] = value;
   }

   /// <summary>What looks wrong with a style's menu.</summary>
   public static List<string> check(JsonObject style, CompiledFont? font)
   {
      if (!has_menu(style))
      {
         return [];
      }

      Dictionary<string, int> n = numbers(style);
      List<string> found = [];

      if (n[CURSOR] == TextCodes.END)
      {
         return found;
      }

      if (font is not null && TextPicture.advance(font, n[CURSOR]) == 0)
      {
         found.Add($"warning: the menu's cursor glyph {n[CURSOR]} is not in the window's font (nothing is drawn)");
      }

      if (n["cursor_width"] != 0 && n["cursor_x"] + n["cursor_width"] > n["option_x"])
      {
         found.Add($"warning: a cursor move clears {n["cursor_width"]} pixels from {n["cursor_x"]}, into the options " +
                   $"at {n["option_x"]}");
      }

      return found;
   }

   private static MenuSetting setting_of(string name)
   {
      if (TextBoxCompiler.MENU.TryGetValue(name, out (int lowest, int highest) range))
      {
         return new MenuSetting(name, MenuSettingKind.Number, range.lowest, range.highest, [], name == CURSOR ? null
                                : 0L);
      }

      if (TextBoxCompiler.MENU_WORDS.TryGetValue(name, out IReadOnlyList<(string word, string constant)>? pairs))
      {
         List<string> words = pairs.Select(p => p.word).ToList();
         return new MenuSetting(name, MenuSettingKind.Word, 0, words.Count - 1, words, words[0]);
      }

      return name == CANCEL_KEYS
         ? new MenuSetting(name, MenuSettingKind.Keys, 0, 0, TextBoxCompiler.PAD_KEYS, new JsonArray(["B"]))
         : new MenuSetting(name, MenuSettingKind.Sprite, 0, 0, [], null);
   }
}
