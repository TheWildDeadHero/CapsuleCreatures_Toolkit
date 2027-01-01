using System.Collections.Frozen;
using System.Numerics;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Compilers.Overworld;

/// <summary>How the player moves in a vehicle class; class 0 is on foot.</summary>
/// <param name="name">Its name.</param>
/// <param name="walk">Pixels per frame when walking.</param>
/// <param name="run">Pixels per frame when running.</param>
/// <param name="can_run">Whether running is possible.</param>
/// <param name="first_animation">First animation of its set of four.</param>
/// <param name="passable">The behaviors it can enter, or null to follow the behaviors' own lists.</param>
/// <param name="dismount">Whether the player leaves it on a cell it can't enter.</param>
/// <param name="turn_frames">Frames a turn on the spot takes.</param>
/// <param name="bumps">Whether walking into something plays the bump.</param>
/// <param name="keeps_moving">Whether it goes on without a key held.</param>
public sealed record VehicleClass(string name, long walk, long run, bool can_run, int first_animation,
                                  IReadOnlyList<string>? passable, bool dismount, int turn_frames, bool bumps,
                                  bool keeps_moving);

/// <summary>What a cell's behavior does.</summary>
/// <param name="name">Its name.</param>
/// <param name="passable">A bit per vehicle class that can enter it.</param>
/// <param name="kind">Its movement: an index into <see cref="WorldSettings.BEHAVIOR_KINDS"/>.</param>
/// <param name="direction">The direction of a ledge or push.</param>
/// <param name="walls">A bit per side that can't be crossed.</param>
public sealed record BehaviorRule(string name, int passable, int kind, int direction, int walls);

/// <summary>A level of the world.</summary>
/// <param name="meets">A bit per level it meets.</param>
/// <param name="keeps">Whether a walker keeps the level it came from.</param>
/// <param name="priority">The sprites' draw priority.</param>
/// <param name="name">Its name.</param>
public sealed record ElevationLevel(int meets, bool keeps, int priority, string name);

/// <summary>A darkness level.</summary>
/// <param name="lit">Half the lit box's side, pixels.</param>
/// <param name="brightness">How dark the rest is.</param>
public sealed record DarknessLevel(int lit, int brightness);

/// <summary>A place the flight menu lists.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">What the menu shows.</param>
/// <param name="map">Its map.</param>
/// <param name="cell">Where the player lands.</param>
/// <param name="facing">The direction the player faces.</param>
public sealed record FlightPoint(string name, string label, string map, Cell cell, int facing);

/// <summary>Colors of a warp's fade between two kinds of map.</summary>
/// <param name="from">Kind of the map left: 1 for the first, or <see cref="ANY"/>.</param>
/// <param name="to">Kind of the map entered.</param>
/// <param name="white_out">Whether it fades out to white.</param>
/// <param name="white_in">Whether it fades in from white.</param>
/// <param name="text">The rule in words.</param>
public sealed record FadeRule(int from, int to, bool white_out, bool white_in, string text)
{
   /// <summary>"Any kind of map".</summary>
   public const int ANY = 0xFF;

   private const int MAX_RULES = 255;
   private const string WHITE = "white";
   private static readonly string[] colors = ["black", WHITE];
   private static readonly FrozenSet<string> rule_keys = ["from", "to", "out", "in"];

   /// <summary>Reads a world's fade rules.</summary>
   public static List<FadeRule> read(JsonObject world)
   {
      List<string> kinds = WorldSettings.map_kinds(world);

      if (world.get("fade_rules", new JsonArray()) is not JsonArray { Count: <= MAX_RULES } listed)
      {
         throw new ManifestError($"world: fade_rules must be a list of at most {MAX_RULES} rules");
      }

      return listed.Select((raw, i) => read(raw, kinds, $"world fade rule {i}")).ToList();
   }

   private static FadeRule read(object? raw, List<string> kinds, string where)
   {
      if (raw is not JsonObject rule || !rule.Keys.All(rule_keys.Contains))
      {
         throw new ManifestError($"{where}: an object with from, in, out, to");
      }

      int side(string key)
      {
         object? name = rule.get(key);
         return name is null ? ANY : kinds.holds(name) ? kinds.position(name) + 1 : throw new ManifestError(
            $"{where}: {key} {JsonText.repr(name)} is not one of the world's map_kinds");
      }

      bool is_white(string key)
      {
         object? color = rule.get(key, colors[0]);
         return colors.holds(color) ? color is WHITE : throw new ManifestError(
            $"{where}: {key} must be one of {string.Join(", ", colors)}");
      }

      return new FadeRule(side("from"), side("to"), is_white("out"), is_white("in"),
                          $"{Rules.text_of(rule.get("from", "any"))} -> {Rules.text_of(rule.get("to", "any"))}");
   }
}

/// <summary>The order sprites are drawn in: base per level plus a step per row of the screen.</summary>
/// <param name="elevation_base">Per level, its base.</param>
/// <param name="bias">Pixels added to the row's position.</param>
/// <param name="mask">Mask of the position.</param>
/// <param name="row_shift">Shift from pixels to rows.</param>
/// <param name="rows">Rows counted.</param>
/// <param name="row_step">Steps per row.</param>
/// <param name="add">Added at the end.</param>
public sealed record DrawOrderRule(IReadOnlyList<int> elevation_base, int bias, int mask, int row_shift, int rows,
                                   int row_step, int add);

/// <summary>The parts of a world that stand in its own file: classes, behaviors, levels and the like.</summary>
public static class WorldSettings
{
   /// <summary>Highest number of vehicle classes.</summary>
   public const int MAX_VEHICLE_CLASSES = 8;

   /// <summary>Levels of a world.</summary>
   public const int ELEVATIONS = 16;

   /// <summary>Highest number of behaviors.</summary>
   public const int MAX_BEHAVIORS = 256;

   /// <summary>Highest number of kinds of object.</summary>
   public const int MAX_OBJECT_KINDS = 254;

   /// <summary>Highest number of kinds of map.</summary>
   public const int MAX_MAP_KINDS = 254;

   /// <summary>Highest number of flight points.</summary>
   public const int MAX_FLIGHT_POINTS = 32;

   /// <summary>Letters of a flight point's label.</summary>
   public const int MAX_FLIGHT_LABEL = 16;

   /// <summary>Frames a turn may take.</summary>
   public const int MAX_TURN_FRAMES = 255;

   /// <summary>Highest first animation.</summary>
   public const int MAX_FIRST_ANIMATION = 255;

   /// <summary>Animations of a set: one per direction.</summary>
   public const int ANIMATION_SET = 4;

   /// <summary>Largest lit half side.</summary>
   public const int MAX_LIT_HALF = 255;

   /// <summary>Darkest brightness step.</summary>
   public const int MAX_BRIGHTNESS = 16;

   /// <summary>Sprite priority of a level that names none.</summary>
   public const int DEFAULT_SPRITE_PRIORITY = 2;

   private const int MAX_GROUP_DEPTH = 8;
   private const int MAX_BYTE = 255;
   private const int MAX_DRAW_WRAP = 256;

   /// <summary>Walking and running speeds, pixels per frame.</summary>
   public static readonly IReadOnlyList<long> SPEEDS = [1, 2, 4, 8];

   /// <summary>Movements a behavior can have.</summary>
   public static readonly IReadOnlyList<string> BEHAVIOR_KINDS = ["none", "slide", "ledge", "push", "counter"];

   private static readonly FrozenSet<string> vehicle_keys =
      ["name", "speeds", "can_run", "first_animation", "passable", "dismount", "turn_frames", "bumps", "keeps_moving"];
   private static readonly FrozenSet<string> speed_keys = ["walk", "run"];
   private static readonly FrozenSet<string> behavior_keys =
      ["name", "solid", "passable", "slide", "ledge", "push", "walls", "counter"];
   private static readonly FrozenSet<string> elevation_keys = ["name", "meets", "on_arrive", "priority"];
   private static readonly FrozenSet<string> darkness_keys = ["lit", "brightness"];
   private static readonly FrozenSet<string> flight_keys = ["name", "label", "map", "x", "y", "facing"];
   private static readonly FrozenSet<string> group_keys = ["name", "maps", "groups"];
   private static readonly FrozenSet<string> draw_keys =
      ["elevation_base", "bias", "row_pixels", "rows", "row_step", "add", "wrap"];

   private static readonly DarknessLevel[] default_darkness = [new(72, 6), new(56, 10), new(40, 13), new(24, 16)];

   /// <summary>A list of distinct names of the world.</summary>
   public static List<string> name_list(JsonObject world, string key, int most)
   {
      return world.get(key, new JsonArray()) is JsonArray listed && listed.Count <= most &&
             Rules.are_distinct_names(listed)
         ? listed.OfType<string>().ToList()
         : throw new ManifestError($"world: {key} must be a list of at most {most} distinct names");
   }

   /// <summary>The world's kinds of object.</summary>
   public static List<string> object_kinds(JsonObject world) => name_list(world, "object_kinds", MAX_OBJECT_KINDS);

   /// <summary>The world's kinds of map.</summary>
   public static List<string> map_kinds(JsonObject world) => name_list(world, "map_kinds", MAX_MAP_KINDS);

   /// <summary>The world's map tags.</summary>
   public static List<string> map_tags(JsonObject world) => name_list(world, "map_tags", MapFormat.MAX_MAP_TAGS);

   /// <summary>The names of the vehicle classes, unchecked (null for one without).</summary>
   public static List<object?> vehicle_names(JsonObject world)
   {
      return world.get("vehicle_classes", new JsonArray(["foot"])) is JsonArray listed
         ? listed.Select(c => c is JsonObject given ? given.get("name") : c).ToList()
         : [];
   }

   /// <summary>The vehicle classes.</summary>
   public static List<VehicleClass> vehicle_classes(JsonObject world)
   {
      JsonArray names = new(vehicle_names(world));

      if (names.Count is < 1 or > MAX_VEHICLE_CLASSES || !Rules.are_distinct_names(names))
      {
         throw new ManifestError("world: vehicle_classes needs 1-8 distinct names (class 0 is on foot)");
      }

      JsonArray raw = world.array("vehicle_classes") ?? new JsonArray(["foot"]);
      return names.OfType<string>().Select(
         (name, i) => vehicle_class(raw[i], name, i, $"world vehicle class {i} ({name})")).ToList();
   }

   private static VehicleClass vehicle_class(object? raw, string name, int index, string where)
   {
      JsonObject given = raw is string ? [] : Rules.keys(raw, vehicle_keys, where);
      JsonObject speeds = Rules.keys(given.get("speeds", new JsonObject()), speed_keys, $"{where} speeds");
      long walk = speed(speeds, "walk", 1, where);
      long run = speed(speeds, "run", 2, where);
      bool can_run = Rules.flag(given, "can_run", true, $"{where}: can_run must be true or false");
      int first = Manifests.integer(given.get("first_animation", 0L), 0, MAX_FIRST_ANIMATION,
                                    $"{where} first_animation");

      if (first % ANIMATION_SET != 0)
      {
         throw new ManifestError($"{where}: first_animation must be a multiple of {ANIMATION_SET} (sets go down, " +
                                 "up, left, right)");
      }

      object? passable = given.get("passable");

      if (passable is not null && (passable is not JsonArray listed || listed.Any(b => b is not string)))
      {
         throw new ManifestError($"{where}: passable lists behavior names");
      }

      if (given.get("dismount", false) is not bool dismount || (dismount && index == 0))
      {
         throw new ManifestError($"{where}: dismount must be true or false (and class 0, on foot, has nothing to " +
                                 "leave)");
      }

      int turn = Manifests.integer(given.get("turn_frames", 0L), 0, MAX_TURN_FRAMES, $"{where} turn_frames");
      bool bumps = Rules.flag(given, "bumps", false, $"{where}: bumps must be true or false");
      bool keeps_moving = Rules.flag(given, "keeps_moving", false, $"{where}: keeps_moving must be true or false");
      return new VehicleClass(name, walk, run, can_run, first, (passable as JsonArray)?.OfType<string>().ToList(),
                              dismount, turn, bumps, keeps_moving);
   }

   private static long speed(JsonObject speeds, string key, long missing, string where)
   {
      return speeds.get(key, missing) is long value && SPEEDS.Contains(value) ? value : throw new ManifestError(
         $"{where}: speeds {key} is pixels per frame, one of {string.Join(", ", SPEEDS)}");
   }

   /// <summary>The behaviors, with what the vehicle classes say about them.</summary>
   public static List<BehaviorRule> behaviors(JsonObject world, IReadOnlyList<VehicleClass> vehicles)
   {
      List<string> classes = vehicles.Select(v => v.name).ToList();
      object? raw = world.get("behaviors", new JsonArray([new JsonObject { ["name"] = MapFormat.DEFAULT_BEHAVIOR }]));

      if (raw is not JsonArray { Count: >= 1 and <= MAX_BEHAVIORS } listed)
      {
         throw new ManifestError("world: behaviors needs 1-256 entries");
      }

      List<BehaviorRule> found = [];

      for (int i = 0; i < listed.Count; i++)
      {
         found.Add(behavior(listed[i], i, classes, found));
      }

      for (int k = 0; k < vehicles.Count; k++)
      {
         if (vehicles[k].passable is not IReadOnlyList<string> enters)
         {
            continue;
         }

         if (enters.FirstOrDefault(n => found.All(b => b.name != n)) is string unknown)
         {
            throw new ManifestError($"world vehicle class {k} ({vehicles[k].name}): passable: unknown behavior " +
                                    JsonText.repr(unknown));
         }

         // The class's own list only takes cells away.
         found = found.Select(b => enters.Contains(b.name) ? b : b with { passable = b.passable & ~(1 << k) })
                      .ToList();
      }

      return found;
   }

   private static BehaviorRule behavior(object? raw, int index, List<string> classes, List<BehaviorRule> before)
   {
      string where = $"world behavior {index}";
      JsonObject given = Rules.keys(raw, behavior_keys, where);

      if (given.text("name") is not { Length: > 0 } name || before.Any(b => b.name == name))
      {
         throw new ManifestError($"{where}: needs a unique name");
      }

      if (index == 0 && name != MapFormat.DEFAULT_BEHAVIOR)
      {
         throw new ManifestError("world: behavior 0 must be \"normal\" (cells without a behavior use it)");
      }

      List<string> moves = BEHAVIOR_KINDS.Skip(1).Where(k => Rules.is_set(given.get(k))).ToList();

      if (moves.Count > 1)
      {
         throw new ManifestError($"{where}: slide, ledge, push and counter exclude each other");
      }

      if (given.get("passable", new JsonArray(classes)) is not JsonArray passable ||
          passable.Any(c => !classes.holds(c)))
      {
         throw new ManifestError($"{where}: passable lists vehicle classes ({string.Join(", ", classes)})");
      }

      int kind = 0;
      int direction = 0;

      if (moves is [string move])
      {
         kind = BEHAVIOR_KINDS.position(move);

         if (move is "ledge" or "push")
         {
            direction = Rules.DIRECTIONS.position(given[move]);

            if (direction < 0)
            {
               throw new ManifestError(
                  $"{where}: {move} needs a direction ({string.Join(", ", Rules.DIRECTIONS)})");
            }
         }
      }

      if (given.get("walls", new JsonArray()) is not JsonArray walls || walls.Any(s => !Rules.DIRECTIONS.holds(s)) ||
          walls.Distinct().Count() != walls.Count)
      {
         throw new ManifestError(
            $"{where}: walls lists directions ({string.Join(", ", Rules.DIRECTIONS)}), each once");
      }

      int mask = Rules.is_set(given.get("solid")) ? 0 : passable.Sum(c => 1 << classes.position(c));
      return new BehaviorRule(name, mask, kind, direction, walls.Sum(s => 1 << Rules.DIRECTIONS.position(s)));
   }

   /// <summary>The levels a world without its own has, as the manifest writes them.</summary>
   /// <param name="priorities">Per level its sprite priority, or null for the default.</param>
   public static JsonArray default_elevations(IReadOnlyList<int>? priorities = null)
   {
      return new JsonArray(Enumerable.Range(0, ELEVATIONS).Select(level =>
      {
         (string name, string meets, string arrive) = level switch
         {
            0 => ("any", "all", "take"),
            Rules.MAX_ELEVATION => ("bridge", "all", "keep"),
            _ => ($"level {level}", "same", "take"),
         };
         return new JsonObject
         {
            ["name"] = name, ["meets"] = meets, ["on_arrive"] = arrive,
            ["priority"] = (long)(priorities?[level] ?? DEFAULT_SPRITE_PRIORITY),
         };
      }));
   }

   /// <summary>The levels.</summary>
   public static List<ElevationLevel> elevations(JsonObject world)
   {
      object? raw = world.get("elevations");

      if (raw is null)
      {
         object? given = world.get("elevation_priority", JsonArray.repeat((long)DEFAULT_SPRITE_PRIORITY, ELEVATIONS));
         raw = given is JsonArray { Count: ELEVATIONS } priorities
            ? default_elevations(priorities.Select(p => Manifests.integer(p, 0, MapFormat.MAX_PRIORITY,
                                                                          "world elevation_priority")).ToList())
            : throw new ManifestError("world: elevation_priority needs 16 sprite priorities (0-3)");
      }
      else if (world.ContainsKey("elevation_priority"))
      {
         throw new ManifestError("world: elevations holds the sprite priorities; leave out elevation_priority");
      }

      if (raw is not JsonArray { Count: ELEVATIONS } listed)
      {
         throw new ManifestError($"world: elevations needs {ELEVATIONS} levels (a cell's 4 elevation bits)");
      }

      List<string> names = [];

      for (int i = 0; i < listed.Count; i++)
      {
         JsonObject level = Rules.keys(listed[i], elevation_keys, $"world elevation {i}");

         if (level.text("name") is not string name || name.Trim().Length == 0 || names.Contains(name) ||
             name is "all" or "same")
         {
            throw new ManifestError($"world elevation {i}: needs a unique name (not 'all' or 'same')");
         }

         names.Add(name);
      }

      return listed.OfType<JsonObject>().Select((level, i) => elevation(level, i, names)).ToList();
   }

   private static ElevationLevel elevation(JsonObject level, int index, List<string> names)
   {
      string where = $"world elevation {index} ({names[index]})";
      int mask = 1 << index;

      switch (level.get("meets", "same"))
      {
         case "all":
            mask = (1 << ELEVATIONS) - 1;
            break;

         case "same":
            break;

         case JsonArray listed:
            foreach (object? entry in listed)
            {
               object? other = names.holds(entry) ? (long)names.position(entry) : entry;
               mask |= other is long and >= 0 and < ELEVATIONS and long number
                  ? 1 << (int)number
                  : throw new ManifestError($"{where}: meets lists levels 0-{ELEVATIONS - 1} or level names, got " +
                                            JsonText.repr(other));
            }

            break;

         default:
            throw new ManifestError($"{where}: meets is \"all\", \"same\" or a list of levels");
      }

      if (level.get("on_arrive", "take") is not ("take" or "keep"))
      {
         throw new ManifestError($"{where}: on_arrive is \"take\" or \"keep\"");
      }

      int priority = Manifests.integer(level.get("priority", (long)DEFAULT_SPRITE_PRIORITY), 0,
                                       MapFormat.MAX_PRIORITY, $"{where} priority");
      return new ElevationLevel(mask, level.get("on_arrive") is "keep", priority, names[index]);
   }

   /// <summary>The darkness levels.</summary>
   public static IReadOnlyList<DarknessLevel> darkness_levels(JsonObject world)
   {
      if (!world.ContainsKey("darkness_levels"))
      {
         return default_darkness;
      }

      if (world.get("darkness_levels") is not JsonArray { Count: <= MapFormat.MAX_DARKNESS } listed)
      {
         throw new ManifestError($"world: darkness_levels must be a list of at most {MapFormat.MAX_DARKNESS} levels");
      }

      return listed.Select((raw, i) =>
      {
         string where = $"world darkness level {i + 1}";
         JsonObject level = Rules.keys(raw, darkness_keys, where);
         return new DarknessLevel(Manifests.integer(level.get("lit"), 0, MAX_LIT_HALF, $"{where} lit"),
                                  Manifests.integer(level.get("brightness"), 0, MAX_BRIGHTNESS,
                                                    $"{where} brightness"));
      }).ToList();
   }

   /// <summary>The flight points.</summary>
   public static List<FlightPoint> flight_points(JsonObject world, IReadOnlyList<string> map_names)
   {
      if (world.get("flight_points", new JsonArray()) is not JsonArray { Count: <= MAX_FLIGHT_POINTS } listed)
      {
         throw new ManifestError($"world: flight_points must be a list of at most {MAX_FLIGHT_POINTS}");
      }

      List<FlightPoint> found = [];

      for (int i = 0; i < listed.Count; i++)
      {
         string where = $"world flight point {i}";
         JsonObject point = Rules.keys(listed[i], flight_keys, where);

         if (point.text("name") is not string name || !Rules.is_identifier(name) || found.Any(f => f.name == name))
         {
            throw new ManifestError($"{where}: needs a name of its own (an identifier)");
         }

         string named = $"{where} ({name})";

         if (point.get("label", name) is not string label || length(label) is < 1 or > MAX_FLIGHT_LABEL)
         {
            throw new ManifestError($"{named}: label: 1 to {MAX_FLIGHT_LABEL} letters");
         }

         if (point.get("map") is not string map || !map_names.Contains(map))
         {
            throw new ManifestError($"{named}: unknown map {JsonText.repr(point.get("map"))}");
         }

         int facing = Rules.DIRECTIONS.position(point.get("facing", "down"));

         if (facing < 0)
         {
            throw new ManifestError($"{named}: facing must be one of {string.Join(", ", Rules.DIRECTIONS)}");
         }

         found.Add(new FlightPoint(name, label, map, new Cell(coordinate(point.get("x"), $"{where} x"),
                                                              coordinate(point.get("y"), $"{where} y")), facing));
      }

      return found;
   }

   /// <summary>A map coordinate.</summary>
   public static int coordinate(object? value, string where)
   {
      return Manifests.integer(value, Rules.MIN_COORDINATE, Rules.MAX_COORDINATE, where);
   }

   /// <summary>Checks the tree of map groups.</summary>
   public static void check_map_groups(object? groups, IReadOnlyList<string> map_names)
   {
      Dictionary<string, string> seen = [];
      check_groups(groups, "world map_groups", 1, map_names, seen);
   }

   private static void check_groups(object? groups, string where, int depth, IReadOnlyList<string> map_names,
                                    Dictionary<string, string> seen)
   {
      if (groups is not JsonArray listed)
      {
         throw new ManifestError($"{where}: groups must be a list");
      }

      if (depth > MAX_GROUP_DEPTH)
      {
         throw new ManifestError($"{where}: map groups nest at most {MAX_GROUP_DEPTH} deep");
      }

      HashSet<string> names = [];

      for (int i = 0; i < listed.Count; i++)
      {
         JsonObject group = Rules.keys(listed[i], group_keys, $"{where} {i}");

         if (group.text("name") is not string name || name.Trim().Length == 0 || name.Contains('/'))
         {
            throw new ManifestError($"{where} {i}: needs a name without '/'");
         }

         if (!names.Add(name))
         {
            throw new ManifestError($"{where} {i}: two groups named {JsonText.repr(name)} side by side");
         }

         string at = $"{where} {JsonText.repr(name)}";

         foreach (object? map in Manifests.list(group, "maps", $"{at}: maps must be a list of map names"))
         {
            if (!map_names.holds(map))
            {
               throw new ManifestError($"{at}: unknown map {JsonText.repr(map)}");
            }

            if (!seen.TryAdd((string)map!, name))
            {
               throw new ManifestError($"{at}: map {JsonText.repr(map)} is already in group " +
                                       JsonText.repr(seen[(string)map!]));
            }
         }

         check_groups(group.get("groups", new JsonArray()), $"{at} group", depth + 1, map_names, seen);
      }
   }

   /// <summary>The draw order rule, or null for the engine's own.</summary>
   public static DrawOrderRule? draw_order(JsonObject world)
   {
      if (!world.ContainsKey("draw_order"))
      {
         return null;
      }

      const string WHERE = "world draw_order";
      JsonObject given = Rules.keys(world.get("draw_order"), draw_keys, WHERE);

      int number(string key, long missing, int lowest, int highest)
      {
         return Manifests.integer(given.get(key, missing), lowest, highest, $"{WHERE} {key}");
      }

      if (given.get("elevation_base", JsonArray.repeat(0L, ELEVATIONS)) is not JsonArray { Count: ELEVATIONS } bases)
      {
         throw new ManifestError($"{WHERE}: elevation_base needs {ELEVATIONS} values (one per elevation)");
      }

      List<int> levels = bases.Select(v => Manifests.integer(v, 0, MAX_BYTE, $"{WHERE} elevation_base")).ToList();
      int row_pixels = number("row_pixels", 16, 1, MAX_DRAW_WRAP);
      int wrap = number("wrap", MAX_DRAW_WRAP, 1, MAX_DRAW_WRAP);

      if (!BitOperations.IsPow2(row_pixels) || !BitOperations.IsPow2(wrap))
      {
         throw new ManifestError($"{WHERE}: row_pixels and wrap are powers of two");
      }

      return new DrawOrderRule(levels, number("bias", 8, sbyte.MinValue, sbyte.MaxValue), wrap - 1,
                               BitOperations.Log2((uint)row_pixels), number("rows", 16, 0, MAX_BYTE),
                               number("row_step", 2, 0, MAX_BYTE), number("add", 1, 0, MAX_BYTE));
   }

   /// <summary>Characters of a text as the engine's tools count them.</summary>
   private static int length(string text) => text.EnumerateRunes().Count();
}
