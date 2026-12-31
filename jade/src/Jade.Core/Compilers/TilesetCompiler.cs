using System.Collections.Frozen;
using Jade.Core.Json;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Compilers;

/// <summary>
/// Compiles a tileset manifest (capsule.tileset/2): draws its sheets, resolves its metatiles and tile animations, and
/// refuses what the engine's map compiler refuses.
/// </summary>
public sealed class TilesetCompiler
{
   private const int MAX_SHEET_SIZE = 1024;

   /// <summary>Tiles of an animation's frame.</summary>
   public const int MAX_ANIMATION_TILES = 32;

   private const int MIN_ANIMATION_FRAMES = 2;

   /// <summary>Frames of an animation.</summary>
   public const int MAX_ANIMATION_FRAMES = 255;

   /// <summary>Screen frames an animation's frame stays when the manifest says nothing.</summary>
   public const int DEFAULT_ANIMATION_PERIOD = 16;

   /// <summary>Screen frames an animation's frame can stay.</summary>
   public const int MAX_ANIMATION_PERIOD = 255;

   /// <summary>Targets of an animation besides its first one, and of a whole map.</summary>
   public const int MAX_ANIMATION_TARGETS = 64;

   /// <summary>Colors of a palette bank, the transparent one included.</summary>
   public const int BANK_COLORS = 16;

   /// <summary>Highest palette index of a tile's pixel.</summary>
   public const int MAX_PIXEL_4BPP = BANK_COLORS - 1;

   /// <summary>Highest map entry.</summary>
   public const int MAX_ENTRY = 0xFFFF;

   /// <summary>Animation flag: no frame is loaded at map entry.</summary>
   private const int FROM_SHEET = 1;

   /// <summary>Animation flag: a map shift loads the map's own tiles again.</summary>
   private const int RELOAD_ON_SHIFT = 2;

   /// <summary>Animation flag: a map shift starts it over.</summary>
   private const int RESTART_ON_SHIFT = 4;

   private const string AUTO_PALETTE = "auto";
   private const char SHARED_PALETTE_MARK = '@';

   /// <summary>What a map shift does to an animation, as flag bits.</summary>
   private static readonly OrderedDictionary<string, int> on_shift =
      new() { ["keep"] = 0, ["reload"] = RELOAD_ON_SHIFT, ["restart"] = RELOAD_ON_SHIFT | RESTART_ON_SHIFT };

   /// <summary>What a map shift can do to an animation.</summary>
   public static IReadOnlyList<string> on_shift_words => on_shift.Keys.ToList();

   private static readonly FrozenSet<string> tileset_keys =
      ["schema", "id", "sheets", "metatiles", "animations", "place", "palettes"];

   private static readonly FrozenSet<string> place_keys = ["sheet", "tile", "tiles", "palette", "palettes"];

   private static readonly FrozenSet<string> sheet_keys =
      ["name", "palette", "image", "size", "shapes", "transparent", "indexed"];

   private static readonly FrozenSet<string> fixed_sheet_keys = ["name", "image", "indexed"];
   private static readonly FrozenSet<string> metatile_keys = ["name", "tiles"];
   private static readonly FrozenSet<string> fixed_metatile_keys = ["name", "entries"];

   private static readonly FrozenSet<string> animation_keys =
      ["name", "tiles", "count", "frames", "period", "phase", "from_sheet", "on_shift", "targets"];

   private static readonly FrozenSet<string> fixed_animation_keys =
      ["name", "at", "count", "frames", "period", "phase", "from_sheet", "on_shift", "targets"];

   private static readonly FrozenSet<string> target_keys = ["tiles", "offset", "phase"];
   private static readonly FrozenSet<string> fixed_target_keys = ["at", "offset", "phase"];

   private readonly Tileset tileset;
   private readonly JsonObject manifest;
   private readonly string folder;
   private readonly string where;
   private readonly IReadOnlyDictionary<string, PixelImage>? unsaved;

   private TilesetCompiler(string name, string path, JsonObject source,
                           IReadOnlyDictionary<string, PixelImage>? unsaved)
   {
      this.unsaved = unsaved;
      where = $"tileset {JsonText.repr(name)}";
      tileset = new Tileset(name);
      manifest = Manifests.check_keys(Manifests.strip(source), tileset_keys, where);
      folder = Path.GetDirectoryName(Path.GetFullPath(path))!;
   }

   /// <summary>Compiles a tileset.</summary>
   /// <param name="name">Its name in the world.</param>
   /// <param name="path">Its manifest file (image paths are relative to it).</param>
   /// <param name="source">The manifest.</param>
   /// <param name="unsaved">Images by path that are not written yet, or null.</param>
   /// <exception cref="ManifestError">The manifest breaks a rule.</exception>
   public static Tileset compile(string name, string path, JsonObject source,
                                 IReadOnlyDictionary<string, PixelImage>? unsaved = null)
   {
      return new TilesetCompiler(name, path, source, unsaved).run();
   }

   /// <summary>The keys an animation can have.</summary>
   /// <param name="is_fixed">Whether its tileset is a fixed one.</param>
   public static IReadOnlySet<string> keys_of_animation(bool is_fixed)
   {
      return is_fixed ? fixed_animation_keys : animation_keys;
   }

   /// <summary>The keys an animation's target can have.</summary>
   /// <param name="is_fixed">Whether its tileset is a fixed one.</param>
   public static IReadOnlySet<string> keys_of_target(bool is_fixed) => is_fixed ? fixed_target_keys : target_keys;

   private Tileset run()
   {
      if (manifest.text("schema") != TILESET_SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be '{TILESET_SCHEMA}'");
      }

      if (manifest.ContainsKey("place"))
      {
         compile_place();
         compile_fixed_metatiles();
      }
      else if (manifest.ContainsKey("palettes"))
      {
         throw new ManifestError($"{where}: palettes belong to a fixed tileset (one with \"place\")");
      }
      else
      {
         compile_sheets();
         compile_metatiles();
      }

      compile_animations();
      return tileset;
   }

   // -- sheets ----------------------------------------------------------------------------------------------------

   private void compile_sheets()
   {
      OrderedDictionary<string, JsonObject> specs = [];
      JsonArray listed = Manifests.list(manifest, "sheets", $"{where}: sheets must be a list");

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} sheet {i}";
         JsonObject spec = Manifests.check_keys(listed[i], sheet_keys, at);

         if (spec.text("name") is not { Length: > 0 } name || name.Contains(':') || name.Contains('/'))
         {
            throw new ManifestError($"{at}: needs a name without ':' or '/'");
         }

         if (!specs.TryAdd(name, spec))
         {
            throw new ManifestError($"{at}: duplicate sheet {JsonText.repr(name)}");
         }
      }

      Dictionary<string, string> owner = specs.Keys.ToDictionary(name => name, name => palette_owner(specs, name));
      Dictionary<string, PixelImage> loaded = [];

      foreach ((string name, JsonObject spec) in specs)
      {
         if (load_sheet(spec, $"{where} sheet {JsonText.repr(name)}") is PixelImage image)
         {
            loaded[name] = image;
         }
      }

      Dictionary<string, int> color_count = [];

      foreach (string name in specs.Keys.Select(name => owner[name]).Distinct())
      {
         List<string> members = specs.Keys.Where(member => owner[member] == name).ToList();
         List<Color5> colors = sheet_palette(specs[name], members, loaded, $"{where} sheet {JsonText.repr(name)}");
         color_count[name] = colors.Count;
         tileset.palettes[group_of(name)] = padded(colors);
      }

      foreach ((string name, JsonObject spec) in specs)
      {
         string at = $"{where} sheet {JsonText.repr(name)}";
         int count = color_count[owner[name]];
         IndexedImage drawn = loaded.TryGetValue(name, out PixelImage? image)
            ? Quantizer.index_image(image, tileset.palettes[group_of(owner[name])][..count])
            : draw_shapes(spec, specs[owner[name]], count, at);
         tileset.sheets[name] = new Sheet(name, group_of(owner[name]), drawn);
      }

      foreach ((string name, JsonObject spec) in specs)
      {
         if (spec.ContainsKey("indexed"))
         {
            throw new ManifestError($"{where} sheet {JsonText.repr(name)}: indexed sheets belong to a fixed " +
                                    "tileset (\"place\")");
         }
      }
   }

   private string group_of(string sheet) => $"{tileset.name}/{sheet}";

   private static Color5[] padded(List<Color5> colors)
   {
      return colors.Concat(Enumerable.Repeat(default(Color5), Quantizer.MAX_COLORS - colors.Count)).ToArray();
   }

   /// <summary>The sheet whose palette a sheet uses: its own, or the one "@other" names.</summary>
   private string palette_owner(OrderedDictionary<string, JsonObject> specs, string name)
   {
      if (specs[name].text("palette") is not string palette || !palette.StartsWith(SHARED_PALETTE_MARK))
      {
         return name;
      }

      string target = palette[1..];
      bool shares_too = specs.TryGetValue(target, out JsonObject? other) &&
                        other.text("palette")?.StartsWith(SHARED_PALETTE_MARK) == true;
      return other is not null && !shares_too ? target : throw new ManifestError(
         $"{where} sheet {JsonText.repr(name)}: '@{target}' must name a sheet with its own palette");
   }

   /// <summary>The image of an image sheet, or null for a shape sheet.</summary>
   private PixelImage? load_sheet(JsonObject spec, string at)
   {
      object? transparent = spec.get("transparent");

      if (!spec.ContainsKey("image"))
      {
         return transparent is null ? null : throw new ManifestError(
            $"{at}: only image sheets take a transparent color (shape sheets use entry 0)");
      }

      if (spec.ContainsKey("shapes") || spec.ContainsKey("size"))
      {
         throw new ManifestError($"{at}: an image sheet has no size or shapes");
      }

      if (spec.text("image") is not string path || Manifests.is_absolute(path))
      {
         throw new ManifestError($"{at}: image paths are relative to the tileset");
      }

      PixelImage image = unsaved?.GetValueOrDefault(path) ?? read(path, at, PngFile.read);
      check_size(path, image.w, image.h, at);

      if (transparent is null)
      {
         return image;
      }

      return Color5.parse_rgb(transparent) is (byte, byte, byte) key ? image.keyed_out(key) : throw new ManifestError(
         $"{at}: transparent is a color like \"#ff00ff\", got {JsonText.repr(transparent)}");
   }

   private T read<T>(string path, string at, Func<string, T> reader)
   {
      string full = Path.GetFullPath(Path.Combine(folder, path));
      tileset.files.Add(full);

      try
      {
         return reader(full);
      }
      catch (ManifestError e)
      {
         throw new ManifestError($"{at}: {e.Message}");
      }
   }

   private static void check_size(string path, int w, int h, string at)
   {
      if (w % Tile.SIZE != 0 || h % Tile.SIZE != 0 || w == 0 || h == 0)
      {
         throw new ManifestError($"{at}: {path} is {w}x{h}; sizes are multiples of {Tile.SIZE}");
      }
   }

   private static List<Color5> sheet_palette(JsonObject spec, List<string> members,
                                             Dictionary<string, PixelImage> loaded, string at)
   {
      object? palette = spec.get("palette");

      if (palette is AUTO_PALETTE)
      {
         return members.All(loaded.ContainsKey)
            ? Quantizer.make_palette(members.Select(member => loaded[member]))
            : throw new ManifestError($"{at}: palette 'auto' needs every sheet sharing it to be an image");
      }

      if (palette is string named)
      {
         throw new ManifestError($"{at}: unknown palette {JsonText.repr(named)}");
      }

      return palette is JsonArray { Count: >= 1 and <= Quantizer.MAX_COLORS } colors
         ? colors.Select(color => Color5.parse(color, at)).ToList()
         : throw new ManifestError($"{at}: palette needs 1-{Quantizer.MAX_COLORS} colors " +
                                   $"(entries 1-{Quantizer.MAX_COLORS})");
   }

   private static IndexedImage draw_shapes(JsonObject spec, JsonObject palette_owner, int color_count, string at)
   {
      if (spec.array("size") is not [object w, object h])
      {
         throw new ManifestError($"{at}: a shape sheet needs \"size\": [w, h] in pixels");
      }

      int width = Manifests.integer(w, Tile.SIZE, MAX_SHEET_SIZE, at);
      int height = Manifests.integer(h, Tile.SIZE, MAX_SHEET_SIZE, at);

      if (width % Tile.SIZE != 0 || height % Tile.SIZE != 0)
      {
         throw new ManifestError($"{at}: size must be multiples of {Tile.SIZE}");
      }

      if (palette_owner.get("palette") is AUTO_PALETTE)
      {
         throw new ManifestError($"{at}: shape sheets use palette indices, so they need an explicit palette");
      }

      ShapeCanvas canvas = new(width, height);
      JsonArray shapes = Manifests.list(spec, "shapes", $"{at}: shapes must be a list");

      for (int i = 0; i < shapes.Count; i++)
      {
         canvas.draw(shapes[i], color_count, $"{at} shape {i}");
      }

      return canvas.image;
   }

   // -- metatiles -------------------------------------------------------------------------------------------------

   private void compile_metatiles()
   {
      JsonArray listed = Manifests.list(manifest, "metatiles", $"{where}: metatiles must be a list");

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} metatile {i}";
         JsonObject given = Manifests.check_keys(listed[i], metatile_keys, at);

         if (given.text("name") is not { Length: > 0 } name || name.Contains('/'))
         {
            throw new ManifestError($"{at}: needs a name without '/'");
         }

         if (tileset.metatiles.ContainsKey(name))
         {
            throw new ManifestError($"{at}: duplicate metatile {JsonText.repr(name)}");
         }

         object? tiles = given.get("tiles", JsonArray.repeat(null, METATILE_TILES));

         if (tiles is not JsonArray { Count: METATILE_TILES } refs)
         {
            throw new ManifestError($"{at}: tiles needs 4 tile references (top-left, top-right, bottom-left, " +
                                    "bottom-right)");
         }

         tileset.metatiles[name] = new Metatile(refs.Select(r => parse_ref(r, $"{at} tiles")).ToList(), null);
      }
   }

   /// <summary>A "sheet:index" reference, with an optional h, v or hv ending (null: transparent).</summary>
   private TileRef? parse_ref(object? value, string at)
   {
      if (value is null)
      {
         return null;
      }

      if (value is not string text || !text.Contains(':'))
      {
         throw new ManifestError(
            $"{at}: tile references look like 'sheet:12' or 'sheet:12hv', got {JsonText.repr(value)}");
      }

      string[] parts = text.Split(':', 2);
      string number = parts[1].TrimEnd('h', 'v');
      string flips = parts[1][number.Length..];

      if (!tileset.sheets.TryGetValue(parts[0], out Sheet? sheet))
      {
         throw new ManifestError($"{at}: unknown sheet {JsonText.repr(parts[0])} in {JsonText.repr(text)}");
      }

      if (number.Length == 0 || !number.All(char.IsAsciiDigit) || !int.TryParse(number, out int index))
      {
         throw new ManifestError($"{at}: bad tile number in {JsonText.repr(text)}");
      }

      sheet.tile(index, at);
      return new TileRef(sheet.name, index, (flips.Contains('h') ? Tile.FLIP_H : 0) |
                                            (flips.Contains('v') ? Tile.FLIP_V : 0));
   }

   // -- fixed tilesets --------------------------------------------------------------------------------------------

   private void compile_place()
   {
      string at = $"{where} place";
      JsonObject place = Manifests.check_keys(manifest.get("place"), place_keys, at);
      int tile = Manifests.integer(place.get("tile"), 0, MAX_TILES - 1, $"{at} tile");
      int tiles = Manifests.integer(place.get("tiles"), 1, MAX_TILES - tile, $"{at} tiles");
      int bank = Manifests.integer(place.get("palette"), 0, MAX_PALETTES - 1, $"{at} palette");
      int banks = Manifests.integer(place.get("palettes"), 0, MAX_PALETTES - bank, $"{at} palettes");
      compile_fixed_sheets();

      if (place.text("sheet") is not string name || !tileset.sheets.TryGetValue(name, out Sheet? sheet))
      {
         throw new ManifestError($"{at}: sheet must name one of the tileset's sheets");
      }

      if (sheet.tile_count > tiles)
      {
         throw new ManifestError(
            $"{at}: sheet {JsonText.repr(name)} holds {sheet.tile_count} tiles; the place owns {tiles}");
      }

      tileset.place = new FixedPlace(name, tile, tiles, bank, banks);

      if (manifest.get("palettes", new JsonArray()) is not JsonArray colors || colors.Count > banks)
      {
         throw new ManifestError($"{where}: palettes lists up to {banks} banks (the place's)");
      }

      for (int i = 0; i < colors.Count; i++)
      {
         if (colors[i] is not JsonArray { Count: BANK_COLORS } row)
         {
            throw new ManifestError($"{where} palettes {i}: needs {BANK_COLORS} colors (entry 0 included)");
         }

         // Entry 0 is transparent: it is checked, not kept.
         tileset.bank_colors.Add(row.Select(c => Color5.parse(c, $"{where} palettes {i}")).ToArray()[1..]);
      }
   }

   private void compile_fixed_sheets()
   {
      JsonArray listed = Manifests.list(manifest, "sheets", $"{where}: sheets must be a list");

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} sheet {i}";
         JsonObject spec = Manifests.check_keys(listed[i], fixed_sheet_keys, at);

         if (spec.text("name") is not { Length: > 0 } name || name.Contains(':') || name.Contains('/') ||
             tileset.sheets.ContainsKey(name))
         {
            throw new ManifestError($"{at}: needs a unique name without ':' or '/'");
         }

         if (spec.get("indexed") is not true || spec.text("image") is not string path || Manifests.is_absolute(path))
         {
            throw new ManifestError($"{at}: a fixed tileset's sheets are indexed images (\"indexed\": true, " +
                                    "\"image\": a path relative to the tileset)");
         }

         IndexedImage image = read(path, at, PngFile.read_indices);
         check_size(path, image.w, image.h, at);

         if (image.indices.Max() is > MAX_PIXEL_4BPP and byte highest)
         {
            throw new ManifestError(
               $"{at}: {path} uses palette index {highest}; 4bpp tiles use 0-{MAX_PIXEL_4BPP}");
         }

         tileset.sheets[name] = new Sheet(name, group_of("fixed"), image);
      }
   }

   private void compile_fixed_metatiles()
   {
      JsonArray listed = Manifests.list(manifest, "metatiles", $"{where}: metatiles must be a list");

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} metatile {i}";
         JsonObject given = Manifests.check_keys(listed[i], fixed_metatile_keys, at);

         if (given.text("name") is not { Length: > 0 } name || name.Contains('/') ||
             tileset.metatiles.ContainsKey(name))
         {
            throw new ManifestError($"{at}: needs a unique name without '/'");
         }

         if (given.array("entries") is not { Count: METATILE_TILES } entries)
         {
            throw new ManifestError($"{at}: entries needs 4 tilemap entries (top-left, top-right, bottom-left, " +
                                    "bottom-right)");
         }

         tileset.metatiles[name] =
            new Metatile(null, entries.Select(e => Manifests.integer(e, 0, MAX_ENTRY, $"{at} entries")).ToList());
      }
   }

   // -- animations ------------------------------------------------------------------------------------------------

   private void compile_animations()
   {
      bool is_fixed = tileset.place is not null;
      JsonArray listed = Manifests.list(manifest, "animations", $"{where}: animations must be a list");
      List<(AnimationTarget target, int count, string name)> spans = [];

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} animation {i}";
         JsonObject given = Manifests.check_keys(listed[i], is_fixed ? fixed_animation_keys : animation_keys, at);
         int count = Manifests.integer(given.get("count", 1L), 1, MAX_ANIMATION_TILES, $"{at} count");

         if (given.text("frames") is not string frames || !tileset.sheets.TryGetValue(frames, out Sheet? sheet))
         {
            throw new ManifestError($"{at}: frames must name a sheet of this tileset");
         }

         int frame_count = sheet.tile_count / count;
         check_frame_count(sheet.tile_count, count, is_fixed, at);
         int period = Manifests.integer(given.get("period", (long)DEFAULT_ANIMATION_PERIOD), 1,
                                        MAX_ANIMATION_PERIOD, $"{at} period");
         List<AnimationTarget> targets = compile_targets(given, sheet, count, frame_count, period, at);

         // Frames are stored from the first target's offset on, so its offset is 0 and the others' are relative.
         int turn = targets[0].offset;
         targets = targets.Select(t => t with { offset = (t.offset - turn + frame_count) % frame_count }).ToList();
         List<Tile[]> tiles = Enumerable.Range(0, frame_count)
            .Select(k => (k + turn) % frame_count)
            .Select(k => Enumerable.Range(k * count, count).Select(tile => sheet.tile(tile, at)).ToArray())
            .ToList();

         string name = Manifests.text(given, "name", $"animation {i}", at);
         spans.AddRange(targets.Select((t, k) => (t, count, $"{JsonText.repr(name)} target {k}")));
         tileset.animations.Add(new TileAnimation(name, count, period, animation_flags(given, at), tiles, targets));
      }

      check_overlap(spans);
   }

   private static void check_frame_count(int tiles, int count, bool is_fixed, string at)
   {
      int frames = tiles / count;
      bool in_range = frames is >= MIN_ANIMATION_FRAMES and <= MAX_ANIMATION_FRAMES;

      if (is_fixed && (!in_range || tiles % count != 0))
      {
         throw new ManifestError($"{at}: frame sheet holds {tiles} tiles, so {(double)tiles / count:G6} frames of " +
                                 $"{count}; needs a whole {MIN_ANIMATION_FRAMES}-{MAX_ANIMATION_FRAMES}");
      }

      if (!in_range)
      {
         throw new ManifestError($"{at}: frame sheet holds {tiles} tiles, so {frames} frames; needs " +
                                 $"{MIN_ANIMATION_FRAMES}-{MAX_ANIMATION_FRAMES}");
      }
   }

   private List<AnimationTarget> compile_targets(JsonObject given, Sheet frames, int count, int frame_count,
                                                 int period, string at)
   {
      string key = tileset.place is null ? "tiles" : "at";

      if (given.get("targets") is not object raw)
      {
         return [resolve_target(given.get(key), frames, count, at) with { phase = phase_of(given, period, at) }];
      }

      if (given.ContainsKey(key))
      {
         throw new ManifestError($"{at}: an animation with targets names its tiles in them (no '{key}')");
      }

      if (raw is not JsonArray { Count: >= 1 and <= MAX_ANIMATION_TARGETS + 1 } listed)
      {
         throw new ManifestError($"{at}: targets lists 1-{MAX_ANIMATION_TARGETS + 1} targets");
      }

      List<AnimationTarget> targets = [];

      for (int k = 0; k < listed.Count; k++)
      {
         string here = $"{at} target {k}";
         JsonObject target = Manifests.check_keys(listed[k], tileset.place is null ? target_keys : fixed_target_keys,
                                                  here);
         AnimationTarget resolved = resolve_target(target.get(key), frames, count, here);
         int offset = Manifests.integer(target.get("offset", 0L), 0, frame_count - 1,
                                        $"{here} offset (a frame index)");
         int? phase = target.ContainsKey("phase") ? phase_of(target, period, here) : phase_of(given, period, at);
         targets.Add(resolved with { offset = offset, phase = phase });
      }

      return targets;
   }

   private AnimationTarget resolve_target(object? value, Sheet frames, int count, string at)
   {
      if (tileset.place is FixedPlace place)
      {
         int first = Manifests.integer(value, 0, place.tiles - count,
                                       $"{at} at (the place owns {place.tiles} tiles)");
         return new AnimationTarget(null, first, 0, null);
      }

      if (parse_ref(value, $"{at} tiles") is not { flips: 0 } target)
      {
         throw new ManifestError($"{at}: tiles must be an unflipped 'sheet:index'");
      }

      Sheet sheet = tileset.sheets[target.sheet];

      if (target.index + count > sheet.tile_count)
      {
         throw new ManifestError(
            $"{at}: {count} tiles from {value} run past the sheet (the frames' tiles must fit)");
      }

      return frames.group == sheet.group ? new AnimationTarget(sheet.name, target.index, 0, null)
                                         : throw new ManifestError(
         $"{at}: frame sheet {JsonText.repr(frames.name)} must share the palette of {JsonText.repr(sheet.name)} " +
         $"(\"palette\": \"@{sheet.group.Split('/', 2)[1]}\")");
   }

   private static int? phase_of(JsonObject given, int period, string at)
   {
      return given.get("phase") is object phase ? Manifests.integer(phase, 0, period - 1, $"{at} phase") : null;
   }

   private static int animation_flags(JsonObject given, string at)
   {
      if (given.get("from_sheet", false) is not bool from_sheet)
      {
         throw new ManifestError($"{at}: from_sheet must be true or false");
      }

      return given.get("on_shift", "keep") is string word && on_shift.TryGetValue(word, out int bits)
         ? bits | (from_sheet ? FROM_SHEET : 0)
         : throw new ManifestError($"{at}: on_shift must be one of {string.Join(", ", on_shift.Keys)}");
   }

   /// <summary>Refuses two animation targets that replace the same tile.</summary>
   private void check_overlap(List<(AnimationTarget target, int count, string name)> spans)
   {
      var sorted = spans.OrderBy(s => s.target.sheet, StringComparer.Ordinal).ThenBy(s => s.target.first).ToList();

      foreach (((AnimationTarget a, int count, string first), (AnimationTarget b, _, string second)) in
               sorted.Zip(sorted.Skip(1)))
      {
         if (a.sheet == b.sheet && b.first < a.first + count)
         {
            throw new ManifestError(
               $"{where}: animation targets {first} and {second} both replace tile {b.first}");
         }
      }
   }
}
