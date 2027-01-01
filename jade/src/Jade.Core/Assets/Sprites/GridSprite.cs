using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Sprites;

/// <summary>Reads direction grids: sprites with a row per pose and a column per direction.</summary>
public static class GridSprite
{
   /// <summary>Whether an asset is a direction grid.</summary>
   public static bool is_grid(JsonObject? asset) => asset?.text("layout") == DirectionGrid.LAYOUT;

   /// <summary>Whether the frames are cut from one sheet.</summary>
   public static bool is_sheet(JsonObject grid) => grid.get("grid") is JsonObject;

   /// <summary>The columns stored: one per direction, or without the last when it mirrors the one before.</summary>
   public static int columns(JsonObject grid)
   {
      return is_sheet(grid) ? (int)grid.integer("columns", DirectionGrid.MIRRORED_COLUMNS)
         : grid.array("grid") is [JsonArray first, ..] ? first.Count : DirectionGrid.MIRRORED_COLUMNS;
   }

   /// <summary>Whether right is left mirrored instead of stored.</summary>
   public static bool right_mirrors_left(JsonObject grid) => columns(grid) == DirectionGrid.MIRRORED_COLUMNS;

   /// <summary>The names of the rows.</summary>
   public static List<string> rows(JsonObject grid)
   {
      return (grid.array("rows") ?? []).Select(PythonValues.text_of).ToList();
   }

   /// <summary>The animations, by rows.</summary>
   public static List<JsonObject> animations(JsonObject grid) => (grid.array("animations") ?? []).objects().ToList();

   /// <summary>The row names of an animation.</summary>
   public static List<string> rows_of(JsonObject animation)
   {
      return (animation.array("rows") ?? []).Select(PythonValues.text_of).ToList();
   }

   /// <summary>The number of the compiled animation an animation plays in a direction, or null.</summary>
   public static int? compiled_index(JsonObject grid, int animation, string direction)
   {
      List<JsonObject> all = animations(grid);
      int place = 0;

      for (int i = 0; i < Math.Max(1, all.Count); i++)
      {
         string? only = i < all.Count ? all[i].text("direction") : null;

         foreach (string shown in only is null ? DirectionGrid.DIRECTIONS : [only])
         {
            if (i == animation && shown == direction)
            {
               return place;
            }

            place++;
         }
      }

      return null;
   }

   /// <summary>The frame and its mirroring in each display frame of one run through a compiled animation.</summary>
   public static List<(int frame, int flips)> timeline(CompiledSprite sprite, int index)
   {
      CompiledAnimation animation = sprite.animations[index];
      return animation.frames.SelectMany((frame, i) => Enumerable.Repeat(
         (frame, animation.flips is { Count: > 0 } flips ? flips[i] : 0),
         animation.durations is { Count: > 0 } durations ? durations[i] : animation.period)).ToList();
   }

   /// <summary>The grid's cells as frames, compiled without merging equal ones.</summary>
   /// <returns>The sprite, or why there is none.</returns>
   public static (CompiledSprite? sprite, string? error) cell_frames(Document manifest, string key)
   {
      try
      {
         JsonObject grid = JsonValues.copy_object(manifest.asset(key));
         DirectionGrid.Expanded plain = DirectionGrid.expand(grid, key);
         return (SpriteCompiler.compile(plain.sprite, manifest.data.child("palettes") ?? [],
                                        new AssetInput(manifest.folder, manifest.pending), key), null);
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         return (null, e.Message);
      }
   }
}
