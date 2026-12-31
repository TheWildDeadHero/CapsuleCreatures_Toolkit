using Jade.Core.Assets.Images;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Assets.Sprites;

/// <summary>The edits of sprite assets: frames, animation steps, sizes. Each runs inside the manifest's edit.</summary>
public static class SpriteEdits
{
   private const string OWN_PALETTE = "auto";

   /// <summary>Adds a sprite without frames.</summary>
   public static JsonObject create(Document manifest, string key, int w, int h, int? index = null)
   {
      check_size(w, h);
      return manifest.add_asset(new JsonObject
      {
         ["key"] = key, ["kind"] = "sprite", ["width"] = (long)w, ["height"] = (long)h, ["palette"] = OWN_PALETTE,
         ["frames"] = new JsonArray(), ["animations"] = new JsonArray([empty_animation()]),
      }, index);
   }

   /// <summary>Adds images as frames and as steps of an animation.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">The sprite.</param>
   /// <param name="images">The images, in the sprite's size.</param>
   /// <param name="animation">The animation that gets the steps.</param>
   /// <param name="at">The place of the first new step, or null for the end.</param>
   /// <param name="duration">Display frames of each step.</param>
   /// <param name="names">Names for the files, or null to number them.</param>
   /// <returns>The places of the new steps.</returns>
   public static List<int> add_images(Document manifest, string key, IReadOnlyList<PixelImage> images,
                                      int animation = 0, int? at = null, int duration = SpriteSteps.DEFAULT_DURATION,
                                      IReadOnlyList<string>? names = null)
   {
      JsonObject sprite = manifest.asset(key);
      (int w, int h) = size_of(sprite);
      JsonArray frames = sprite.array_or_new("frames");
      List<SpriteStep> steps = frames.Count > 0 ? SpriteSteps.steps(sprite, animation) : [];
      int first = Math.Clamp(at ?? steps.Count, 0, steps.Count);
      List<SpriteStep> added = [];

      for (int i = 0; i < images.Count; i++)
      {
         if ((images[i].w, images[i].h) != (w, h))
         {
            throw new DocumentError($"image {i} is {images[i].w}x{images[i].h}, the sprite is {w}x{h}");
         }

         string stem = names is { Count: > 0 } ? names[i] : $"{slug(key)}_{frames.Count}";
         frames.Add(new JsonObject { ["image"] = store(manifest, key, stem, images[i]) });
         added.Add(new SpriteStep(frames.Count - 1, duration));
      }

      steps.InsertRange(first, added);
      check_steps(steps);
      write(sprite, animation, steps);
      return Enumerable.Range(first, added.Count).ToList();
   }

   /// <summary>Gives a frame another image.</summary>
   public static void replace_image(Document manifest, string key, int frame, PixelImage image, string? stem = null)
   {
      JsonObject sprite = manifest.asset(key);

      if ((image.w, image.h) != size_of(sprite))
      {
         throw new DocumentError("image does not match the sprite size");
      }

      sprite.array_or_new("frames")[frame] =
         new JsonObject { ["image"] = store(manifest, key, stem ?? $"{slug(key)}_{frame}", image) };
   }

   /// <summary>Sets how long steps stay.</summary>
   public static void set_durations(Document manifest, string key, IEnumerable<int> rows, int duration,
                                    int animation = 0)
   {
      if (duration is < 1 or > SpriteSteps.MAX_DURATION)
      {
         throw new DocumentError($"duration must be 1-{SpriteSteps.MAX_DURATION}");
      }

      change_steps(manifest, key, animation, rows, step => step with { duration = duration });
   }

   /// <summary>Sets how steps are mirrored.</summary>
   public static void set_flips(Document manifest, string key, IEnumerable<int> rows, int flips, int animation = 0)
   {
      if (flips is < 0 or > SpriteCompiler.MAX_FLIP)
      {
         throw new DocumentError($"a step's flips are 0-{SpriteCompiler.MAX_FLIP} (1 horizontal, 2 vertical)");
      }

      change_steps(manifest, key, animation, rows, step => step with { flips = flips });
   }

   /// <summary>Repeats steps after the last of them.</summary>
   /// <returns>The places of the copies.</returns>
   public static List<int> duplicate_steps(Document manifest, string key, IEnumerable<int> rows, int animation = 0)
   {
      JsonObject sprite = manifest.asset(key);
      List<SpriteStep> steps = SpriteSteps.steps(sprite, animation);
      List<int> chosen = rows.Distinct().Order().ToList();
      List<SpriteStep> copies = chosen.Select(r => steps[r]).ToList();
      int at = chosen[^1] + 1;
      steps.InsertRange(at, copies);
      check_steps(steps);
      write(sprite, animation, steps);
      return Enumerable.Range(at, copies.Count).ToList();
   }

   /// <summary>Removes steps; frames no animation shows any more go too.</summary>
   public static void remove_steps(Document manifest, string key, IEnumerable<int> rows, int animation = 0)
   {
      JsonObject sprite = manifest.asset(key);
      HashSet<int> dropped = rows.ToHashSet();
      write(sprite, animation, SpriteSteps.steps(sprite, animation).Where((_, i) => !dropped.Contains(i)).ToList());
      drop_unused_frames(sprite);
   }

   /// <summary>Moves steps up or down; they end up next to each other.</summary>
   /// <returns>Their new places.</returns>
   public static List<int> move_steps(Document manifest, string key, IEnumerable<int> rows, int delta,
                                      int animation = 0)
   {
      JsonObject sprite = manifest.asset(key);
      List<SpriteStep> steps = SpriteSteps.steps(sprite, animation);
      List<int> chosen = rows.Distinct().Order().ToList();
      List<SpriteStep> rest = steps.Where((_, i) => !chosen.Contains(i)).ToList();
      int at = Math.Max(0, Math.Min(rest.Count, chosen[0] + delta));
      rest.InsertRange(at, chosen.Select(r => steps[r]));
      write(sprite, animation, rest);
      return Enumerable.Range(at, chosen.Count).ToList();
   }

   /// <summary>Sets whether an animation starts again at its end.</summary>
   public static void set_loop(Document manifest, string key, bool loops, int animation = 0)
   {
      JsonObject changed = animation_of(manifest.asset(key), animation);

      if (loops)
      {
         changed.Remove("loop");
      }
      else
      {
         changed["loop"] = false;
      }
   }

   /// <summary>Adds an animation: a copy of another one, or one that shows the first frame.</summary>
   /// <returns>Its number.</returns>
   public static int add_animation(Document manifest, string key, int? copied = null)
   {
      JsonObject sprite = manifest.asset(key);
      bool has_frames = sprite.array("frames") is { Count: > 0 };

      // Without animations the compiler plays the first frame: that one is written out first.
      if (sprite.array("animations") is not { Count: > 0 })
      {
         sprite["animations"] = new JsonArray([first_frame(has_frames, 1)]);
      }

      JsonArray all = sprite.array("animations")!;
      all.Add(copied is int from and >= 0 && from < all.Count ? JsonValues.copy(all[from])
                 : first_frame(has_frames, SpriteSteps.DEFAULT_DURATION));
      return all.Count - 1;
   }

   /// <summary>Removes an animation, with the frames only it showed.</summary>
   public static void remove_animation(Document manifest, string key, int animation)
   {
      JsonObject sprite = manifest.asset(key);

      if (sprite.array("animations") is not { Count: > 1 } all)
      {
         throw new DocumentError("a sprite needs at least one animation");
      }

      all.RemoveAt(animation);
      drop_unused_frames(sprite);
   }

   /// <summary>Sets whether only the shown frame is kept in video memory.</summary>
   public static void set_stream(Document manifest, string key, bool on)
   {
      JsonObject sprite = manifest.asset(key);

      if (on)
      {
         sprite["stream"] = true;
      }
      else
      {
         sprite.Remove("stream");
      }
   }

   /// <summary>Sets which animation plays for each step of a walk, or removes the table.</summary>
   public static void set_step_table(Document manifest, string key, IReadOnlyList<int>? table)
   {
      JsonObject sprite = manifest.asset(key);

      if (table is null)
      {
         sprite.Remove("steps");
         return;
      }

      if (table.Count != SpriteCompiler.STEP_ENTRIES ||
          table.Any(v => v is < 0 or > SpriteCompiler.MAX_ANIMATION_FRAMES))
      {
         throw new DocumentError($"a step table has {SpriteCompiler.STEP_ENTRIES} animation entries, " +
                                 $"0-{SpriteCompiler.MAX_ANIMATION_FRAMES}");
      }

      sprite["steps"] = new JsonArray(table.Select(v => (object?)(long)v));
   }

   /// <summary>How many frames a sheet holds.</summary>
   public static int sheet_frame_count(string path, int w, int h)
   {
      IndexedImage sheet = PalettePng.read(path);

      if (sheet.w % w != 0 || sheet.h % h != 0)
      {
         throw new DocumentError(
            $"{Path.GetFileName(path)} is {sheet.w}x{sheet.h}, not a sheet of {w}x{h} frames");
      }

      return sheet.w / w * (sheet.h / h);
   }

   /// <summary>Adds all frames of a palette sheet, which is copied next to the manifest as it is.</summary>
   /// <returns>The places of the new steps.</returns>
   public static List<int> add_sheet_frames(Document manifest, string key, string source, int animation = 0,
                                            int duration = SpriteSteps.DEFAULT_DURATION)
   {
      JsonObject sprite = manifest.asset(key);

      if (sprite.text("palette") == OWN_PALETTE)
      {
         throw new DocumentError("indexed frames keep their palette indices: give the sprite a palette of its own first");
      }

      (int w, int h) = size_of(sprite);
      int count = sheet_frame_count(source, w, h);
      string relative = DocumentImages.unique_path(manifest, $"frames/{slug(key)}",
                                                   Path.GetFileNameWithoutExtension(source));
      string target = Path.Combine(manifest.folder, relative);
      Directory.CreateDirectory(Path.GetDirectoryName(target)!);
      File.Copy(source, target);

      JsonArray frames = sprite.array_or_new("frames");
      List<SpriteStep> steps = frames.Count > 0 ? SpriteSteps.steps(sprite, animation) : [];
      int first = steps.Count;

      for (int i = 0; i < count; i++)
      {
         frames.Add(new JsonObject { ["image"] = relative, ["frame"] = (long)i, ["indexed"] = true });
         steps.Add(new SpriteStep(frames.Count - 1, duration));
      }

      check_steps(steps);
      write(sprite, animation, steps);
      return Enumerable.Range(first, count).ToList();
   }

   /// <summary>Changes a sprite's size; its images are placed in the middle of the new one.</summary>
   public static void resize(Document manifest, string key, int w, int h)
   {
      check_size(w, h);
      JsonObject sprite = manifest.asset(key);
      JsonArray frames = sprite.array("frames") ?? [];

      if (frames.objects().Any(frame => PythonValues.is_true(frame.get("indexed"))))
      {
         throw new DocumentError(
            "a sprite of indexed sheet frames keeps its size (its sheet's frames are that size)");
      }

      (sprite["width"], sprite["height"]) = ((long)w, (long)h);

      for (int i = 0; i < frames.Count; i++)
      {
         if ((frames[i] as JsonObject)?.text("image") is string path &&
             DocumentImages.read(manifest, path) is PixelImage image)
         {
            string stem = path[(path.LastIndexOf('/') + 1)..];
            int dot = stem.LastIndexOf('.');
            replace_image(manifest, key, i, ImageFit.center(image, w, h), dot < 0 ? stem : stem[..dot]);
         }
      }
   }

   /// <summary>The size of a sprite.</summary>
   public static (int w, int h) size_of(JsonObject sprite)
   {
      return ((int)sprite.integer("width", 0), (int)sprite.integer("height", 0));
   }

   /// <summary>The part of a key that names the folder of its images.</summary>
   public static string slug(string key)
   {
      string name = key[(key.IndexOf(':') + 1)..].Trim().ToLowerInvariant().Replace(' ', '_');
      return name.Length > 0 ? name : "sprite";
   }

   private static string store(Document manifest, string key, string stem, PixelImage image)
   {
      string path = DocumentImages.unique_path(manifest, $"frames/{slug(key)}", stem);
      manifest.pending[path] = image;
      return path;
   }

   private static void check_size(int w, int h)
   {
      if (!SpriteSteps.SIZES.Contains((w, h)))
      {
         throw new DocumentError($"{w}x{h} is not a sprite size");
      }
   }

   private static void check_steps(List<SpriteStep> steps)
   {
      if (steps.Count > SpriteSteps.MAX_STEPS)
      {
         throw new DocumentError($"an animation has at most {SpriteSteps.MAX_STEPS} steps");
      }
   }

   private static JsonObject empty_animation() =>
      new() { ["frames"] = new JsonArray(), ["durations"] = new JsonArray() };

   private static JsonObject first_frame(bool has_frames, int period)
   {
      return new JsonObject
      {
         ["frames"] = has_frames ? new JsonArray([0L]) : new JsonArray(), ["period"] = (long)period,
      };
   }

   private static JsonObject animation_of(JsonObject sprite, int animation)
   {
      JsonArray all = sprite.array_or_new("animations");

      if (all.Count == 0)
      {
         all.Add(empty_animation());
      }

      return all.ElementAtOrDefault(animation) as JsonObject ??
             throw new DocumentError($"the sprite has no animation {animation}");
   }

   private static void change_steps(Document manifest, string key, int animation, IEnumerable<int> rows,
                                    Func<SpriteStep, SpriteStep> change)
   {
      JsonObject sprite = manifest.asset(key);
      List<SpriteStep> steps = SpriteSteps.steps(sprite, animation);

      foreach (int row in rows)
      {
         steps[row] = change(steps[row]);
      }

      write(sprite, animation, steps);
   }

   /// <summary>Writes steps in the shortest form: one period when all stay equally long, flips only when there are any.
   /// </summary>
   private static void write(JsonObject sprite, int animation, IReadOnlyList<SpriteStep> steps)
   {
      JsonObject changed = animation_of(sprite, animation);
      changed["frames"] = list(steps.Select(step => step.frame));
      changed.Remove("period");
      changed.Remove("durations");

      if (steps.Count > 0 && steps.All(step => step.duration == steps[0].duration))
      {
         changed["period"] = steps[0].duration;
      }
      else
      {
         changed["durations"] = list(steps.Select(step => step.duration));
      }

      if (steps.Any(step => step.flips != 0))
      {
         changed["flips"] = list(steps.Select(step => step.flips));
      }
      else
      {
         changed.Remove("flips");
      }
   }

   private static JsonArray list(IEnumerable<long> values) => new(values.Select(v => (object?)v));

   private static void drop_unused_frames(JsonObject sprite)
   {
      JsonArray frames = sprite.array("frames") ?? [];
      IReadOnlyList<JsonObject> all = SpriteSteps.animations(sprite);
      List<long> used = all.SelectMany(a => a.array("frames") ?? []).OfType<long>().Distinct().Order().ToList();

      if (used.SequenceEqual(Enumerable.Range(0, frames.Count).Select(i => (long)i)))
      {
         return;
      }

      sprite["frames"] = new JsonArray(used.Where(i => i >= 0 && i < frames.Count).Select(i => frames[(int)i]));

      foreach (JsonObject animation in all)
      {
         animation["frames"] = list((animation.array("frames") ?? []).OfType<long>().Select(f =>
                                                                                            (long)used.IndexOf(f)));
      }
   }
}
