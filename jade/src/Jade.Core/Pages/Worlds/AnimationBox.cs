using System.Diagnostics;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Tilesets;

namespace Jade.Core.Pages;

/// <summary>A tileset's tile animations, their targets and how they run.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class AnimationBox(TilesetPanel panel)
{
   private const double LIST_WIDTH = 180;
   private const double PREVIEW_ZOOM = 2;
   private const int TICK_MS = 16;

   /// <summary>Cycles of the GBA's processor per second and per screen frame.</summary>
   private const long CLOCK = 16777216;
   private const long FRAME_CYCLES = 280896;
   private const long MS_PER_SECOND = 1000;

   private readonly Stopwatch clock = new();
   private IDisposable? timer;
   private int chosen;
   private int chosen_target;
   private long time;
   private string? frames_shown;

   /// <summary>Stops playing.</summary>
   public void stop()
   {
      timer?.Dispose();
      timer = null;
      time = 0;
   }

   private JsonObject? data => panel.document?.data;

   private List<JsonObject> animations => data is null ? [] : TileAnimations.of(data);

   private int index => Math.Clamp(chosen, 0, Math.Max(0, animations.Count - 1));

   /// <summary>What it shows.</summary>
   public Node view()
   {
      List<JsonObject> list = animations;
      List<ListEntry> entries = list.Select((a, i) => new ListEntry($"{i}", a.text("name") ?? $"animation {i}"))
                                    .ToList();
      Column left = new(
         new EntryList(entries, list.Count > 0 ? $"{index}" : null, id =>
         {
            (chosen, chosen_target) = (int.Parse(id), 0);
            panel.refresh();
         })
         {
            key = "animations", weight = 1,
         },
         new Row(new Button("Add", add), new Button("Remove", remove)))
      {
         width = LIST_WIDTH,
      };
      return new Split(true, left, new Scroll(list.Count > 0 ? form(list[index]) : new Label("No animation is chosen."))
      {
         weight = 1,
      });
   }

   private Column form(JsonObject animation)
   {
      List<JsonObject> targets = TileAnimations.targets(animation);
      bool is_fixed = FixedTilesets.is_fixed(data!);
      long period = TileAnimations.period(animation);
      IReadOnlyList<string> sheets = TilesetEdits.names(data!, "sheets");
      return new Column(
         new TextField("Name", animation.text("name") ?? "", text => set("name", text.Trim() is { Length: > 0 } name
                                                                            ? name
                                                                            : null)),
         new TextField("First tile", is_fixed ? $"{animation.integer("at", 0)}" : animation.text("tiles") ?? "",
                       text => set_first(text.Trim(), is_fixed))
         {
            enabled = targets.Count == 0,
            tip = "First replaced tile: \"sheet:index\", or for a fixed tileset its number counted from the " +
                  "placement's first tile (\"at\")",
         },
         new NumberField("Tiles", animation.integer("count", 1), 1, TilesetCompiler.MAX_ANIMATION_TILES,
                         value => set("count", (long)value)),
         Choice.of("Frame sheet", sheets, animation.text("frames"), name => set("frames", name)),
         new NumberField("Period", period, 1, TilesetCompiler.MAX_ANIMATION_PERIOD, set_period),
         new NumberField("Phase", animation.get("phase") as long?, 0, period - 1, value => set("phase", (long)value))
         {
            enabled = targets.Count == 0, placeholder = "auto", clear = () => set("phase", null),
            tip = "Frames into the period when a map is entered (auto: the compiler spreads the map's animations " +
                  "over " +
                  "their periods)",
         },
         new Check("Start from the sheet's own tiles", animation.get("from_sheet") is true, on => set("from_sheet", on))
         {
            tip = "No frame is uploaded when a map is entered: the tileset's own tiles show until the first frame " +
                  "change",
         },
         Choice.of("On a map shift", TilesetCompiler.on_shift_words, animation.text("on_shift") ?? TileAnimations.KEEP,
                   word => set("on_shift", word)) with
         {
            tip = "When the walker steps onto a connected map that runs it too: keep (runs on), reload (its tiles " +
                  "are " +
                  "reloaded) or restart (reloaded and started over)",
         },
         new Label("Targets"), target_buttons(targets), target_table(targets), preview(animation));
   }

   // -- the animation's settings ----------------------------------------------------------------------------------

   private void set(string key, object? value) => set_all(new JsonObject { [key] = value });

   private void set_all(JsonObject fields)
   {
      JsonObject animation = animations[index];
      int at = index;

      if (fields.Any(f => !JsonValues.same(animation.get(f.Key), f.Value)))
      {
         panel.edit("Animation", document => TileAnimations.set(document.data, at, fields));
      }
   }

   private void set_first(string text, bool is_fixed)
   {
      if (!is_fixed)
      {
         set("tiles", text.Length > 0 ? text : animations[index].get("tiles"));
      }
      else if (long.TryParse(text, out long at))
      {
         set("at", at);
      }
      else
      {
         panel.refresh();
      }
   }

   private void set_period(double value)
   {
      JsonObject fields = new() { ["period"] = (long)value };

      // The phase stays inside the period.
      if (animations[index].get("phase") is long phase && phase >= (long)value)
      {
         fields["phase"] = (long)value - 1;
      }

      set_all(fields);
   }

   private void add()
   {
      if (data is not JsonObject open || TilesetEdits.names(open, "sheets") is not { Count: > 0 } sheets)
      {
         panel.tell("The tileset needs a sheet first (its frames are another sheet's tiles)");
         return;
      }

      string name = TilesetEdits.unique_name(TilesetEdits.names(open, "animations"), "animation");
      string? first = FixedTilesets.is_fixed(open) ? null : $"{sheets[0]}:0";

      if (panel.edit("Add animation", document => TileAnimations.add(document.data, name, sheets[^1], first)))
      {
         chosen = animations.Count - 1;
         panel.refresh();
      }
   }

   private void remove()
   {
      if (animations.Count == 0)
      {
         panel.miss("Remove animation", "animation");
         return;
      }

      int at = index;
      panel.edit("Remove animation", document => TileAnimations.remove(document.data, at));
   }

   // -- targets ---------------------------------------------------------------------------------------------------

   private Row target_buttons(List<JsonObject> targets)
   {
      int at = index;
      return new Row(
         new Check("Several targets (the frames stored once)", targets.Count > 0, on => panel.edit(
                      "Animation targets", document =>
                      {
                         if (on)
                         {
                            TileAnimations.use_targets(document.data, at);
                         }
                         else
                         {
                            TileAnimations.set_targets(document.data, at, null);
                         }
                      })),
         new Button("Add target", () => panel.edit("Add target",
                                                   document => TileAnimations.add_target(document.data, at)))
         {
            tip = "Another tile range showing the same frames",
         },
         new Button("Remove target", () => panel.edit("Remove target", document => TileAnimations.remove_target(
                                                         document.data, at, chosen_target)))
         {
            enabled = targets.Count > 0,
         })
      {
         wraps = true,
      };
   }

   private Table target_table(List<JsonObject> targets)
   {
      string key = TileAnimations.first_key(data!);
      List<TableColumn> columns =
      [
         new TableColumn("First tile", CellKind.Text), new TableColumn("Offset", CellKind.Text),
         new TableColumn("Phase", CellKind.Text),
      ];
      List<IReadOnlyList<TableCell>> rows = targets.Select(IReadOnlyList<TableCell> (t) =>
         [$"{t.get(key)}", $"{t.integer("offset", 0)}", $"{t.get("phase")}"]).ToList();
      return new Table(columns, rows)
      {
         key = "targets", enabled = targets.Count > 0, selected_row = targets.Count > 0 ? chosen_target : -1,
         select = (row, _) =>
         {
            chosen_target = row;
            panel.refresh();
         },
         commit = (row, column, text) => set_target(targets, row, column, text.Trim()),
         tip = "First tile: \"sheet:index\" (a fixed tileset: a tile of its placement); offset: the frame it shows " +
               "while target 0 shows frame 0; phase: frames into the period at map entry (empty: the animation's)",
      };
   }

   private void set_target(List<JsonObject> targets, int row, int column, string text)
   {
      bool is_number = long.TryParse(text, out long number) && number >= 0;
      bool is_tile = column == 0 && !FixedTilesets.is_fixed(data!) && text.Length > 0;
      bool is_cleared = column == 2 && text.Length == 0;

      if (!is_number && !is_tile && !is_cleared)
      {
         panel.refresh();
         panel.tell("A target's first tile is a tile reference, its offset and phase numbers");
         return;
      }

      string key = column switch { 0 => TileAnimations.first_key(data!), 1 => "offset", _ => "phase" };
      List<JsonObject> items = targets.Select(JsonValues.copy_object).ToList();
      items[row][key] = is_tile ? text : is_cleared ? null : number;
      int at = index;
      panel.edit("Animation target", document => TileAnimations.set_targets(document.data, at, items));
   }

   // -- the preview -----------------------------------------------------------------------------------------------

   private Node preview(JsonObject animation)
   {
      if (panel.compiled is not Tileset made || made.animations.ElementAtOrDefault(index) is not TileAnimation running)
      {
         return new Label("The tileset does not compile", TextStyle.Muted);
      }

      int count = running.frames.Count;
      List<int> shown = TileAnimations.frames_at(running, time);
      int bank = first_bank(animation);
      string frames = string.Join(' ', shown);
      IReadOnlyList<Color5> colors = SheetPictures.colors(made, animation.text("frames") ?? "", bank);
      PixelImage picture() => SheetPictures.targets(running, shown, colors);
      PixelImage first = picture();
      return new Column(
         new Label($"{count} frames, offsets 0-{count - 1}; the targets of the tileset save {made.saved_bytes} bytes " +
                   "of ROM"),
         new Canvas(first.w, first.h, (panel.document!.revision, index, bank, frames), picture)
         {
            zoom = PREVIEW_ZOOM, key = "frames",
         },
         new Row(new Toggle(timer is null ? "Play" : "Pause", timer is not null, play),
                 new Label($"display frame {time}: frames {frames}")));
   }

   /// <summary>The bank a fixed tileset's metatiles show the animation in, else the one chosen for the sheet.</summary>
   private int first_bank(JsonObject animation)
   {
      JsonObject from = TileAnimations.targets(animation).FirstOrDefault() ?? animation;
      return FixedTilesets.is_fixed(data!) && FixedTilesets.bank_of_tile(data!, from.integer("at", 0)) is int found
         ? found
         : panel.bank;
   }

   private void play(bool on)
   {
      stop();

      if (on)
      {
         clock.Restart();
         timer = panel.host.repeat(TimeSpan.FromMilliseconds(TICK_MS), () =>
         {
            time = clock.ElapsedMilliseconds * CLOCK / (FRAME_CYCLES * MS_PER_SECOND);

            // Between two frame changes nothing looks different.
            if (panel.compiled?.animations.ElementAtOrDefault(index) is TileAnimation running &&
                string.Join(' ', TileAnimations.frames_at(running, time)) is var frames && frames != frames_shown)
            {
               frames_shown = frames;
               panel.refresh();
            }
         });
      }

      panel.refresh();
   }
}
