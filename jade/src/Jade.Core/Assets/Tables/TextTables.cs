using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Tables;

/// <summary>A text of a text table.</summary>
/// <param name="key">Its key.</param>
/// <param name="text">The text, with markup.</param>
/// <param name="wrap">Its wrap mode.</param>
/// <param name="font">Its font's name, or null for the box's.</param>
/// <param name="is_explicit">Whether the entry names its wrap mode or font itself.</param>
internal sealed record TextRow(string key, string text, string wrap, string? font, bool is_explicit);

/// <summary>A table's box, which its texts must fit.</summary>
/// <param name="font">The font's name, or null.</param>
/// <param name="width">Pixels in a line, or 0.</param>
/// <param name="lines">Lines in a page, or 0 for the usual number.</param>
internal sealed record TableBox(string? font, int width, int lines);

/// <summary>The texts of a text table (capsule.texts/1) and their changes; each is undone as one step.</summary>
internal static partial class TextTables
{
   /// <summary>The authored breaks stay.</summary>
   public const string ORIGINAL = "original";

   /// <summary>Lines are broken to the box. The mode of an entry that names none.</summary>
   public const string AUTO = "auto";

   private const string TEXTS = "texts";
   private const string TEXT = "text";
   private const string WRAP = "wrap";
   private const string FONT = "font";
   private const string BOX = "box";
   private const string LANGUAGE = "language";

   /// <summary>The wrap modes.</summary>
   public static IReadOnlyList<string> wrap_modes { get; } = [ORIGINAL, AUTO];

   /// <summary>The texts, in the table's order.</summary>
   public static List<TextRow> rows(Document table)
   {
      return (table.data.child(TEXTS) ?? []).Select(entry => row_of(entry.Key, entry.Value)).OfType<TextRow>().ToList();
   }

   /// <summary>A text by its key.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static TextRow entry(Document table, string key)
   {
      return table.data.child(TEXTS) is JsonObject texts && texts.TryGetValue(key, out object? value) &&
             row_of(key, value) is TextRow row ? row : throw no_text(key);
   }

   /// <summary>The names of the table's fonts.</summary>
   public static List<string> fonts(Document table) => table.data.child("fonts")?.Keys.ToList() ?? [];

   /// <summary>The table's box, or null.</summary>
   public static TableBox? box(Document table)
   {
      return table.data.child(BOX) is not { Count: > 0 } box ? null
         : new TableBox(box.text(FONT), (int)box.integer("width", 0), (int)box.integer("lines", 0));
   }

   /// <summary>The file of one of the table's fonts, or null.</summary>
   public static string? font_path(Document table, string? name)
   {
      return name is not null && table.data.child("fonts")?.text(name) is string relative
         ? PathText.real(Path.Combine(table.folder, relative)) : null;
   }

   // -- changes; each works inside Document.edit ------------------------------------------------------------------

   /// <summary>Changes a text.</summary>
   public static void set_text(Document table, string key, string text)
   {
      JsonObject texts = texts_with(table, key);

      if (texts[key] is JsonObject settings)
      {
         settings[TEXT] = text;
      }
      else
      {
         texts[key] = text;
      }

      check(table);
   }

   /// <summary>Changes a text's wrap mode.</summary>
   public static void set_wrap(Document table, string key, string wrap)
   {
      if (!wrap_modes.Contains(wrap))
      {
         throw new DocumentError($"wrap is one of {string.Join(", ", wrap_modes)}");
      }

      JsonObject texts = texts_with(table, key);

      if (texts[key] is JsonObject || wrap != AUTO)
      {
         settings_of(texts, key)[WRAP] = wrap;
         check(table);
      }
   }

   /// <summary>Changes a text's font; null: the box's.</summary>
   public static void set_font(Document table, string key, string? font)
   {
      JsonObject texts = texts_with(table, key);

      if (texts[key] is not JsonObject && font is null)
      {
         return;
      }

      JsonObject settings = settings_of(texts, key);

      if (font is null)
      {
         settings.Remove(FONT);
      }
      else
      {
         settings[FONT] = font;
      }

      check(table);
   }

   /// <summary>Adds an empty text.</summary>
   /// <param name="table">The table.</param>
   /// <param name="key">Its key, "namespace:NAME".</param>
   /// <param name="taken">Keys the build's other tables have.</param>
   public static void add(Document table, string key, IReadOnlyCollection<string> taken)
   {
      JsonObject texts = table.data.child_or_new(TEXTS);
      check_key(key);

      if (texts.ContainsKey(key) || taken.Contains(key))
      {
         throw new DocumentError($"there is a text {JsonText.repr(key)} already");
      }

      texts[key] = "";
      check(table);
   }

   /// <summary>Removes a text.</summary>
   public static void remove(Document table, string key) => texts_with(table, key).Remove(key);

   /// <summary>Gives a text another key; it keeps its place.</summary>
   /// <param name="table">The table.</param>
   /// <param name="old">Its key.</param>
   /// <param name="key">Its new key.</param>
   /// <param name="taken">Keys the build's other tables have.</param>
   public static void rename(Document table, string old, string key, IReadOnlyCollection<string> taken)
   {
      JsonObject texts = texts_with(table, old);
      check_key(key);

      if (key != old && (texts.ContainsKey(key) || taken.Contains(key)))
      {
         throw new DocumentError($"there is a text {JsonText.repr(key)} already");
      }

      JsonObject renamed = [];

      foreach ((string name, object? value) in texts)
      {
         renamed[name == old ? key : name] = value;
      }

      table.data[TEXTS] = renamed;
   }

   /// <summary>Changes the box; what is null is left out, and a box of nothing is no box.</summary>
   public static void set_box(Document table, string? font, long? width, long? lines)
   {
      JsonObject box = [];

      foreach ((string name, object? value) in new (string, object?)[] { (FONT, font), ("width", width),
                                                                         ("lines", lines) })
      {
         if (value is < 0L)
         {
            throw new DocumentError($"the box's {name} is a number of pixels or lines");
         }

         if (value is not null)
         {
            box[name] = value;
         }
      }

      if (box.Count > 0)
      {
         table.data[BOX] = box;
      }
      else
      {
         table.data.Remove(BOX);
      }

      check(table);
   }

   /// <summary>Changes the table's language; null or empty: every language.</summary>
   public static void set_language(Document table, string? language)
   {
      if (language is not { Length: > 0 })
      {
         table.data.Remove(LANGUAGE);
      }
      else if (language_code().IsMatch(language))
      {
         table.data[LANGUAGE] = language;
      }
      else
      {
         throw new DocumentError($"{JsonText.repr(language)} is not a language code (letters, digits, - or _)");
      }

      check(table);
   }

   private static TextRow? row_of(string key, object? value)
   {
      return value switch
      {
         string text => new TextRow(key, text, AUTO, null, false),
         JsonObject settings => new TextRow(key, shown(settings, TEXT, ""), shown(settings, WRAP, AUTO),
                                            settings.text(FONT),
                                            settings.ContainsKey(WRAP) || settings.ContainsKey(FONT)),
         _ => null,
      };
   }

   private static string shown(JsonObject settings, string name, string missing)
   {
      return PythonValues.text_of(settings.get(name, missing));
   }

   private static JsonObject texts_with(Document table, string key)
   {
      return table.data.child(TEXTS) is JsonObject texts && texts.ContainsKey(key) ? texts : throw no_text(key);
   }

   private static JsonObject settings_of(JsonObject texts, string key)
   {
      if (texts[key] is not JsonObject settings)
      {
         texts[key] = settings = new JsonObject { [TEXT] = texts[key] };
      }

      return settings;
   }

   private static DocumentError no_text(string key) => new($"the table has no text {JsonText.repr(key)}");

   private static void check_key(string key)
   {
      try
      {
         AssetInput.key_of(key, "asset");
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   /// <summary>A table the compiler refuses is no change to keep.</summary>
   private static void check(Document table)
   {
      try
      {
         AssetExpansion.table_texts(table.data, table.path);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   [GeneratedRegex(@"\A[A-Za-z0-9][A-Za-z0-9_-]*\z")]
   private static partial Regex language_code();
}
