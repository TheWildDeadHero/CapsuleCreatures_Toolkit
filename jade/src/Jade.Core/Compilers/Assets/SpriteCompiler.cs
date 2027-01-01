using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Assets;

/// <summary>Compiles sprite assets given as a list of frames (see <see cref="DirectionGrid"/> for the other layout).
/// </summary>
public static class SpriteCompiler
{
   /// <summary>Highest mirroring of a frame: 1 horizontal, 2 vertical, 3 both.</summary>
   public const int MAX_FLIP = 3;

   /// <summary>Entries of the walk animations' step table.</summary>
   public const int STEP_ENTRIES = 4;

   /// <summary>Most frames an animation shows.</summary>
   public const int MAX_ANIMATION_FRAMES = 255;

   /// <summary>Longest time a frame shows, in display frames.</summary>
   public const int MAX_DURATION = 255;

   /// <summary>Display frames a frame shows when the animation doesn't say.</summary>
   public const int DEFAULT_PERIOD = 8;

   /// <summary>The object sizes the GBA has, with their numbers.</summary>
   public static readonly IReadOnlyDictionary<(int w, int h), (int shape, int size)> OBJECT_SIZES =
      new OrderedDictionary<(int, int), (int, int)>
      {
         [(8, 8)] = (0, 0), [(16, 16)] = (0, 1), [(32, 32)] = (0, 2), [(64, 64)] = (0, 3),
         [(16, 8)] = (1, 0), [(32, 8)] = (1, 1), [(32, 16)] = (1, 2), [(64, 32)] = (1, 3),
         [(8, 16)] = (2, 0), [(8, 32)] = (2, 1), [(16, 32)] = (2, 2), [(32, 64)] = (2, 3),
      };

   /// <summary>The keys of a sprite.</summary>
   internal static readonly FrozenSet<string> KEYS =
      ["key", "kind", "palette", "width", "height", "frames", "animations", "stream", "steps", "layout", "grid",
       "rows", "columns"];

   private const string AUTO_PALETTE = "auto";

   private static readonly FrozenSet<string> frame_keys = ["shapes", "image", "frame", "indexed"];
   private static readonly FrozenSet<string> animation_keys = ["frames", "period", "durations", "loop", "flips"];

   /// <summary>Compiles a sprite.</summary>
   /// <param name="asset">The asset, without editor data.</param>
   /// <param name="named">The manifest's palettes.</param>
   /// <param name="input">Where its pictures are.</param>
   /// <param name="where">Its place, for refusals.</param>
   public static CompiledSprite compile(JsonObject asset, JsonObject named, AssetInput input, string where)
   {
      (int w, int h) = size_of(asset, where);
      (int shape, int size) = OBJECT_SIZES[(w, h)];

      if (asset.array("frames") is not { Count: > 0 } frames)
      {
         throw new ManifestError($"{where}: needs at least one frame");
      }

      Dictionary<int, PixelImage> pictures = [];
      Dictionary<int, IndexedImage> indexed = [];
      load(frames, w, h, input, where, pictures, indexed);
      bool is_auto = asset.get("palette") is AUTO_PALETTE;

      if (is_auto && pictures.Count != frames.Count)
      {
         throw new ManifestError($"{where}: palette 'auto' needs every frame to be an image");
      }

      List<Color5> colors = is_auto ? Quantizer.make_palette(frames.Select((_, f) => pictures[f])) : [];
      int[] palette = is_auto
         ? [0, .. colors.Select(c => c.bgr555), .. new int[Quantizer.MAX_COLORS - colors.Count]]
         : AssetInput.palette(asset.get("palette"), named, where);

      if (!is_auto)
      {
         colors = palette.Skip(1).Select(Color5.from_bgr555).ToList();
      }

      List<byte[]> tiles = [];

      for (int f = 0; f < frames.Count; f++)
      {
         string at = $"{where} frame {f}";
         IndexedImage image = indexed.TryGetValue(f, out IndexedImage? cut) ? cut
            : pictures.TryGetValue(f, out PixelImage? picture) ? Quantizer.index_image(picture, colors)
            : AssetInput.draw(w, h, 0, ((JsonObject)frames[f]!).get("shapes", new JsonArray()), Quantizer.MAX_COLORS,
                              at);
         tiles.AddRange(TilePacking.cut_all(image));
      }

      List<CompiledAnimation> animations = compile_animations(asset, frames.Count, where);

      if (asset.get("stream", false) is not bool streams)
      {
         throw new ManifestError($"{where}: stream must be true or false");
      }

      object? steps = asset.get("steps");

      if (steps is not null && AssetInput.numbers(steps, 0, MAX_ANIMATION_FRAMES)?.Count != STEP_ENTRIES)
      {
         throw new ManifestError($"{where}: steps must be {STEP_ENTRIES} animation entries");
      }

      return new CompiledSprite(w, h, shape, size, TilePacking.pack(tiles), palette, frames.Count,
                                streams ? w / Tile.SIZE * (h / Tile.SIZE) : tiles.Count, animations, streams,
                                AssetInput.numbers(steps, 0, MAX_ANIMATION_FRAMES));
   }

   private static (int w, int h) size_of(JsonObject asset, string where)
   {
      return asset.get("width") is long w && asset.get("height") is long h && w <= int.MaxValue && h <= int.MaxValue &&
             OBJECT_SIZES.ContainsKey(((int)w, (int)h))
         ? ((int)w, (int)h)
         : throw new ManifestError(
            $"{where}: {PythonValues.text_of(asset.get("width"))}x{PythonValues.text_of(asset.get("height"))} is not a sprite size " +
            $"({string.Join(", ", OBJECT_SIZES.Keys.Select(s => $"{s.w}x{s.h}"))})");
   }

   private static void load(JsonArray frames, int w, int h, AssetInput input, string where,
                            Dictionary<int, PixelImage> pictures, Dictionary<int, IndexedImage> indexed)
   {
      for (int f = 0; f < frames.Count; f++)
      {
         string at = $"{where} frame {f}";
         JsonObject frame = Manifests.check_keys(frames[f], frame_keys, at);

         if (!frame.ContainsKey("image"))
         {
            continue;
         }

         if (frame.ContainsKey("shapes"))
         {
            throw new ManifestError($"{at}: a frame has shapes or an image, not both");
         }

         if (frame.get("indexed") is true)
         {
            indexed[f] = cut_frame(frame, w, h, input, at);
            continue;
         }

         if (frame.ContainsKey("frame") || frame.ContainsKey("indexed"))
         {
            throw new ManifestError($"{at}: frame (a sheet's frame) needs indexed: true");
         }

         pictures[f] = input.picture(frame.get("image"), w, h, at);
      }
   }

   /// <summary>One frame of an indexed sheet, whose frames are in reading order.</summary>
   private static IndexedImage cut_frame(JsonObject frame, int w, int h, AssetInput input, string where)
   {
      if (!AssetInput.is_relative_path(frame.get("image")))
      {
         throw AssetInput.not_relative(frame.get("image"), where);
      }

      string path = frame.text("image")!;
      IndexedImage sheet = input.indices(path, where);

      if (sheet.w % w != 0 || sheet.h % h != 0)
      {
         throw new ManifestError($"{where}: {path} is {sheet.w}x{sheet.h}, not a sheet of {w}x{h} frames");
      }

      int per_row = sheet.w / w;
      int count = per_row * (sheet.h / h);
      int n = AssetInput.number(frame, "frame", 0, count - 1, 0, $"{where}: frame must be 0-{count - 1} of {path}");
      IndexedImage cut = new(w, h, new byte[w * h]);

      for (int y = 0; y < h; y++)
      {
         Array.Copy(sheet.indices, (n / per_row * h + y) * sheet.w + n % per_row * w, cut.indices, y * w, w);
      }

      return cut.indices.All(v => v <= AssetInput.MAX_PIXEL) ? cut : throw new ManifestError(
         $"{where}: {path} uses palette indices past 15 (a 4bpp sprite has 16)");
   }

   private static List<CompiledAnimation> compile_animations(JsonObject asset, int frames, string where)
   {
      if (!asset.ContainsKey("animations"))
      {
         return [new CompiledAnimation([0], 1, true, null, null)];
      }

      JsonArray listed = AssetInput.entries(asset.get("animations"), $"{where}: animations must be a list");
      return listed.Select((value, i) => compile_animation(value, frames, $"{where} animation {i}")).ToList();
   }

   private static CompiledAnimation compile_animation(object? value, int frames, string where)
   {
      JsonObject given = Manifests.check_keys(value, animation_keys, where);

      if (AssetInput.numbers(given.get("frames"), 0, frames - 1) is not { Count: >= 1 and <= MAX_ANIMATION_FRAMES }
          shown)
      {
         throw new ManifestError($"{where}: frames must be 1-255 indices below {frames}");
      }

      List<int>? durations = null;
      int period = 0;

      if (given.get("durations") is object times)
      {
         if (given.ContainsKey("period"))
         {
            throw new ManifestError($"{where}: use period or durations, not both");
         }

         durations = AssetInput.numbers(times, 1, MAX_DURATION);

         if (durations?.Count != shown.Count)
         {
            throw new ManifestError($"{where}: durations must be one 1-255 value per frame");
         }
      }
      else
      {
         period = AssetInput.number(given, "period", 1, MAX_DURATION, DEFAULT_PERIOD,
                                    $"{where}: period must be 1-255");
      }

      List<int>? flips = AssetInput.numbers(given.get("flips"), 0, MAX_FLIP);

      if (given.get("flips") is not null && flips?.Count != shown.Count)
      {
         throw new ManifestError($"{where}: flips must be one 0-3 value per frame");
      }

      return new CompiledAnimation(shown, period, PythonValues.is_true(given.get("loop", true)), durations, flips);
   }
}
