using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>A door sprite a map shows on a cell or on every cell of a metatile.</summary>
/// <param name="key">The door's asset key.</param>
/// <param name="metatile">The metatile's number on the map, or <see cref="CompiledMap.NO_METATILE"/>.</param>
/// <param name="x">The cell's column, or <see cref="WorldLinks.ANY_CELL"/>.</param>
/// <param name="y">The cell's row.</param>
/// <param name="door">The door as named.</param>
public sealed record DoorBinding(uint key, int metatile, int x, int y, string door);

/// <summary>A script run by talking to cells of a behavior.</summary>
/// <param name="script">The script's number.</param>
/// <param name="flag">The flag that must be set, or <see cref="Rules.NONE"/>.</param>
/// <param name="behavior">The behavior's number.</param>
/// <param name="facing">The direction the player must look, or <see cref="WorldLinks.ANY_DIRECTION"/>.</param>
/// <param name="vehicle">The vehicle class, or <see cref="WorldLinks.ANY_VEHICLE"/>.</param>
/// <param name="flags">1: on the same level only; 2: after the other actions.</param>
/// <param name="where">What it links, for messages.</param>
public sealed record Interaction(int script, int flag, int behavior, int facing, int vehicle, int flags,
                                 string where);

/// <summary>What runs when trainers spot the player.</summary>
/// <param name="script">The script's number.</param>
/// <param name="positions">Trainers that can spot at once.</param>
/// <param name="order">Which of them goes first.</param>
public sealed record SpotterRule(int script, int positions, int order);

/// <summary>The world's clock.</summary>
/// <param name="periods">The start hours of the times of day.</param>
/// <param name="start_hour">Hour a new game starts at.</param>
/// <param name="start_weekday">Weekday it starts on.</param>
/// <param name="cooldown">Seconds between two waits.</param>
/// <param name="longest_wait">Hours a wait lasts at most.</param>
/// <param name="seasons">The seasons.</param>
/// <param name="mode">How seasons change.</param>
/// <param name="season_days">Days of a season.</param>
public sealed record ClockRule(IReadOnlyList<int> periods, int start_hour, int start_weekday, long cooldown,
                               int longest_wait, IReadOnlyList<string> seasons, int mode, int season_days);

/// <summary>An override set with its place and its flag or variable resolved.</summary>
/// <param name="name">Its name.</param>
/// <param name="map">Its map's number.</param>
/// <param name="persist">0 kept with the map, 1 a flag, 2 a variable.</param>
/// <param name="id">The flag's or variable's number.</param>
/// <param name="value">The variable's value.</param>
/// <param name="cells">What it changes.</param>
public sealed record ResolvedOverrides(string name, int map, int persist, int id, int value,
                                       IReadOnlyList<OverrideCell> cells);

/// <summary>
/// Compiles what ties a world's maps to doors and scripts: door bindings, interactions, spotters, the clock and
/// override sets.
/// </summary>
public static class WorldLinks
{
   /// <summary>Column of a door binding for every cell of a metatile.</summary>
   public const int ANY_CELL = short.MinValue;

   /// <summary>Facing of an interaction from any side.</summary>
   public const int ANY_DIRECTION = 4;

   /// <summary>Vehicle of an interaction on any vehicle.</summary>
   public const int ANY_VEHICLE = 0xFF;

   /// <summary>Tileset of a door binding for every tileset.</summary>
   public const string ANY_TILESET = "*";

   /// <summary>Door bindings of a map.</summary>
   public const int MAX_DOOR_BINDINGS = 255;

   /// <summary>Interactions of a world.</summary>
   public const int MAX_INTERACTIONS = 0xFFFF;

   /// <summary>Trainers that can spot at once.</summary>
   public const int MAX_SPOT_POSITIONS = 3;

   /// <summary>Hours of a day.</summary>
   public const int HOURS = 24;

   /// <summary>Which spotting trainer goes first.</summary>
   public static readonly IReadOnlyList<string> SPOT_ORDERS = ["nearest", "local"];

   /// <summary>How seasons change.</summary>
   public static readonly IReadOnlyList<string> SEASON_MODES = ["fixed_days", "calendar_month"];

   /// <summary>Where an override set's state is kept.</summary>
   public static readonly IReadOnlyList<string> PERSISTS = ["map", "flag", "var"];

   private const int SAME_LEVEL = 1;
   private const int AFTER_ACTIONS = 2;
   private const int MAX_OVERRIDE_ITEMS = 0xFFFF;
   private const int WEEKDAYS = 7;
   private const int MAX_PERIODS = 8;
   private const int MAX_SEASONS = 12;
   private const int MAX_SEASON_DAYS = 0xFFFF;
   private const long DEFAULT_START_HOUR = 10;
   private const long DEFAULT_LONGEST_WAIT = 23;
   private const long DEFAULT_SEASON_DAYS = 7;
   private const string DEFAULT_COOLDOWN = "30m";
   private const long MINUTE = 60;
   private const long HOUR = 60 * MINUTE;

   /// <summary>Characters of a duration whose number still fits into 64 bits once it is in seconds.</summary>
   private const int MAX_DURATION_TEXT = 14;

   private static readonly Dictionary<char, long> units = new()
   {
      ['s'] = 1, ['m'] = MINUTE, ['h'] = HOUR, ['d'] = HOURS * HOUR,
   };

   private static readonly FrozenSet<string> door_keys = ["tileset", "metatile", "door"];
   private static readonly FrozenSet<string> interaction_keys =
      ["behavior", "script", "facing", "vehicle", "flag", "same_level", "after_actions"];
   private static readonly FrozenSet<string> spotter_keys = ["script", "positions", "order"];
   private static readonly FrozenSet<string> clock_keys = ["periods", "start", "wait", "seasons"];
   private static readonly FrozenSet<string> start_keys = ["hour", "weekday"];
   private static readonly FrozenSet<string> wait_keys = ["cooldown", "max_hours_per_use"];
   private static readonly FrozenSet<string> season_keys = ["names", "mode", "length_days"];

   // -- doors -----------------------------------------------------------------------------------------------------

   /// <summary>The doors of every map: those its warps name, then those the world binds to metatiles.</summary>
   /// <param name="world">The world.</param>
   /// <param name="maps">The compiled maps.</param>
   /// <param name="events">Their events.</param>
   public static OrderedDictionary<string, IReadOnlyList<DoorBinding>> doors(
      JsonObject world, IReadOnlyList<CompiledMap> maps, IReadOnlyDictionary<string, MapEvents> events)
   {
      JsonArray raw = Manifests.list(world, "doors", "world: doors lists door bindings");
      List<(string tileset, string metatile, uint key, string door)> rules = raw.Select((entry, i) =>
      {
         string where = $"world door binding {i}";
         JsonObject binding = Rules.keys(entry, door_keys, where);

         if (binding.text("door") is not string door || !door.StartsWith(Rules.DOOR, StringComparison.Ordinal))
         {
            throw new ManifestError($"{where}: door names a door asset (\"door:NAME\")");
         }

         return binding.text("tileset") is string tileset && binding.text("metatile") is string metatile
            ? (tileset, metatile, Rules.key_of(door, where), door)
            : throw new ManifestError($"{where}: needs a tileset (or \"*\") and a metatile name");
      }).ToList();
      OrderedDictionary<string, IReadOnlyList<DoorBinding>> compiled = [];

      foreach (CompiledMap map in maps)
      {
         List<DoorBinding> found = events[map.name].doors
            .Select(d => new DoorBinding(d.key, CompiledMap.NO_METATILE, d.cell.x, d.cell.y, d.door)).ToList();
         List<string[]> names = map.dictionary.Select(entry => entry.Split('/', 2)).ToList();

         foreach ((string tileset, string metatile, uint key, string door) in rules)
         {
            found.AddRange(names.Index().Where(n => n.Item[1] == metatile &&
                                                    (tileset == ANY_TILESET || tileset == n.Item[0]))
                                .Select(n => new DoorBinding(key, n.Index, ANY_CELL, 0, door)));
         }

         compiled[map.name] = found.Count <= MAX_DOOR_BINDINGS ? found : throw new ManifestError(
            $"map {JsonText.repr(map.name)}: {found.Count} door bindings; at most {MAX_DOOR_BINDINGS}");
      }

      return compiled;
   }

   // -- scripts by behavior and by sight --------------------------------------------------------------------------

   /// <summary>The world's interactions.</summary>
   /// <param name="world">The world.</param>
   /// <param name="behaviors">Its behaviors' names, in order.</param>
   /// <param name="classes">Its vehicle classes.</param>
   /// <param name="names">The scripts' names.</param>
   public static List<Interaction> interactions(JsonObject world, IReadOnlyList<string> behaviors,
                                                IReadOnlyList<string> classes, ScriptNames names)
   {
      string message = $"world: interactions lists up to {MAX_INTERACTIONS} rules";
      JsonArray raw = Manifests.list(world, "interactions", message);

      if (raw.Count > MAX_INTERACTIONS)
      {
         throw new ManifestError(message);
      }

      return raw.Select((entry, i) =>
      {
         string where = $"world interaction {i}";
         JsonObject rule = Rules.keys(entry, interaction_keys, where);
         int behavior = behaviors.position(rule.get("behavior"));

         if (behavior < 0)
         {
            throw new ManifestError($"{where}: unknown behavior {JsonText.repr(rule.get("behavior"))}");
         }

         object? facing = rule.get("facing");

         if (facing is not null && !Rules.DIRECTIONS.holds(facing))
         {
            throw new ManifestError($"{where}: facing must be one of {string.Join(", ", Rules.DIRECTIONS)}");
         }

         object? vehicle = rule.get("vehicle");

         if (vehicle is not null && !classes.holds(vehicle))
         {
            throw new ManifestError($"{where}: unknown vehicle class {JsonText.repr(vehicle)}");
         }

         bool same_level = Rules.flag(rule, "same_level", false, $"{where}: same_level must be true or false");
         bool after = Rules.flag(rule, "after_actions", false, $"{where}: after_actions must be true or false");
         int script = names.script(rule.get("script"), where);
         int flag = rule.get("flag") is object named ? names.flag(named, where) : Rules.NONE;
         return new Interaction(script, flag, behavior,
                                facing is null ? ANY_DIRECTION : Rules.DIRECTIONS.position(facing),
                                vehicle is null ? ANY_VEHICLE : classes.position(vehicle),
                                (same_level ? SAME_LEVEL : 0) | (after ? AFTER_ACTIONS : 0),
                                $"{behaviors[behavior]} -> {rule.text("script")}");
      }).ToList();
   }

   /// <summary>The rule for trainers that spot the player, or null when the world has none.</summary>
   public static SpotterRule? spotters(JsonObject world, ScriptNames names)
   {
      if (!world.TryGetValue("spotters", out object? raw))
      {
         return null;
      }

      const string WHERE = "world spotters";
      JsonObject rule = Rules.keys(raw, spotter_keys, WHERE);

      if (rule.get("positions", 1L) is not (long and >= 1 and <= MAX_SPOT_POSITIONS and long positions))
      {
         throw new ManifestError($"{WHERE}: positions must be 1-{MAX_SPOT_POSITIONS}");
      }

      int order = SPOT_ORDERS.position(rule.get("order", SPOT_ORDERS[0]));
      return order >= 0
         ? new SpotterRule(names.script(rule.get("script"), WHERE), (int)positions, order)
         : throw new ManifestError($"{WHERE}: order must be one of {string.Join(", ", SPOT_ORDERS)}");
   }

   // -- the clock -------------------------------------------------------------------------------------------------

   /// <summary>The world's clock, or null when it has none.</summary>
   public static ClockRule? clock(JsonObject world)
   {
      if (!world.TryGetValue("clock", out object? raw))
      {
         return null;
      }

      const string WHERE = "world clock";

      if (raw is not JsonObject)
      {
         throw new ManifestError($"{WHERE}: an object");
      }

      JsonObject clock = Rules.keys(raw, clock_keys, WHERE);
      JsonArray? listed = clock.get("periods", new JsonArray([0L])) as JsonArray;
      List<long> periods = listed?.OfType<long>().ToList() ?? [];

      if (periods.Count is 0 or > MAX_PERIODS || periods.Count != listed!.Count ||
          periods.Any(h => h is < 0 or >= HOURS) || !periods.SequenceEqual(periods.Distinct().Order()))
      {
         throw new ManifestError($"{WHERE}: periods are 1-{MAX_PERIODS} start hours (0-{HOURS - 1}), ascending, " +
                                 "each once");
      }

      JsonObject start = Rules.keys(clock.get("start", new JsonObject()), start_keys, $"{WHERE} start");
      int hour = Manifests.integer(start.get("hour", DEFAULT_START_HOUR), 0, HOURS - 1, $"{WHERE} start hour");
      int weekday = Manifests.integer(start.get("weekday", 0L), 0, WEEKDAYS - 1, $"{WHERE} start weekday");
      JsonObject wait = Rules.keys(clock.get("wait", new JsonObject()), wait_keys, $"{WHERE} wait");
      long cooldown = seconds(wait.get("cooldown", DEFAULT_COOLDOWN), $"{WHERE} wait cooldown");
      int longest = Manifests.integer(wait.get("max_hours_per_use", DEFAULT_LONGEST_WAIT), 1, HOURS * WEEKDAYS - 1,
                                      $"{WHERE} wait max_hours_per_use");
      JsonObject seasons = Rules.keys(clock.get("seasons", new JsonObject()), season_keys, $"{WHERE} seasons");

      if (seasons.get("names", new JsonArray(["season"])) is not JsonArray { Count: >= 1 and <= MAX_SEASONS } names ||
          !Rules.are_distinct_names(names))
      {
         throw new ManifestError($"{WHERE}: seasons names are 1-{MAX_SEASONS} distinct names");
      }

      int mode = SEASON_MODES.position(seasons.get("mode", SEASON_MODES[0]));

      if (mode < 0)
      {
         throw new ManifestError($"{WHERE}: seasons mode must be one of {string.Join(", ", SEASON_MODES)}");
      }

      int days = Manifests.integer(seasons.get("length_days", DEFAULT_SEASON_DAYS), 1, MAX_SEASON_DAYS,
                                   $"{WHERE} seasons length_days");
      return new ClockRule(periods.Select(h => (int)h).ToList(), hour, weekday, cooldown, longest,
                           names.OfType<string>().ToList(), mode, days);
   }

   /// <summary>A duration such as 90 or "30m", in seconds.</summary>
   /// <exception cref="ManifestError">It is no duration.</exception>
   public static long seconds(object? value, string where)
   {
      long found = value switch
      {
         long whole => whole,
         string { Length: > 1 } text when units.TryGetValue(text[^1], out long unit) &&
                                          text[..^1].All(char.IsAsciiDigit) =>
            text.Length <= MAX_DURATION_TEXT ? long.Parse(text[..^1]) * unit : long.MaxValue,
         System.Numerics.BigInteger => long.MaxValue,
         _ => throw new ManifestError(
            $"{where}: a duration is whole seconds or a number with s, m, h or d (\"30m\")"),
      };
      return found is >= 0 and <= uint.MaxValue ? found : throw new ManifestError(
         $"{where}: at most {uint.MaxValue} seconds");
   }

   // -- override sets ---------------------------------------------------------------------------------------------

   /// <summary>The override sets of every map, each name once in the world.</summary>
   public static List<ResolvedOverrides> overrides(IReadOnlyList<CompiledMap> maps, ScriptNames names)
   {
      Dictionary<string, string> seen = [];
      List<ResolvedOverrides> found = [];

      foreach ((int number, CompiledMap map) in maps.Index())
      {
         foreach ((int i, OverrideSet set) in map.override_sets.Index())
         {
            string where = $"map {JsonText.repr(map.name)} override set {i}";

            if (!seen.TryAdd(set.name, map.name))
            {
               throw new ManifestError($"{where}: override set {JsonText.repr(set.name)} is also one of map " +
                                       $"{JsonText.repr(seen[set.name])} (scripts name sets the world over)");
            }

            found.Add(new ResolvedOverrides(set.name, number, PERSISTS.position(set.persist),
                                            persist_id(set, names, where), set.value, set.cells));
         }
      }

      return found.Count <= MAX_OVERRIDE_ITEMS && found.Sum(s => s.cells.Count) <= MAX_OVERRIDE_ITEMS
         ? found
         : throw new ManifestError("world: too many override sets or cells (16-bit indices)");
   }

   private static int persist_id(OverrideSet set, ScriptNames names, string where)
   {
      if (set.persist == PERSISTS[1])
      {
         return names.flag(set.persist_name, where);
      }

      if (set.persist != PERSISTS[2])
      {
         return 0;
      }

      ScriptVariable variable = names.variable(set.persist_name, where);
      return set.value >= variable.lowest && set.value <= variable.highest ? variable.id : throw new ManifestError(
         $"{where}: {set.value} is outside {set.persist_name}'s range {variable.lowest}..{variable.highest}");
   }
}
