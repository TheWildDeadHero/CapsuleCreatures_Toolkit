using Jade.Core.Assets.Images;
using Jade.Core.Assets.Sprites;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Editors;

/// <summary>A direction grid: its rows of poses, its animations by rows, and the four walks playing.</summary>
public sealed class GridPanel(AssetsPage page) : AssetPanel(page)
{
   private const string ALL_DIRECTIONS = "all four directions";
   private const string MIRRORED_HEADER = "right = left mirrored";
   private const int CELL_ZOOM = 2;
   private const int WALK_ZOOM = 3;
   private const int GAP = 4;

   private readonly PicturePlayer walks = PicturePlayer.with_zoom(WALK_ZOOM);
   private string? key;
   private string? row;
   private int animation;
   private CompiledSprite? cells;
   private CompiledSprite? compiled;
   private string? error;

   /// <inheritdoc/>
   public override string id => "grid";

   /// <inheritdoc/>
   public override string title => "Direction grid";

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [walks];

   private JsonObject grid => manifest.asset(key!);

   private JsonObject? chosen => GridSprite.animations(grid).ElementAtOrDefault(animation);

   /// <summary>Shows a grid, or nothing.</summary>
   public void show(string? name)
   {
      if (key != name)
      {
         (key, row, animation) = (name, null, 0);
         walks.stop();
      }

      if (key is null)
      {
         walks.stop();
         walks.show_views();
         return;
      }

      (cells, error) = GridSprite.cell_frames(manifest, key);
      AssetReport report = manifest.compile_asset(grid);
      compiled = report.ok ? report.sprite : null;
      error = report.error ?? error;
      List<string> names = GridSprite.rows(grid);
      row = row is not null && names.Contains(row) ? row : null;
      animation = Math.Clamp(animation, 0, Math.Max(0, GridSprite.animations(grid).Count - 1));
      build_walks();
   }

   /// <inheritdoc/>
   public override void stop() => walks.stop();

   /// <inheritdoc/>
   protected override Node content()
   {
      if (key is null || !GridSprite.is_grid(manifest.find_asset(key)))
      {
         return new Column();
      }

      string saved = compiled?.grid is CompiledGrid found
         ? $"ROM saved: {found.saved} bytes ({compiled.frames} frames stored)" : $"error: {error}";
      return new Column(
         new Row(new Check("Right mirrors left (3 columns, no right pixels stored)",
                           GridSprite.right_mirrors_left(grid), set_mirrored),
                 new Label(saved, style_of(compiled is null)) { key = "saved" }) { wraps = true },
         new Split(true, rows_view(), animations_view()) { weight = 1 },
         new Embedded(walks) { key = "walks" });
   }

   private Column rows_view()
   {
      List<string> names = GridSprite.rows(grid);
      List<ListEntry> entries = names.Select((name, i) => new ListEntry(name, name)
      {
         picture = cells is null ? null : row_picture(i),
         tip = GridSprite.right_mirrors_left(grid) ? "Not stored: the left frame mirrored horizontally" : null,
      }).ToList();
      string columns = string.Join(", ", DirectionGrid.DIRECTIONS.Take(GridSprite.columns(grid)));
      return new Column(
         new Label(columns + (GridSprite.right_mirrors_left(grid) ? $", {MIRRORED_HEADER}" : "")) { key = "columns" },
         new EntryList(entries, row, name =>
         {
            row = name;
            refresh();
         }) { key = "rows", weight = 1 },
         new Row(
            new Button("Add row...", () => attempt(add_row)) { tip = "A copy of the chosen row at the bottom" },
            new Button("Rename row...", () => attempt(rename_row)) { tip = "Animations naming it follow" },
            new Button("Remove row", () => change_row(name => GridEdits.remove_row(manifest, key!, name))),
            new Button("Up", () => change_row(name => GridEdits.move_row(manifest, key!, name, -1))),
            new Button("Down", () => change_row(name => GridEdits.move_row(manifest, key!, name, 1)))) { wraps = true })
      {
         weight = 1,
      };
   }

   private Column animations_view()
   {
      List<ListEntry> entries = GridSprite.animations(grid).Select((shown, i) => new ListEntry(
         $"{i}", $"{i}: {string.Join(' ', GridSprite.rows_of(shown))} ({timing_of(shown)}, " +
                 $"{shown.text("direction") ?? "all"})")).ToList();
      return new Column(
         new Label("Animations (by rows; each plays in the four directions)"),
         new EntryList(entries, $"{animation}", choose) { key = "animations", weight = 1 },
         new Row(new Button("Add", add_animation) { tip = "A copy of the chosen animation" },
                 new Button("Remove", remove_animation)),
         chosen is JsonObject shown_animation ? fields(shown_animation) : null) { weight = 1 };
   }

   private Column fields(JsonObject shown)
   {
      JsonArray? durations = shown.array("durations");
      long period = durations is null ? shown.integer("period", 1) : durations.FirstOrDefault() as long? ?? 1;
      List<string> names = GridSprite.rows_of(shown);
      return new Column(
         new TextField("Rows", string.Join(", ", names), text => set_rows(names_in(text)))
         {
            tip = "Row names in order, comma separated (e.g. step_a, stand, step_b, stand)",
            suggestions = GridSprite.rows(grid),
         },
         new Row(
            new NumberField("Period", period, 1, SpriteSteps.MAX_DURATION, n => set(("period", (long)n)))
            {
               enabled = durations is null,
            },
            new Check("a duration per row", durations is not null, on => set(on
               ? ("durations", JsonArray.repeat(period, names.Count)) : ("period", period))),
            new TextField("Durations", string.Join(", ", (durations ?? []).Select(PythonValues.text_of)),
                          text => set_durations(text, names.Count, period))
            {
               enabled = durations is not null, tip = "Display frames per row step, comma separated",
            }) { wraps = true },
         new Check("loop", shown.get("loop") is not false, on =>
                   set(("loop", on && !shown.ContainsKey("loop") ? null : on))),
         Choice.of("Plays", [ALL_DIRECTIONS, .. DirectionGrid.DIRECTIONS], shown.text("direction") ?? ALL_DIRECTIONS,
                   name => set(("direction", name == ALL_DIRECTIONS ? null : name))));
   }

   private static string timing_of(JsonObject shown)
   {
      return shown.ContainsKey("durations")
         ? $"durations {PythonValues.text_of(shown.get("durations"))}"
         : $"period {PythonValues.text_of(shown.get("period", 1L))}";
   }

   /// <summary>A row's frames next to each other, the mirrored one too.</summary>
   private PixelImage row_picture(int number)
   {
      int columns = GridSprite.columns(grid);
      int step = cells!.w * CELL_ZOOM + GAP;
      PixelImage strip = new(step * DirectionGrid.DIRECTIONS.Count - GAP, cells.h * CELL_ZOOM);

      for (int c = 0; c < DirectionGrid.DIRECTIONS.Count; c++)
      {
         bool is_mirrored = c >= columns;
         PixelImage frame = SpritePicture.frame_image(
            cells, number * columns + (is_mirrored ? DirectionGrid.MIRRORED_FROM : c), is_mirrored ? 1 : 0);
         PixelImage large = ImageFit.scale_nearest(frame, frame.w * CELL_ZOOM, frame.h * CELL_ZOOM);

         for (int y = 0; y < large.h; y++)
         {
            large.rgba.AsSpan(y * large.w * PixelImage.RGBA_BYTES, large.w * PixelImage.RGBA_BYTES)
                 .CopyTo(strip.rgba.AsSpan((y * strip.w + c * step) * PixelImage.RGBA_BYTES));
         }
      }

      return strip;
   }

   private void build_walks()
   {
      CompiledSprite? sprite = compiled;
      walks.show_views(DirectionGrid.DIRECTIONS.Select(direction =>
      {
         List<(int frame, int flips)> timeline =
            sprite is not null && GridSprite.compiled_index(grid, animation, direction) is int index
               ? GridSprite.timeline(sprite, index) : [];
         return new PlayerView(direction, at =>
         {
            if (timeline.Count == 0)
            {
               return null;
            }

            (int frame, int flips) = timeline[(int)(at % timeline.Count)];
            return SpritePicture.frame_image(sprite!, frame, flips);
         });
      }).ToList());
      walks.refresh();
   }

   // -- edits -------------------------------------------------------------------------------------------------------

   private string? picked_row => row ?? GridSprite.rows(grid).LastOrDefault();

   private void choose(string name)
   {
      animation = int.Parse(name);
      build_walks();
      refresh();
   }

   private void set_mirrored(bool on)
   {
      int lost = 0;

      if (edit("Right mirrors left", () => lost = GridEdits.set_right_mirrors_left(manifest, key!, on)) && lost > 0)
      {
         say($"{lost} right frame(s) differed from the left ones mirrored; undo to keep them");
      }
   }

   private async Task add_row()
   {
      string? copied = picked_row;

      if (await ask_name("Add row", "Row name:") is string name)
      {
         edit("Grid row", () => GridEdits.add_row(manifest, key!, name, copied));
      }
   }

   private async Task rename_row()
   {
      if (picked_row is string old && await ask_name("Rename row", "Row name:", old) is string name &&
          edit("Grid row", () => GridEdits.rename_row(manifest, key!, old, name)))
      {
         row = name;
      }
   }

   private void change_row(Action<string> change)
   {
      if (picked_row is string name)
      {
         edit("Grid row", () => change(name));
      }
   }

   private static List<string> names_in(string text)
   {
      return text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries).ToList();
   }

   private void set(params IReadOnlyList<(string key, object? value)> fields)
   {
      edit("Grid animation", () => GridEdits.set_animation(manifest, key!, animation, fields));
   }

   /// <summary>Other rows; durations per row follow, a new row takes the first one's.</summary>
   private void set_rows(List<string> names)
   {
      JsonArray? durations = chosen?.array("durations");

      if (durations is null)
      {
         set(("rows", new JsonArray(names)));
      }
      else
      {
         set(("rows", new JsonArray(names)),
             ("durations", filled(durations, durations.FirstOrDefault() ?? 1L, names.Count)));
      }
   }

   private void set_durations(string text, int count, long missing)
   {
      List<string> given = names_in(text);

      if (!given.All(n => int.TryParse(n, out _)))
      {
         refresh();
         say("Durations are numbers, comma separated");
         return;
      }

      set(("durations", filled(new JsonArray(given.Select(n => (object?)long.Parse(n))), missing, count)));
   }

   private static JsonArray filled(JsonArray durations, object missing, int count)
   {
      return new JsonArray(durations.Concat(Enumerable.Repeat(missing, count)).Take(count));
   }

   private void add_animation()
   {
      JsonObject added = chosen is JsonObject copied ? JsonValues.copy_object(copied) : new JsonObject
      {
         ["rows"] = new JsonArray(GridSprite.rows(grid).Take(1)), ["period"] = (long)GridEdits.NEW_PERIOD,
      };
      int index = animation;

      if (edit("Grid animation", () => index = GridEdits.add_animation(manifest, key!, added)))
      {
         choose($"{index}");
      }
   }

   private void remove_animation()
   {
      edit("Remove grid animation", () => GridEdits.remove_animation(manifest, key!, animation));
   }
}
