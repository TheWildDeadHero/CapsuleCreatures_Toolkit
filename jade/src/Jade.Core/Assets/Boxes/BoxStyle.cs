using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Boxes;

/// <summary>Reads a text box style: its settings with what the engine takes for those left out.</summary>
public static class BoxStyle
{
   /// <summary>The key of a style's own colors, and of a frame's.</summary>
   public const string PALETTE = "palette";

   /// <summary>The key of a frame's picture.</summary>
   public const string FRAME_IMAGE = "image";

   /// <summary>The key of a window's arrow picture.</summary>
   public const string ARROW_IMAGE = "arrow_image";

   /// <summary>The key of a preview's frame line entries.</summary>
   public const string FRAME_ENTRIES = "frame_entries";

   private const string PREVIEW = "preview";
   private const string COLORS = "colors";

   /// <summary>The entries of a frame's two lines while the style names none.</summary>
   public static readonly IReadOnlyList<int> NEW_ENTRIES = [4, 5];

   /// <summary>A setting's value: a number, a word, or null when an optional one is left out.</summary>
   public static object? value(JsonObject style, string group, string name)
   {
      BoxSetting? setting = BoxSettings.of(group, name);
      object? given = style.child(group)?.get(name);
      return setting?.words.Count > 0 ? given is string word && setting.words.Contains(word) ? word : setting.missing
         : given is long ? given : setting is null ? 0L : setting.missing;
   }

   /// <summary>A setting as the engine's number.</summary>
   public static int number(JsonObject style, string group, string name)
   {
      return value(style, group, name) switch
      {
         string word => BoxSettings.of(group, name)!.words.ToList().IndexOf(word),
         long number => (int)Math.Clamp(number, int.MinValue, int.MaxValue),
         _ => name == "arrow" ? TextCodes.END : BoxSettings.LAYER_CHAR_BLOCK,
      };
   }

   /// <summary>A window setting as the engine's number.</summary>
   public static int window(JsonObject style, string name) => number(style, BoxSettings.WINDOW, name);

   /// <summary>A frame setting as the engine's number.</summary>
   public static int frame(JsonObject style, string name) => number(style, BoxSettings.FRAME, name);

   /// <summary>The settings of a window's arrow picture, or null.</summary>
   public static JsonObject? arrow_image(JsonObject style) => style.child(BoxSettings.WINDOW)?.child(ARROW_IMAGE);

   /// <summary>The file of the frame's picture, or null.</summary>
   public static string? frame_image(JsonObject style)
   {
      object? found = style.child(BoxSettings.FRAME)?.get(FRAME_IMAGE);
      return PythonValues.is_true(found) ? PythonValues.text_of(found) : null;
   }

   /// <summary>The picture an older editor showed for the frame, or null.</summary>
   public static string? preview_image(JsonObject style)
   {
      object? found = preview(style).get("frame_image");
      return PythonValues.is_true(found) ? PythonValues.text_of(found) : null;
   }

   /// <summary>The compiled arrow picture, or null when there is none or it does not compile.</summary>
   public static CompiledArrow? compiled_arrow(JsonObject style, string folder)
   {
      if (arrow_image(style) is not JsonObject arrow)
      {
         return null;
      }

      try
      {
         return TextBoxCompiler.compile_arrow(arrow, new AssetInput(folder), PythonValues.text_of(style.get("key")));
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         return null;
      }
   }

   /// <summary>How its window types and scrolls.</summary>
   public static TextWindowSettings settings(JsonObject style, string folder)
   {
      return new TextWindowSettings
      {
         width = window(style, "width"), height = window(style, "height"), left = window(style, "left"),
         top = window(style, "top"), lines = window(style, "lines"), ink = window(style, "ink"),
         shadow = window(style, "shadow"), background = window(style, "background"),
         frames_per_char = window(style, "frames_per_char"), scroll_speed = window(style, "scroll_speed"),
         arrow = value(style, BoxSettings.WINDOW, "arrow") is null ? null : window(style, "arrow"),
         typing = (TypingMode)window(style, "typing"), char_delay = window(style, "char_delay"),
         speedup = (SpeedupMode)window(style, "speedup"), lead_frames = window(style, "lead_frames"),
         picture = compiled_arrow(style, folder),
      };
   }

   /// <summary>What the editor keeps for the style's preview.</summary>
   public static JsonObject preview(JsonObject style) => style.child("editor")?.child(PREVIEW) ?? [];

   /// <summary>The preview's part of a style, made when missing.</summary>
   internal static JsonObject preview_or_new(JsonObject style) => style.child_or_new("editor").child_or_new(PREVIEW);

   /// <summary>The colors stored in the style, for entries 1 to 15, or null.</summary>
   public static List<string>? palette(JsonObject style) => texts(style.array(PALETTE));

   /// <summary>The frame's own colors, for entries 1 to 15, or null.</summary>
   public static List<string>? frame_palette(JsonObject style) => texts(style.child(BoxSettings.FRAME)?.array(PALETTE));

   /// <summary>The colors the window is drawn with.</summary>
   public static TextPens pens(JsonObject style) => pens(style, palette(style));

   /// <summary>The colors the frame is drawn with: its own, or the window's.</summary>
   public static TextPens frame_pens(JsonObject style) => pens(style, frame_palette(style) ?? palette(style));

   /// <summary>The entries of a generated frame's two lines, the outer one first.</summary>
   public static (int outer, int inner) frame_entries(JsonObject style)
   {
      JsonArray? given = preview(style).array(FRAME_ENTRIES);
      int at(int place) => given?.ElementAtOrDefault(place) is long entry ? (int)entry : NEW_ENTRIES[place];
      return (at(0), at(1));
   }

   private static List<string>? texts(JsonArray? colors) => colors?.Select(PythonValues.text_of).ToList();

   private static TextPens pens(JsonObject style, List<string>? stored)
   {
      List<Rgb> colors = TextPens.default_colors();
      List<string> given = texts(preview(style).array(COLORS)) ?? [];

      if (stored is not null)
      {
         // The first entry is the backdrop: it stays the preview's.
         given = [given.FirstOrDefault() ?? colors[0].ToString(), .. stored];
      }

      for (int i = 0; i < Math.Min(given.Count, colors.Count); i++)
      {
         try
         {
            colors[i] = Rgb.parse(given[i]);
         }
         catch (DocumentError)
         {
            // The entry keeps its usual color.
         }
      }

      return new TextPens(window(style, "ink"), window(style, "shadow"), window(style, "background"), colors);
   }
}
