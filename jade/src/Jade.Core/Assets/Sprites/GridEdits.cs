using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Sprites;

/// <summary>
/// The edits of direction grids. Each works on a copy and is refused when the copy does not compile; each runs inside
/// the manifest's edit.
/// </summary>
public static class GridEdits
{
   /// <summary>Display frames a pose of a new animation stays.</summary>
   public const int NEW_PERIOD = 8;

   private const string SHEET_FOLDER = "frames";

   private static readonly string[] new_rows = ["stand", "step_a", "step_b"];
   private static readonly string[] new_palette = ["#f0c8a0", "#3060c0", "#203070", "#202020"];
   private static readonly HashSet<string> box_shapes = ["rect", "frame", "vgradient", "stripes", "checker", "dots"];
   private static readonly HashSet<string> round_shapes = ["circle", "ring", "ellipse"];

   /// <summary>Adds a grid of empty frames: a standing row and two steps.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">Its key.</param>
   /// <param name="w">Width of a frame.</param>
   /// <param name="h">Height of a frame.</param>
   /// <param name="names">The rows, or null for the usual ones.</param>
   /// <param name="is_mirrored">Whether right is left mirrored.</param>
   public static JsonObject create(Document manifest, string key, int w, int h, IReadOnlyList<string>? names = null,
                                   bool is_mirrored = true)
   {
      names ??= new_rows;
      int columns = is_mirrored ? DirectionGrid.MIRRORED_COLUMNS : DirectionGrid.DIRECTIONS.Count;
      JsonArray animations = [new JsonObject { ["rows"] = list(names.Take(1)), ["period"] = 1L }];

      if (names.Count > 1)
      {
         animations.Add(new JsonObject
         {
            ["rows"] = list(names.Skip(1).Append(names[0])), ["period"] = (long)NEW_PERIOD,
         });
      }

      JsonObject grid = new()
      {
         ["key"] = key, ["kind"] = "sprite", ["width"] = (long)w, ["height"] = (long)h,
         ["palette"] = list(new_palette), ["layout"] = DirectionGrid.LAYOUT, ["rows"] = list(names),
         ["grid"] = new JsonArray(names.Select(_ => new JsonArray(
            Enumerable.Range(0, columns).Select(_ => new JsonObject { ["shapes"] = new JsonArray() })))),
         ["animations"] = animations,
      };
      check(manifest, grid);
      return manifest.add_asset(grid);
   }

   /// <summary>Sets whether right is left mirrored instead of stored.</summary>
   /// <returns>How many stored right frames differed from the mirrored ones and are gone.</returns>
   public static int set_right_mirrors_left(Document manifest, string key, bool on)
   {
      int lost = 0;
      change(manifest, key, grid =>
      {
         if (GridSprite.right_mirrors_left(grid) == on)
         {
            return;
         }

         if (GridSprite.is_sheet(grid))
         {
            lost = mirror_sheet(manifest, grid, on);
            return;
         }

         List<JsonArray> rows = grid.array("grid")!.OfType<JsonArray>().ToList();
         lost = on ? rows.Count : 0;
         grid["grid"] = new JsonArray(rows.Select(row => new JsonArray(
            on ? row.Take(DirectionGrid.MIRRORED_COLUMNS)
               : row.Append(mirror_frame(manifest, row[DirectionGrid.MIRRORED_FROM],
                                         SpriteEdits.size_of(grid).w)))));
      });
      return lost;
   }

   /// <summary>Renames a row; the animations that name it follow.</summary>
   public static void rename_row(Document manifest, string key, string old, string name)
   {
      change(manifest, key, grid =>
      {
         List<string> names = GridSprite.rows(grid);

         if (!names.Contains(old))
         {
            throw new DocumentError($"no row {JsonText.repr(old)} (rows: {string.Join(", ", names)})");
         }

         if (name != old)
         {
            refuse_taken(names, name);
         }

         grid["rows"] = list(names.Select(n => n == old ? name : n));

         foreach (JsonObject animation in GridSprite.animations(grid))
         {
            animation["rows"] = list(GridSprite.rows_of(animation).Select(n => n == old ? name : n));
         }
      });
   }

   /// <summary>Adds a row at the bottom, a copy of another one.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">The grid.</param>
   /// <param name="name">The new row.</param>
   /// <param name="copied">The row it copies, or null for the last.</param>
   public static void add_row(Document manifest, string key, string name, string? copied = null)
   {
      change(manifest, key, grid =>
      {
         List<string> names = GridSprite.rows(grid);
         refuse_taken(names, name);
         int source = copied is null ? names.Count - 1 : place_of(names, copied);
         arrange(manifest, grid, [.. Enumerable.Range(0, names.Count), source]);
         grid["rows"] = list(names.Append(name));
      });
   }

   /// <summary>Removes a row, also from the animations that show other rows too.</summary>
   public static void remove_row(Document manifest, string key, string name)
   {
      change(manifest, key, grid =>
      {
         List<string> names = GridSprite.rows(grid);
         int removed = place_of(names, name);
         List<JsonObject> animations = GridSprite.animations(grid);

         for (int i = 0; i < animations.Count; i++)
         {
            take_row_out(animations[i], i, name);
         }

         List<int> kept = Enumerable.Range(0, names.Count).Where(r => r != removed).ToList();
         arrange(manifest, grid, kept);
         grid["rows"] = list(kept.Select(r => names[r]));
      });
   }

   /// <summary>Moves a row up or down.</summary>
   public static void move_row(Document manifest, string key, string name, int delta)
   {
      change(manifest, key, grid =>
      {
         List<string> names = GridSprite.rows(grid);
         int from = place_of(names, name);
         int to = from + delta;

         if (to < 0 || to >= names.Count)
         {
            return;
         }

         int[] order = Enumerable.Range(0, names.Count).ToArray();
         (order[from], order[to]) = (order[to], order[from]);
         arrange(manifest, grid, order);
         grid["rows"] = list(order.Select(r => names[r]));
      });
   }

   /// <summary>Adds an animation.</summary>
   /// <returns>Its number.</returns>
   public static int add_animation(Document manifest, string key, JsonObject animation)
   {
      int index = 0;
      change(manifest, key, grid =>
      {
         JsonArray all = grid.array_or_new("animations");
         all.Add(JsonValues.copy(animation));
         index = all.Count - 1;
      });
      return index;
   }

   /// <summary>Changes settings of an animation; null takes one away.</summary>
   public static void set_animation(Document manifest, string key, int index,
                                    params IReadOnlyList<(string key, object? value)> fields)
   {
      List<string> unknown = fields.Select(f => f.key).Where(k => !DirectionGrid.ANIMATION_KEYS.Contains(k))
                                   .Order(StringComparer.Ordinal).ToList();

      if (unknown.Count > 0)
      {
         string known = string.Join(", ", DirectionGrid.ANIMATION_KEYS.Order(StringComparer.Ordinal));
         throw new DocumentError($"a grid animation has {known}, not {string.Join(", ", unknown)}");
      }

      change(manifest, key, grid =>
      {
         JsonObject animation = GridSprite.animations(grid).ElementAtOrDefault(index) ??
                                throw new DocumentError($"no animation {index}");

         foreach ((string field, object? value) in fields)
         {
            if (value is null)
            {
               animation.Remove(field);
            }
            else
            {
               animation[field] = value;
            }
         }

         if (fields.Any(f => f is { key: "durations", value: not null }))
         {
            animation.Remove("period");
         }

         if (fields.Any(f => f is { key: "period", value: not null }))
         {
            animation.Remove("durations");
         }
      });
   }

   /// <summary>Removes an animation.</summary>
   public static void remove_animation(Document manifest, string key, int index)
   {
      change(manifest, key, grid =>
      {
         if (GridSprite.animations(grid).Count <= 1)
         {
            throw new DocumentError("a sprite keeps one animation");
         }

         grid.array("animations")!.RemoveAt(index);
      });
   }

   private static void check(Document manifest, JsonObject grid)
   {
      if (manifest.compile_asset(grid) is { error: string error })
      {
         throw new DocumentError(error);
      }
   }

   private static void change(Document manifest, string key, Action<JsonObject> edit)
   {
      JsonObject grid = manifest.asset(key);

      if (!GridSprite.is_grid(grid))
      {
         throw new DocumentError($"{key} is not a direction grid");
      }

      JsonObject changed = JsonValues.copy_object(grid);
      edit(changed);
      check(manifest, changed);
      grid.Clear();

      foreach ((string name, object? value) in changed)
      {
         grid[name] = value;
      }
   }

   private static int place_of(List<string> names, string name)
   {
      int place = names.IndexOf(name);
      return place >= 0 ? place : throw new DocumentError($"no row {JsonText.repr(name)}");
   }

   private static void refuse_taken(List<string> names, string name)
   {
      if (names.Contains(name))
      {
         throw new DocumentError($"the grid has a row {JsonText.repr(name)} already");
      }
   }

   private static void take_row_out(JsonObject animation, int number, string name)
   {
      List<string> shown = GridSprite.rows_of(animation);

      if (shown.All(n => n == name))
      {
         throw new DocumentError($"animation {number} shows only row {JsonText.repr(name)}; change it first");
      }

      if (animation.array("durations") is JsonArray durations)
      {
         animation["durations"] = new JsonArray(durations.Zip(shown).Where(pair => pair.Second != name)
                                                         .Select(pair => pair.First));
      }

      animation["rows"] = list(shown.Where(n => n != name));
   }

   /// <summary>Puts the grid's frames in another order of rows; a row may be named twice or left out.</summary>
   private static void arrange(Document manifest, JsonObject grid, IReadOnlyList<int> order)
   {
      if (GridSprite.is_sheet(grid))
      {
         List<List<byte[]>> blocks = GridSheet.read(manifest, grid);
         GridSheet.write(manifest, grid, order.Select(r => blocks[r]).ToList());
         return;
      }

      JsonArray rows = grid.array("grid")!;
      grid["grid"] = new JsonArray(order.Select(r => JsonValues.copy(rows[r])));
   }

   private static int mirror_sheet(Document manifest, JsonObject grid, bool on)
   {
      List<List<byte[]>> blocks = GridSheet.read(manifest, grid);
      int w = SpriteEdits.size_of(grid).w;
      int lost = 0;

      if (on)
      {
         lost = blocks.Count(row => !row[^1].AsSpan().SequenceEqual(
                                GridSheet.mirror(row[DirectionGrid.MIRRORED_FROM], w)));
         blocks = blocks.Select(row => row.Take(DirectionGrid.MIRRORED_COLUMNS).ToList()).ToList();
         grid.Remove("columns");
      }
      else
      {
         blocks.ForEach(row => row.Add(GridSheet.mirror(row[DirectionGrid.MIRRORED_FROM], w)));
         grid["columns"] = (long)DirectionGrid.DIRECTIONS.Count;
      }

      GridSheet.write(manifest, grid, blocks);
      return lost;
   }

   private static object? mirror_frame(Document manifest, object? value, int w)
   {
      if (JsonValues.copy(value) is not JsonObject frame)
      {
         return JsonValues.copy(value);
      }

      if (frame.array("shapes") is JsonArray shapes)
      {
         shapes.objects().ToList().ForEach(shape => mirror_shape(shape, w));
      }
      else if (frame.text("image") is string path && !PythonValues.is_true(frame.get("indexed")) &&
               DocumentImages.read(manifest, path) is PixelImage image)
      {
         string relative = DocumentImages.unique_path(manifest, SHEET_FOLDER,
                                                      Path.GetFileNameWithoutExtension(path) + "_right");
         manifest.pending[relative] = ImageFit.mirror(image);
         frame["image"] = relative;
      }

      return frame;
   }

   private static void mirror_shape(JsonObject shape, int w)
   {
      string kind = shape.text("shape") ?? "";

      if (box_shapes.Contains(kind) && shape.get("x") is long x && shape.get("w") is long width)
      {
         shape["x"] = w - x - width;
      }
      else if (round_shapes.Contains(kind) && shape.get("cx") is long center)
      {
         // Pixel columns mirror as x -> width - 1 - x.
         shape["cx"] = w - 1 - center;
      }
      else if (kind == "hgradient" && shape.array("colors") is JsonArray colors)
      {
         shape["x"] = w - shape.integer("x", 0) - shape.integer("w", w);
         shape["colors"] = new JsonArray(Enumerable.Reverse(colors));
      }
   }

   private static JsonArray list(IEnumerable<string> names) => new(names);
}
