using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Drawing;
using Jade.Core.Json;

namespace Jade.Core.Assets.Doors;

/// <summary>The door assets of a manifest. Every change is compiled before it is kept, and refused when it fails.
/// </summary>
public static class DoorEdits
{
   /// <summary>The kind of a door asset.</summary>
   public const string KIND = "door";

   /// <summary>What a door's key starts with.</summary>
   public const string KEY_PREFIX = "door:";

   /// <summary>Frames that load their tiles into the map's tile area.</summary>
   public const string SHOW_TILES = "tiles";

   /// <summary>Frames that are the cells' own map entries.</summary>
   public const string SHOW_OVERRIDE = "override";

   /// <summary>The opening steps.</summary>
   public const string OPEN = "open";

   /// <summary>The closing steps.</summary>
   public const string CLOSE = "close";

   /// <summary>Ticks of a new step.</summary>
   public const long NEW_TICKS = 4;

   private const int NEW_FRAMES = 3;
   private const string SHEET_FOLDER = "doors";
   private const string LAYERS = "layers";

   /// <summary>The entries of a cell's layer, in order.</summary>
   public static IReadOnlyList<string> slots { get; } = ["top-left", "top-right", "bottom-left", "bottom-right"];

   /// <summary>How a door's frames show.</summary>
   public static IReadOnlyList<string> shows { get; } = [SHOW_TILES, SHOW_OVERRIDE];

   // -- what a door says --------------------------------------------------------------------------------------------

   /// <summary>A door's metatiles across and down.</summary>
   public static (int w, int h) cells_of(JsonObject door)
   {
      return door.array("cells") is [long w, long h] ? ((int)w, (int)h) : (1, 1);
   }

   /// <summary>The map layers it covers.</summary>
   public static int layers_of(JsonObject door) => door.get(LAYERS, 1L) is long layers ? (int)layers : 1;

   /// <summary>How its frames show.</summary>
   public static string show_of(JsonObject door) => door.text("show") ?? SHOW_TILES;

   /// <summary>Whether its frames load tiles.</summary>
   public static bool has_tiles(JsonObject door) => show_of(door) == SHOW_TILES;

   /// <summary>Whether it closes with the opening steps backwards.</summary>
   public static bool is_reverse(JsonObject door) => door.get(CLOSE, DoorCompiler.REVERSE) is DoorCompiler.REVERSE;

   /// <summary>An entry of a door.</summary>
   /// <param name="door">The door.</param>
   /// <param name="cell">The cell, top row first.</param>
   /// <param name="layer">The layer.</param>
   /// <param name="slot">The quarter of the metatile.</param>
   /// <param name="frame">The frame, of a door that overrides entries.</param>
   public static object? entry_of(JsonObject door, int cell, int layer, int slot, int frame = 0)
   {
      return (cells_in(door,
                       frame)?.ElementAtOrDefault(cell) as JsonArray)?.ElementAtOrDefault(layer) is JsonArray entries
         ? entries.ElementAtOrDefault(slot)
         : null;
   }

   /// <summary>The steps of the opening or the closing: frame and ticks each.</summary>
   public static List<(object? frame, long ticks)> steps_of(JsonObject door, string which)
   {
      bool is_backwards = which == CLOSE && is_reverse(door);
      IEnumerable<(object?, long)> steps = (door.array(is_backwards ? OPEN : which) ?? []).OfType<JsonArray>().Select(
         step => (step.ElementAtOrDefault(0), step.ElementAtOrDefault(1) as long? ?? 0));
      return (is_backwards ? steps.Reverse() : steps).ToList();
   }

   /// <summary>The frame shown in each display frame of the opening or closing.</summary>
   public static List<object?> timeline(JsonObject door, string which)
   {
      return steps_of(door, which).SelectMany(step => Enumerable.Repeat(step.frame, (int)step.ticks)).ToList();
   }

   private static JsonArray? cells_in(JsonObject door, int frame)
   {
      return has_tiles(door) ? door.array("entries") : door.array("frames")?.ElementAtOrDefault(frame) as JsonArray;
   }

   // -- changes ----------------------------------------------------------------------------------------------------

   /// <summary>Adds a door that compiles: with an empty sheet, or with empty map entries.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">Its key.</param>
   /// <param name="width">Metatiles across.</param>
   /// <param name="height">Metatiles down.</param>
   /// <param name="show">How its frames show.</param>
   /// <param name="index">Its place, or null for the end.</param>
   public static void create(Document manifest, string key, int width = 1, int height = 1, string show = SHOW_TILES,
                             int? index = null)
   {
      if (!key.StartsWith(KEY_PREFIX, StringComparison.Ordinal))
      {
         throw new DocumentError($"a door's key is {KEY_PREFIX}NAME");
      }

      if (!shows.Contains(show))
      {
         throw new DocumentError($"a door shows as {string.Join(" or ", shows)}");
      }

      JsonObject made =
         new() { ["key"] = key, ["kind"] = KIND, ["cells"] = new JsonArray([(long)width, (long)height]) };
      start_frames(made, width, height, 1, show);
      made[OPEN] = new JsonArray(Enumerable.Range(0, NEW_FRAMES).Select(frame => step((long)frame))
                                           .Prepend(step(DoorCompiler.CLOSED_WORD)));
      check(manifest, made);
      manifest.add_asset(made, index);
   }

   /// <summary>Changes a door's size. Its cells stay where they are above the bottom-left one.</summary>
   public static void set_cells(Document manifest, string key, int width, int height)
   {
      change(manifest, key, door =>
      {
         (int w, int h) old = cells_of(door);
         int layers = layers_of(door);
         door["cells"] = new JsonArray([(long)width, (long)height]);

         JsonArray resized(JsonArray? cells, Func<int, JsonArray> fresh)
         {
            return new JsonArray(from y in Enumerable.Range(0, height)
                                 from x in Enumerable.Range(0, width)
                                 let old_y = old.h - height + y
                                 let cell = old_y * old.w + x
                                 select old_y >= 0 && x < old.w && cell < cells?.Count ? JsonValues.copy(cells[cell])
                                                                                       : fresh(y * width + x));
         }

         if (has_tiles(door))
         {
            int frame_tiles = (int)door.integer("frame_tiles", 0);
            door["entries"] = resized(door.array("entries"), cell => tile_cell(cell, layers, frame_tiles));
         }
         else
         {
            door["frames"] = new JsonArray((door.array("frames") ?? []).OfType<JsonArray>().Select(
                                              frame => resized(frame, _ => empty_cell(layers))));
         }
      });
   }

   /// <summary>Changes how many map layers a door covers.</summary>
   public static void set_layers(Document manifest, string key, int layers)
   {
      JsonArray fitted(JsonArray cells)
      {
         return new JsonArray(cells.OfType<JsonArray>().Select(cell => new JsonArray(
            Enumerable.Range(0, layers).Select(layer => layer < cell.Count ? JsonValues.copy(cell[layer])
                                               : empty_layer()))));
      }

      change(manifest, key, door =>
      {
         if (layers == 1)
         {
            door.Remove(LAYERS);
         }
         else
         {
            door[LAYERS] = (long)layers;
         }

         if (has_tiles(door))
         {
            door["entries"] = fitted(door.array("entries") ?? []);
         }
         else
         {
            door["frames"] = new JsonArray((door.array("frames") ?? []).OfType<JsonArray>().Select(fitted));
         }
      });
   }

   /// <summary>Changes how a door's frames show; they start empty, and steps naming frames there are no more
   /// go.</summary>
   public static void set_show(Document manifest, string key, string show)
   {
      change(manifest, key, door =>
      {
         if (show_of(door) == show)
         {
            return;
         }

         (int w, int h) = cells_of(door);

         foreach (string part in (string[])["sheet", "frame_tiles", "load_at", "entries", "frames", "show"])
         {
            door.Remove(part);
         }

         start_frames(door, w, h, layers_of(door), show);

         foreach (string which in (string[])[OPEN, CLOSE])
         {
            if (door.array(which) is JsonArray steps)
            {
               List<object?> kept = [.. steps.Where(is_kept)];
               door[which] = new JsonArray(kept.Count > 0 ? kept : [step(DoorCompiler.CLOSED_WORD)]);
            }
         }
      });
   }

   /// <summary>Changes the direction a walker arriving on the door walks out.</summary>
   public static void set_exit(Document manifest, string key, string direction)
   {
      set(manifest, key, "exit", direction == DirectionGrid.DIRECTIONS[0] ? null : direction);
   }

   /// <summary>Changes where its tiles load: a map tile, or null for the end of the map's tile area.</summary>
   public static void set_load_at(Document manifest, string key, int? tile) =>
      set(manifest, key, "load_at", (long?)tile);

   /// <summary>Changes how many tiles a frame has.</summary>
   public static void set_frame_tiles(Document manifest, string key, int tiles)
   {
      set(manifest, key, "frame_tiles", (long)tiles);
   }

   /// <summary>Changes the sounds; an empty name is none.</summary>
   public static void set_sounds(Document manifest, string key, string? open, string? close)
   {
      JsonObject sounds = [];

      foreach ((string which, string? sound) in ((string, string?)[])[(OPEN, open), (CLOSE, close)])
      {
         if (!string.IsNullOrEmpty(sound))
         {
            sounds[which] = sound;
         }
      }

      set(manifest, key, "sounds", sounds.Count > 0 ? sounds : null);
   }

   /// <summary>Changes an entry; see <see cref="entry_of"/>.</summary>
   public static void set_entry(Document manifest, string key, (int cell, int layer, int slot) at, object? value,
                                int frame = 0)
   {
      change(manifest, key, door =>
      {
         if ((cells_in(door, frame)?.ElementAtOrDefault(at.cell) as JsonArray)?.ElementAtOrDefault(at.layer)
             is not JsonArray entries || at.slot >= entries.Count)
         {
            throw new DocumentError($"{key} has no such entry");
         }

         entries[at.slot] = DoorEntry.tidied(value);
      });
   }

   /// <summary>Changes the steps of the opening or closing.</summary>
   /// <param name="manifest">The manifest.</param>
   /// <param name="key">The door.</param>
   /// <param name="which"><see cref="OPEN"/> or <see cref="CLOSE"/>.</param>
   /// <param name="steps">Frame and ticks each, or null to close with the opening backwards.</param>
   public static void set_steps(Document manifest, string key, string which,
                                IReadOnlyList<(object? frame, long ticks)>? steps)
   {
      manifest.asset(key);

      if (steps is null && which == OPEN)
      {
         throw new DocumentError("only the close may be the open reversed");
      }

      set(manifest, key, which,
          steps is null ? null : new JsonArray(steps.Select(s => new JsonArray([s.frame, s.ticks]))));
   }

   /// <summary>
   /// Gives a door a palette PNG as its sheet: the frames one after another, whose pixels are indices into the map's
   /// banks. The file is copied beside the manifest at once.
   /// </summary>
   /// <returns>The copy's path in the manifest.</returns>
   public static string set_sheet(Document manifest, string key, string source)
   {
      string stem = key[(key.IndexOf(':') + 1)..].Trim().ToLowerInvariant().Replace(' ', '_');
      string relative = DocumentImages.unique_path(manifest, SHEET_FOLDER, stem.Length > 0 ? stem : KIND);
      string target = Path.Combine(manifest.folder, relative);
      Directory.CreateDirectory(Path.GetDirectoryName(target)!);
      File.Copy(source, target);
      change(manifest, key, door => door["sheet"] = new JsonObject { ["image"] = relative, ["indexed"] = true });
      return relative;
   }

   private static void set(Document manifest, string key, string part, object? value)
   {
      change(manifest, key, door =>
      {
         if (value is null)
         {
            door.Remove(part);
         }
         else
         {
            door[part] = value;
         }
      });
   }

   /// <summary>Changes a copy of a door, and the door itself once the copy compiles.</summary>
   private static void change(Document manifest, string key, Action<JsonObject> edit)
   {
      JsonObject door = manifest.asset(key);
      JsonObject changed = JsonValues.copy_object(door);
      edit(changed);
      check(manifest, changed);
      door.Clear();

      foreach ((string part, object? value) in changed)
      {
         door[part] = value;
      }
   }

   private static void check(Document manifest, JsonObject door)
   {
      if (manifest.compile_asset(door).error is string error)
      {
         throw new DocumentError(error);
      }
   }

   // -- new parts ---------------------------------------------------------------------------------------------------

   /// <summary>Whether a step names a frame a door with new frames has.</summary>
   private static bool is_kept(object? step)
   {
      return (step as JsonArray)?.FirstOrDefault() is DoorCompiler.CLOSED_WORD or long and < NEW_FRAMES;
   }

   private static void start_frames(JsonObject door, int width, int height, int layers, string show)
   {
      int cells = width * height;

      if (show == SHOW_TILES)
      {
         int frame_tiles = cells * slots.Count;
         door["sheet"] = new JsonObject
         {
            ["size"] = new JsonArray([(long)width * MetatileAtlas.METATILE,
                                      (long)height * MetatileAtlas.METATILE * NEW_FRAMES]),
            ["shapes"] = new JsonArray(),
         };
         door["frame_tiles"] = (long)frame_tiles;
         door["entries"] =
            new JsonArray(Enumerable.Range(0, cells).Select(cell => tile_cell(cell, layers, frame_tiles)));
      }
      else
      {
         door["show"] = show;
         door["frames"] = new JsonArray(Enumerable.Range(0, NEW_FRAMES).Select(
            _ => new JsonArray(Enumerable.Range(0, cells).Select(_ => empty_cell(layers)))));
      }
   }

   /// <summary>A cell that shows its own four tiles of the frame on the first layer.</summary>
   private static JsonArray tile_cell(int cell, int layers, int frame_tiles)
   {
      int first = cell * slots.Count;
      JsonArray own = new(Enumerable.Range(first, slots.Count).Select(
                             tile => tile < frame_tiles ? (object?)new JsonObject { ["tile"] = (long)tile } : 0L));
      return new JsonArray(Enumerable.Range(1, layers - 1).Select(_ => empty_layer()).Prepend(own));
   }

   private static JsonArray empty_cell(int layers) => new(Enumerable.Range(0, layers).Select(_ => empty_layer()));

   private static JsonArray empty_layer() => JsonArray.repeat(0L, slots.Count);

   private static JsonArray step(object frame) => new([frame, NEW_TICKS]);
}
