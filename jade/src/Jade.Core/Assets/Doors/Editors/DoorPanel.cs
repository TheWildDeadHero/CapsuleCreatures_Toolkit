using System.Globalization;
using Jade.Core.Assets.Editors;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Doors.Editors;

/// <summary>The doors of a manifest: their cells, frames, timing and sounds, and a preview on a world's map.</summary>
public sealed class DoorPanel : AssetPanel
{
   private const string TITLE = "Doors";
   private const string NEW_KEY = "door:NEW DOOR";
   private const double LIST_WIDTH = 220;
   private const double PREVIEW_WIDTH = 340;

   private static readonly TableColumn[] entry_columns =
      [new("Cell and layer"), .. DoorEdits.slots.Select(slot => new TableColumn(slot, CellKind.Text))];

   private static readonly TableColumn[] step_columns =
   [
      new("Frame", CellKind.Text)
      {
         tip = $"A frame number or \"{DoorCompiler.CLOSED_WORD}\"; it is drawn on the step's first display frame",
      },
      new("Ticks", CellKind.Text) { tip = $"Display frames it shows (1-{SpriteCompiler.MAX_DURATION})" },
   ];

   private readonly DoorPreview preview;
   private readonly Dictionary<string, int> picked_steps = [];
   private string? key;
   private int entry_frame;

   private (int revision, string? key) checked_state = (-1, null);
   private AssetReport? report;
   private DoorSounds? sounds;

   /// <summary>Creates the panel.</summary>
   /// <param name="page">The page it is on.</param>
   public DoorPanel(AssetsPage page) : base(page)
   {
      preview = new DoorPreview(page);
      preview.status += say;
   }

   /// <inheritdoc/>
   public override string id => "doors";

   /// <inheritdoc/>
   public override string title => TITLE;

   /// <inheritdoc/>
   protected override IEnumerable<Panel> inner_panels => [preview];

   /// <inheritdoc/>
   public override void stop() => preview.stop();

   private JsonObject? door => manifest.find_asset(key) is JsonObject found && found.text("kind") == DoorEdits.KIND
                                  ? found
                                  : null;

   /// <inheritdoc/>
   protected override Node content()
   {
      List<string> keys = manifest.assets(DoorEdits.KIND).Select(asset => asset.text("key")).OfType<string>().ToList();
      key = key is not null && keys.Contains(key) ? key : keys.FirstOrDefault();
      check();
      preview.show(key, report?.compiled?.doors.FirstOrDefault());
      return new Split(
         true,
         new Column(
            new Label(TITLE),
            new EntryList(keys.Select(name => new ListEntry(name, name)).ToList(), key, pick) { key = "doors",
                                                                                               weight = 1 },
            new Row(new Button("New...",
                               () => attempt(create)) { tip = "A door that compiles: an empty sheet of frames" },
                    new Button("Rename...", () => attempt(rename)), new Button("Delete", delete)) { wraps = true })
         {
            width = LIST_WIDTH,
         },
         door is JsonObject shown ? new Scroll(form(shown)) { weight = 1 } : new Column() { weight = 1 },
         new Embedded(preview) { key = "preview", width = PREVIEW_WIDTH })
      {
         weight = 1,
      };
   }

   /// <summary>Compiles the door and looks its sounds up once per change.</summary>
   private void check()
   {
      if (checked_state != (manifest.revision, key))
      {
         checked_state = (manifest.revision, key);
         report = door is null ? null : manifest.compile_asset(door);
         sounds = door?.child("sounds") is { Count: > 0 } ? DoorSounds.of(manifest) : null;
      }
   }

   private void pick(string name)
   {
      key = name;
      entry_frame = 0;
      picked_steps.Clear();
      preview.forget_frame();
      refresh();
   }

   private bool change(string label, Action<Document, string> edit_door)
   {
      return key is string name && edit(label, () => edit_door(manifest, name));
   }

   // -- its settings ----------------------------------------------------------------------------------------------

   private Column form(JsonObject shown)
   {
      (int w, int h) = DoorEdits.cells_of(shown);
      JsonObject? named = shown.child("sounds");
      string problems = sounds is null ? "" : string.Join('\n', sounds.problems(shown));
      return new Column(
         new Row(new NumberField("Cells", w, 1, DoorCompiler.MAX_CELLS, n => set_cells((int)n, h)) { key = "width" },
                 new NumberField("x", h, 1, DoorCompiler.MAX_CELLS, n => set_cells(w, (int)n)) { key = "height" },
                 new Label("cells (the anchor is the bottom-left one)", TextStyle.Muted)) { wraps = true },
         new NumberField("Map layers", DoorEdits.layers_of(shown), 1, DoorCompiler.MAX_LAYERS,
                         n => change("Door layers", (d, name) => DoorEdits.set_layers(d, name, (int)n))),
         Choice.of("Frames show as", DoorEdits.shows, DoorEdits.show_of(shown),
                   show => change("Door frames", (d, name) => DoorEdits.set_show(d, name, show))) with
         {
            tip = "tiles: the frames' tiles load into the map's tile area and the entries draw them; override: each " +
                  "frame is the cells' own map entries",
         },
         new Row(new Label($"Sheet: {sheet_text(shown)}") { key = "sheet" },
                 new Button("Indexed sheet...", () => attempt(choose_sheet))
                 {
                    tip = "A palette PNG of the frames, one after another in reading order; its pixels are indices " +
                          "into " +
                          "the map bank each entry names",
                    enabled = DoorEdits.has_tiles(shown),
                 }) { wraps = true },
         DoorEdits.has_tiles(shown) ? loading(shown) : null,
         Choice.of("Exit", DirectionGrid.DIRECTIONS, shown.text("exit") ?? DirectionGrid.DIRECTIONS[0],
                   direction => change("Door", (d, name) => DoorEdits.set_exit(d, name, direction))) with
         {
            tip = "The direction a walker arriving on the door walks out",
         },
         sound("Open sound", named?.text(DoorEdits.OPEN), text => set_sounds(text, named?.text(DoorEdits.CLOSE))),
         sound("Close sound", named?.text(DoorEdits.CLOSE), text => set_sounds(named?.text(DoorEdits.OPEN), text)),
         report?.error is string error ? new Label(error, TextStyle.Error) { key = "error" } : null,
         problems.Length > 0 ? new Label(problems, TextStyle.Warning) { key = "sound problems" } : null,
         entries(shown, w, h),
         new Row(steps(shown, DoorEdits.OPEN, "Open"), steps(shown, DoorEdits.CLOSE, "Close")));
   }

   private static string sheet_text(JsonObject shown)
   {
      if (!DoorEdits.has_tiles(shown))
      {
         return "(an override door has no sheet)";
      }

      JsonObject? sheet = shown.child("sheet");
      return sheet?.text("image") is string image ? $"{image} (indexed: pixels are map bank indices)"
           : sheet?.array("size") is [long w, long h] ? $"shapes, {w}x{h}" : "shapes, ?x?";
   }

   private Row loading(JsonObject shown)
   {
      bool is_at_end = shown.get("load_at", DoorCompiler.LOAD_AT_END) is DoorCompiler.LOAD_AT_END;
      int place = report?.compiled?.doors.FirstOrDefault()?.load_at ?? 0;
      return new Row(
         new NumberField("Tiles per frame", shown.integer("frame_tiles", 1), 1, DoorCompiler.MAP_TILES,
                         n => change("Door", (d, name) => DoorEdits.set_frame_tiles(d, name, (int)n))),
         new Check("Loaded at the end of the map's tile area", is_at_end,
                   on => change("Door", (d, name) => DoorEdits.set_load_at(d, name, on ? null : place)))
         {
            key = "load at end",
         },
         new NumberField("Loaded at", place, 0, DoorCompiler.MAP_TILES - 1,
                         n => change("Door", (d, name) => DoorEdits.set_load_at(d, name, (int)n)))
         {
            enabled = !is_at_end,
         }) { wraps = true };
   }

   private static TextField sound(string label, string? value, Action<string> commit)
   {
      return new TextField(label, value ?? "", text => commit(text.Trim()))
      {
         placeholder = "sound key (none)",
         tip = "sound:NAME: a sound asset of the manifest or a constant of the game's scripts (the sound ids `sound " +
               "se " +
               "NAME` plays); the studio checks it, the engine does not yet",
      };
   }

   private void set_sounds(string? open, string? close)
   {
      change("Door", (d, name) => DoorEdits.set_sounds(d, name, open, close));
   }

   private void set_cells(int w, int h) => change("Door cells", (d, name) => DoorEdits.set_cells(d, name, w, h));

   private async Task choose_sheet()
   {
      if (await host.open_file(new FileQuestion("Indexed door sheet", ".png")) is string path)
      {
         change("Door sheet", (d, name) => DoorEdits.set_sheet(d, name, path));
      }
   }

   // -- its map entries -------------------------------------------------------------------------------------------

   private Column entries(JsonObject shown, int w, int h)
   {
      int layers = Math.Max(1, DoorEdits.layers_of(shown));
      int frames = DoorEdits.has_tiles(shown) ? 1 : Math.Max(1, shown.array("frames")?.Count ?? 1);
      entry_frame = Math.Min(entry_frame, frames - 1);

      IReadOnlyList<TableCell> row(int number)
      {
         (int cell, int layer) = Math.DivRem(number, layers);
         return
         [
            $"cell {cell} ({cell % w},{cell / w}) layer {layer}",
            .. DoorEdits.slots.Select((_, slot) => new TableCell(
               DoorEntry.text_of(DoorEdits.entry_of(shown, cell, layer, slot, entry_frame)))),
         ];
      }

      return new Column(
         new Row(new Label("Entries per cell (top row first) and layer"),
                 DoorEdits.has_tiles(shown)
                    ? null
                    : new NumberField("Frame", entry_frame, 0, frames - 1, n =>
                    {
                       entry_frame = (int)n;
                       refresh();
                    }) { key = "entry frame" }),
         new Table(entry_columns, [.. Enumerable.Range(0, w * h * layers).Select(row)])
         {
            key = "entries",
            tip = "tK: frame tile K; pB: palette bank B; h / v / hv: flipped; or a raw map entry (0x...)",
            commit = (number, column, text) => change("Door entry", (d, name) => DoorEdits.set_entry(
               d, name, (number / layers, number % layers, column - 1), DoorEntry.parse(text), entry_frame)),
         });
   }

   // -- its timing ------------------------------------------------------------------------------------------------

   private Column steps(JsonObject shown, string which, string label)
   {
      List<(object? frame, long ticks)> steps = DoorEdits.steps_of(shown, which);
      bool is_reverse = which == DoorEdits.CLOSE && DoorEdits.is_reverse(shown);
      int picked = picked_steps.GetValueOrDefault(which, -1);
      return new Column(
         new Label(label),
         new Table(step_columns, [.. steps.Select(IReadOnlyList<TableCell> (step) =>
                                     [Compilers.PythonValues.text_of(step.frame), $"{step.ticks}"])])
         {
            key = $"{which} steps", enabled = !is_reverse, selected_row = picked < steps.Count ? picked : -1,
            select = (row, _) =>
            {
               picked_steps[which] = row;
               refresh();
            },
            commit = (row, column, text) => edit_step(which, steps, row, column, text),
         },
         new Row(new Button("Add step", () => set_steps(which, [.. steps, steps.LastOrDefault((DoorCompiler.CLOSED_WORD,
                                                                                               DoorEdits.NEW_TICKS))]))
                 {
                    key = $"add {which} step",
                 },
                 new Button("Remove step", () => remove_step(which, steps)) { key = $"remove {which} step" },
                 new Button("Play", () => preview.play(DoorEdits.timeline(shown, which)))
                 {
                    key = $"play {which}", tip = "Play it at the GBA's frame rate",
                 }) { wraps = true },
         which == DoorEdits.OPEN
            ? null
            : new Check("Close: the open steps reversed", is_reverse,
                        on => set_steps(which, on ? null : steps, "Door close")))
      {
         weight = 1,
      };
   }

   private void set_steps(string which, IReadOnlyList<(object? frame, long ticks)>? steps, string label = "Door steps")
   {
      change(label, (d, name) => DoorEdits.set_steps(d, name, which, steps));
   }

   private void edit_step(string which, List<(object? frame, long ticks)> steps, int row, int column, string text)
   {
      text = text.Trim();
      bool is_frame = column == 0;
      long? number = long.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out long given) ? given
         : null;

      if (row >= steps.Count || number is null && !(is_frame && text == DoorCompiler.CLOSED_WORD))
      {
         refresh();
         say($"The frame of a step is a number or {DoorCompiler.CLOSED_WORD}; its ticks a number");
         return;
      }

      List<(object? frame, long ticks)> changed = [.. steps];
      changed[row] = is_frame ? (number is long frame ? frame : text, steps[row].ticks)
         : (steps[row].frame, number!.Value);
      set_steps(which, changed);
   }

   private void remove_step(string which, List<(object? frame, long ticks)> steps)
   {
      if (picked_steps.GetValueOrDefault(which, -1) is int row and >= 0 && row < steps.Count)
      {
         set_steps(which, [.. steps.Where((_, i) => i != row)]);
      }
   }

   // -- the doors -------------------------------------------------------------------------------------------------

   private async Task create()
   {
      if (await ask_name("New door", "Key:", NEW_KEY) is string name &&
          edit("New door", () => DoorEdits.create(manifest, name)))
      {
         pick(name);
      }
   }

   private async Task rename()
   {
      if (key is string old && await ask_name("Rename door", "Key:", old) is string name &&
          edit("Rename door", () => manifest.rename_asset(old, name)))
      {
         key = name;
      }
   }

   private void delete()
   {
      if (key is string name)
      {
         edit("Delete door", () => manifest.remove_asset(name));
      }
   }
}
