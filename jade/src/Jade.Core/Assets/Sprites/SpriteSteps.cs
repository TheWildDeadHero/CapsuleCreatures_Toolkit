using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Assets.Sprites;

/// <summary>One step of a sprite's animation.</summary>
/// <param name="frame">The frame shown.</param>
/// <param name="duration">Display frames it stays.</param>
/// <param name="flips">1 mirrored left to right, 2 top to bottom, 3 both.</param>
public readonly record struct SpriteStep(long frame, long duration, long flips = 0);

/// <summary>The animations of a sprite asset as steps, and the time they take.</summary>
public static class SpriteSteps
{
   /// <summary>Display frames of a new step, and of a period left out by an old manifest.</summary>
   public const int DEFAULT_DURATION = 8;

   /// <summary>Longest step, display frames.</summary>
   public const int MAX_DURATION = 255;

   /// <summary>Most steps of an animation.</summary>
   public const int MAX_STEPS = 255;

   /// <summary>Steps of the hardware's clock in a second.</summary>
   public const long CLOCK = 16777216;

   /// <summary>Steps of the hardware's clock in a display frame.</summary>
   public const long FRAME_CYCLES = 280896;

   /// <summary>Milliseconds in a second.</summary>
   public const int MS_PER_SECOND = 1000;

   private const int DEFAULT_TILES_PER_SLOT = 64;
   private const int HALF = 2;

   /// <summary>The sizes a sprite may have, smallest first.</summary>
   public static IReadOnlyList<(int w, int h)> SIZES { get; } =
      SpriteCompiler.OBJECT_SIZES.Keys.OrderBy(size => (size.w * size.h, size.w, size.h)).ToList();

   /// <summary>Tiles one sprite slot of the engine holds.</summary>
   public static int tiles_per_slot =>
      (int)EngineFolder.header_constant("capsule/gfx/sprites.h", "kTilesPerSlot", DEFAULT_TILES_PER_SLOT);

   /// <summary>The time of display frames, rounded to a millisecond.</summary>
   public static long frames_to_ms(long frames) => (frames * MS_PER_SECOND * FRAME_CYCLES + CLOCK / HALF) / CLOCK;

   /// <summary>The display frame shown after a time.</summary>
   public static long ms_to_frames(long milliseconds) => milliseconds * CLOCK / (FRAME_CYCLES * MS_PER_SECOND);

   /// <summary>The smallest sprite size an image fits in, or the largest there is.</summary>
   public static (int w, int h) smallest_size(int w, int h)
   {
      return SIZES.FirstOrDefault(size => size.w >= w && size.h >= h, SIZES[^1]);
   }

   /// <summary>Tiles of one frame.</summary>
   public static long tiles_per_frame(JsonObject sprite)
   {
      return sprite.integer("width", Tile.SIZE) / Tile.SIZE * (sprite.integer("height", Tile.SIZE) / Tile.SIZE);
   }

   /// <summary>The tiles a sprite takes in video memory, and how many there are for it.</summary>
   public static (long used, int limit) tile_budget(JsonObject sprite)
   {
      int frames = sprite.get("stream") is true ? 1 : sprite.array("frames")?.Count ?? 0;
      return (tiles_per_frame(sprite) * frames, tiles_per_slot);
   }

   /// <summary>The sprite's animations; one without any plays its first frame.</summary>
   public static IReadOnlyList<JsonObject> animations(JsonObject sprite)
   {
      return sprite.array("animations")?.objects().ToList() ?? [];
   }

   /// <summary>The steps of an animation.</summary>
   public static List<SpriteStep> steps(JsonObject sprite, int animation = 0)
   {
      IReadOnlyList<JsonObject> all = animations(sprite);

      if (all.Count == 0 && animation == 0)
      {
         return [new SpriteStep(0, 1)];
      }

      if (animation >= all.Count)
      {
         throw new DocumentError($"the sprite has no animation {animation}");
      }

      JsonObject shown = all[animation];
      List<long> frames = numbers(shown.array("frames"));
      List<long> durations = shown.array("durations") is JsonArray given ? numbers(given)
         : Enumerable.Repeat(shown.integer("period", DEFAULT_DURATION), frames.Count).ToList();
      int count = Math.Min(frames.Count, durations.Count);
      List<long> flips = numbers(shown.array("flips"));
      return Enumerable.Range(0, count)
                       .Select(i => new SpriteStep(frames[i], durations[i], flips.Count == count ? flips[i]
                                                   : 0)).ToList();
   }

   /// <summary>The step shown in each display frame of one run through an animation.</summary>
   public static List<SpriteStep> timeline(JsonObject sprite, int animation = 0)
   {
      return steps(sprite, animation).SelectMany(step => Enumerable.Repeat(step, (int)Math.Max(0, step.duration)))
                                     .ToList();
   }

   /// <summary>Display frames of one run through an animation.</summary>
   public static long total_duration(JsonObject sprite, int animation = 0)
   {
      return steps(sprite, animation).Sum(step => step.duration);
   }

   /// <summary>Whether an animation starts again at its end.</summary>
   public static bool loops(JsonObject sprite, int animation)
   {
      IReadOnlyList<JsonObject> all = animations(sprite);
      return all.Count == 0 || all[Math.Clamp(animation, 0, all.Count - 1)].get("loop") is not false;
   }

   private static List<long> numbers(JsonArray? values) => (values ?? []).Select(v => v is long n ? n : 0).ToList();
}
