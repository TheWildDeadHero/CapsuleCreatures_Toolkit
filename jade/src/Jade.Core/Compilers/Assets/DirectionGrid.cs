using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Assets;

/// <summary>A sprite whose frames are a grid: a column per direction and a row per pose.</summary>
public static class DirectionGrid
{
   /// <summary>The sprite layout's name.</summary>
   public const string LAYOUT = "direction_grid";

   /// <summary>Columns of a grid whose right frames are the left ones mirrored.</summary>
   public const int MIRRORED_COLUMNS = 3;

   /// <summary>The column that right mirrors.</summary>
   public const int MIRRORED_FROM = 2;

   /// <summary>The directions, in the engine's order; a grid's columns are in it too.</summary>
   public static readonly IReadOnlyList<string> DIRECTIONS = ["down", "up", "left", "right"];

   /// <summary>The keys of a grid's animation.</summary>
   public static readonly IReadOnlySet<string> ANIMATION_KEYS =
      new HashSet<string> { "rows", "direction", "period", "durations", "loop" };

   private static readonly FrozenSet<string> sheet_keys = ["image", "indexed"];

   /// <summary>A grid as a plain list of frames with an animation per direction.</summary>
   /// <param name="sprite">The sprite.</param>
   /// <param name="columns">The grid's columns.</param>
   /// <param name="rows">The rows' names.</param>
   public sealed record Expanded(JsonObject sprite, int columns, IReadOnlyList<string> rows);

   /// <summary>Compiles a grid. Equal frames are stored once.</summary>
   public static CompiledSprite compile(JsonObject asset, JsonObject named, AssetInput input, string where)
   {
      Expanded plain = expand(asset, where);
      CompiledSprite sprite = SpriteCompiler.compile(plain.sprite, named, input, where);
      int frame_bytes = sprite.tiles.Length / sprite.frames * TilePacking.WORD_BYTES;
      int mirrored = plain.columns == MIRRORED_COLUMNS ? plain.rows.Count : 0;
      CompiledSprite merged = merge_frames(sprite);
      int saved = (sprite.frames - merged.frames + mirrored) * frame_bytes;
      return merged with { grid = new CompiledGrid(plain.rows, plain.columns, saved) };
   }

   /// <summary>Turns a grid into a sprite with a list of frames.</summary>
   public static Expanded expand(JsonObject asset, string where)
   {
      if (asset.ContainsKey("frames"))
      {
         throw new ManifestError($"{where}: a direction grid's frames are its grid");
      }

      if (asset.array("rows") is not { Count: > 0 } named || !named.All(r => r is string { Length: > 0 }) ||
          named.Distinct().Count() != named.Count)
      {
         throw new ManifestError($"{where}: rows names the grid's rows, each once");
      }

      List<string> rows = named.OfType<string>().ToList();
      List<List<object?>> cells = cells_of(asset, rows, where);
      int columns = cells[0].Count;
      JsonArray animations = asset.ContainsKey("animations")
         ? AssetInput.entries(asset.get("animations"), $"{where}: animations must be a list")
         : [new JsonObject { ["rows"] = new JsonArray([rows[0]]), ["period"] = 1L }];
      JsonObject plain = [];

      foreach ((string key, object? value) in asset)
      {
         if (key is not ("layout" or "grid" or "rows" or "columns"))
         {
            plain[key] = value;
         }
      }

      plain["frames"] = new JsonArray(cells.SelectMany(row => row));
      plain["animations"] = new JsonArray(animations.SelectMany(
         (value, i) => animations_of(value, rows, columns, $"{where} animation {i}")));
      return new Expanded(plain, columns, rows);
   }

   private static List<List<object?>> cells_of(JsonObject asset, List<string> rows, string where)
   {
      switch (asset.get("grid"))
      {
         case JsonObject sheet:
            object? columns = asset.get("columns", (long)MIRRORED_COLUMNS);

            if (columns is not long count || (count != MIRRORED_COLUMNS && count != DIRECTIONS.Count))
            {
               throw new ManifestError($"{where}: columns is 3 (right mirrors left) or 4");
            }

            Manifests.check_keys(sheet, sheet_keys, $"{where} grid");

            if (sheet.get("indexed") is not true)
            {
               throw new ManifestError($"{where} grid: a grid sheet is an indexed image (\"indexed\": true)");
            }

            return rows.Select((_, r) => Enumerable.Range(0, (int)count).Select(c => (object?)new JsonObject
            {
               ["image"] = sheet.get("image"), ["frame"] = r * count + c, ["indexed"] = true,
            }).ToList()).ToList();

         case JsonArray listed when listed.Count == rows.Count:
            int across = (listed[0] as JsonArray)?.Count ?? 0;

            if ((across != MIRRORED_COLUMNS && across != DIRECTIONS.Count) ||
                asset.get("columns", (long)across) is not long given || given != across ||
                listed.Any(row => row is not JsonArray cells || cells.Count != across))
            {
               throw new ManifestError($"{where}: every grid row has 3 frames (down, up, left) or 4 (and right)");
            }

            return listed.Select(row => ((JsonArray)row!).ToList()).ToList();

         default:
            throw new ManifestError($"{where}: grid is an indexed sheet or one row of frames per row name");
      }
   }

   private static IEnumerable<object?> animations_of(object? value, List<string> rows, int columns, string where)
   {
      JsonObject given = Manifests.check_keys(value, ANIMATION_KEYS, where);

      if (given.array("rows") is not { Count: > 0 } names || !names.All(n => n is string name && rows.Contains(name)))
      {
         throw new ManifestError($"{where}: rows lists row names of the grid ({string.Join(", ", rows)})");
      }

      int only = given.text("direction") is string direction ? DIRECTIONS.ToList().IndexOf(direction) : -1;

      if (given.ContainsKey("direction") && only < 0)
      {
         throw new ManifestError($"{where}: direction is one of {string.Join(", ", DIRECTIONS)}");
      }

      List<int> places = names.Select(n => rows.IndexOf((string)n!)).ToList();

      foreach (int d in only >= 0 ? [only] : Enumerable.Range(0, DIRECTIONS.Count))
      {
         bool is_mirrored = d == DIRECTIONS.Count - 1 && columns == MIRRORED_COLUMNS;
         int column = is_mirrored ? MIRRORED_FROM : d;
         JsonObject made = [];

         foreach ((string key, object? entry) in given)
         {
            if (key is "period" or "durations" or "loop")
            {
               made[key] = entry;
            }
         }

         made["frames"] = new JsonArray(places.Select(row => (object?)(long)(row * columns + column)));

         if (is_mirrored)
         {
            made["flips"] = JsonArray.repeat(1L, places.Count);
         }

         yield return made;
      }
   }

   private static CompiledSprite merge_frames(CompiledSprite sprite)
   {
      int size = sprite.tiles.Length / sprite.frames;
      List<uint[]> kept = [];
      List<int> place = [];

      for (int f = 0; f < sprite.frames; f++)
      {
         uint[] frame = sprite.tiles[(f * size)..((f + 1) * size)];
         int found = kept.FindIndex(other => other.AsSpan().SequenceEqual(frame));

         if (found < 0)
         {
            found = kept.Count;
            kept.Add(frame);
         }

         place.Add(found);
      }

      uint[] tiles = kept.SelectMany(frame => frame).ToArray();
      return sprite with
      {
         tiles = tiles,
         frames = kept.Count,
         animations = sprite.animations.Select(a => a with { frames = a.frames.Select(f => place[f]).ToList() })
                            .ToList(),
         tiles_total = sprite.streams ? sprite.tiles_total : tiles.Length / TilePacking.WORDS_4BPP,
      };
   }
}
