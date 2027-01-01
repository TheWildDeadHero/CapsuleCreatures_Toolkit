using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Assets;

/// <summary>Compiles door assets.</summary>
public static class DoorCompiler
{
   /// <summary>The frame number that means the closed door.</summary>
   public const int CLOSED = 0xFF;

   /// <summary>The manifest's word for it.</summary>
   public const string CLOSED_WORD = "closed";

   /// <summary>The word for closing steps that are the opening ones backwards.</summary>
   public const string REVERSE = "reverse";

   /// <summary>The word for tiles that load at the end of the map's.</summary>
   public const string LOAD_AT_END = "end";

   /// <summary>Tiles a map has.</summary>
   public const int MAP_TILES = 1024;

   /// <summary>Most metatiles across or down.</summary>
   public const int MAX_CELLS = 4;

   /// <summary>Most map layers.</summary>
   public const int MAX_LAYERS = 4;

   private const string SHOW_TILES = "tiles";
   private const string SHOW_OVERRIDE = "override";

   private const int CELL_ENTRIES = 4;
   private const int MAX_ENTRY = 0xFFFF;
   private const int MAX_BANK = 15;
   private const int BANK_SHIFT = 12;
   private const int PAIR = 2;

   /// <summary>The keys of a door.</summary>
   internal static readonly FrozenSet<string> KEYS =
      ["key", "kind", "cells", "show", "layers", "sheet", "frame_tiles", "load_at", "entries", "frames", "open",
       "close", "sounds", "exit"];

   private static readonly FrozenSet<string> sheet_keys = ["image", "indexed", "size", "shapes"];
   private static readonly FrozenSet<string> entry_keys = ["tile", "palette", "flip"];
   private static readonly FrozenSet<string> sound_keys = ["open", "close"];

   private static readonly Dictionary<string, int> flips_of =
      new() { [""] = 0, ["h"] = Tile.FLIP_H, ["v"] = Tile.FLIP_V, ["hv"] = Tile.FLIP_H | Tile.FLIP_V };

   /// <summary>The cells a door's map entries are for.</summary>
   /// <param name="cells">How many metatiles.</param>
   /// <param name="layers">Layers of each.</param>
   /// <param name="load_at">The first map tile of a frame, or null when entries are plain numbers.</param>
   /// <param name="frame_tiles">Tiles of a frame.</param>
   private sealed record Cells(int cells, int layers, int? load_at, int frame_tiles);

   /// <summary>Compiles a door.</summary>
   public static CompiledDoor compile(JsonObject asset, AssetInput input, string where)
   {
      if (AssetInput.numbers(asset.get("cells", new JsonArray([1L, 1L])), 1, MAX_CELLS) is not [int width, int height])
      {
         throw new ManifestError($"{where}: cells is [width, height], 1-{MAX_CELLS} metatiles each");
      }

      object? show = asset.get("show", SHOW_TILES);

      if (show is not (SHOW_TILES or SHOW_OVERRIDE))
      {
         throw new ManifestError($"{where}: show is tiles or override");
      }

      int layers = AssetInput.number(asset, "layers", 1, MAX_LAYERS, 1, $"{where}: layers is 1-{MAX_LAYERS}");
      Cells cells = new(width * height, layers, null, 0);
      bool is_override = show is SHOW_OVERRIDE;
      List<byte[]> sheet = [];
      List<int> entries;
      int frames;

      if (is_override)
      {
         entries = override_entries(asset, cells, where, out frames);
      }
      else
      {
         sheet = sheet_of(asset, input, where);
         cells = loaded_cells(asset, sheet, cells, where);
         frames = sheet.Count / cells.frame_tiles;
         entries = entries_of(asset.get("entries"), cells, $"{where} entries");
      }

      List<DoorStep> open = steps_of(asset.get("open"), frames, $"{where} open");
      List<DoorStep> close = asset.get("close", REVERSE) is REVERSE
         ? Enumerable.Reverse(open).ToList()
         : steps_of(asset.get("close"), frames, $"{where} close");

      if (asset.get("sounds", new JsonObject()) is not JsonObject sounds)
      {
         throw new ManifestError($"{where}: sounds is {{\"open\", \"close\"}}");
      }

      Manifests.check_keys(sounds, sound_keys, $"{where} sounds");
      uint sound(string part) => sounds.get(part) is object key ? AssetInput.key_of(key, $"{where} sounds {part}") : 0;
      (uint, uint) keys = (sound("open"), sound("close"));
      int exit = asset.get("exit", DirectionGrid.DIRECTIONS[0]) is string direction
         ? DirectionGrid.DIRECTIONS.ToList().IndexOf(direction)
         : -1;

      return new CompiledDoor
      {
         key = PythonValues.text_of(asset.get("key")), is_override = is_override, tiles = TilePacking.pack(sheet),
         entries = entries, open = open, close = close, sounds = keys, load_at = cells.load_at ?? 0, frames = frames,
         frame_tiles = cells.frame_tiles, width = width, height = height, layers = layers,
         entry_frames = is_override ? frames : 1,
         exit = exit >= 0 ? exit : throw new ManifestError(
            $"{where}: exit is one of {string.Join(", ", DirectionGrid.DIRECTIONS)}"),
      };
   }

   private static List<byte[]> sheet_of(JsonObject asset, AssetInput input, string where)
   {
      if (asset.ContainsKey("frames"))
      {
         throw new ManifestError($"{where}: a tiles door gives a sheet and entries (frames are an override door's)");
      }

      return TilePacking.cut_all(sheet_picture(asset.get("sheet"), input, $"{where} sheet")).ToList();
   }

   /// <summary>The picture of a door's sheet: an indexed file or shapes.</summary>
   public static IndexedImage sheet_picture(object? value, AssetInput input, string where)
   {
      if (value is not JsonObject)
      {
         throw new ManifestError($"{where}: sheet is an indexed image or shapes");
      }

      JsonObject sheet = Manifests.check_keys(value, sheet_keys, where);

      if (!sheet.ContainsKey("image"))
      {
         return AssetInput.numbers(sheet.get("size"), Tile.SIZE, int.MaxValue) is [int w, int h] &&
                w % Tile.SIZE == 0 && h % Tile.SIZE == 0
            ? AssetInput.draw(w, h, 0, sheet.get("shapes", new JsonArray()), Quantizer.MAX_COLORS, where)
            : throw new ManifestError($"{where}: a shapes sheet needs \"size\": [w, h], multiples of 8 pixels");
      }

      if (sheet.get("indexed") is not true || sheet.ContainsKey("shapes") || sheet.ContainsKey("size"))
      {
         throw new ManifestError($"{where}: an image sheet is indexed (\"indexed\": true) and has no size or shapes");
      }

      if (!AssetInput.is_relative_path(sheet.get("image")))
      {
         throw AssetInput.not_relative(sheet.get("image"), where);
      }

      IndexedImage image = input.indices(sheet.text("image")!, where);
      return image.w % Tile.SIZE == 0 && image.h % Tile.SIZE == 0 && image.indices.All(v => v <= AssetInput.MAX_PIXEL)
         ? image
         : throw new ManifestError($"{where}: {sheet.text("image")} must be multiples of 8 pixels with palette " +
                                   "indices 0-15");
   }

   /// <summary>The cells of a door with tiles, with where they load.</summary>
   private static Cells loaded_cells(JsonObject asset, List<byte[]> sheet, Cells cells, string where)
   {
      if (!AssetInput.is_number(asset.get("frame_tiles"), 1, MAP_TILES))
      {
         throw new ManifestError($"{where}: frame_tiles is the tiles of one frame");
      }

      int frame_tiles = (int)asset.integer("frame_tiles", 0);

      if (sheet.Count % frame_tiles != 0 || sheet.Count / frame_tiles > SpriteCompiler.MAX_ANIMATION_FRAMES)
      {
         throw new ManifestError($"{where}: the sheet's {sheet.Count} tiles are not whole frames of {frame_tiles}");
      }

      int last = MAP_TILES - frame_tiles;
      int load_at = asset.get("load_at", LOAD_AT_END) is LOAD_AT_END ? last : AssetInput.number(
         asset, "load_at", 0, last, last, $"{where}: load_at is \"end\" or a map tile 0-{last}");
      return cells with { load_at = load_at, frame_tiles = frame_tiles };
   }

   private static List<int> override_entries(JsonObject asset, Cells cells, string where, out int frames)
   {
      foreach (string key in (string[])["sheet", "frame_tiles", "load_at", "entries"])
      {
         if (asset.ContainsKey(key))
         {
            throw new ManifestError($"{where}: {key} is a tiles door's (an override door lists frames)");
         }
      }

      if (asset.get("frames") is not JsonArray { Count: >= 1 and <= SpriteCompiler.MAX_ANIMATION_FRAMES } listed)
      {
         throw new ManifestError($"{where}: frames lists 1-{SpriteCompiler.MAX_ANIMATION_FRAMES} frames of the " +
                                 "cells' map entries");
      }

      frames = listed.Count;
      return listed.SelectMany((frame, i) => entries_of(frame, cells, $"{where} frame {i}")).ToList();
   }

   private static List<int> entries_of(object? value, Cells cells, string where)
   {
      if (value is not JsonArray listed || listed.Count != cells.cells)
      {
         throw new ManifestError($"{where}: needs {cells.cells} cells (top row first, left to right)");
      }

      List<int> entries = [];

      for (int c = 0; c < listed.Count; c++)
      {
         if (listed[c] is not JsonArray layers || layers.Count != cells.layers)
         {
            throw new ManifestError($"{where} cell {c}: needs {cells.layers} layers of {CELL_ENTRIES} entries");
         }

         for (int k = 0; k < layers.Count; k++)
         {
            string at = $"{where} cell {c} layer {k}";
            entries.AddRange(layers[k] is JsonArray { Count: CELL_ENTRIES } layer
               ? layer.Select(entry => entry_of(entry, cells, at))
               : throw new ManifestError($"{at}: needs {CELL_ENTRIES} entries (top-left, top-right, bottom-left, " +
                                         "bottom-right)"));
         }
      }

      return entries;
   }

   private static int entry_of(object? value, Cells cells, string where)
   {
      if (value is long number)
      {
         return number is >= 0 and <= MAX_ENTRY
            ? (int)number
            : throw new ManifestError($"{where}: a map entry is 0-{MAX_ENTRY}");
      }

      if (cells.load_at is not int load_at || value is not JsonObject)
      {
         throw new ManifestError($"{where}: an entry is a map entry" +
                                 (cells.load_at is null ? "" : " or {\"tile\", \"palette\", \"flip\"}"));
      }

      JsonObject given = Manifests.check_keys(value, entry_keys, where);
      int tile = AssetInput.number(given, "tile", 0, cells.frame_tiles - 1, -1,
                                   $"{where}: tile is one of the frame's tiles, 0-{cells.frame_tiles - 1}");
      int bank = AssetInput.number(given, "palette", 0, MAX_BANK, 0,
                                   $"{where}: palette is a map palette bank 0-{MAX_BANK}");
      return given.get("flip", "") is string flip && flips_of.TryGetValue(flip, out int bits)
         ? load_at + tile | bits | bank << BANK_SHIFT
         : throw new ManifestError($"{where}: flip is h, v or hv");
   }

   private static List<DoorStep> steps_of(object? value, int frames, string where)
   {
      if (value is not JsonArray { Count: >= 1 and <= SpriteCompiler.MAX_ANIMATION_FRAMES } listed)
      {
         throw new ManifestError($"{where}: needs 1-{SpriteCompiler.MAX_ANIMATION_FRAMES} steps [frame or " +
                                 "\"closed\", ticks]");
      }

      return listed.Select((step, i) =>
      {
         if (step is not JsonArray { Count: PAIR } pair)
         {
            throw new ManifestError($"{where} step {i}: a step is [frame or \"closed\", ticks]");
         }

         if (pair[0] is not CLOSED_WORD && !AssetInput.is_number(pair[0], 0, frames - 1))
         {
            throw new ManifestError($"{where} step {i}: frame is 0-{frames - 1} or \"closed\"");
         }

         int frame = pair[0] is long number ? (int)number : CLOSED;
         return AssetInput.is_number(pair[1], 1, SpriteCompiler.MAX_DURATION)
            ? new DoorStep(frame, (int)(long)pair[1]!)
            : throw new ManifestError(
               $"{where} step {i}: ticks is 1-{SpriteCompiler.MAX_DURATION} display frames");
      }).ToList();
   }
}
