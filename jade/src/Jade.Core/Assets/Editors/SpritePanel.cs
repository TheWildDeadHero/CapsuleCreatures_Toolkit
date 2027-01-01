using System.Text.RegularExpressions;
using Jade.Core.Assets.Images;
using Jade.Core.Assets.Sprites;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>Sprites and their animations: import of images, steps with times, playback.</summary>
public sealed partial class SpritePanel : AssetPanel
{
   private const int THUMBNAIL = 48;
   private const int PLAYBACK_ZOOM = 4;
   private const int MAX_ZOOM = 12;
   private const int NEW_GRID_W = 16;
   private const int NEW_GRID_H = 32;
   private const int LIST_WEIGHT = 2;
   private const int STEPS_WEIGHT = 5;
   private const int PLAYBACK_WEIGHT = 3;

   private static readonly (int, int) new_size = (32, 32);
   private static readonly string[] flip_names = ["none", "horizontal", "vertical", "both"];

   private readonly PicturePlayer player = PicturePlayer.with_zoom(
      PLAYBACK_ZOOM, MAX_ZOOM, "Preview the animation at half speed, as the engine plays a slow walk in place " +
                               "(gfx::sprites::set_half_speed())");
   private readonly GridPanel grid;
   private readonly HashSet<int> chosen = [];
   private List<PixelImage?> pictures = [];
   private CompiledSprite? compiled;
   private string? key;
   private int animation;
   private int duration = SpriteSteps.DEFAULT_DURATION;

   /// <summary>Makes the panel.</summary>
   public SpritePanel(AssetsPage page) : base(page)
   {
      grid = new GridPanel(page);
      grid.status += say;
   }

   /// <summary>The sprite sizes, as lists show them.</summary>
   public static IReadOnlyList<string> SIZE_NAMES { get; } =
      SpriteSteps.SIZES.Select(size => $"{size.w} x {size.h}").ToList();

   /// <inheritdoc/>
   public override string id => "animation";

   /// <inheritdoc/>
   public override string title => "Animation";

   /// <summary>The chosen steps, in order.</summary>
   public IReadOnlyList<int> chosen_steps => chosen.Order().ToList();

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [player, grid];

   private JsonObject? sprite => manifest.find_asset(key) is JsonObject found && found.text("kind") == "sprite" ? found
      : null;

   /// <inheritdoc/>
   public override void stop()
   {
      player.stop();
      grid.stop();
   }

   /// <inheritdoc/>
   public override void documents_changed()
   {
      if (page.session is not null)
      {
         read_sprite();
      }

      refresh();
   }

   // -- the view ----------------------------------------------------------------------------------------------------

   /// <inheritdoc/>
   protected override Node content()
   {
      List<string> keys = manifest.assets("sprite").Select(a => PythonValues.text_of(a.get("key"))).ToList();

      if (key is null || !keys.Contains(key))
      {
         choose(keys.FirstOrDefault());
      }

      return new Split(true, sprite_list(keys), GridSprite.is_grid(sprite)
                          ? new Embedded(grid) { key = "grid", weight = STEPS_WEIGHT + PLAYBACK_WEIGHT }
                             : frames_view());
   }

   private Column sprite_list(List<string> keys)
   {
      List<ListEntry> entries = keys.Select(name =>
      {
         string? error = page.report_for(name)?.error;
         return new ListEntry(name, name) { tip = error, style = error is null ? TextStyle.Normal : TextStyle.Error };
      }).ToList();
      return new Column(
         new Label("Sprites"),
         new EntryList(entries, key, name =>
         {
            choose(name);
            refresh();
         }) { key = "sprites", weight = 1 },
         new Row(new Button("New...", () => attempt(new_sprite)) { tip = "Add an empty sprite" },
                 new Button("From images...", () => attempt(new_from_images))
                 {
                    tip = "Create a sprite from bitmap files",
                 }),
         new Button("New direction grid...", () => attempt(new_grid))
         {
            tip = "A sprite whose frames are a grid: columns down, up, left (right mirrors left), one row per named frame",
         },
         new Row(new Button("Rename...", () => attempt(rename)), new Button("Delete", delete)))
      {
         weight = LIST_WEIGHT,
      };
   }

   private Split frames_view()
   {
      JsonObject? shown = sprite;
      List<SpriteStep> steps = steps_of(shown);
      return new Split(
         true,
         new Column(shown is null ? null : settings(shown),
                    new Label(error_of(shown), TextStyle.Error) { key = "error" },
                    step_list(shown, steps), step_buttons(steps), step_fields(steps)) { weight = STEPS_WEIGHT },
         new Embedded(player) { key = "player", weight = PLAYBACK_WEIGHT })
      {
         weight = STEPS_WEIGHT + PLAYBACK_WEIGHT,
      };
   }

   private string error_of(JsonObject? shown)
   {
      return shown is null ? "No sprite. Use New... or From images..." : page.report_for(key)?.error ?? "";
   }

   private Column settings(JsonObject shown)
   {
      int count = Math.Max(1, SpriteSteps.animations(shown).Count);
      bool is_streamed = shown.get("stream") is true;
      (long used, int limit) = SpriteSteps.tile_budget(shown);
      JsonArray? table = shown.array("steps");
      return new Column(
         new Row(
            new Choice("Size", SIZE_NAMES, SpriteSteps.SIZES.ToList().IndexOf(SpriteEdits.size_of(shown)), resize),
            new Choice("Animation", Enumerable.Range(0, count).Select(i => $"{i}").ToList(), animation, i =>
            {
               choose(key, i);
               refresh();
            }),
            new Button("+", add_animation) { tip = "Add an animation (copy of this one)" },
            new Button("-", remove_animation) { tip = "Remove this animation" },
            new Check("Loop", SpriteSteps.loops(shown, animation),
                      on => change("Loop", () =>
                                   SpriteEdits.set_loop(manifest, key!, on, animation)))) { wraps = true },
         new Row(
            new Label($"{shown.array("frames")?.Count ?? 0} frames, {used}/{limit} tiles" +
                      (is_streamed ? " (streamed: one frame)" : "")) { key = "budget" },
            show(palette_strip(), 1, (manifest.revision, key ?? "", compiled is null), "palette") with
            {
               tip = "Palette entries 0 (transparent) to 15, as the GBA shows them",
            }) { wraps = true },
         new Row(
            [
               new Check("Streamed", is_streamed,
                         on => change("Stream", () => SpriteEdits.set_stream(manifest, key!, on)))
               {
                  tip = "Only the frame shown is in the sprite slot's tiles (uploaded when it changes), so the frames " +
                        "together may use more tiles than a slot holds; one frame must fit",
               },
               new Check("Step table", table is not null, on =>
                         set_table(on ? new int[SpriteCompiler.STEP_ENTRIES] : null))
               {
                  tip = "The walk animations pause on one of two standing entries between steps and a new step starts " +
                        "after the other one, so the feet alternate: first stand, second stand, after the second, " +
                        "after the first",
               },
               .. Enumerable.Range(0, SpriteCompiler.STEP_ENTRIES).Select(i => step_entry(table, i)),
            ]) { wraps = true });
   }

   private NumberField step_entry(JsonArray? table, int place)
   {
      List<int> values = Enumerable.Range(0, SpriteCompiler.STEP_ENTRIES)
                                   .Select(i => table?.ElementAtOrDefault(i) is long value ? (int)value : 0).ToList();
      return new NumberField(null, values[place], 0, SpriteCompiler.MAX_ANIMATION_FRAMES, n =>
      {
         values[place] = (int)n;
         set_table(values);
      }) { key = $"step entry {place}", enabled = table is not null };
   }

   private EntryList step_list(JsonObject? shown, List<SpriteStep> steps)
   {
      JsonArray frames = shown?.array("frames") ?? [];
      List<ListEntry> entries = steps.Select((step, i) =>
      {
         PixelImage? picture = step.frame >= 0 && step.frame < pictures.Count ? pictures[(int)step.frame] : null;
         string mirrored = step.flips is > 0 and <= SpriteCompiler.MAX_FLIP
            ? $" \u00b7 mirrored {flip_names[step.flips]}" : "";
         JsonObject? frame = frames.ElementAtOrDefault((int)step.frame) as JsonObject;
         return new ListEntry($"{i}", $"frame {step.frame}")
         {
            detail = $"{step.duration} frames \u00b7 {SpriteSteps.frames_to_ms(step.duration)} ms{mirrored}",
            picture = picture is null ? null : thumbnail(picture), ticked = chosen.Contains(i),
            tip = frame is null ? "?" : frame.text("image") ?? "shapes",
         };
      }).ToList();
      return new EntryList(entries, chosen.Count == 1 ? $"{chosen.First()}" : null, step =>
                           choose_steps(int.Parse(step)))
      {
         key = "steps", weight = 1, tip = "Tick several steps to change them together",
         tick = (step, on) =>
         {
            choose_steps(on ? [.. chosen, int.Parse(step)] : [.. chosen.Where(i => i != int.Parse(step))]);
         },
      };
   }

   private Row step_buttons(List<SpriteStep> steps)
   {
      bool has = chosen.Count > 0;
      bool is_there = sprite is not null;
      return new Row(
         new Button("Import images...", () => attempt(import_images)) { tip = "Add bitmap files as new frames" },
         new Button("Replace image...", () => attempt(replace_image))
         {
            tip = "New bitmap for the selected step's frame", enabled = has,
         },
         new Button("Indexed sheet...", () => attempt(import_sheet))
         {
            tip = "Add every frame of a palette PNG of frames of the sprite's size, its palette indices used as they " +
                  "are (imported sprites; the sprite needs a palette of its own)", enabled = is_there,
         },
         new Button("Duplicate", () => change_steps("Duplicate steps",
                                                    rows => SpriteEdits.duplicate_steps(manifest, key!, rows,
                                                                                        animation)))
         {
            tip = "Repeat the selected steps (no new tiles)", enabled = has,
         },
         new Button("Remove", () => change_steps("Remove steps", rows =>
         {
            SpriteEdits.remove_steps(manifest, key!, rows, animation);
            return [Math.Max(0, rows[0] - 1)];
         })) { enabled = has },
         new Button("Up", () => move(-1)) { enabled = has },
         new Button("Down", () => move(1)) { enabled = has },
         new Button("Select all", () => choose_steps(Enumerable.Range(0, steps.Count).ToArray()))) { wraps = true };
   }

   private Row step_fields(List<SpriteStep> steps)
   {
      bool has = chosen.Count > 0 && chosen.Min() < steps.Count;
      return new Row(
         new NumberField("Selected steps show for (frames)", duration, 1, SpriteSteps.MAX_DURATION,
                         n => duration = (int)n),
         new Button("Apply", () => change_steps("Set duration", rows =>
         {
            SpriteEdits.set_durations(manifest, key!, rows, duration, animation);
            return rows;
         })) { enabled = has },
         new Choice("Mirrored", flip_names, has ? (int)steps[chosen.Min()].flips : 0,
                    flips => change_steps("Mirror steps", rows =>
                    {
                       SpriteEdits.set_flips(manifest, key!, rows, flips, animation);
                       return rows;
                    })) { enabled = has }) { wraps = true };
   }

   // -- choosing ----------------------------------------------------------------------------------------------------

   /// <summary>Shows a sprite.</summary>
   public void choose(string? name, int animation = 0)
   {
      (key, this.animation) = (name, animation);
      chosen.Clear();
      read_sprite();
   }

   /// <summary>Chooses the steps the buttons work on, and shows the first of them.</summary>
   public void choose_steps(params int[] rows)
   {
      chosen.Clear();
      chosen.UnionWith(rows);
      show_chosen();
      refresh();
   }

   /// <summary>Reads the sprite again after a change.</summary>
   private void read_sprite()
   {
      JsonObject? shown = sprite;
      grid.show(GridSprite.is_grid(shown) ? key : null);

      if (shown is null || GridSprite.is_grid(shown))
      {
         player.stop();
         player.show_views();
         return;
      }

      animation = Math.Clamp(animation, 0, Math.Max(0, SpriteSteps.animations(shown).Count - 1));
      int stored = shown.array("frames")?.Count ?? 0;

      // Compiled pixels only while they match the frames: the check runs just after an edit.
      compiled = page.report_for(key)?.sprite is CompiledSprite found && found.frames == stored ? found : null;
      pictures = compiled is not null
         ? Enumerable.Range(0, stored).Select(f => (PixelImage?)SpritePicture.frame_image(compiled, f)).ToList()
         : (shown.array("frames") ?? []).Select(
            frame => (frame as JsonObject)?.text("image") is string path ? DocumentImages.read(manifest, path) : null)
                                        .ToList();

      List<SpriteStep> steps = steps_of(shown);
      chosen.RemoveWhere(row => row >= steps.Count);
      List<SpriteStep> timeline = stored > 0 ? SpriteSteps.timeline(shown, animation) : [];
      bool loops = SpriteSteps.loops(shown, animation);
      List<PixelImage?> frames = pictures;

      // A single run stops on its last step.
      int place(long at) => (int)(loops ? at % timeline.Count : Math.Min(at, timeline.Count - 1));

      player.show_views(new PlayerView(null, at => timeline.Count == 0 ? null
                                       : picture_of(frames, timeline[place(at)])));
      player.describe = at => timeline.Count == 0 ? "" :
         $"frame {timeline[place(at)].frame}  \u00b7  {place(at) + 1}/{timeline.Count}  " +
         $"({SpriteSteps.frames_to_ms(place(at))} ms)";
      show_chosen();
   }

   private static PixelImage? picture_of(List<PixelImage?> frames, SpriteStep step)
   {
      const int HORIZONTAL = 1;
      const int VERTICAL = 2;
      PixelImage? picture = step.frame < frames.Count ? frames[(int)step.frame] : null;
      return picture is null || step.flips == 0
         ? picture : ImageFit.flip(picture, (step.flips & HORIZONTAL) != 0, (step.flips & VERTICAL) != 0);
   }

   private void show_chosen()
   {
      List<SpriteStep> steps = steps_of(sprite);

      if (chosen.Count > 0 && chosen.Min() is int first && first < steps.Count)
      {
         duration = (int)steps[first].duration;

         if (!player.is_playing)
         {
            player.show_frame(steps.Take(first).Sum(step => step.duration));
         }
      }
      else if (!player.is_playing)
      {
         player.show_frame(0);
      }
   }

   private List<SpriteStep> steps_of(JsonObject? shown)
   {
      return shown?.array("frames") is { Count: > 0 } ? SpriteSteps.steps(shown, animation) : [];
   }

   // -- edits -------------------------------------------------------------------------------------------------------

   private void change(string label, Action edits)
   {
      edit(label, edits);
   }

   /// <summary>Changes the chosen steps and chooses the ones the edit names.</summary>
   private void change_steps(string label, Func<List<int>, IReadOnlyList<int>> edits)
   {
      if (sprite is null || chosen.Count == 0)
      {
         return;
      }

      IReadOnlyList<int> after = [];

      if (edit(label, () => after = edits(chosen.Order().ToList())))
      {
         choose_steps(after.ToArray());
      }
   }

   private void move(int delta)
   {
      change_steps("Move steps", rows => SpriteEdits.move_steps(manifest, key!, rows, delta, animation));
   }

   private void resize(int size)
   {
      (int w, int h) = SpriteSteps.SIZES[size];

      if (sprite is JsonObject shown && SpriteEdits.size_of(shown) != (w, h))
      {
         change("Resize sprite", () => SpriteEdits.resize(manifest, key!, w, h));
      }
   }

   private void set_table(IReadOnlyList<int>? table)
   {
      change("Step table", () => SpriteEdits.set_step_table(manifest, key!, table));
   }

   private void add_animation()
   {
      int added = 0;

      if (edit("Add animation", () => added = SpriteEdits.add_animation(manifest, key!, animation)))
      {
         choose(key, added);
         refresh();
      }
   }

   private void remove_animation()
   {
      if (edit("Remove animation", () => SpriteEdits.remove_animation(manifest, key!, animation)))
      {
         choose(key, Math.Max(0, animation - 1));
         refresh();
      }
   }

   private async Task new_sprite()
   {
      if (await ask_name("New sprite", "Key:", "sprite:NEW SPRITE") is not string name ||
          await host.ask_choice("New sprite", "Size:", SIZE_NAMES, SpriteSteps.SIZES.ToList().IndexOf(new_size))
             is not int size)
      {
         return;
      }

      (int w, int h) = SpriteSteps.SIZES[size];

      if (edit("New sprite", () => SpriteEdits.create(manifest, name, w, h)))
      {
         choose(name);
      }
   }

   private async Task new_grid()
   {
      if (await ask_name("New direction grid", "Key:", "sprite:NEW NPC") is string name &&
          edit("New grid sprite", () => GridEdits.create(manifest, name, NEW_GRID_W, NEW_GRID_H)))
      {
         choose(name);
      }
   }

   private async Task rename()
   {
      if (key is string old && await ask_name("Rename sprite", "Key:", old) is string name && name != old &&
          edit("Rename sprite", () => manifest.rename_asset(old, name)))
      {
         choose(name);
      }
   }

   private void delete()
   {
      if (key is string name && edit("Delete sprite", () => manifest.remove_asset(name)))
      {
         choose(null);
         refresh();
      }
   }

   // -- import ------------------------------------------------------------------------------------------------------

   private async Task<List<(string name, PixelImage image)>> ask_images(string question)
   {
      List<string> paths = [.. await host.open_files(new FileQuestion(question, ImageFiles.EXTENSIONS))];
      paths.Sort(ImageFiles.compare_names);

      try
      {
         return paths.Select(path => (Path.GetFileNameWithoutExtension(path), ImageFiles.read(path))).ToList();
      }
      catch (DocumentError e)
      {
         await host.tell(question, e.Message);
         return [];
      }
   }

   private async Task<ImportForm?> ask_options(List<(string name, PixelImage image)> images, string? name = null,
                                               bool asks_time = true)
   {
      ImportForm form = new(images[0].image, name, asks_time);
      string question = $"Import {images.Count} image{(images.Count != 1 ? "s" : "")}";
      return await host.show_form(question, form, "OK") ? form : null;
   }

   private async Task new_from_images()
   {
      List<(string name, PixelImage image)> images = await ask_images("Images for a new sprite");

      if (images.Count == 0)
      {
         return;
      }

      // "walk_01" proposes "sprite:WALK".
      string stem = frame_number().Replace(images[0].name, "");
      string proposed = "sprite:" + (stem.Length > 0 ? stem : "NEW SPRITE").Replace('_', ' ').ToUpperInvariant();

      if (await ask_options(images, proposed) is not ImportForm form)
      {
         return;
      }

      (int w, int h) = form.size;

      if (edit("New sprite from images", () =>
          {
             SpriteEdits.create(manifest, form.key, w, h);
             add(form.key, images, form, (w, h), 0, null);
          }))
      {
         choose(form.key);
      }
   }

   private async Task import_images()
   {
      if (sprite is not JsonObject shown)
      {
         await new_from_images();
         return;
      }

      List<(string name, PixelImage image)> images = await ask_images("Import frames");

      if (images.Count == 0 || await ask_options(images) is not ImportForm form)
      {
         return;
      }

      // After the last chosen step, or at the end.
      int? at = chosen.Count > 0 ? chosen.Max() + 1 : null;
      List<int> added = [];

      if (edit("Import frames", () => added = add(key!, images, form, SpriteEdits.size_of(shown), animation, at)))
      {
         choose_steps(added.ToArray());
      }
   }

   private List<int> add(string name, List<(string name, PixelImage image)> images, ImportForm form,
                         (int w, int h) size, int into, int? at)
   {
      return SpriteEdits.add_images(manifest, name, images.Select(i => form.prepare(i.image, size.w, size.h)).ToList(),
                                    into, at, form.duration, images.Select(i => i.name).ToList());
   }

   private async Task replace_image()
   {
      if (sprite is not JsonObject shown || chosen.Count == 0)
      {
         return;
      }

      List<(string name, PixelImage image)> images = await ask_images("Replace frame image");

      if (images.Count == 0 || await ask_options(images[..1], null, false) is not ImportForm form)
      {
         return;
      }

      (int w, int h) = SpriteEdits.size_of(shown);
      int frame = (int)steps_of(shown)[chosen.Min()].frame;
      PixelImage image = form.prepare(images[0].image, w, h);
      edit("Replace image", () => SpriteEdits.replace_image(manifest, key!, frame, image, images[0].name));
   }

   private async Task import_sheet()
   {
      if (sprite is null || await host.open_file(new FileQuestion("Indexed sheet", ".png")) is not string path)
      {
         return;
      }

      List<int> added = [];

      if (edit("Indexed sheet", () => added = SpriteEdits.add_sheet_frames(manifest, key!, path, animation)))
      {
         choose_steps(added.ToArray());
      }
   }

   // -- pictures ----------------------------------------------------------------------------------------------------

   private static PixelImage thumbnail(PixelImage picture)
   {
      int zoom = Math.Max(1, THUMBNAIL / Math.Max(1, Math.Max(picture.w, picture.h)));
      return zoom == 1 ? picture : ImageFit.scale_nearest(picture, picture.w * zoom, picture.h * zoom);
   }

   private PixelImage palette_strip()
   {
      const int SWATCH = 12;
      const int GAP = 2;
      (byte, byte, byte) frame = (96, 96, 96);
      PixelImage strip = new(AssetInput.PALETTE_ENTRIES * SWATCH, SWATCH);

      for (int entry = 0; entry < AssetInput.PALETTE_ENTRIES; entry++)
      {
         (byte r, byte g, byte b)? color = entry > 0 && entry < compiled?.palette.Length
            ? Color5.from_bgr555(compiled.palette[entry]).expanded() : null;

         for (int i = 0; i < (SWATCH - GAP) * (SWATCH - GAP); i++)
         {
            (int x, int y) = (i % (SWATCH - GAP), i / (SWATCH - GAP));
            bool is_edge = x == 0 || y == 0 || x == SWATCH - GAP - 1 || y == SWATCH - GAP - 1;
            bool is_line = entry == 0 && x == y;

            if ((is_edge || is_line ? frame : color) is (byte, byte, byte) painted)
            {
               strip.set(y * strip.w + entry * SWATCH + x, painted);
            }
         }
      }

      return strip;
   }

   [GeneratedRegex(@"[_\-\s]*\d+$")]
   private static partial Regex frame_number();
}
