using System.Text.RegularExpressions;
using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Boxes;

/// <summary>A style of an older editor that became an asset.</summary>
/// <param name="name">Its name there.</param>
/// <param name="key">Its key now.</param>
/// <param name="dropped">The settings the engine does not have.</param>
public sealed record MovedStyle(string name, string key, IReadOnlyList<string> dropped);

/// <summary>The edits of an asset manifest's text box styles. Every change runs inside the document's edit.</summary>
public static partial class BoxStyles
{
   private const string KEY_PREFIX = "text_box:";
   private const string OLD_STYLES = "text_boxes";
   private const string PREVIEW = "preview";
   private const string COLORS = "colors";
   private const int ENTRIES = 2;

   private static readonly string[] arrow_keys = ["delay", "height", "image", "steps"];

   /// <summary>The style with a key.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public static JsonObject style(Document manifest, string key)
   {
      return manifest.assets(TextBoxFonts.KIND).FirstOrDefault(s => s.text("key") == key) ??
             throw new DocumentError($"no text box style {JsonText.repr(key)}");
   }

   /// <summary>Adds a style: a new one, or a copy of another.</summary>
   /// <returns>Its whole key.</returns>
   public static string add(Document manifest, string key, string? font = null, string? like = null)
   {
      key = full_key(key);
      manifest.check_new_key(key);
      JsonObject added = like is null ? new_style(key, font) : JsonValues.copy_object(style(manifest, like));
      added["key"] = key;

      if (font is not null)
      {
         added["font"] = font;
      }

      manifest.data.array_or_new("assets").Add(added);
      return key;
   }

   /// <summary>The key with its kind in front.</summary>
   /// <exception cref="DocumentError">It is empty.</exception>
   public static string full_key(string key)
   {
      key = key.Trim();
      return key.Length == 0 ? throw new DocumentError("a style has a key (text_box:NAME)")
         : key.StartsWith(KEY_PREFIX, StringComparison.Ordinal) ? key : KEY_PREFIX + key;
   }

   /// <summary>Removes a style.</summary>
   public static void remove(Document manifest, string key)
   {
      JsonObject removed = style(manifest, key);
      manifest.data.array("assets")!.RemoveAll(a => ReferenceEquals(a, removed));
   }

   /// <summary>Renames a style.</summary>
   public static void rename(Document manifest, string key, string to)
   {
      JsonObject renamed = style(manifest, key);
      to = full_key(to);
      manifest.check_new_key(to, renamed);
      renamed["key"] = to;
   }

   /// <summary>Sets a style's font; nothing takes it out.</summary>
   public static void set_font(Document manifest, string key, string? font)
   {
      set_or_remove(style(manifest, key), "font", string.IsNullOrEmpty(font) ? null : font);
   }

   /// <summary>Sets a number or a word of the window or the frame; null leaves it out.</summary>
   public static void set_value(Document manifest, string key, string group, string name, object? value)
   {
      JsonObject found = style(manifest, key);
      BoxSetting setting = BoxSettings.of(group, name) ??
                           throw new DocumentError($"the engine's text_box has no {group} setting {JsonText.repr(name)}");

      if (setting.words.Count > 0 && value is not null && !(value is string word && setting.words.Contains(word)))
      {
         throw new DocumentError($"{name} is one of {string.Join(", ", setting.words)}");
      }

      if (setting.words.Count == 0 && value is not null &&
          !AssetInput.is_number(value, setting.lowest, setting.highest))
      {
         throw new DocumentError($"{name} is {setting.lowest}-{setting.highest}");
      }

      set_part(found, group, name, value);
   }

   /// <summary>Sets the colors the game loads for the window; null leaves them to the game.</summary>
   public static void set_palette(Document manifest, string key, IReadOnlyList<string>? colors)
   {
      set_or_remove(style(manifest, key), BoxStyle.PALETTE, checked_palette(colors));
   }

   /// <summary>Sets the frame's own colors; null takes the window's.</summary>
   public static void set_frame_palette(Document manifest, string key, IReadOnlyList<string>? colors)
   {
      set_part(style(manifest, key), BoxSettings.FRAME, BoxStyle.PALETTE, checked_palette(colors));
   }

   /// <summary>Sets the frame's picture; null takes it out.</summary>
   public static void set_frame_image(Document manifest, string key, string? path)
   {
      set_part(style(manifest, key), BoxSettings.FRAME, BoxStyle.FRAME_IMAGE, path is null ? null
               : relative_path(path));
   }

   /// <summary>Sets the window's arrow picture ("image", "height", "steps", "delay"); null takes it out.</summary>
   public static void set_arrow(Document manifest, string key, JsonObject? arrow)
   {
      JsonObject found = style(manifest, key);

      if (arrow is not null)
      {
         List<string> unknown = arrow.Keys.Where(k => !arrow_keys.Contains(k)).Order(PythonText.order).ToList();

         if (unknown.Count > 0)
         {
            throw new DocumentError($"an arrow image has no setting {string.Join(", ", unknown)} " +
                                    $"(it takes {string.Join(", ", arrow_keys)})");
         }

         arrow = JsonValues.copy_object(arrow);
         arrow["image"] = relative_path(PythonValues.is_true(arrow.get("image")) ? PythonValues.text_of(arrow["image"])
                                        : "");
      }

      set_part(found, BoxSettings.WINDOW, BoxStyle.ARROW_IMAGE, arrow);
   }

   /// <summary>Sets the font a text's Font control picks; nothing takes it out.</summary>
   public static void set_control_font(Document manifest, string key, int number, string? font)
   {
      if (number is < 0 or >= TextBoxCompiler.MAX_FONTS)
      {
         throw new DocumentError($"a Font control's number is 0-{TextBoxCompiler.MAX_FONTS - 1}");
      }

      JsonObject found = style(manifest, key);
      JsonObject fonts = found.child_or_new("fonts");
      set_or_remove(fonts, $"{number}", string.IsNullOrEmpty(font) ? null : font);

      if (fonts.Count == 0)
      {
         found.Remove("fonts");
         return;
      }

      JsonObject ordered = [];

      foreach ((string at, object? name) in fonts.OrderBy(f => PythonValues.whole(f.Key)))
      {
         ordered[at] = name;
      }

      found["fonts"] = ordered;
   }

   /// <summary>Sets the colors the preview shows for what the game loads.</summary>
   public static void set_preview_colors(Document manifest, string key, IReadOnlyList<string> colors)
   {
      JsonObject preview = BoxStyle.preview_or_new(style(manifest, key));

      if (colors.Count > TextPens.BANK_COLORS)
      {
         throw new DocumentError($"colors are at most {TextPens.BANK_COLORS} hex colours (#rrggbb)");
      }

      preview[COLORS] = parsed(colors);
   }

   /// <summary>Sets the entries of a generated frame's two lines.</summary>
   public static void set_frame_entries(Document manifest, string key, IReadOnlyList<int> entries)
   {
      JsonObject preview = BoxStyle.preview_or_new(style(manifest, key));

      if (entries.Count != ENTRIES || entries.Any(e => e is < 0 or >= TextPens.BANK_COLORS))
      {
         throw new DocumentError($"frame_entries are {ENTRIES} palette entries (outer, inner)");
      }

      preview[BoxStyle.FRAME_ENTRIES] = new JsonArray(entries.Select(e => (object?)(long)e));
   }

   /// <summary>The styles an older editor kept beside the assets.</summary>
   public static IReadOnlyList<JsonObject> old_styles(Document manifest)
   {
      return (manifest.data.child("editor")?.array(OLD_STYLES) ?? []).objects().ToList();
   }

   /// <summary>Makes assets of the styles an older editor kept beside them.</summary>
   public static List<MovedStyle> move_old_styles(Document manifest)
   {
      List<MovedStyle> moved = [];

      foreach (JsonObject old in old_styles(manifest))
      {
         string name = PythonValues.text_of(old.get("name", "style"));
         string wanted = KEY_PREFIX +
            (other_characters().Replace(name, "_").Trim('_').ToUpperInvariant() is { Length: > 0 } made
                                          ? made : "STYLE");
         string key = Enumerable.Range(1, manifest.assets().Count() + 1).Select(n => n == 1 ? wanted : $"{wanted}_{n}")
                                .First(k => manifest.find_asset(k) is null);
         JsonObject asset = new() { ["key"] = key, ["kind"] = TextBoxFonts.KIND };
         List<string> dropped = [];

         if (PythonValues.is_true(old.get("font")))
         {
            asset["font"] = old["font"];
         }

         foreach (string group in (string[])[BoxSettings.WINDOW, BoxSettings.FRAME])
         {
            if (known_settings(old.child(group) ?? [], group, dropped) is { Count: > 0 } kept)
            {
               asset[group] = kept;
            }
         }

         if (old.child(PREVIEW) is JsonObject preview)
         {
            asset["editor"] = new JsonObject { [PREVIEW] = JsonValues.copy_object(preview) };
         }

         manifest.data.array_or_new("assets").Add(asset);
         moved.Add(new MovedStyle(name, key, dropped));
      }

      if (manifest.data.child("editor") is JsonObject editor)
      {
         editor.Remove(OLD_STYLES);

         if (editor.Count == 0)
         {
            manifest.data.Remove("editor");
         }
      }

      return moved;
   }

   /// <summary>The box of a text table that fits a style: the width of its lines, and how many there are.</summary>
   public static (int width, int lines) table_box(JsonObject style)
   {
      int width = BoxStyle.window(style, "width") * BoxLimits.TILE - BoxStyle.window(style, "left");
      return (Math.Max(width, 0), BoxStyle.window(style, "lines"));
   }

   /// <summary>Gives a text table the box that fits a style, inside the table's edit.</summary>
   public static void fit_table(Document table, JsonObject style)
   {
      (int width, int lines) = table_box(style);
      JsonObject box = [];

      if (table.data.child("box")?.get("font") is object font)
      {
         box["font"] = font;
      }

      (box["width"], box["lines"]) = ((long)width, (long)lines);
      table.data["box"] = box;

      try
      {
         AssetExpansion.table_texts(table.data, table.path);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }
   }

   private static JsonObject known_settings(JsonObject old, string group, List<string> dropped)
   {
      JsonObject kept = [];

      foreach ((string name, object? value) in old)
      {
         if (name == "arrow" && value is long and TextCodes.END)
         {
            // The older way to say that there is none.
            continue;
         }

         if (BoxSettings.of(group, name) is { words.Count: 0 } setting &&
             AssetInput.is_number(value, setting.lowest, setting.highest))
         {
            kept[name] = value;
         }
         else
         {
            dropped.Add($"{group}.{name}");
         }
      }

      return kept;
   }

   private static JsonObject new_style(string key, string? font)
   {
      JsonObject made = new() { ["key"] = key, ["kind"] = TextBoxFonts.KIND };

      if (!string.IsNullOrEmpty(font))
      {
         made["font"] = font;
      }

      made[BoxSettings.WINDOW] = new JsonObject
      {
         ["x"] = 2L, ["y"] = 15L, ["width"] = 26L, ["height"] = 4L, ["top"] = 1L, ["lines"] = 2L, ["background"] = 1L,
         ["ink"] = 2L, ["shadow"] = 3L,
      };
      made[BoxSettings.FRAME] = new JsonObject { ["pad_left"] = 1L };
      made["editor"] = new JsonObject
      {
         [PREVIEW] = new JsonObject
         {
            [BoxStyle.FRAME_ENTRIES] = new JsonArray(BoxStyle.NEW_ENTRIES.Select(e => (object?)(long)e)),
            [COLORS] = new JsonArray(TextPens.default_colors().Select(c => c.ToString())),
         },
      };
      return made;
   }

   private static void set_or_remove(JsonObject target, string name, object? value)
   {
      if (value is null)
      {
         target.Remove(name);
      }
      else
      {
         target[name] = value;
      }
   }

   /// <summary>Sets a value of a part of the style; a part left empty goes.</summary>
   private static void set_part(JsonObject style, string group, string name, object? value)
   {
      JsonObject part = style.child_or_new(group);
      set_or_remove(part, name, value);

      if (part.Count == 0)
      {
         style.Remove(group);
      }
   }

   private static JsonArray? checked_palette(IReadOnlyList<string>? colors)
   {
      // Entry 0 is clear, so a palette gives the others.
      const int MOST = TextPens.BANK_COLORS - 1;
      return colors is null ? null : colors.Count is > 0 and <= MOST ? parsed(colors)
         : throw new DocumentError($"a palette is 1-{MOST} colours (#rrggbb) for entries 1-{MOST}");
   }

   private static JsonArray parsed(IReadOnlyList<string> colors)
   {
      return new JsonArray(colors.Select(c => Rgb.parse(c).ToString()));
   }

   private static string relative_path(string path)
   {
      string text = PathText.unified(path.Trim());

      if (text.Length == 0 || text.StartsWith('/') || drive().IsMatch(text))
      {
         throw new DocumentError("an image is a path relative to the manifest");
      }

      return string.Join('/', text.Split('/').Where(part => part is not ("" or "."))) is { Length: > 0 } tidy ? tidy
         : ".";
   }

   [GeneratedRegex("[^A-Za-z0-9]+")]
   private static partial Regex other_characters();

   [GeneratedRegex("^[A-Za-z]:")]
   private static partial Regex drive();
}
