using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Scripts;

/// <summary>A point the player can fly to.</summary>
internal sealed record FlightPoint(string name, string label, string map, int x, int y, int facing);

/// <summary>What scripts name of a game's world, and what of the scripts its maps use.</summary>
internal sealed class ScriptWorld
{
   private const int MAX_OBJECT_KINDS = byte.MaxValue - 1;
   private const int MAX_MAP_TAGS = 16;
   private const int MAX_FLIGHT_POINTS = 32;
   private const int MAX_FLIGHT_LABEL = 16;
   private const int DEFAULT_DARKNESS = 4;
   private const int MAX_BRIGHTNESS = 16;

   private readonly JsonObject world;
   private readonly List<JsonObject> manifests = [];

   private ScriptWorld(JsonObject world, string path)
   {
      this.world = world;
      map_names = (world.child("maps") ?? []).Keys.ToList();
      vehicles = (world.get("vehicle_classes", new JsonArray { "foot" }) as JsonArray ?? [])
         .Select(entry => shown(entry is JsonObject kind ? kind.get("name") : entry)).ToList();
      string folder = Path.GetDirectoryName(path) ?? "";
      List<string> read = [];

      foreach (object? relative in (world.child("maps") ?? []).Values)
      {
         string file = ManifestFiles.join(folder, shown(relative));

         try
         {
            object? map = ManifestFiles.json(file);
            read.Add(file);

            if (map is JsonObject found)
            {
               manifests.Add(found);
            }
         }
         catch (UnreadableFile)
         {
            // The world's own checks name a map that cannot be read.
         }
      }

      files = read;
      uses = found_uses();
   }

   /// <summary>The map files read.</summary>
   public IReadOnlyList<string> files { get; }

   /// <summary>The maps' names, by the engine's numbers.</summary>
   public IReadOnlyList<string> map_names { get; }

   /// <summary>The vehicle classes' names.</summary>
   public IReadOnlyList<string> vehicles { get; }

   /// <summary>The flags and variables the maps' events and objects use.</summary>
   public IReadOnlySet<(string kind, string name)> uses { get; }

   /// <summary>What field statements name, or null when the world breaks a rule (<see cref="check"/>).</summary>
   public ScriptField? field { get; private set; }

   /// <summary>Reads a world and its maps.</summary>
   /// <exception cref="UnreadableFile">The world cannot be read.</exception>
   public static ScriptWorld load(string path)
   {
      return new ScriptWorld(ManifestFiles.json(path) as JsonObject ?? [], path);
   }

   /// <summary>Reads the parts with rules of their own.</summary>
   /// <param name="name">The world's file name.</param>
   /// <exception cref="ScriptError">One breaks a rule.</exception>
   public void check(string name)
   {
      try
      {
         List<string> behaviors = world.ContainsKey("behaviors")
            ? (world.array("behaviors") ?? []).objects().Select(entry => shown(entry.get("name"))).ToList()
            : ["normal"];
         IReadOnlyList<string> kinds = MapCompiler.name_list(world, "object_kinds", MAX_OBJECT_KINDS);
         IReadOnlyList<string> tags = MapCompiler.name_list(world, "map_tags", MAX_MAP_TAGS);
         List<FlightPoint> points = flight_points();
         int darkest = darkness_levels();
         List<JsonObject> sets = manifests.SelectMany(map => (map.array("override_sets") ?? []).objects()).ToList();
         List<JsonObject> rules = tree_rules();
         field = new ScriptField
         {
            behaviors = behaviors, object_kinds = kinds, map_tags = tags, flight_points = points, maps = map_names,
            darkest = darkest, places = plot_names("places", "name"), crops = plot_names("crops", "id"),
            levels = tree_names(), override_sets = sets.Select(set => shown(set.get("name"))).ToList(),
            persistent = sets.SelectMany(persistent_of).ToList(),
            has_escape = manifests.Concat(rules).Any(map => map.get("escape_point") is true),
            is_dark = manifests.Concat(rules).Any(map => map.integer("darkness", 0) > 0),
         };
      }
      catch (ManifestError e)
      {
         throw new ScriptError($"{name}: {e.Message}");
      }
   }

   private static string shown(object? value) => value as string ?? JsonText.repr(value);

   private static IEnumerable<(string, string)> persistent_of(JsonObject set)
   {
      return new[] { "flag", "var" }.Where(kind => set.child("persist")?.ContainsKey(kind) == true)
                                    .Select(kind => (kind, shown(set.child("persist")!.get(kind))));
   }

   private List<string> plot_names(string list, string key)
   {
      return (world.child("plots")?.array(list) ?? []).objects().Select(entry => shown(entry.get(key))).ToList();
   }

   private int darkness_levels()
   {
      if (!world.ContainsKey("darkness_levels"))
      {
         return DEFAULT_DARKNESS;
      }

      if (world.array("darkness_levels") is not { Count: <= ScriptLanguage.MAX_DARKNESS } levels)
      {
         throw new ManifestError($"world: darkness_levels must be a list of at most {ScriptLanguage.MAX_DARKNESS} " +
                                 "levels");
      }

      foreach ((int i, object? given) in levels.Index())
      {
         string at = $"world darkness level {i + 1}";
         JsonObject level = Manifests.check_keys(given, new HashSet<string> { "lit", "brightness" }, at);
         Manifests.integer(level.get("lit"), 0, byte.MaxValue, $"{at} lit");
         Manifests.integer(level.get("brightness"), 0, MAX_BRIGHTNESS, $"{at} brightness");
      }

      return levels.Count;
   }

   private List<FlightPoint> flight_points()
   {
      if (world.get("flight_points", new JsonArray()) is not JsonArray { Count: <= MAX_FLIGHT_POINTS } given)
      {
         throw new ManifestError($"world: flight_points must be a list of at most {MAX_FLIGHT_POINTS}");
      }

      List<FlightPoint> found = [];

      foreach ((int i, object? entry) in given.Index())
      {
         string at = $"world flight point {i}";
         JsonObject point = Manifests.check_keys(
            entry, new HashSet<string> { "name", "label", "map", "x", "y", "facing" }, at);

         if (point.text("name") is not string name || !PythonText.is_identifier(name) ||
             found.Any(other => other.name == name))
         {
            throw new ManifestError($"{at}: needs a name of its own (an identifier)");
         }

         if (point.get("label", name) is not string { Length: > 0 } label ||
             BattleManifest.characters(label) > MAX_FLIGHT_LABEL)
         {
            throw new ManifestError($"{at} ({name}): label: 1 to {MAX_FLIGHT_LABEL} letters");
         }

         if (point.text("map") is not string map || !map_names.Contains(map))
         {
            throw new ManifestError($"{at} ({name}): unknown map {JsonText.repr(point.get("map"))}");
         }

         int facing = ScriptVmTable.index_of(ScriptLanguage.DIRECTIONS, point.get("facing", "down") as string);

         if (facing < 0)
         {
            throw new ManifestError($"{at} ({name}): facing must be one of " +
                                    string.Join(", ", ScriptLanguage.DIRECTIONS));
         }

         found.Add(new FlightPoint(
                      name, label, map, Manifests.integer(point.get("x"), short.MinValue, short.MaxValue, $"{at} x"),
                      Manifests.integer(point.get("y"), short.MinValue, short.MaxValue, $"{at} y"), facing));
      }

      return found;
   }

   private Dictionary<string, List<JsonObject>> tree_levels()
   {
      List<JsonObject> worlds = objects_in(world, "worlds");
      List<JsonObject> regions = worlds.SelectMany(level => objects_in(level, "regions")).ToList();
      return new Dictionary<string, List<JsonObject>>
      {
         ["world"] = worlds, ["region"] = regions,
         ["subregion"] = regions.SelectMany(level => objects_in(level, "subregions")).ToList(),
      };
   }

   private static List<JsonObject> objects_in(JsonObject from, string key) =>
      (from.array(key) ?? []).objects().ToList();

   private Dictionary<string, IReadOnlyDictionary<string, int>> tree_names()
   {
      Dictionary<string, IReadOnlyDictionary<string, int>> found = [];

      foreach ((string kind, List<JsonObject> levels) in tree_levels())
      {
         OrderedDictionary<string, int> names = [];

         foreach (JsonObject level in levels)
         {
            names.TryAdd(shown(level.get("name")), names.Count);
         }

         found[kind] = names;
      }

      return found;
   }

   private List<JsonObject> tree_rules()
   {
      return tree_levels().Values.SelectMany(levels => levels)
                          .Select(level => level.child("rules")?.child("field") ?? []).ToList();
   }

   private HashSet<(string kind, string name)> found_uses()
   {
      HashSet<(string kind, string name)> found = [];

      foreach (JsonObject map in manifests)
      {
         JsonObject events = map.child("events") ?? [];
         List<JsonObject> readers = [.. objects_in(events, "triggers"), .. objects_in(events, "signs")];

         foreach (JsonObject thing in objects_in(map, "objects"))
         {
            readers.Add(thing);
            readers.AddRange(objects_in(thing, "pages").Select(page => page.child("when")).OfType<JsonObject>());

            if (thing.child("spotter")?.text("until") is string until)
            {
               found.Add(("flag", until));
            }

            foreach (string step in thing.child("route")?.array("steps")?.OfType<string>() ?? [])
            {
               if (RouteCompiler.words(step) is ["set" or "clear", string flag])
               {
                  found.Add(("flag", flag));
               }
            }
         }

         foreach ((string kind, string? name) in readers.SelectMany(
                     reader => new[] { ("flag", reader.text("flag")), ("var", reader.text("var")) }))
         {
            if (name is not null)
            {
               found.Add((kind, name));
            }
         }
      }

      return found;
   }
}

/// <summary>What field statements name of a world.</summary>
internal sealed record ScriptField
{
   /// <summary>The cell behaviors.</summary>
   public IReadOnlyList<string> behaviors { get; init; } = [];

   /// <summary>The kinds of objects.</summary>
   public IReadOnlyList<string> object_kinds { get; init; } = [];

   /// <summary>The map tags.</summary>
   public IReadOnlyList<string> map_tags { get; init; } = [];

   /// <summary>The points the player can fly to.</summary>
   public IReadOnlyList<FlightPoint> flight_points { get; init; } = [];

   /// <summary>The maps, by the engine's numbers.</summary>
   public IReadOnlyList<string> maps { get; init; } = [];

   /// <summary>The number of the darkest level.</summary>
   public int darkest { get; init; }

   /// <summary>The plots.</summary>
   public IReadOnlyList<string> places { get; init; } = [];

   /// <summary>The crops.</summary>
   public IReadOnlyList<string> crops { get; init; } = [];

   /// <summary>The names in the worlds tree and their numbers, by level.</summary>
   public IReadOnlyDictionary<string, IReadOnlyDictionary<string, int>> levels { get; init; } =
      new Dictionary<string, IReadOnlyDictionary<string, int>>();

   /// <summary>The override sets of all maps.</summary>
   public IReadOnlyList<string> override_sets { get; init; } = [];

   /// <summary>The flags and variables override sets are kept in.</summary>
   public IReadOnlyList<(string kind, string name)> persistent { get; init; } = [];

   /// <summary>Whether a map records an escape point.</summary>
   public bool has_escape { get; init; }

   /// <summary>Whether a map is dark.</summary>
   public bool is_dark { get; init; }
}
