using System.Collections.Frozen;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using Jade.Core.Worlds;

namespace Jade.Core.Compilers.Overworld;

/// <summary>How to compile a world.</summary>
public sealed record WorldOptions
{
   /// <summary>Manifests by full path that replace their file: the open documents.</summary>
   public IReadOnlyDictionary<string, JsonObject>? open { get; init; }

   /// <summary>The maps to compile, or null for all.</summary>
   public IReadOnlyCollection<string>? only_maps { get; init; }

   /// <summary>The scripts manifest the game names, or null.</summary>
   public string? scripts { get; init; }

   /// <summary>The game's code page.</summary>
   public CodePage codepage { get; init; } = CodePage.DEFAULT;

   /// <summary>Compiles a tileset by name, path and manifest; one that keeps its results saves time.</summary>
   public Func<string, string, JsonObject, Tileset> tileset { get; init; } =
      (name, path, source) => TilesetCompiler.compile(name, path, source);
}

/// <summary>Where a new game starts.</summary>
/// <param name="map">The map's number.</param>
/// <param name="cell">The cell.</param>
/// <param name="facing">The direction looked at.</param>
public sealed record WorldStart(int map, Cell cell, int facing);

/// <summary>A world with everything in it compiled: what the engine loads, before it is written as C++.</summary>
public sealed class CompiledWorld
{
   /// <summary>Vehicle classes.</summary>
   public required IReadOnlyList<VehicleClass> vehicles { get; init; }

   /// <summary>Behaviors.</summary>
   public required IReadOnlyList<BehaviorRule> behaviors { get; init; }

   /// <summary>Elevations.</summary>
   public required IReadOnlyList<ElevationLevel> elevations { get; init; }

   /// <summary>Darkness levels.</summary>
   public required IReadOnlyList<DarknessLevel> darkness { get; init; }

   /// <summary>Tilesets.</summary>
   public required IReadOnlyDictionary<string, Tileset> tilesets { get; init; }

   /// <summary>The maps compiled.</summary>
   public required IReadOnlyList<CompiledMap> maps { get; init; }

   /// <summary>Every map of the world.</summary>
   public required IReadOnlyList<string> map_names { get; init; }

   /// <summary>Where a new game starts.</summary>
   public required WorldStart start { get; init; }

   /// <summary>Flight points.</summary>
   public required IReadOnlyList<FlightPoint> flight_points { get; init; }

   /// <summary>Encounters.</summary>
   public required CompiledEncounters encounters { get; init; }

   /// <summary>The scripts' names.</summary>
   public required ScriptNames names { get; init; }

   /// <summary>Events of each map.</summary>
   public required IReadOnlyDictionary<string, MapEvents> events { get; init; }

   /// <summary>Step hooks.</summary>
   public required IReadOnlyList<StepHook> step_hooks { get; init; }

   /// <summary>Objects of each map.</summary>
   public required IReadOnlyDictionary<string, MapObjects> objects { get; init; }

   /// <summary>Locations.</summary>
   public required CompiledLocations locations { get; init; }

   /// <summary>The draw order, or null for the engine's own.</summary>
   public required DrawOrderRule? draw_order { get; init; }

   /// <summary>Doors of each map.</summary>
   public required IReadOnlyDictionary<string, IReadOnlyList<DoorBinding>> doors { get; init; }

   /// <summary>Interactions.</summary>
   public required IReadOnlyList<Interaction> interactions { get; init; }

   /// <summary>The rule for trainers that spot the player, or null.</summary>
   public required SpotterRule? spotters { get; init; }

   /// <summary>The clock, or null.</summary>
   public required ClockRule? clock { get; init; }

   /// <summary>The plots, or null.</summary>
   public required CompiledPlots? plots { get; init; }

   /// <summary>Override sets.</summary>
   public required IReadOnlyList<ResolvedOverrides> override_sets { get; init; }

   /// <summary>Fade rules.</summary>
   public required IReadOnlyList<FadeRule> fade_rules { get; init; }

   /// <summary>The worlds tree, or null.</summary>
   public required WorldTree? tree { get; init; }

   /// <summary>Per map its rule modules, as bits; empty without a tree.</summary>
   public required IReadOnlyList<uint> modules { get; init; }

   /// <summary>Per map its flight menu, or null.</summary>
   public required IReadOnlyDictionary<string, int>? flight_menus { get; init; }

   /// <summary>The fade rules of maps with their own.</summary>
   public required IReadOnlyDictionary<string, IReadOnlyList<FadeRule>> map_fades { get; init; }

   /// <summary>The manifests read.</summary>
   public required IReadOnlyList<string> files { get; init; }
}

/// <summary>Compiles a whole world, and so checks it as the game's build does.</summary>
public sealed class WorldCompiler
{
   /// <summary>The keys of a world.</summary>
   internal static readonly FrozenSet<string> world_keys =
   [
      "schema", "id", "vehicle_classes", "behaviors", "elevations", "elevation_priority", "tilesets", "maps", "start",
      "map_groups", "battle", "encounter_methods", "encounter_conditions", "encounter_tables", "scripts", "step_hooks",
      "transition", "banner_styles", "locations", "object_kinds", "map_tags", "flight_points", "darkness_levels",
      "draw_order", "doors", "interactions", "spotters", "clock", "plots", "map_kinds", "fade_rules", "worlds",
      "advanced",
   ];

   private static readonly FrozenSet<string> start_keys = ["map", "x", "y", "facing"];

   private readonly WorldOptions options;
   private readonly WorldFiles as_read;
   private readonly WorldFiles files;
   private readonly string path;
   private readonly string folder;
   private readonly JsonObject world;
   private readonly OrderedDictionary<string, string> map_paths;

   private WorldCompiler(string path, WorldOptions options)
   {
      this.options = options;
      this.path = PathText.real(path);
      folder = Path.GetDirectoryName(this.path)!;
      as_read = new WorldFiles(options.open);
      files = new WorldFiles(options.open);
      object? read = files.load(this.path, "world");
      (read as JsonObject)?.Remove("ext");
      world = Rules.keys(read, world_keys, "world");

      if (world.text("schema") != MapFormat.WORLD_SCHEMA)
      {
         throw new ManifestError($"world: schema must be '{MapFormat.WORLD_SCHEMA}'");
      }

      DisplayNames.check_settings(world);
      map_paths = listed("maps");
   }

   /// <summary>Compiles a world.</summary>
   /// <param name="path">Its file.</param>
   /// <param name="options">What to read and compile.</param>
   /// <exception cref="ManifestError">Something breaks a rule.</exception>
   public static CompiledWorld compile(string path, WorldOptions? options = null)
   {
      return new WorldCompiler(path, options ?? new WorldOptions()).run();
   }

   /// <summary>The scripts manifest a world and its game name, or null.</summary>
   /// <param name="world">The world.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="given">The file the game names, or null.</param>
   /// <exception cref="ManifestError">The two differ, or the world's is no relative path.</exception>
   public static string? scripts_manifest(JsonObject world, string folder, string? given)
   {
      object? scripts = world.get("scripts");

      if (scripts is not null && (scripts is not string text || Manifests.is_absolute(text)))
      {
         throw new ManifestError("world: scripts names the scripts manifest by a relative path");
      }

      string? target = scripts is string { Length: > 0 } relative ? WorldFiles.resolve(folder, relative) : null;

      if (given is null)
      {
         return target;
      }

      string real = PathText.real(given);
      return target is null || target == real ? real : throw new ManifestError(
         $"world: scripts names {scripts}, but the game's project.json names {Path.GetFileName(given)} in another " +
         "folder; they must be the same file");
   }

   private CompiledWorld run()
   {
      List<string> map_names = map_paths.Keys.ToList();
      WorldTree? tree = WorldTree.load(world, map_names);
      List<uint> modules = [];
      OrderedDictionary<string, int>? flight_menus = null;
      IReadOnlyDictionary<string, IReadOnlyList<FadeRule>> map_fades =
         new OrderedDictionary<string, IReadOnlyList<FadeRule>>();

      if (tree is not null)
      {
         OrderedDictionary<string, JsonObject> maps = read_maps(as_read);

         foreach ((string name, JsonObject map) in maps)
         {
            files.replace(map_paths[name], tree.resolved_map(name, map, map_paths[name], path));
         }

         modules = tree.module_masks(maps);
         flight_menus = tree.flight_menus(maps);
         map_fades = tree.map_fades(maps);
      }

      List<VehicleClass> vehicles = WorldSettings.vehicle_classes(world);
      List<string> classes = vehicles.Select(v => v.name).ToList();
      List<BehaviorRule> behaviors = WorldSettings.behaviors(world, vehicles);
      List<string> behavior_names = behaviors.Select(b => b.name).ToList();
      List<ElevationLevel> elevations = WorldSettings.elevations(world);
      IReadOnlyList<DarknessLevel> darkness = WorldSettings.darkness_levels(world);
      OrderedDictionary<string, Tileset> tilesets = compile_tilesets();
      List<CompiledMap> compiled = compile_maps(tilesets, new WorldRules(behavior_names, WorldSettings.map_tags(world),
                                                                         darkness.Count,
                                                                         WorldSettings.map_kinds(world)));
      WorldSettings.check_map_groups(world.get("map_groups", new JsonArray()), map_names);
      WorldStart start = read_start();
      List<FlightPoint> flight_points = WorldSettings.flight_points(world, map_names);
      List<string> kinds = WorldSettings.object_kinds(world);
      CompiledEncounters encounters = EncounterCompiler.compile(world, folder, classes, map_paths, files,
                                                                options.only_maps);
      OrderedDictionary<string, JsonObject> sources = read_maps(files);
      string? scripts = scripts_manifest(world, folder, options.scripts);
      ScriptNames names = scripts is null ? ScriptNames.none : ScriptNames.read(scripts, options.codepage).required;
      Dictionary<string, MapGround> grounds = sources.ToDictionary(m => m.Key, m => MapGround.of(m.Value));
      OrderedDictionary<string, MapEvents> events = EventCompiler.compile(sources, names, grounds);
      List<StepHook> hooks = EventCompiler.step_hooks(world.get("step_hooks"));
      OrderedDictionary<string, MapObjects> objects = ObjectCompiler.compile(sources, names, grounds, kinds, classes);
      EventCompiler.check_ids(map_names, objects);
      CompiledLocations locations = LocationCompiler.compile(world, folder, sources, options.codepage,
                                                             FieldTexts.load(scripts, options.codepage));

      return new CompiledWorld
      {
         vehicles = vehicles, behaviors = behaviors, elevations = elevations, darkness = darkness, tilesets = tilesets,
         maps = compiled, map_names = map_names, start = start, flight_points = flight_points, encounters = encounters,
         names = names, events = events, step_hooks = hooks, objects = objects, locations = locations,
         draw_order = WorldSettings.draw_order(world), doors = WorldLinks.doors(world, compiled, events),
         interactions = WorldLinks.interactions(world, behavior_names, classes, names),
         spotters = WorldLinks.spotters(world, names), clock = WorldLinks.clock(world),
         plots = PlotCompiler.compile(world, compiled.Select(m => m.name).ToList(), map_names, objects, read_items),
         override_sets = WorldLinks.overrides(compiled, names), fade_rules = FadeRule.read(world), tree = tree,
         modules = modules, flight_menus = flight_menus, map_fades = map_fades, files = files.read,
      };
   }

   private OrderedDictionary<string, string> listed(string kind)
   {
      OrderedDictionary<string, string> paths = [];

      if (!Rules.is_set(world.get(kind)))
      {
         return paths;
      }

      foreach ((string name, object? relative) in world.child(kind) ??
                                                  throw new ManifestError($"world: {kind} must be an object"))
      {
         paths[name] = relative is string text ? WorldFiles.resolve(folder, text) : throw new ManifestError(
            $"world: {kind} {JsonText.repr(name)} must name a file");
      }

      return paths;
   }

   private OrderedDictionary<string, JsonObject> read_maps(WorldFiles from)
   {
      OrderedDictionary<string, JsonObject> maps = [];

      foreach ((string name, string file) in map_paths)
      {
         string where = $"map {JsonText.repr(name)}";
         maps[name] = from.load(file, where) as JsonObject ?? throw new ManifestError($"{where}: expected an object");
      }

      return maps;
   }

   private OrderedDictionary<string, Tileset> compile_tilesets()
   {
      IReadOnlySet<string>? wanted = used_tilesets();
      OrderedDictionary<string, Tileset> tilesets = [];

      foreach ((string name, string file) in listed("tilesets").Where(t => wanted?.Contains(t.Key) != false))
      {
         string where = $"tileset {JsonText.repr(name)}";
         tilesets[name] = options.tileset(name, file, files.load(file, where) as JsonObject ??
                                                      throw new ManifestError($"{where}: expected an object"));
      }

      return tilesets;
   }

   /// <summary>The tilesets the wanted maps list, or null for all: a map without a list may use any.</summary>
   private HashSet<string>? used_tilesets()
   {
      if (options.only_maps is null)
      {
         return null;
      }

      HashSet<string> used = [];

      foreach (string name in options.only_maps.Where(map_paths.ContainsKey))
      {
         try
         {
            if ((files.load(map_paths[name], $"map {JsonText.repr(name)}") as JsonObject)?.array("tilesets") is not
                JsonArray named)
            {
               return null;
            }

            used.UnionWith(named.Select(Rules.text_of));
         }
         catch (ManifestError)
         {
            return null;
         }
      }

      return used;
   }

   private List<CompiledMap> compile_maps(IReadOnlyDictionary<string, Tileset> tilesets, WorldRules rules)
   {
      List<CompiledMap> maps = [];

      foreach ((string name, string file) in map_paths.Where(m => options.only_maps?.Contains(m.Key) != false))
      {
         string where = $"map {JsonText.repr(name)}";
         JsonObject source = files.load(file, where) as JsonObject ??
                             throw new ManifestError($"{where}: expected an object");
         maps.Add(MapCompiler.compile(name, source, tilesets, rules));
      }

      if (maps.Count == 0)
      {
         throw new ManifestError("world: needs at least one map");
      }

      return maps.DistinctBy(m => m.key).Count() == maps.Count ? maps : throw new ManifestError(
         "world: two map names give the same key");
   }

   private WorldStart read_start()
   {
      const string WHERE = "world start";
      JsonObject start = Rules.keys(world.get("start"), start_keys, WHERE);
      int map = map_paths.Keys.ToList().position(start.get("map"));

      if (map < 0)
      {
         throw new ManifestError($"{WHERE}: unknown map {JsonText.repr(start.get("map"))}");
      }

      int facing = Rules.DIRECTIONS.position(start.get("facing", Rules.DIRECTIONS[0]));
      return facing < 0
         ? throw new ManifestError($"{WHERE}: facing must be one of {string.Join(", ", Rules.DIRECTIONS)}")
         : new WorldStart(map, new Cell(Manifests.integer(start.get("x"), Rules.MIN_COORDINATE, Rules.MAX_COORDINATE,
                                                          $"{WHERE} x"),
                                        Manifests.integer(start.get("y"), Rules.MIN_COORDINATE, Rules.MAX_COORDINATE,
                                                          $"{WHERE} y")), facing);
   }

   private IReadOnlyList<string>? read_items()
   {
      return world.text("battle") is string relative
         ? BattleNames.load(WorldFiles.resolve(folder, relative), files).items
         : null;
   }
}
