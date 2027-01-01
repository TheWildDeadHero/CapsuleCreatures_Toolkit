using Jade.Core.Assets.Boxes;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Menus;

/// <summary>What the editor keeps to try a style's menu: its options and the keys pressed.</summary>
public sealed class MenuPreview
{
   /// <summary>A menu of one column.</summary>
   public const string COLUMN = "column";

   /// <summary>A menu with several columns.</summary>
   public const string GRID = "grid";

   /// <summary>A menu that scrolls.</summary>
   public const string LIST = "list";

   /// <summary>A question.</summary>
   public const string YES_NO = "yes_no";

   private const string PREVIEW = "menu_preview";
   private const int DEFAULT_COLUMNS = 2;
   private const int DEFAULT_SHOWN = 4;
   private const int REPEATS = 2;

   /// <summary>The kinds of menus.</summary>
   public static readonly IReadOnlyList<string> KINDS = [COLUMN, GRID, LIST, YES_NO];

   /// <summary>The options of a question that names none.</summary>
   public static readonly IReadOnlyList<string> YES_NO_ITEMS = ["Yes", "No"];

   private static readonly string[] new_items = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh"];
   private static readonly long[] new_repeat = [40, 5];

   private static readonly OrderedDictionary<string, string> meanings = new()
   {
      ["kind"] = "one of KINDS", ["items"] = "a list of option texts (text:KEY: a table's text)",
      ["columns"] = "grid columns (2 or more)", ["option_width"] = "grid pixels per column (0: fitted)",
      ["shown"] = "list rows shown", ["cursor"] = "the first option under the cursor",
      ["cancel"] = "a cancel key answers (true / false)", ["script"] = "the keys (parse_script())",
      ["repeat"] = "[start, every] frames of the pad's repeat", ["fit"] = "the window fitted to the options",
      ["x"] = "the window's column (cells)", ["y"] = "its row",
   };

   private readonly JsonObject given;

   private MenuPreview(JsonObject style)
   {
      given = style.child("editor")?.child(PREVIEW) ?? [];
      cells = (long)BoxStyle.window(style, "width") * BoxStyle.window(style, "height");
   }

   private readonly long cells;

   /// <summary>One of <see cref="KINDS"/>.</summary>
   public string kind => given.text("kind") ?? COLUMN;

   /// <summary>The options' texts.</summary>
   public IReadOnlyList<string> items => given.array("items")?.Select(PythonValues.text_of).ToList() ?? [.. new_items];

   /// <summary>A grid's columns.</summary>
   public int columns => number("columns", DEFAULT_COLUMNS);

   /// <summary>Pixels per column of a grid; 0 fits them.</summary>
   public int option_width => number("option_width", 0);

   /// <summary>The rows of a list on show.</summary>
   public int shown => number("shown", DEFAULT_SHOWN);

   /// <summary>The option under the cursor at first.</summary>
   public int cursor => number("cursor", 0);

   /// <summary>Whether a cancel key answers.</summary>
   public bool cancel => given.get("cancel", true) is not false;

   /// <summary>The keys pressed.</summary>
   public string script => given.text("script") ?? "down down a";

   /// <summary>Frames before the first repeat of a held key, and between repeats.</summary>
   public (int start, int every) repeat
   {
      get
      {
         JsonArray? pair = given.array("repeat");
         int at(int place) => (int)(pair?.ElementAtOrDefault(place) as long? ?? new_repeat[place]);
         return (at(0), at(1));
      }
   }

   /// <summary>Whether the window takes the size of its options.</summary>
   public bool fit => given.get("fit") as bool? ?? cells <= 1;

   /// <summary>The window's column in the preview, or null for the style's.</summary>
   public long? x => given.get("x") as long?;

   /// <summary>The window's row in the preview, or null for the style's.</summary>
   public long? y => given.get("y") as long?;

   /// <summary>Reads a style's.</summary>
   public static MenuPreview of(JsonObject style) => new(style);

   /// <summary>Sets a setting; null leaves it out.</summary>
   public static void set(Document manifest, string key, string name, object? value)
   {
      if (!meanings.TryGetValue(name, out string? meaning))
      {
         throw new DocumentError($"a menu preview has no setting {JsonText.repr(name)} " +
                                 $"({string.Join(", ", meanings.Keys)})");
      }

      if (value is not null && !is_right(name, value))
      {
         throw new DocumentError($"menu preview {name} is {meaning}");
      }

      if (name == "script" && value is string script)
      {
         MenuKeys.parse(script);
      }

      JsonObject preview = BoxStyles.style(manifest, key).child_or_new("editor").child_or_new(PREVIEW);

      if (value is null)
      {
         preview.Remove(name);
      }
      else
      {
         preview[name] = value;
      }
   }

   private int number(string name, int missing) => (int)(given.get(name) as long? ?? missing);

   private static bool is_right(string name, object value)
   {
      return name switch
      {
         "kind" => KINDS.Contains(value as string),
         "items" => value is JsonArray items && items.All(i => i is string),
         "cancel" or "fit" => value is bool,
         "script" => value is string,
         "repeat" => value is JsonArray { Count: REPEATS } pair &&
            AssetInput.numbers(pair, 0, int.MaxValue) is not null,
         _ => AssetInput.is_number(value, 0, int.MaxValue),
      };
   }
}
