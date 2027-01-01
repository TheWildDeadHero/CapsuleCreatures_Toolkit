using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Tilesets;

/// <summary>Edits of a tileset's sheets and metatiles. Each works inside a <see cref="Document.edit"/>.</summary>
public static class TilesetEdits
{
   private const int MAX_SLOT = MapFormat.METATILE_TILES - 1;
   private const string IMAGE_FOLDER = "sheets";

   /// <summary>The names in a list of the tileset ("sheets", "metatiles", "animations").</summary>
   public static List<string> names(JsonObject tileset, string list)
   {
      return tileset.array(list)?.objects().Select(entry => entry.text("name") ?? "").ToList() ?? [];
   }

   /// <summary>A sheet by name.</summary>
   public static JsonObject sheet(JsonObject tileset, string name) => entry(tileset, "sheets", "sheet", name);

   /// <summary>A metatile by name.</summary>
   public static JsonObject metatile(JsonObject tileset, string name) => entry(tileset, "metatiles", "metatile", name);

   private static JsonObject entry(JsonObject tileset, string list, string kind, string name)
   {
      return tileset.array(list)?.objects().FirstOrDefault(e => e.text("name") == name) ??
             throw new DocumentError($"no {kind} {JsonText.repr(name)}");
   }

   /// <summary>A name nothing has yet: "base", or "base_2" and so on.</summary>
   public static string unique_name(IReadOnlyCollection<string> existing, string start)
   {
      const int FIRST_COPY = 2;
      string name = start;

      for (int n = FIRST_COPY; existing.Contains(name); n++)
      {
         name = $"{start}_{n}";
      }

      return name;
   }

   // -- sheets ----------------------------------------------------------------------------------------------------

   /// <summary>Adds a sheet from an image, whose colors become its palette.</summary>
   /// <returns>The sheet's name.</returns>
   public static string add_sheet(Document document, string name, PixelImage image)
   {
      check_size(image.w, image.h);
      name = unique_name(names(document.data, "sheets"), name);
      string path = DocumentImages.unique_path(document, IMAGE_FOLDER, name);
      document.pending[path] = image;
      document.data.array_or_new("sheets").Add(
         new JsonObject { ["name"] = name, ["palette"] = "auto", ["image"] = path });
      return name;
   }

   /// <summary>Refuses an image that is not made of whole tiles.</summary>
   internal static void check_size(int w, int h)
   {
      if (w % Tile.SIZE != 0 || h % Tile.SIZE != 0 || w == 0 || h == 0)
      {
         throw new DocumentError($"sheet images are multiples of 8 pixels, this one is {w}x{h}");
      }
   }

   /// <summary>Sets the color of an image sheet that is transparent; null: none.</summary>
   public static void set_transparent(JsonObject tileset, string sheet_name, string? color)
   {
      JsonObject changed = sheet(tileset, sheet_name);

      if (!changed.ContainsKey("image"))
      {
         throw new DocumentError("only image sheets take a transparent color (shape sheets use palette entry 0)");
      }

      if (color is null)
      {
         changed.Remove("transparent");
         return;
      }

      string lower = color.ToLowerInvariant();
      changed["transparent"] = Color5.parse_rgb(lower) is not null ? lower : throw new DocumentError(
         $"a transparent color looks like #ff00ff, not {JsonText.repr(color)}");
   }

   /// <summary>The color of a pixel of a sheet's image as "#rrggbb", or null.</summary>
   public static string? source_color(Document document, string sheet_name, int x, int y)
   {
      PixelImage? image = sheet(document.data, sheet_name).text("image") is string path
         ? DocumentImages.read(document, path)
         : null;

      if (image is null || x < 0 || y < 0 || x >= image.w || y >= image.h)
      {
         return null;
      }

      int at = (y * image.w + x) * PixelImage.RGBA_BYTES;
      return $"#{image.rgba[at]:x2}{image.rgba[at + PixelImage.GREEN]:x2}{image.rgba[at + PixelImage.BLUE]:x2}";
   }

   // -- metatiles -------------------------------------------------------------------------------------------------

   /// <summary>Adds a metatile.</summary>
   /// <param name="tileset">The tileset.</param>
   /// <param name="name">Its name; a number is added when it is taken.</param>
   /// <param name="tiles">Its four references, or null for an empty one.</param>
   /// <returns>Its name.</returns>
   public static string add_metatile(JsonObject tileset, string name, IEnumerable<string?>? tiles = null)
   {
      JsonArray refs = tiles is null ? JsonArray.repeat(null, MapFormat.METATILE_TILES) : new JsonArray(tiles);

      if (refs.Count != MapFormat.METATILE_TILES)
      {
         throw new DocumentError($"a metatile has {MapFormat.METATILE_TILES} tile references");
      }

      name = unique_name(names(tileset, "metatiles"), name);
      tileset.array_or_new("metatiles").Add(new JsonObject { ["name"] = name, ["tiles"] = refs });
      return name;
   }

   /// <summary>Puts rows of references onto a metatile from a slot on; what does not fit is left out.</summary>
   public static void place(JsonObject tileset, string name, int slot, IReadOnlyList<IReadOnlyList<string?>> rows)
   {
      JsonArray refs = refs_of(metatile(tileset, check_slot(slot, name)));

      foreach ((int at, string? tile) in covered(slot, rows))
      {
         refs[at] = tile;
      }
   }

   /// <summary>The slots some rows cover from a slot on, with what goes there.</summary>
   public static IEnumerable<(int slot, T value)> covered<T>(int slot, IReadOnlyList<IReadOnlyList<T>> rows)
   {
      return from y in Enumerable.Range(0, rows.Count)
             from x in Enumerable.Range(0, rows[y].Count)
             let column = slot % TileText.SIDE + x
             let row = slot / TileText.SIDE + y
             where column < TileText.SIDE && row < TileText.SIDE
             select (row * TileText.SIDE + column, rows[y][x]);
   }

   /// <summary>Mirrors a metatile's tile; an empty slot stays as it is.</summary>
   /// <param name="tileset">The tileset.</param>
   /// <param name="name">The metatile.</param>
   /// <param name="slot">The slot.</param>
   /// <param name="horizontal">Whether left and right are swapped, else top and bottom.</param>
   public static void toggle_flip(JsonObject tileset, string name, int slot, bool horizontal)
   {
      JsonArray refs = refs_of(metatile(tileset, check_slot(slot, name)));

      if (TileText.parse(refs[slot] as string) is TileRef tile)
      {
         refs[slot] = TileText.of(tile.sheet, tile.index, (tile.flips & Tile.FLIP_H) != 0 != horizontal,
                                  (tile.flips & Tile.FLIP_V) != 0 == horizontal);
      }
   }

   private static string check_slot(int slot, string name)
   {
      return slot is >= 0 and <= MAX_SLOT ? name : throw new DocumentError($"slots are 0-{MAX_SLOT}");
   }

   private static JsonArray refs_of(JsonObject metatile)
   {
      if (metatile.array("tiles") is JsonArray { Count: MapFormat.METATILE_TILES } refs)
      {
         return refs;
      }

      JsonArray made = JsonArray.repeat(null, MapFormat.METATILE_TILES);
      metatile["tiles"] = made;
      return made;
   }

   /// <summary>Renames a metatile in its tileset; <see cref="World"/> changes the maps too.</summary>
   public static void rename_metatile(JsonObject tileset, string old, string name)
   {
      if (name.Length == 0 || name.Contains('/'))
      {
         throw new DocumentError("metatile names have no '/'");
      }

      if (names(tileset, "metatiles").Contains(name))
      {
         throw new DocumentError($"metatile {JsonText.repr(name)} exists");
      }

      metatile(tileset, old)["name"] = name;
   }

   /// <summary>Removes a metatile.</summary>
   public static void remove_metatile(JsonObject tileset, string name)
   {
      JsonObject gone = metatile(tileset, name);
      JsonArray list = tileset.array("metatiles")!;
      list.RemoveAt(list.FindIndex(m => ReferenceEquals(m, gone)));
   }

   /// <summary>Adds a metatile for each 16x16 block of a sheet that shows something.</summary>
   /// <returns>Their names.</returns>
   public static List<string> metatiles_from_sheet(JsonObject tileset, Sheet sheet)
   {
      List<string> added = [];

      for (int row = 0; row < sheet.tile_count / sheet.w / TileText.SIDE; row++)
      {
         for (int column = 0; column < sheet.w / TileText.SIDE; column++)
         {
            string[] refs = TileText.block_at(sheet.name, sheet.w, column, row);

            if (!refs.All(r => sheet.tile(TileText.parse(r)!.index, sheet.name).Equals(Tile.BLANK)))
            {
               added.Add(add_metatile(tileset, $"{sheet.name}_{column}_{row}", refs));
            }
         }
      }

      return added;
   }
}
