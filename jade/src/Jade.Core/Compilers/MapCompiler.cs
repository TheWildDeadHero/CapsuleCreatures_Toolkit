using Jade.Core.Compilers.Overworld;
using System.Collections.Frozen;
using Jade.Core.Json;
using Jade.Core.Worlds;
using static Jade.Core.Worlds.MapFormat;

namespace Jade.Core.Compilers;

/// <summary>What a map's compile takes from its world.</summary>
/// <param name="behaviors">The world's behavior names, in order.</param>
/// <param name="tags">The world's map tags.</param>
/// <param name="darkest">The world's darkest level.</param>
/// <param name="kinds">The world's map kinds.</param>
public sealed record WorldRules(IReadOnlyList<string> behaviors, IReadOnlyList<string> tags, int darkest,
                                IReadOnlyList<string> kinds);

/// <summary>
/// Compiles a map manifest (capsule.map/2) against its tilesets: tiles without repeats, palette banks, chunks and the
/// border. It refuses what the engine's map compiler refuses.
/// </summary>
public sealed class MapCompiler
{
   private const int MIN_CHUNK_POSITION = -2048;
   private const int MAX_CHUNK_POSITION = 2047;

   /// <summary>Chunk positions the rectangle around a map's chunks may hold (64 x 64).</summary>
   private const int MAX_CHUNK_POSITIONS = 4096;

   private const int MIN_COORDINATE = short.MinValue;
   private const int MAX_COORDINATE = short.MaxValue;
   /// <summary>Cells an object view reaches to a side.</summary>
   public const int MAX_VIEW_CELLS = 127;
   private const int VIEW_SIDES = 4;
   /// <summary>Override sets of a map.</summary>
   public const int MAX_OVERRIDE_SETS = 32;
   private const int MAX_ENTRY = 0xFFFF;
   private const int MAX_MAP_KINDS = 254;
   private const int MAX_LIT_HALF = 255;
   private const int MAX_BRIGHTNESS = 16;

   /// <summary>Map flag: running is off.</summary>
   private const int NO_RUN = 1;

   /// <summary>Map flag: an escape point.</summary>
   private const int ESCAPE_POINT = 2;

   private static readonly FrozenSet<string> map_keys =
      ["schema", "id", "tilesets", "layers", "metatiles", "behaviors", "chunks", "border", "backdrop", "encounters",
       "area", "events", "objects", "location", "can_run", "darkness", "tags", "kind", "escape_point", "object_view",
       "stacked_objects", "unpainted_events", "override_sets"];

   private static readonly FrozenSet<string> layer_keys = ["bg", "priority", "content", "purpose"];
   private static readonly FrozenSet<string> chunk_keys = ["at", "cells", "layers"];
   private static readonly FrozenSet<string> border_keys = ["size", "layers", "phase"];
   private static readonly FrozenSet<string> override_set_keys = ["name", "persist", "cells"];
   private static readonly FrozenSet<string> persist_keys = ["flag", "var", "value"];
   private static readonly FrozenSet<string> override_cell_keys = ["cell", "layer", "metatile", "entries"];
   private static readonly FrozenSet<string> darkness_level_keys = ["lit", "brightness"];

   /// <summary>Layer purposes in the order the engine's message lists them.</summary>
   private const string PURPOSE_LIST =
      "unused, terrain, geometry, canopy, infrastructure, backdrop, environment_effect";

   private readonly string name;
   private readonly string where;
   private readonly JsonObject map;
   private readonly IReadOnlyDictionary<string, Tileset> tilesets;
   private readonly WorldRules rules;

   private readonly List<(int bg, int priority)> layers = [];
   private readonly List<string> dictionary = [];
   private readonly List<(Tileset tileset, Metatile metatile)> metatiles = [];
   private readonly List<int> behaviors = [];
   private readonly List<Tile> tiles = [];
   private readonly List<MapAnimation> animations = [];
   private readonly OrderedDictionary<string, int> banks = [];

   private MapCompiler(string name, JsonObject source, IReadOnlyDictionary<string, Tileset> tilesets,
                       WorldRules rules)
   {
      this.name = name;
      this.tilesets = tilesets;
      this.rules = rules;
      where = $"map {JsonText.repr(name)}";
      JsonObject stripped = (JsonObject)Manifests.strip(source)!;
      JsonObject own = Manifests.map_without_extensions(stripped);

      // In a world with a tree these keys are gone by now: WorldTree resolved them.
      WorldTree.refuse_tree_keys(own, where);
      map = Manifests.check_keys(own, map_keys, where);
   }

   /// <summary>Compiles a map.</summary>
   /// <param name="name">Its name in the world.</param>
   /// <param name="source">The manifest; in a world with a tree, as <see cref="WorldTree.resolved_map"/> gives it.
   /// </param>
   /// <param name="tilesets">The compiled tilesets it may use, by name.</param>
   /// <param name="rules">What the world says about its maps.</param>
   /// <exception cref="ManifestError">The manifest breaks a rule.</exception>
   public static CompiledMap compile(string name, JsonObject source, IReadOnlyDictionary<string, Tileset> tilesets,
                                     WorldRules rules)
   {
      return new MapCompiler(name, source, tilesets, rules).run();
   }

   /// <summary>Reads what a map's compile takes from its world.</summary>
   public static WorldRules rules_of(JsonObject world)
   {
      List<string> behaviors = world.array("behaviors")?.objects().Select(b => b.text("name") ?? "?").ToList() ?? [];
      JsonArray? levels = world.ContainsKey("darkness_levels") ? world.array("darkness_levels") : null;

      if (world.ContainsKey("darkness_levels") && levels is not { Count: <= MAX_DARKNESS })
      {
         throw new ManifestError($"world: darkness_levels must be a list of at most {MAX_DARKNESS} levels");
      }

      for (int i = 0; i < (levels?.Count ?? 0); i++)
      {
         string at = $"world darkness level {i + 1}";
         JsonObject level = Manifests.check_keys(Manifests.strip(levels![i]), darkness_level_keys, at);
         Manifests.integer(level.get("lit"), 0, MAX_LIT_HALF, $"{at} lit");
         Manifests.integer(level.get("brightness"), 0, MAX_BRIGHTNESS, $"{at} brightness");
      }

      return new WorldRules(behaviors.Count > 0 ? behaviors : [DEFAULT_BEHAVIOR],
                            name_list(world, "map_tags", MAX_MAP_TAGS), levels?.Count ?? DEFAULT_DARKNESS_LEVELS,
                            name_list(world, "map_kinds", MAX_MAP_KINDS));
   }

   internal static List<string> name_list(JsonObject world, string key, int most)
   {
      JsonArray? listed = world.get(key, new JsonArray()) as JsonArray;
      List<string> names = listed?.OfType<string>().Where(n => n.Length > 0).Distinct().ToList() ?? [];
      return listed is not null && listed.Count <= most && names.Count == listed.Count
         ? names
         : throw new ManifestError($"world: {key} must be a list of at most {most} distinct names");
   }

   private CompiledMap run()
   {
      if (map.text("schema") != MAP_SCHEMA)
      {
         throw new ManifestError($"{where}: schema must be '{MAP_SCHEMA}'");
      }

      List<string>? uses = read_tilesets();
      read_layers();
      read_dictionary(uses);
      read_behaviors();

      List<string> placed = (uses ?? []).Where(t => tilesets[t].place is not null)
         .Concat(metatiles.Where(m => m.tileset.place is not null).Select(m => m.tileset.name)).ToList();
      List<int[]> entries;
      List<Color5[]> palettes;

      if (placed.Count > 0)
      {
         palettes = load_fixed(uses);
         entries = metatiles.Select(m => m.metatile.entries!.ToArray()).ToList();
         check_animations();
      }
      else
      {
         entries = pack_tiles();
         palettes = banks.Keys.Select(group => tilesets[group.Split('/', 2)[0]].palettes[group]).ToList();
      }

      if (tiles.Count > MAX_TILES)
      {
         throw new ManifestError($"{where}: {tiles.Count} unique tiles; the map's VRAM holds {MAX_TILES}");
      }

      List<CompiledChunk> chunks = read_chunks();
      CellArea grid = chunk_grid(chunks);
      (CellArea border_area, List<ushort[]> border) = read_border();
      Color5 backdrop = Color5.parse(map.get("backdrop", DEFAULT_BACKDROP), $"{where} backdrop");
      bool can_run = read_flag("can_run", true);
      int darkness = Manifests.integer(map.get("darkness", 0L), 0, rules.darkest, $"{where} darkness");
      int tags = read_tags();
      bool escape_point = read_flag("escape_point", false);
      check_kind();

      return new CompiledMap
      {
         object_view = read_object_view(),
         override_sets = read_override_sets(chunks.Select(chunk => chunk.at).ToHashSet()),
         name = name,
         key = Manifests.asset_key("map", name, where),
         layers = layers,
         dictionary = dictionary,
         metatiles = entries,
         tiles = tiles,
         palettes = palettes,
         animations = animations,
         chunks = chunks,
         grid = grid,
         border_area = border_area,
         border = border,
         backdrop = backdrop,
         flags = (can_run ? 0 : NO_RUN) | (escape_point ? ESCAPE_POINT : 0),
         darkness = darkness,
         tags = tags,
      };
   }

   // -- what the map uses -----------------------------------------------------------------------------------------

   private List<string>? read_tilesets()
   {
      if (map.get("tilesets") is not object raw)
      {
         return null;
      }

      if (raw is not JsonArray listed || listed.Any(t => t is not string) ||
          listed.Distinct().Count() != listed.Count)
      {
         throw new ManifestError($"{where}: tilesets lists tileset names, each once");
      }

      List<string> uses = listed.OfType<string>().ToList();
      return uses.Find(t => !tilesets.ContainsKey(t)) is string unknown
         ? throw new ManifestError($"{where}: tilesets: unknown tileset {JsonText.repr(unknown)}")
         : uses;
   }

   private void read_layers()
   {
      if (map.get("layers", new JsonArray()) is not JsonArray { Count: <= MAX_LAYERS } listed)
      {
         throw new ManifestError($"{where}: layers lists up to {MAX_LAYERS} tile layers");
      }

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} layer {i}";
         JsonObject layer = Manifests.check_keys(listed[i], layer_keys, at);
         int bg = Manifests.integer(layer.get("bg"), 0, MAX_BG, $"{at} bg");

         if (layers.Any(other => other.bg == bg))
         {
            throw new ManifestError($"{at}: BG{bg} already holds another layer");
         }

         if (layer.get("content", LAYER_CONTENT) is not LAYER_CONTENT)
         {
            throw new ManifestError($"{at}: content must be one of {LAYER_CONTENT} (other kinds come later)");
         }

         if (layer.get("purpose", DEFAULT_PURPOSE) is not string purpose || !PURPOSES.Contains(purpose))
         {
            throw new ManifestError($"{at}: purpose must be one of {PURPOSE_LIST}");
         }

         layers.Add((bg, Manifests.integer(layer.get("priority", (long)bg), 0, MAX_PRIORITY, $"{at} priority")));
      }
   }

   private void read_dictionary(List<string>? uses)
   {
      object? raw = map.get("metatiles", new JsonArray());

      if (raw is ALL_METATILES)
      {
         if (uses is null)
         {
            throw new ManifestError($"{where}: metatiles \"all\" needs the map's tilesets");
         }

         raw = new JsonArray(uses.SelectMany(t => tilesets[t].metatiles.Keys.Select(m => $"{t}/{m}")));
      }

      if (raw is not JsonArray { Count: <= MAX_METATILES } listed)
      {
         throw new ManifestError(
            $"{where}: metatiles needs up to {MAX_METATILES} \"tileset/metatile\" names");
      }

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} metatiles {i}";

         if (listed[i] is not string full || full.Split('/') is not [string from, string metatile])
         {
            throw new ManifestError($"{at}: expected \"tileset/metatile\", got {JsonText.repr(listed[i])}");
         }

         if (!tilesets.TryGetValue(from, out Tileset? tileset))
         {
            throw new ManifestError($"{at}: unknown tileset {JsonText.repr(from)}");
         }

         if (uses is not null && !uses.Contains(from))
         {
            string offered = uses.Count > 0 ? string.Join(", ", uses) : "none";
            throw new ManifestError($"{at}: {JsonText.repr(full)} is from tileset {JsonText.repr(from)}, which the " +
                                    $"map's tilesets ({offered}) leave out");
         }

         if (!tileset.metatiles.TryGetValue(metatile, out Metatile? found))
         {
            throw new ManifestError(
               $"{at}: tileset {JsonText.repr(from)} has no metatile {JsonText.repr(metatile)}");
         }

         dictionary.Add(full);
         metatiles.Add((tileset, found));
      }
   }

   private void read_behaviors()
   {
      object? raw = map.get("behaviors", new JsonArray([rules.behaviors[0]]));

      if (raw is not JsonArray { Count: >= 1 and <= MAX_BEHAVIORS } listed)
      {
         throw new ManifestError($"{where}: behaviors lists 1-{MAX_BEHAVIORS} world behavior names");
      }

      List<string> known = rules.behaviors.ToList();

      for (int i = 0; i < listed.Count; i++)
      {
         int index = listed[i] is string behavior ? known.IndexOf(behavior) : -1;
         behaviors.Add(index >= 0 ? index : throw new ManifestError(
            $"{where} behaviors {i}: unknown behavior {JsonText.repr(listed[i])} (the world's: " +
            $"{string.Join(", ", known)})"));
      }
   }

   // -- tiles and palettes ----------------------------------------------------------------------------------------

   /// <summary>
   /// Gives every tile the map's metatiles draw a place in VRAM, equal tiles (also flipped ones) only once, and
   /// every palette a bank in order of first use.
   /// </summary>
   /// <returns>The metatiles' map entries.</returns>
   private List<int[]> pack_tiles()
   {
      Dictionary<Tile, (int index, int flips)> lookup = [];
      Dictionary<(string tileset, string sheet, int tile), int> animated = [];

      void add(Tile tile)
      {
         foreach ((int flips, Tile turned) in tile.orientations())
         {
            lookup.TryAdd(turned, (tiles.Count, flips));
         }

         tiles.Add(tile);
      }

      // Tile 0 is transparent.
      add(Tile.BLANK);

      foreach (Tileset tileset in metatiles.Select(m => m.tileset).Distinct())
      {
         foreach (TileAnimation animation in tileset.animations)
         {
            List<int> first = [];

            // Each target's tiles get places of their own: the animation overwrites them.
            foreach (AnimationTarget target in animation.targets)
            {
               Sheet sheet = tileset.sheets[target.sheet!];
               first.Add(tiles.Count);

               for (int i = 0; i < animation.count; i++)
               {
                  animated[(tileset.name, sheet.name, target.first + i)] = tiles.Count;
                  tiles.Add(sheet.tile(target.first + i, where));
               }

               bank_of(sheet);
            }

            animations.Add(new MapAnimation($"{tileset.name}/{animation.name}", animation, first));
         }
      }

      check_animations();

      int entry(Tileset tileset, TileRef? wanted)
      {
         if (wanted is null)
         {
            return 0;
         }

         Sheet sheet = tileset.sheets[wanted.sheet];
         int bank = bank_of(sheet) << CompiledMap.ENTRY_BANK_SHIFT;

         if (animated.TryGetValue((tileset.name, sheet.name, wanted.index), out int moving))
         {
            return moving | wanted.flips | bank;
         }

         Tile tile = sheet.tile(wanted.index, where);

         if (!lookup.ContainsKey(tile))
         {
            add(tile);
         }

         // The stored tile may be a flipped copy: combining both flips gives the one to draw.
         (int index, int flips) = lookup[tile];
         return index | (flips ^ wanted.flips) | bank;
      }

      return metatiles.Select(m => m.metatile.tiles!.Select(t => entry(m.tileset, t)).ToArray()).ToList();
   }

   private int bank_of(Sheet sheet)
   {
      if (banks.TryGetValue(sheet.group, out int bank))
      {
         return bank;
      }

      banks[sheet.group] = banks.Count;
      return banks.Count <= MAX_PALETTES ? banks.Count - 1 : throw new ManifestError(
         $"{where}: uses {banks.Count} palettes; a map has {MAX_PALETTES} (fixed palettes for now; per-chunk " +
         "palette streaming comes later)");
   }

   private void check_animations()
   {
      if (animations.Count > MAX_ANIMATIONS)
      {
         throw new ManifestError($"{where}: {animations.Count} tile animations; at most {MAX_ANIMATIONS}");
      }

      int more = animations.Sum(animation => animation.first.Count - 1);

      if (more > TilesetCompiler.MAX_ANIMATION_TARGETS)
      {
         throw new ManifestError($"{where}: its animations have {more} more targets; at most " +
                                 $"{TilesetCompiler.MAX_ANIMATION_TARGETS}");
      }
   }

   /// <summary>Loads each fixed tileset at its place: no renumbering and no removal of equal tiles.</summary>
   /// <returns>The palette banks.</returns>
   private List<Color5[]> load_fixed(List<string>? uses)
   {
      if (uses is null || uses.Any(t => tilesets[t].place is null))
      {
         throw new ManifestError($"{where}: a map drawing from fixed tilesets lists its tilesets, all of them fixed");
      }

      List<FixedPlace> places = uses.Select(t => tilesets[t].place!).ToList();
      string?[] tile_owner = new string?[places.Max(p => p.tile + p.tiles)];
      string?[] bank_owner = new string?[places.Max(p => p.palette + p.palettes)];
      List<Color5[]> palettes = bank_owner.Select(_ => new Color5[Quantizer.MAX_COLORS]).ToList();
      tiles.AddRange(Enumerable.Repeat(Tile.BLANK, tile_owner.Length));

      foreach (string use in uses)
      {
         Tileset tileset = tilesets[use];
         FixedPlace place = tileset.place!;
         claim(tile_owner, place.tile, place.tiles, use, "VRAM tile");
         claim(bank_owner, place.palette, place.palettes, use, "palette bank");
         Sheet sheet = tileset.sheets[place.sheet];

         for (int i = 0; i < sheet.tile_count; i++)
         {
            tiles[place.tile + i] = sheet.tile(i, where);
         }

         for (int i = 0; i < tileset.bank_colors.Count; i++)
         {
            palettes[place.palette + i] = tileset.bank_colors[i];
         }

         animations.AddRange(tileset.animations.Select(
            a => new MapAnimation($"{use}/{a.name}", a, a.targets.Select(t => place.tile + t.first).ToList())));
      }

      return palettes;
   }

   private void claim(string?[] owner, int first, int count, string tileset, string what)
   {
      for (int i = first; i < first + count; i++)
      {
         if (owner[i] is string other)
         {
            throw new ManifestError(
               $"{where}: tilesets {JsonText.repr(other)} and {JsonText.repr(tileset)} both place {what} {i}");
         }

         owner[i] = tileset;
      }
   }

   // -- chunks and border -----------------------------------------------------------------------------------------

   private List<CompiledChunk> read_chunks()
   {
      JsonArray listed = Manifests.list(map, "chunks", $"{where}: chunks must be a list");
      Dictionary<Cell, int> seen = [];
      List<CompiledChunk> chunks = [];

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} chunk {i}";
         JsonObject chunk = Manifests.check_keys(listed[i], chunk_keys, at);

         if (chunk.array("at") is not { Count: 2 } position)
         {
            throw new ManifestError($"{at}: at must be [chunk x, chunk y]");
         }

         Cell cell = new(Manifests.integer(position[0], MIN_CHUNK_POSITION, MAX_CHUNK_POSITION, at),
                         Manifests.integer(position[1], MIN_CHUNK_POSITION, MAX_CHUNK_POSITION, at));

         if (!seen.TryAdd(cell, i))
         {
            throw new ManifestError($"{at}: chunk {cell.x},{cell.y} appears twice (also chunk {seen[cell]})");
         }

         uint[] cells = grid_values(chunk.get("cells"), attribute, at,
                                    $"{at}: cells must be {CHUNK} rows of {CHUNK} attribute cells or null");

         if (chunk.get("layers", new JsonArray()) is not JsonArray grids || grids.Count > layers.Count)
         {
            throw new ManifestError($"{at}: layers holds one grid per tile layer ({layers.Count})");
         }

         chunks.Add(new CompiledChunk(cell, cells, layers.Select(
            (_, k) => tile_grid(k < grids.Count ? grids[k] : null, $"{at} layer {k}")).ToList()));
      }

      if (chunks.Count == 0)
      {
         // A blank map is one unpainted chunk.
         chunks.Add(new CompiledChunk(new Cell(0, 0), filled(CompiledMap.UNPAINTED),
                                      layers.Select(_ => filled(CompiledMap.NO_METATILE)).ToList()));
      }

      return chunks.OrderBy(chunk => chunk.at.y).ThenBy(chunk => chunk.at.x).ToList();
   }

   private static T[] filled<T>(T value) => Enumerable.Repeat(value, CHUNK_CELLS).ToArray();

   private static T[] grid_values<T>(object? value, Func<object?, string, T> convert, string at, string message)
   {
      if (value is not JsonArray { Count: CHUNK } rows || rows.Any(row => row is not JsonArray { Count: CHUNK }))
      {
         throw new ManifestError(message);
      }

      T[] values = new T[CHUNK_CELLS];

      for (int i = 0; i < CHUNK_CELLS; i++)
      {
         (int x, int y) = (i % CHUNK, i / CHUNK);
         values[i] = convert(((JsonArray)rows[y]!)[x], $"{at} cell {x},{y}");
      }

      return values;
   }

   /// <summary>An attribute cell with the map's behavior number replaced by the world's.</summary>
   private uint attribute(object? value, string at)
   {
      if (value is null)
      {
         return CompiledMap.UNPAINTED;
      }

      long cell = Manifests.integer(value, 0, (int)AttributeCell.CELL_BITS, at);
      int behavior = (int)AttributeCell.get(cell, AttributeField.Behavior);
      return behavior < behaviors.Count
         ? (uint)AttributeCell.with(cell, AttributeField.Behavior, behaviors[behavior])
         : throw new ManifestError(
            $"{at}: behavior index {behavior} is past the map's behaviors ({behaviors.Count})");
   }

   private ushort[] tile_grid(object? value, string at)
   {
      return value is null
         ? filled(CompiledMap.NO_METATILE)
         : grid_values(value, metatile, at, $"{at}: needs {CHUNK} rows of {CHUNK} dictionary indices or null");
   }

   private ushort metatile(object? value, string at)
   {
      string note = dictionary.Count > 0 ? "" : " (the map has no metatiles)";
      return value is null ? CompiledMap.NO_METATILE
                           : (ushort)Manifests.integer(value, 0, dictionary.Count - 1, at + note);
   }

   private CellArea chunk_grid(List<CompiledChunk> chunks)
   {
      CellArea span = CellArea.between(new Cell(chunks.Min(c => c.at.x), chunks.Min(c => c.at.y)),
                                       new Cell(chunks.Max(c => c.at.x), chunks.Max(c => c.at.y)));
      return span.w * span.h <= MAX_CHUNK_POSITIONS ? span : throw new ManifestError(
         $"{where}: chunks span {span.w}x{span.h}; at most {MAX_CHUNK_POSITIONS} chunk positions (64x64)");
   }

   private (CellArea area, List<ushort[]> patterns) read_border()
   {
      string at = $"{where} border";
      JsonObject border = Manifests.check_keys(map.get("border", new JsonObject()), border_keys, at);
      (int w, int h) = read_pair(border, "size", 1, at, _ => (1, MAX_BORDER_SIZE));

      if (border.get("layers", new JsonArray()) is not JsonArray listed || listed.Count > layers.Count)
      {
         throw new ManifestError($"{at}: layers holds one pattern per tile layer ({layers.Count})");
      }

      List<ushort[]> patterns = [];

      for (int k = 0; k < layers.Count; k++)
      {
         object? cells = k < listed.Count ? listed[k] : JsonArray.repeat(null, w * h);

         if (cells is not JsonArray pattern || pattern.Count != w * h)
         {
            throw new ManifestError($"{at} layer {k}: needs {w * h} dictionary indices or null");
         }

         patterns.Add(pattern.Select(v => v is null
                                        ? CompiledMap.NO_METATILE
                                        : (ushort)Manifests.integer(v, 0, dictionary.Count - 1, $"{at} layer {k}"))
                             .ToArray());
      }

      (int x, int y) = read_pair(border, "phase", 0, at, i => (0, (i == 0 ? w : h) - 1));
      return (new CellArea(x, y, w, h), patterns);
   }

   private static (int, int) read_pair(JsonObject from, string key, long missing, string at,
                                       Func<int, (int lowest, int highest)> range)
   {
      if (from.get(key, new JsonArray([missing, missing])) is not JsonArray { Count: >= 2 } values)
      {
         throw new ManifestError($"{at}: {key} must be two whole numbers");
      }

      int[] pair = Enumerable.Range(0, 2)
                             .Select(i => Manifests.integer(values[i], range(i).lowest, range(i).highest, at))
                             .ToArray();
      return (pair[0], pair[1]);
   }

   // -- the map's rules -------------------------------------------------------------------------------------------

   private bool read_flag(string key, bool missing)
   {
      return map.get(key, missing) as bool? ??
             throw new ManifestError($"{where}: {key} must be true or false");
   }

   private int read_tags()
   {
      List<string> known = rules.tags.ToList();
      JsonArray? listed = map.get("tags", new JsonArray()) as JsonArray;

      if (listed is null || listed.Any(t => t is not string tag || !known.Contains(tag)) ||
          listed.Distinct().Count() != listed.Count)
      {
         string offered = known.Count > 0 ? string.Join(", ", known) : "none declared";
         throw new ManifestError($"{where}: tags lists the world's map_tags ({offered}), each once");
      }

      return listed.OfType<string>().Sum(tag => 1 << known.IndexOf(tag));
   }

   private void check_kind()
   {
      if (map.get("kind") is object kind && (kind is not string named || !rules.kinds.Contains(named)))
      {
         string offered = rules.kinds.Count > 0 ? string.Join(", ", rules.kinds) : "none declared";
         throw new ManifestError(
            $"{where}: kind {JsonText.repr(kind)} is not one of the world's map_kinds ({offered})");
      }
   }

   private int[] read_object_view()
   {
      if (map.get("object_view") is not object raw)
      {
         return new int[VIEW_SIDES];
      }

      if (raw is not JsonArray { Count: VIEW_SIDES } listed)
      {
         throw new ManifestError($"{where}: object_view must be [left, right, up, down]");
      }

      int[] sides = listed.Select(n => Manifests.integer(n, 0, MAX_VIEW_CELLS, $"{where} object_view")).ToArray();
      return sides.Any(n => n > 0) ? sides : throw new ManifestError(
         $"{where}: object_view needs a cell on some side (leave it out to spawn every object)");
   }

   // -- override sets ---------------------------------------------------------------------------------------------

   private List<OverrideSet> read_override_sets(HashSet<Cell> chunk_positions)
   {
      if (map.get("override_sets", new JsonArray()) is not JsonArray { Count: <= MAX_OVERRIDE_SETS } listed)
      {
         throw new ManifestError($"{where}: override_sets lists up to {MAX_OVERRIDE_SETS} sets");
      }

      List<OverrideSet> sets = [];

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where} override set {i}";
         JsonObject given = Manifests.check_keys(listed[i], override_set_keys, at);

         if (given.text("name") is not string set_name || !is_identifier(set_name) ||
             sets.Any(other => other.name == set_name))
         {
            throw new ManifestError($"{at}: needs a unique name (letters, digits, '_')");
         }

         (string persist, string? persist_name, int value) = read_persist(given, $"{at} persist");

         if (given.array("cells") is not { Count: > 0 } cells)
         {
            throw new ManifestError($"{at}: cells lists the cells it changes");
         }

         List<OverrideCell> changes = [];

         for (int k = 0; k < cells.Count; k++)
         {
            OverrideCell change = read_override_cell(cells[k], chunk_positions, $"{at} cell {k}");

            if (changes.Any(other => other.cell == change.cell && other.layer == change.layer))
            {
               throw new ManifestError($"{at} cell {k}: the set changes {change.cell.x},{change.cell.y} layer " +
                                       $"{change.layer} twice");
            }

            changes.Add(change);
         }

         sets.Add(new OverrideSet(set_name, persist, persist_name, value, changes));
      }

      return sets;
   }

   private static bool is_identifier(string text)
   {
      return text.Length > 0 && !char.IsDigit(text[0]) && text.All(c => char.IsLetterOrDigit(c) || c == '_');
   }

   private static (string persist, string? name, int value) read_persist(JsonObject set, string at)
   {
      if (!set.ContainsKey("persist"))
      {
         return ("map", null, 0);
      }

      JsonObject given = Manifests.check_keys(set.get("persist"), persist_keys, at);
      bool is_flag = given.ContainsKey("flag");
      bool is_var = given.ContainsKey("var");

      if (is_flag == is_var || given.ContainsKey("value") != is_var)
      {
         throw new ManifestError($"{at}: needs a flag, or a var and a value");
      }

      if (is_flag)
      {
         return ("flag", Manifests.text(given, "flag", null, at), 0);
      }

      int value = Manifests.integer(given.get("value"), MIN_COORDINATE, MAX_COORDINATE, $"{at} value");
      return value != 0 ? ("var", Manifests.text(given, "var", null, at), value) : throw new ManifestError(
         $"{at}: the value must not be 0 (clearing the set writes 0)");
   }

   private OverrideCell read_override_cell(object? value, HashSet<Cell> chunk_positions, string at)
   {
      JsonObject given = Manifests.check_keys(value, override_cell_keys, at);

      if (given.array("cell") is not { Count: 2 } position)
      {
         throw new ManifestError($"{at}: cell must be [x, y]");
      }

      Cell cell = new(Manifests.integer(position[0], MIN_COORDINATE, MAX_COORDINATE, at),
                      Manifests.integer(position[1], MIN_COORDINATE, MAX_COORDINATE, at));

      if (!chunk_positions.Contains(MapCells.chunk_of(cell)))
      {
         throw new ManifestError($"{at}: {cell.x},{cell.y} is outside the map's chunks");
      }

      string layer_note = layers.Count > 0 ? $"(the map has {layers.Count} layers)" : "(the map has no layers)";
      int layer = Manifests.integer(given.get("layer", layers.Count > 0 ? 0L : null), 0, layers.Count - 1,
                                    $"{at} layer {layer_note}");

      if (given.ContainsKey("metatile") == given.ContainsKey("entries"))
      {
         throw new ManifestError($"{at}: needs a metatile (or null) or four entries");
      }

      if (given.ContainsKey("entries"))
      {
         return given.array("entries") is { Count: METATILE_TILES } entries
            ? new OverrideCell(cell, layer, entries.Select(e => Manifests.integer(e, 0, MAX_ENTRY, $"{at} entries"))
                                                   .ToList(), 0)
            : throw new ManifestError($"{at}: entries are {METATILE_TILES} map entries");
      }

      object? metatile = given.get("metatile");
      int index = metatile is string wanted ? dictionary.IndexOf(wanted) : -1;

      if (metatile is not null && index < 0)
      {
         throw new ManifestError($"{at}: metatile {JsonText.repr(metatile)} is not in the map's metatiles");
      }

      return new OverrideCell(cell, layer, null, metatile is null ? CompiledMap.NO_METATILE : index);
   }
}
