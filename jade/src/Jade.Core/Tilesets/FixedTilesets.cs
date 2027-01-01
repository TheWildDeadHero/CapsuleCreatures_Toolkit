using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using Jade.Core.Worlds;

namespace Jade.Core.Tilesets;

/// <summary>A map entry taken apart.</summary>
/// <param name="tile">The VRAM tile.</param>
/// <param name="h">Whether it is mirrored left to right.</param>
/// <param name="v">Whether it is mirrored top to bottom.</param>
/// <param name="bank">The palette bank.</param>
public readonly record struct TileEntry(int tile, bool h, bool v, int bank)
{
   private const int MAX_BANK = TilesetCompiler.MAX_ENTRY >> CompiledMap.ENTRY_BANK_SHIFT;

   /// <summary>The entry's number.</summary>
   /// <exception cref="DocumentError">The tile or the bank is out of range.</exception>
   public int packed =>
      FixedTilesets.whole(tile, 0, CompiledMap.ENTRY_TILE_MASK, "tile") | (h ? Tile.FLIP_H : 0) |
      (v ? Tile.FLIP_V : 0) | FixedTilesets.whole(bank, 0, MAX_BANK, "bank") << CompiledMap.ENTRY_BANK_SHIFT;

   /// <summary>Takes an entry apart.</summary>
   public static TileEntry of(int entry)
   {
      return new TileEntry(entry & CompiledMap.ENTRY_TILE_MASK, (entry & Tile.FLIP_H) != 0,
                           (entry & Tile.FLIP_V) != 0, entry >> CompiledMap.ENTRY_BANK_SHIFT);
   }
}

/// <summary>
/// Edits of a tileset with a fixed place in VRAM: its indexed sheets are used as they are, its metatiles are raw map
/// entries and it lists its own palette banks.
/// </summary>
public static class FixedTilesets
{
   /// <summary>The color of a new bank's entries.</summary>
   public const string BLACK = "#000000";

   private static readonly string[] place_keys = ["sheet", "tile", "tiles", "palette", "palettes"];

   /// <summary>A fixed tileset's place, or null.</summary>
   public static JsonObject? place_of(JsonObject tileset) => tileset.child("place");

   /// <summary>Whether a tileset has a fixed place.</summary>
   public static bool is_fixed(JsonObject tileset) => place_of(tileset) is not null;

   /// <summary>Refuses a number out of range.</summary>
   internal static int whole(object? value, long lowest, long highest, string what)
   {
      long? number = value switch { int small => small, long large => large, _ => null };
      return number >= lowest && number <= highest ? (int)number : throw new DocumentError(
         $"{what} is {lowest}-{highest}");
   }

   /// <summary>Changes a tileset's place, or gives an empty tileset one.</summary>
   /// <param name="tileset">The tileset.</param>
   /// <param name="fields">What changes: sheet, tile, tiles, palette, palettes.</param>
   public static void set_place(JsonObject tileset, JsonObject fields)
   {
      List<string> unknown = fields.Keys.Except(place_keys).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"a placement has no {string.Join(", ", unknown)} (keys: " +
                                 $"{string.Join(", ", place_keys)})");
      }

      if (!is_fixed(tileset))
      {
         if (tileset.array("sheets")?.objects().Any(s => !s.integer_flag("indexed")) == true ||
             tileset.array("metatiles")?.objects().Any(m => m.ContainsKey("tiles")) == true)
         {
            throw new DocumentError("only an empty tileset (or one of indexed sheets) becomes a fixed one: its " +
                                    "sheets are indexed images and its metatiles raw tilemap entries");
         }

         tileset["place"] = new JsonObject
         {
            ["sheet"] = null, ["tile"] = 0L, ["tiles"] = 1L, ["palette"] = 0L, ["palettes"] = 1L,
         };
      }

      JsonObject place = place_of(tileset)!;
      JsonObject next = JsonValues.copy_object(place);

      foreach ((string key, object? value) in fields)
      {
         next[key] = value;
      }

      if (next.get("sheet") is object sheet &&
          !(sheet is string name && TilesetEdits.names(tileset, "sheets").Contains(name)))
      {
         throw new DocumentError($"the tileset has no sheet {JsonText.repr(sheet)}");
      }

      int tile = whole(next.get("tile"), 0, MapFormat.MAX_TILES - 1, "tile (the first VRAM tile)");
      whole(next.get("tiles"), 1, MapFormat.MAX_TILES - tile, "tiles (VRAM tiles it owns)");
      int bank = whole(next.get("palette"), 0, MapFormat.MAX_PALETTES - 1, "palette (the first palette bank)");
      int banks = whole(next.get("palettes"), 0, MapFormat.MAX_PALETTES - bank, "palettes (banks it owns)");
      int listed = tileset.array("palettes")?.Count ?? 0;
      tileset["place"] = listed <= banks ? next : throw new DocumentError(
         $"the tileset lists {listed} banks; remove some before owning fewer");
   }

   private static bool integer_flag(this JsonObject entry, string key) => Compilers.Overworld.Rules.is_set(
      entry.get(key));

   /// <summary>Copies an indexed PNG next to the tileset and lists it as a sheet.</summary>
   /// <returns>The sheet's name.</returns>
   public static string add_sheet(Document document, string name, string source)
   {
      IndexedImage image;

      try
      {
         image = PngFile.read_indices(source);
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message);
      }

      TilesetEdits.check_size(image.w, image.h);

      if (image.indices.Max() is > TilesetCompiler.MAX_PIXEL_4BPP and byte highest)
      {
         throw new DocumentError($"the image uses palette index {highest}; 4bpp tiles use " +
                                 $"0-{TilesetCompiler.MAX_PIXEL_4BPP}");
      }

      name = TilesetEdits.unique_name(TilesetEdits.names(document.data, "sheets"), name);
      string path = DocumentImages.unique_path(document, "sheets", name);
      string target = Path.Combine(document.folder, path);
      Directory.CreateDirectory(Path.GetDirectoryName(target)!);
      File.Copy(source, target);
      document.data.array_or_new("sheets").Add(
         new JsonObject { ["name"] = name, ["image"] = path, ["indexed"] = true });
      return name;
   }

   // -- palette banks ---------------------------------------------------------------------------------------------

   /// <summary>The banks a tileset lists, each 16 colors.</summary>
   public static List<List<string>> bank_colors(JsonObject tileset)
   {
      return tileset.array("palettes")?.OfType<JsonArray>()
                    .Select(bank => bank.Select(color => color as string ?? BLACK).ToList()).ToList() ?? [];
   }

   /// <summary>Sets a color of a bank; banks up to it are added black.</summary>
   public static void set_bank_color(JsonObject tileset, int bank, int entry, string color)
   {
      JsonObject place = place_of(tileset) ??
                         throw new DocumentError("only a fixed tileset (one with a placement) lists palette banks");
      whole(bank, 0, Math.Max(0, place.integer("palettes", 0) - 1), "bank (the placement's banks)");
      whole(entry, 0, TilesetCompiler.BANK_COLORS - 1, "entry");

      if (Color5.parse_rgb(color) is null)
      {
         throw new DocumentError($"a color looks like #208020, not {JsonText.repr(color)}");
      }

      JsonArray banks = tileset.array_or_new("palettes");

      while (banks.Count <= bank)
      {
         banks.Add(JsonArray.repeat(BLACK, TilesetCompiler.BANK_COLORS));
      }

      ((JsonArray)banks[bank]!)[entry] = color.ToLowerInvariant();
   }

   /// <summary>Removes the last bank.</summary>
   public static void remove_last_bank(JsonObject tileset)
   {
      if (tileset.array("palettes") is not { Count: > 0 } banks)
      {
         throw new DocumentError("the tileset lists no banks");
      }

      banks.RemoveAt(banks.Count - 1);

      if (banks.Count == 0)
      {
         tileset.Remove("palettes");
      }
   }

   // -- raw entries -----------------------------------------------------------------------------------------------

   /// <summary>Adds a metatile of raw entries showing the place's first tile.</summary>
   /// <returns>Its name.</returns>
   public static string add_metatile(JsonObject tileset, string name)
   {
      JsonObject place = place_of(tileset) ??
                         throw new DocumentError("raw entries belong to a fixed tileset (one with a placement)");
      long entry = new TileEntry((int)place.integer("tile", 0), false, false, (int)place.integer("palette", 0)).packed;
      name = TilesetEdits.unique_name(TilesetEdits.names(tileset, "metatiles"), name);
      tileset.array_or_new("metatiles").Add(new JsonObject
      {
         ["name"] = name, ["entries"] = JsonArray.repeat(entry, MapFormat.METATILE_TILES),
      });
      return name;
   }

   /// <summary>Sets one of a metatile's raw entries.</summary>
   public static void set_entry(JsonObject tileset, string name, int slot, int entry)
   {
      whole(slot, 0, MapFormat.METATILE_TILES - 1, "slot");
      JsonArray entries = TilesetEdits.metatile(tileset, name).array("entries") ??
                          throw new DocumentError($"metatile {JsonText.repr(name)} has tile references, not raw " +
                                                  "entries");
      entries[slot] = (long)whole(entry, 0, TilesetCompiler.MAX_ENTRY, "a tilemap entry");
   }

   /// <summary>The bank the tileset's metatiles show a tile in, counted from its place; null: none shows it.</summary>
   public static int? bank_of_tile(JsonObject tileset, long at)
   {
      long? tile = place_of(tileset)?.integer("tile", 0) + at;
      return tileset.array("metatiles")?.objects().SelectMany(m => m.array("entries") ?? []).OfType<long>()
                    .Select(e => TileEntry.of((int)e)).Where(e => e.tile == tile).Select(e => (int?)e.bank)
                    .FirstOrDefault();
   }
}
