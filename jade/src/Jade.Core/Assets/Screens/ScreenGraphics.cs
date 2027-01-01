using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Screens;

/// <summary>The tiles, maps and palettes of an asset manifest and their edits. A change that would not compile is
/// refused; every change runs inside the document's edit.</summary>
public static class ScreenGraphics
{
   /// <summary>The kind of tiles.</summary>
   public const string TILES = "tiles";

   /// <summary>The kind of a map.</summary>
   public const string TILEMAP = "tilemap";

   /// <summary>The kind of a palette.</summary>
   public const string PALETTE = "palette";

   /// <summary>Cells per row of a map that doesn't say, and of the GBA's.</summary>
   public const int ROW_CELLS = ScreenAssetCompiler.DEFAULT_COLUMNS;

   private const int NEW_ROWS = 32;
   private const long NEW_WIDTH = 32;
   private const long NEW_HEIGHT = 8;
   private const string CELLS = "cells";
   private const string DATA = "data";
   private const string COLORS = "colors";
   private const string COLUMNS = "columns";

   /// <summary>The kinds.</summary>
   public static IReadOnlyList<string> KINDS { get; } = [TILES, TILEMAP, PALETTE];

   /// <summary>The assets of these kinds, or of one of them.</summary>
   public static IEnumerable<JsonObject> graphics(this Document manifest, string? kind = null)
   {
      return manifest.assets().Where(a => a.text("kind") is string given && KINDS.Contains(given) &&
                                          (kind is null || given == kind));
   }

   /// <summary>The keys of a kind.</summary>
   public static List<string> graphics_keys(this Document manifest, string kind)
   {
      return manifest.graphics(kind).Select(a => PythonValues.text_of(a.get("key"))).ToList();
   }

   /// <summary>A name with its kind in front.</summary>
   public static string full_key(string kind, string name)
   {
      return name.StartsWith($"{kind}:", StringComparison.Ordinal) ? name : $"{kind}:{name}";
   }

   /// <summary>A name without its kind.</summary>
   public static string stem(string name) => name[(name.IndexOf(':') + 1)..];

   /// <summary>Compiles one of these assets.</summary>
   /// <exception cref="DocumentError">It does not compile.</exception>
   public static CompiledAssets compile(Document manifest, JsonObject asset)
   {
      AssetReport report = manifest.compile_asset(asset);
      return report.ok && report.compiled is CompiledAssets compiled ? compiled
         : throw new DocumentError(report.error ?? "not a screen graphics asset");
   }

   /// <summary>Adds an asset that compiles.</summary>
   /// <returns>Its key.</returns>
   public static string add(Document manifest, JsonObject asset)
   {
      compile(manifest, asset);
      return manifest.add_asset(asset).text("key")!;
   }

   /// <summary>Adds an empty canvas to draw shapes on.</summary>
   public static string new_tiles(Document manifest, string name)
   {
      return add(manifest, new JsonObject
      {
         ["key"] = full_key(TILES, name), ["kind"] = TILES, ["bpp"] = (long)ScreenTiles.BPP_4, ["width"] = NEW_WIDTH,
         ["height"] = NEW_HEIGHT, ["fill"] = 0L, ["shapes"] = new JsonArray(),
      });
   }

   /// <summary>Adds a map of tile 0.</summary>
   public static string new_tilemap(Document manifest, string name)
   {
      return add(manifest, new JsonObject
      {
         ["key"] = full_key(TILEMAP, name), ["kind"] = TILEMAP, [CELLS] = JsonArray.repeat(0L, NEW_ROWS * ROW_CELLS),
      });
   }

   /// <summary>Adds a bank of grays.</summary>
   public static string new_palette(Document manifest, string name)
   {
      return add(manifest, new JsonObject
      {
         ["key"] = full_key(PALETTE, name), ["kind"] = PALETTE, [COLORS] = new JsonArray(ScreenColors.gray_ramp()),
      });
   }

   /// <summary>Sets fields of an asset; null takes one out.</summary>
   public static void set_fields(Document manifest, string key, params (string name, object? value)[] fields)
   {
      change(manifest, key, asset =>
      {
         foreach ((string name, object? value) in fields)
         {
            if (value is null)
            {
               asset.Remove(name);
            }
            else
            {
               asset[name] = value;
            }
         }
      });
   }

   /// <summary>Sets the shapes tiles are drawn with.</summary>
   public static void set_shapes(Document manifest, string key, object? shapes)
   {
      if (shapes is not JsonArray)
      {
         throw new DocumentError("shapes is a list of shape objects");
      }

      if (manifest.asset(key).ContainsKey(DATA))
      {
         throw new DocumentError($"{key} is a data file; its tiles have no shapes");
      }

      set_fields(manifest, key, ("shapes", shapes));
   }

   // -- palettes ----------------------------------------------------------------------------------------------------

   /// <summary>Sets a color of a palette, or adds the one after its last.</summary>
   public static void set_color(Document manifest, string key, int index, object? color)
   {
      ScreenColors.number_of(color);
      change(manifest, key, asset =>
      {
         JsonArray colors = asset.array_or_new(COLORS);

         if (index < 0 || index > colors.Count)
         {
            throw new DocumentError($"entry {index}: the palette has {colors.Count} colours");
         }

         if (index == colors.Count)
         {
            colors.Add(color);
         }
         else
         {
            colors[index] = color;
         }
      });
   }

   /// <summary>Sets how many banks a palette fills; new ones are gray.</summary>
   public static void set_banks(Document manifest, string key, int banks)
   {
      int most = ScreenColors.MAX_COLORS / ScreenColors.BANK_SIZE;

      if (banks < 1 || banks > most)
      {
         throw new DocumentError($"a palette has 1-{most} banks");
      }

      change(manifest, key, asset =>
      {
         JsonArray colors = asset.array(COLORS) ?? [];
         int wanted = banks * ScreenColors.BANK_SIZE;
         asset[COLORS] = new JsonArray(colors.Take(wanted).Concat(ScreenColors.gray_ramp(banks).Skip(colors.Count)));
      });
   }

   // -- maps --------------------------------------------------------------------------------------------------------

   /// <summary>Cells per row of a map.</summary>
   public static int columns_of(JsonObject asset) =>
      (int)Math.Clamp(asset.integer(COLUMNS, ROW_CELLS), 1, int.MaxValue);

   /// <summary>Copies the entries of a map's file into the manifest.</summary>
   public static void to_cells(Document manifest, string key)
   {
      CompiledTilemap? map = compile(manifest, manifest.asset(key)).tilemaps.FirstOrDefault();
      change(manifest, key, asset =>
      {
         asset.Remove(DATA);
         asset[CELLS] = new JsonArray((map?.cells ?? []).Select(c => (object?)(long)c));
      });
   }

   /// <summary>Paints a rectangle of a map.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">The map.</param>
   /// <param name="x">The left column.</param>
   /// <param name="y">The top row.</param>
   /// <param name="entry">The entry.</param>
   /// <param name="w">Columns.</param>
   /// <param name="h">Rows.</param>
   /// <param name="step">What is added to the tile from cell to cell.</param>
   public static void paint(Document manifest, string key, int x, int y, int entry, int w = 1, int h = 1, int step = 0)
   {
      (int columns, bool is_affine) = painted(manifest, key);
      change(manifest, key, asset =>
      {
         JsonArray cells = asset.array(CELLS) ?? [];

         for (int n = 0; n < w * h; n++)
         {
            (int column, int row) = (x + n % w, y + n / w);
            int at = row * columns + column;

            if (column < 0 || column >= columns || at < 0 || at >= cells.Count)
            {
               throw new DocumentError($"cell {column},{row} is outside the map ({columns} x {cells.Count / columns})");
            }

            cells[at] = is_affine ? entry + n * step & MapEntry.MAX_AFFINE_TILE
               : (long)(entry & ~MapEntry.MAX_TILE | (entry & MapEntry.MAX_TILE) + n * step & MapEntry.MAX_TILE);
         }
      });
   }

   /// <summary>Sets how many rows a map has; new cells show tile 0.</summary>
   public static void set_rows(Document manifest, string key, int rows)
   {
      (int columns, _) = painted(manifest, key);
      change(manifest, key, asset =>
      {
         JsonArray cells = asset.array(CELLS) ?? [];
         int wanted = Math.Max(0, rows * columns);
         asset[CELLS] = new JsonArray(cells.Take(wanted).Concat(JsonArray.repeat(0L,
                                                                                 Math.Max(0, wanted - cells.Count))));
      });
   }

   private static (int columns, bool is_affine) painted(Document manifest, string key)
   {
      JsonObject asset = manifest.asset(key);
      return asset.ContainsKey(CELLS) ? (columns_of(asset), PythonValues.is_true(asset.get("affine")))
         : throw new DocumentError($"{key} reads a data file; turn it into cells first");
   }

   /// <summary>Changes a copy of an asset and keeps it when it compiles.</summary>
   private static void change(Document manifest, string key, Action<JsonObject> edits)
   {
      JsonObject asset = manifest.asset(key);

      if (asset.text("kind") is not string kind || !KINDS.Contains(kind))
      {
         throw new DocumentError($"{JsonText.repr(key)} is a {PythonValues.text_of(asset.get("kind"))}, not tiles, a " +
                                 "tilemap or a palette");
      }

      JsonObject changed = JsonValues.copy_object(asset);
      edits(changed);
      compile(manifest, changed);
      asset.Clear();

      foreach ((string name, object? value) in changed)
      {
         asset[name] = value;
      }
   }
}
