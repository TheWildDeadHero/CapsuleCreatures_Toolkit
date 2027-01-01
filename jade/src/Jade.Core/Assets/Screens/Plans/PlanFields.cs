using System.Text.RegularExpressions;
using Jade.Core.Assets.Texts;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Assets.Screens.Plans;

/// <summary>What a field of a plan holds.</summary>
public enum PlanFieldKind
{
   /// <summary>A whole number.</summary>
   Number,

   /// <summary>True or false.</summary>
   Switch,

   /// <summary>One of some words.</summary>
   Word,

   /// <summary>An asset's key.</summary>
   Asset,

   /// <summary>A name.</summary>
   Name,
}

/// <summary>A field of a plan's items.</summary>
/// <param name="key">Its key.</param>
/// <param name="kind">What it holds.</param>
/// <param name="missing">Its value when an item doesn't say.</param>
/// <param name="help">What it means.</param>
/// <param name="lowest">The lowest number.</param>
/// <param name="highest">The highest number.</param>
public sealed record PlanField(string key, PlanFieldKind kind, object missing, string help, int lowest = 0,
                               int highest = 0)
{
   /// <summary>The words it may hold.</summary>
   public Func<IReadOnlyCollection<string>>? words { get; init; }

   /// <summary>The kind of asset it names.</summary>
   public string asset_kind { get; init; } = "";
}

/// <summary>The fields of a screen plan's items.</summary>
public static partial class PlanFields
{
   /// <summary>The section of the background layers.</summary>
   public const string LAYERS = "layers";

   /// <summary>The section of the palettes.</summary>
   public const string PALETTES = "palettes";

   /// <summary>The section of the text windows.</summary>
   public const string WINDOWS = "windows";

   /// <summary>The section of the sprites' tiles.</summary>
   public const string SHEETS = "sheets";

   /// <summary>The section of the sprites.</summary>
   public const string SPRITES = "sprites";

   private const int MAX_TAG = 0xFFFE;
   private const int NEW_WINDOW_COLUMNS = 8;
   private const int NEW_WINDOW_ROWS = 2;

   private static readonly Dictionary<string, bool> switch_words = new()
   {
      ["1"] = true, ["true"] = true, ["on"] = true, ["yes"] = true,
      ["0"] = false, ["false"] = false, ["off"] = false, ["no"] = false,
   };

   private static readonly Dictionary<string, PlanField[]> fields = new()
   {
      [LAYERS] =
      [
         number("bg", 0, "background layer", 0, PlanMemory.LAYERS - 1),
         number("char_block", 0, "character block of its tiles (16 KB each)", 0, PlanMemory.CHAR_BLOCKS - 1),
         number("screen_block", PlanMemory.SCREEN_BLOCKS - 1, "first screen block of its map (2 KB each)", 0,
                PlanMemory.SCREEN_BLOCKS - 1),
         number("screen_size", 0, "0 = 32x32 cells, 1 = 64x32, 2 = 32x64, 3 = 64x64 (affine: 16 << size square)", 0,
                PlanMemory.MAX_SCREEN_SIZE),
         flag("bpp8", false, "8bpp tiles (an affine layer's always are)"),
         number("priority", 0, "0 is in front", 0, PlanMemory.PRIORITIES - 1),
         number("first_tile", 0, "the tile loads and fills count from (the template's base tile)", 0,
                MapEntry.MAX_TILE),
         asset("tiles", "tiles loaded into its character block (preview)", ScreenGraphics.TILES),
         number("tiles_offset", 0, "first tile of the load, from first_tile", 0, MapEntry.MAX_TILE),
         asset("tilemap", "tilemap copied into its map as stored (preview)", ScreenGraphics.TILEMAP),
         number("tilemap_offset", 0, "first map entry the tilemap writes", 0, PlanMemory.MAX_MAP_OFFSET),
         flag("shown", true, "shown once set up (layers::show())"),
         number("scroll_x", 0, "scroll offset across, pixels", short.MinValue, short.MaxValue),
         number("scroll_y", 0, "scroll offset down, pixels", short.MinValue, short.MaxValue),
         flag("later", false, "applied later with layers::init() (not part of the Plan)"),
      ],
      [PALETTES] =
      [
         asset("palette", "the palette asset", ScreenGraphics.PALETTE),
         word("target", "bg", "BG palette memory at a bank, or OBJ memory under a tag", () =>
              ["bg", PlanPalette.SPRITES]),
         number("bank", 0, "BG: the first bank it loads into", 0, MapEntry.MAX_BANK),
         number("tag", 0, "OBJ: its palette tag (the first free bank)", 0, MAX_TAG),
         number("from_bank", 0, "the asset's first bank loaded", 0,
                ScreenColors.MAX_COLORS / ScreenColors.BANK_SIZE - 1),
         number("banks", 1, "banks loaded (OBJ: one per tag)", 1, MapEntry.BANKS),
      ],
      [WINDOWS] =
      [
         name("window"),
         number("bg", 0, "the layer it is mirrored into", 0, PlanMemory.LAYERS - 1),
         number("x", 1, "left column", 0, PlanMemory.MAX_CELLS - 1),
         number("y", 1, "top row", 0, PlanMemory.MAX_CELLS - 1),
         number("w", NEW_WINDOW_COLUMNS, "columns", 1, PlanMemory.MAX_CELLS),
         number("h", NEW_WINDOW_ROWS, "rows", 1, PlanMemory.MAX_CELLS),
         number("first_tile", 1, "its first tile in the layer's character block", 0, MapEntry.MAX_TILE),
         number("palette", 0, "its palette bank", 0, MapEntry.MAX_BANK),
         number("fill", 1, "the colour index it is cleared to (preview)", 0, ScreenColors.BANK_SIZE - 1),
      ],
      [SHEETS] =
      [
         number("tag", 1, "its tile tag", 0, MAX_TAG),
         asset("tiles", "4bpp tiles loaded (sprites::load_sheet())", ScreenGraphics.TILES),
         number("reserve", 0, "or tiles reserved for the screen to write (sprites::reserve_sheet())", 0,
                PlanMemory.SPRITE_TILES),
      ],
      [SPRITES] =
      [
         name("sprite"),
         number("sheet", 1, "its sheet's tag", 0, MAX_TAG),
         number("palette_tag", 0, "its palette's tag", 0, MAX_TAG),
         word("shape", "square", "OBJ shape (hal::video::ObjShape)", () => PlanWords.shapes.Keys),
         number("size", 1, "OBJ size 0-3 (with the shape: its pixels)", 0, PlanSprite.MAX_SIZE),
         number("x", ScreenPicture.WIDTH / 2, "centre x", short.MinValue, short.MaxValue),
         number("y", ScreenPicture.HEIGHT / 2, "centre y", short.MinValue, short.MaxValue),
         number("priority", 0, "0 is in front (over layers of the same priority)", 0, PlanMemory.PRIORITIES - 1),
         number("subpriority", 0, "lower is in front among equal priorities", 0, byte.MaxValue),
         number("frame", 0, "tile shown, from the sheet's first (an animation frame's value)", 0,
                PlanMemory.SPRITE_TILES - 1),
         flag("hflip", false, "mirrored horizontally"),
         flag("vflip", false, "mirrored vertically"),
         word("mode", "normal", "drawing mode (hal::video::ObjMode)", () => PlanWords.modes.Keys),
         word("affine", PlanSprite.PLAIN, "affine mode (double: drawn in a box twice its size)", () =>
              PlanWords.affine.Keys),
      ],
   };

   /// <summary>The sections of a plan.</summary>
   public static IReadOnlyList<string> SECTIONS { get; } = [LAYERS, PALETTES, WINDOWS, SHEETS, SPRITES];

   /// <summary>The fields of a section's items.</summary>
   public static IReadOnlyList<PlanField> of(string section) => fields[section];

   /// <summary>A field.</summary>
   /// <exception cref="DocumentError">The section has none with this key.</exception>
   public static PlanField of(string section, string key)
   {
      return fields[section].FirstOrDefault(f => f.key == key) ??
             throw new DocumentError($"{section} have no field {JsonText.repr(key)} (known: " +
                                     $"{string.Join(", ", fields[section].Select(f => f.key))})");
   }

   /// <summary>A field's value in an item: as the file has it, or what a missing one means.</summary>
   public static object? value(JsonObject item, string section, string key) => item.get(key, of(section, key).missing);

   /// <summary>A number of an item; a value of another type counts as missing.</summary>
   public static int number(JsonObject item, string section, string key)
   {
      return (int)Math.Clamp(item.get(key) as long? ?? (long)of(section, key).missing, int.MinValue, int.MaxValue);
   }

   /// <summary>Whether a switch of an item is on.</summary>
   public static bool is_on(JsonObject item, string section, string key) => item.get(key) as bool? ??
      (bool)of(section, key).missing;

   /// <summary>A text of an item.</summary>
   public static string text(JsonObject item, string section, string key) => item.text(key) ??
      (string)of(section, key).missing;

   /// <summary>Whether a text is a name a header can use: small letters, digits and "_".</summary>
   public static bool is_name(object? value) => value is string text && name_word().IsMatch(text);

   /// <summary>Checks a value, and reads it when it was typed as text.</summary>
   /// <exception cref="DocumentError">The field cannot hold it.</exception>
   public static object check(string section, string key, object? raw)
   {
      PlanField field = of(section, key);
      return field.kind switch
      {
         PlanFieldKind.Number => check_number(field, raw),
         PlanFieldKind.Switch => check_switch(field, raw),
         PlanFieldKind.Word => raw is string given && field.words!().Contains(given) ? given
            : throw new DocumentError($"{key}: one of {string.Join(", ", field.words!())}, got {JsonText.repr(raw)}"),
         _ => check_text(field, raw),
      };
   }

   /// <summary>An item with every field at its default and some set.</summary>
   public static JsonObject new_item(string section, params IEnumerable<(string key, object? value)> given)
   {
      JsonObject item = [];

      foreach (PlanField field in of(section))
      {
         item[field.key] = field.missing;
      }

      foreach ((string key, object? value) in given)
      {
         item[key] = check(section, key, value);
      }

      return item;
   }

   private static object check_number(PlanField field, object? raw)
   {
      if (raw is string text)
      {
         raw = PythonText.parse_integer(text) is { } number ? (object)(long)number
            : throw new DocumentError($"{field.key}: a number, got {JsonText.repr(raw)}");
      }

      return raw is long given && given >= field.lowest && given <= field.highest ? given
         : throw new DocumentError($"{field.key}: {field.lowest}-{field.highest}, got {JsonText.repr(raw)}");
   }

   private static object check_switch(PlanField field, object? raw)
   {
      return raw switch
      {
         bool given => given,
         string text => switch_words.TryGetValue(text.ToLowerInvariant(), out bool given) ? given
            : throw new DocumentError($"{field.key}: on or off, got {JsonText.repr(raw)}"),
         _ => throw new DocumentError($"{field.key}: true or false, got {JsonText.repr(raw)}"),
      };
   }

   private static object check_text(PlanField field, object? raw)
   {
      if (raw is not string text)
      {
         throw new DocumentError($"{field.key}: a word, got {JsonText.repr(raw)}");
      }

      if (field.kind == PlanFieldKind.Asset && text.Length > 0 &&
          !text.StartsWith($"{field.asset_kind}:", StringComparison.Ordinal))
      {
         throw new DocumentError($"{field.key}: a {field.asset_kind} key ({field.asset_kind}:NAME), got {JsonText.repr(raw)}");
      }

      return field.kind == PlanFieldKind.Name && !is_name(text)
         ? throw new DocumentError($"{field.key}: snake_case (the export's names), got {JsonText.repr(raw)}")
         : text;
   }

   private static PlanField number(string key, int missing, string help, int lowest, int highest)
   {
      return new PlanField(key, PlanFieldKind.Number, (long)missing, help, lowest, highest);
   }

   private static PlanField flag(string key, bool missing, string help) =>
      new(key, PlanFieldKind.Switch, missing, help);

   private static PlanField name(string missing) => new("name", PlanFieldKind.Name, missing, "its name (the export's)");

   private static PlanField asset(string key, string help, string kind)
   {
      return new PlanField(key, PlanFieldKind.Asset, "", help) { asset_kind = kind };
   }

   private static PlanField word(string key, string missing, string help, Func<IReadOnlyCollection<string>> words)
   {
      return new PlanField(key, PlanFieldKind.Word, missing, help) { words = words };
   }

   [GeneratedRegex(@"^[a-z][a-z0-9_]*\z")]
   private static partial Regex name_word();
}
