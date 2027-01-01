using System.Collections.Frozen;
using System.Globalization;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Assets;

/// <summary>Compiles text box styles.</summary>
public static class TextBoxCompiler
{
   /// <summary>Pixels across an arrow's picture.</summary>
   public const int ARROW_WIDTH = 8;

   /// <summary>Most rows of an arrow's picture.</summary>
   public const int MAX_ARROW_ROWS = 255;

   /// <summary>Pixels per side of a frame's picture: three by three tiles.</summary>
   public const int FRAME_PIXELS = 24;

   /// <summary>Most fonts the Font control picks from.</summary>
   public const int MAX_FONTS = 255;

   private const int PIXEL_BITS = 4;
   private const int MAX_BYTE = 255;
   private const int MAX_CODE = 254;
   private const int MAX_SOUND = 65535;
   private const int MAX_CELL = 63;
   private const int MAX_SIZE = 32;
   private const int MAX_TILE = 1023;
   private const int MAX_BANK = 15;
   private const int MAX_PAD = 31;
   private const int MAX_BG = 3;

   /// <summary>The window's numbers with their ranges.</summary>
   public static readonly IReadOnlyDictionary<string, (int lowest, int highest)> WINDOW =
      new OrderedDictionary<string, (int, int)>
      {
         ["bg"] = (0, MAX_BG), ["char_block"] = (0, MAX_BG), ["first_tile"] = (0, MAX_TILE),
         ["palette_bank"] = (0, MAX_BANK), ["x"] = (0, MAX_CELL), ["y"] = (0, MAX_CELL), ["width"] = (1, MAX_SIZE),
         ["height"] = (1, MAX_SIZE), ["left"] = (0, MAX_BYTE), ["top"] = (0, MAX_BYTE), ["lines"] = (1, MAX_BYTE),
         ["ink"] = (0, MAX_BANK), ["shadow"] = (0, MAX_BANK), ["background"] = (0, MAX_BANK),
         ["frames_per_char"] = (0, MAX_BYTE), ["scroll_speed"] = (0, MAX_BYTE), ["arrow"] = (0, MAX_CODE),
         ["char_delay"] = (0, MAX_BYTE), ["lead_frames"] = (0, MAX_BYTE),
      };

   /// <summary>The words of the window's typing, in the engine's order.</summary>
   public static readonly IReadOnlyList<string> TYPING = ["interval", "counter"];

   /// <summary>The words of the window's speedup, in the engine's order.</summary>
   public static readonly IReadOnlyList<string> SPEEDUP = ["rest", "per_frame", "none"];

   /// <summary>The frame's numbers with their ranges.</summary>
   public static readonly IReadOnlyDictionary<string, (int lowest, int highest)> FRAME =
      new OrderedDictionary<string, (int, int)>
      {
         ["first_tile"] = (0, MAX_TILE), ["palette_bank"] = (0, MAX_BANK), ["pad_left"] = (0, MAX_PAD),
         ["pad_top"] = (0, MAX_PAD), ["pad_right"] = (0, MAX_PAD), ["pad_bottom"] = (0, MAX_PAD),
      };

   /// <summary>The menu's numbers with their ranges.</summary>
   public static readonly IReadOnlyDictionary<string, (int lowest, int highest)> MENU =
      new OrderedDictionary<string, (int, int)>
      {
         ["option_x"] = (0, MAX_BYTE), ["cursor_x"] = (0, MAX_BYTE), ["top"] = (0, MAX_BYTE),
         ["row_height"] = (0, MAX_BYTE), ["cursor_width"] = (0, MAX_BYTE), ["cursor_height"] = (0, MAX_BYTE),
         ["cursor"] = (0, MAX_CODE), ["wrap_above"] = (0, MAX_BYTE), ["input_delay"] = (0, MAX_BYTE),
         ["sound_move"] = (0, MAX_SOUND), ["sound_choose"] = (0, MAX_SOUND), ["sound_cancel"] = (0, MAX_SOUND),
         ["sound_open"] = (0, MAX_SOUND), ["arrow_up"] = (0, MAX_BYTE), ["arrow_down"] = (0, MAX_BYTE),
         ["arrow_amplitude"] = (0, MAX_BYTE), ["arrow_speed"] = (0, MAX_BYTE),
      };

   /// <summary>The menu's words, each with the engine's constant.</summary>
   public static readonly IReadOnlyDictionary<string, IReadOnlyList<(string word, string constant)>> MENU_WORDS =
      new OrderedDictionary<string, IReadOnlyList<(string, string)>>
      {
         ["wrap"] = [("never", "kWrapNever"), ("always", "kWrapAlways"), ("above", "kWrapAbove")],
         ["move_keys"] = [("pressed", "kMovePressed"), ("repeated", "kMoveRepeated")],
         ["move_sound"] = [("when_moved", "kSoundWhenMoved"), ("always", "kSoundAlways")],
         ["order"] = [("one_action", "kOneAction"), ("every_key", "kEveryKey")],
      };

   /// <summary>The pad's keys, in the order of their bits.</summary>
   public static readonly IReadOnlyList<string> PAD_KEYS =
      ["A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L", "X", "Y"];

   /// <summary>The menu's settings in the engine's order.</summary>
   public static readonly IReadOnlyList<string> MENU_ORDER =
      ["option_x", "cursor_x", "top", "row_height", "cursor_width", "cursor_height", "cursor", "wrap", "wrap_above",
       "input_delay", "move_keys", "move_sound", "order", "cancel_keys", "sound_move", "sound_choose",
       "sound_cancel", "sound_open", "arrow_sprite", "arrow_up", "arrow_down", "arrow_amplitude", "arrow_speed"];

   /// <summary>The keys of a text box style.</summary>
   internal static readonly FrozenSet<string> KEYS =
      ["key", "kind", "font", "fonts", "window", "frame", "menu", "palette"];

   private static readonly FrozenSet<string> arrow_keys = ["image", "height", "steps", "delay"];
   private static readonly FrozenSet<string> menu_keys = MENU_ORDER.ToFrozenSet();
   private static readonly FrozenSet<string> window_keys = WINDOW.Keys.Concat(["typing", "speedup"]).ToFrozenSet();
   private static readonly FrozenSet<string> frame_keys = FRAME.Keys.ToFrozenSet();

   /// <summary>Compiles a style.</summary>
   public static CompiledTextBox compile(JsonObject asset, AssetInput input, string where)
   {
      JsonObject? window_given = without(asset.get("window", new JsonObject()), "arrow_image");
      object? arrow = asset.child("window")?.get("arrow_image");
      Dictionary<string, int> window = numbers(window_given, WINDOW, window_keys, where, "window");
      window["typing"] = word(window_given!, "typing", TYPING, where);
      window["speedup"] = word(window_given!, "speedup", SPEEDUP, where);
      JsonObject? frame_given = asset.child("frame");
      Dictionary<string, int> frame = numbers(without(asset.get("frame", new JsonObject()), "image", "palette"), FRAME,
                                              frame_keys, where, "frame");
      SortedDictionary<int, uint> fonts = fonts_of(asset, where);
      CompiledArrow? picture = arrow is null ? null : compile_arrow(arrow, input, where);
      Dictionary<string, string>? menu = asset.ContainsKey("menu") ? compile_menu(asset.get("menu"), where) : null;
      int[]? palette = palette_of(asset, $"{where} palette");
      int[]? frame_palette = palette_of(frame_given, $"{where} frame palette");
      uint[]? frame_tiles = frame_given?.ContainsKey("image") == true
         ? compile_frame(frame_given.get("image"), input, where)
         : null;
      return new CompiledTextBox
      {
         key = PythonValues.text_of(asset.get("key")), font = font_key(asset.get("font"), "font", where), fonts = fonts,
         window = window, frame = frame, arrow = picture, menu = menu, palette = palette,
         frame_palette = frame_palette, frame_tiles = frame_tiles,
      };
   }

   private static JsonObject? without(object? value, params string[] keys)
   {
      if (value is not JsonObject given)
      {
         return null;
      }

      JsonObject kept = [];

      foreach ((string key, object? entry) in given)
      {
         if (!keys.Contains(key))
         {
            kept[key] = entry;
         }
      }

      return kept;
   }

   private static Dictionary<string, int> numbers(
      JsonObject? given, IReadOnlyDictionary<string, (int lowest, int highest)> ranges, FrozenSet<string> allowed,
      string where, string what)
   {
      if (given is null)
      {
         throw new ManifestError($"{where}: {what} is an object of settings");
      }

      Manifests.check_keys(given, allowed, $"{where}: {what}");
      Dictionary<string, int> found = [];

      foreach ((string key, object? value) in given)
      {
         if (ranges.TryGetValue(key, out (int lowest, int highest) range))
         {
            found[key] = AssetInput.is_number(value, range.lowest, range.highest) ? (int)(long)value!
               : throw new ManifestError($"{where}: {what} {key} must be {range.lowest}-{range.highest}");
         }
      }

      return found;
   }

   private static int word(JsonObject window, string key, IReadOnlyList<string> words, string where)
   {
      int place = window.get(key, words[0]) is string given ? words.ToList().IndexOf(given) : -1;
      return place >= 0 ? place
         : throw new ManifestError($"{where}: window {key} is one of {string.Join(", ", words)}");
   }

   private static uint font_key(object? value, string what, string where)
   {
      return value is string ? AssetInput.key_of(value, $"{where} {what}")
         : throw new ManifestError($"{where}: {what} names a font asset (\"font:NAME\")");
   }

   private static SortedDictionary<int, uint> fonts_of(JsonObject asset, string where)
   {
      if (asset.get("fonts", new JsonObject()) is not JsonObject given)
      {
         throw new ManifestError($"{where}: fonts maps a Font control's number (\"0\"-\"254\") to a font asset");
      }

      SortedDictionary<int, uint> fonts = [];

      foreach ((string text, object? font) in given)
      {
         if (!int.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out int number) ||
             number >= MAX_FONTS)
         {
            throw new ManifestError($"{where}: fonts: {JsonText.repr(text)} is not a Font control number " +
                                    $"(0-{MAX_FONTS - 1})");
         }

         fonts[number] = font_key(font, $"fonts {text}", where);
      }

      return fonts;
   }

   private static int[]? palette_of(JsonObject? from, string where)
   {
      return from?.ContainsKey("palette") == true ? AssetInput.palette(from.get("palette"), [], where) : null;
   }

   /// <summary>Compiles the picture of a window's arrow.</summary>
   internal static CompiledArrow compile_arrow(object? value, AssetInput input, string where)
   {
      if (value is not JsonObject)
      {
         throw new ManifestError($"{where}: arrow_image is an object " +
                                 $"({string.Join(", ", arrow_keys.Order(StringComparer.Ordinal))})");
      }

      JsonObject arrow = Manifests.check_keys(value, arrow_keys, $"{where}: arrow_image");

      if (!AssetInput.is_relative_path(arrow.get("image")))
      {
         throw new ManifestError($"{where}: arrow_image image is a relative path with '/' separators");
      }

      string path = arrow.text("image")!;
      IndexedImage image = input.indices(path, where);

      if (image.w != ARROW_WIDTH || image.h is < 1 or > MAX_ARROW_ROWS ||
          image.indices.Any(v => v > AssetInput.MAX_PIXEL))
      {
         throw new ManifestError($"{where}: arrow_image {path} must be {ARROW_WIDTH} pixels wide, " +
                                 $"1-{MAX_ARROW_ROWS} rows, indices 0-{AssetInput.MAX_PIXEL}");
      }

      List<uint> rows = image.indices.Chunk(ARROW_WIDTH).Select(
         row => row.Select((v, x) => (uint)v << (x * PIXEL_BITS)).Aggregate((a, b) => a | b)).ToList();
      int height = AssetInput.number(arrow, "height", 1, image.h, image.h,
                                     $"{where}: arrow_image height must be 1-{image.h}");

      if (AssetInput.numbers(arrow.get("steps", new JsonArray([0L])), 0, image.h - 1) is not
          { Count: >= 1 and <= MAX_ARROW_ROWS } steps)
      {
         throw new ManifestError($"{where}: arrow_image steps are 1-{MAX_ARROW_ROWS} rows of the image " +
                                 $"(0-{image.h - 1})");
      }

      return new CompiledArrow(rows, height, steps, AssetInput.number(
         arrow, "delay", 0, MAX_ARROW_ROWS, 0, $"{where}: arrow_image delay must be 0-{MAX_ARROW_ROWS}"));
   }

   private static uint[] compile_frame(object? value, AssetInput input, string where)
   {
      if (!AssetInput.is_relative_path(value))
      {
         throw new ManifestError($"{where}: frame image is a relative path with '/' separators");
      }

      IndexedImage image = input.indices((string)value!, where);
      return image is { w: FRAME_PIXELS, h: FRAME_PIXELS } && image.indices.All(v => v <= AssetInput.MAX_PIXEL)
         ? TilePacking.pack(TilePacking.cut_all(image))
         : throw new ManifestError($"{where}: frame image {value} must be {FRAME_PIXELS}x{FRAME_PIXELS} pixels, " +
                                   $"indices 0-{AssetInput.MAX_PIXEL}");
   }

   private static Dictionary<string, string> compile_menu(object? value, string where)
   {
      if (value is not JsonObject)
      {
         throw new ManifestError($"{where}: menu is an object of settings");
      }

      JsonObject menu = Manifests.check_keys(value, menu_keys, $"{where}: menu");
      Dictionary<string, string> found = [];

      foreach ((string key, (int lowest, int highest)) in MENU)
      {
         if (menu.ContainsKey(key))
         {
            found[key] = AssetInput.number(menu, key, lowest, highest, 0,
                                           $"{where}: menu {key} must be {lowest}-{highest}")
                                   .ToString(CultureInfo.InvariantCulture);
         }
      }

      foreach ((string key, IReadOnlyList<(string word, string constant)> words) in MENU_WORDS)
      {
         if (menu.ContainsKey(key))
         {
            string? constant = words.FirstOrDefault(w => w.word == menu.text(key)).constant;
            found[key] = constant is not null ? $"ui::{constant}" : throw new ManifestError(
               $"{where}: menu {key} is one of {string.Join(", ", words.Select(w => w.word))}");
         }
      }

      if (menu.ContainsKey("cancel_keys"))
      {
         if (menu.array("cancel_keys") is not JsonArray keys ||
             !keys.All(k => k is string key && PAD_KEYS.Contains(key)))
         {
            throw new ManifestError($"{where}: menu cancel_keys lists keys of {string.Join(", ", PAD_KEYS)}");
         }

         int bits = keys.Aggregate(0, (all, key) => all | 1 << PAD_KEYS.ToList().IndexOf((string)key!));
         found["cancel_keys"] = $"0x{bits:X4}u";
      }

      if (menu.ContainsKey("arrow_sprite"))
      {
         found["arrow_sprite"] = menu.get("arrow_sprite") is string sprite
            ? $"AssetKey{{0x{AssetInput.key_of(sprite, where):X8}u}}"
            : throw new ManifestError($"{where}: menu arrow_sprite names a sprite asset (\"sprite:NAME\")");
      }

      return found;
   }
}
