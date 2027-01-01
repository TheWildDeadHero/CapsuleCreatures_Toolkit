using System.Numerics;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>An event of a map.</summary>
/// <param name="kind">"warps", "triggers" or "signs".</param>
/// <param name="index">Its number among them.</param>
/// <param name="data">What the map says of it.</param>
public sealed record PlacedEvent(string kind, int index, JsonObject data);

/// <summary>The warps, triggers and signs of maps, and the world's step hooks.</summary>
public static partial class EventEdits
{
   /// <summary>The kinds of events, with what one of each is called.</summary>
   public static readonly IReadOnlyDictionary<string, string> KINDS = new OrderedDictionary<string, string>
   {
      [WARPS] = "warp", [TRIGGERS] = "trigger", [SIGNS] = "sign",
   };

   /// <summary>Warps.</summary>
   public const string WARPS = "warps";

   /// <summary>Triggers.</summary>
   public const string TRIGGERS = "triggers";

   /// <summary>Signs.</summary>
   public const string SIGNS = "signs";

   /// <summary>A warp or trigger that starts when the player arrives on it.</summary>
   public const string STEP = "step";

   /// <summary>A warp opened from the cell before it.</summary>
   public const string DOOR = "door";

   /// <summary>A warp that never starts: others arrive there.</summary>
   public const string LANDING = "none";

   /// <summary>The ways a warp starts that take a direction.</summary>
   public static readonly IReadOnlyList<string> DIRECTED = ["press", "arrow", DOOR];

   /// <summary>The longest time between two runs of a step hook.</summary>
   public const int MAX_HOOK_PERIOD = 32768;

   private const string EVENTS = "events";
   private const string AREA = "area";
   private const string UNPAINTED = "unpainted_events";
   private const string HOOKS = "step_hooks";
   private const string ELEVATION = "elevation";

   private static readonly Dictionary<string, string[]> fields = new()
   {
      [WARPS] = [ELEVATION, "to", "warp", "trigger", "direction", "transition", DOOR],
      [TRIGGERS] = [ELEVATION, "script", "var", "value", "run"],
      [SIGNS] = [ELEVATION, "script", "facing", "flag"],
   };

   private static readonly Dictionary<string, Cell> steps = new()
   {
      ["down"] = new Cell(0, 1), ["up"] = new Cell(0, -1), ["left"] = new Cell(-1, 0), ["right"] = new Cell(1, 0),
   };

   // -- reading ---------------------------------------------------------------------------------------------------

   /// <summary>A map's events of a kind.</summary>
   public static List<JsonObject> of(JsonObject map, string kind)
   {
      return map.child(EVENTS)?.array(kind)?.objects().ToList() ?? [];
   }

   /// <summary>A map's events: warps, triggers, signs.</summary>
   public static List<PlacedEvent> all(JsonObject map)
   {
      return KINDS.Keys.SelectMany(kind => of(map, kind).Select((e, i) => new PlacedEvent(kind, i, e))).ToList();
   }

   /// <summary>The events on a cell.</summary>
   public static List<PlacedEvent> at(JsonObject map, Cell cell)
   {
      return all(map).Where(e => Cells.of(e.data.get("at")) == cell).ToList();
   }

   /// <summary>What an event does, in a line.</summary>
   public static string describe(string kind, JsonObject data)
   {
      string text(string key) => Rules.text_of(data.get(key));
      string level = Rules.is_set(data.get(ELEVATION)) ? $" (level {text(ELEVATION)})" : "";

      if (kind == WARPS)
      {
         string trigger = data.text("trigger") ?? STEP;
         string how = DIRECTED.Contains(trigger) ? $", {trigger} {text("direction")}"
                    : trigger == LANDING ? ", a landing only" : "";
         string transition = data.ContainsKey("transition") ? $", {text("transition")}" : "";
         string door = data.ContainsKey(DOOR) ? $", door {text(DOOR)}" : "";
         string number = Rules.text_of(data.get("warp", 0L));
         string to = data.text("to") == EventCompiler.DYNAMIC ? $"a destination the game decides (warp {number})"
                                                              : $"{text("to")} #{number}";
         return $"warp to {to}{how}{transition}{door}{level}";
      }

      if (kind == TRIGGERS)
      {
         string condition = data.ContainsKey("var") ? $" while {text("var")} == {Rules.text_of(data.get("value", 0L))}"
            : "";
         string run = data.get("run", STEP) is STEP ? "" : $", runs at once ({text("run")})";
         return $"trigger: {text("script")}{condition}{run}{level}";
      }

      string facing = data.get("facing", "any") is "any" ? "" : $", facing {text("facing")}";
      string flag = data.ContainsKey("flag") ? $", until {text("flag")}" : "";
      return $"sign: {text("script")}{facing}{flag}{level}";
   }

   /// <summary>The cell a door warp is opened from, or null for another event.</summary>
   public static Cell? door_front(JsonObject warp)
   {
      return warp.text("trigger") == DOOR && warp.text("direction") is string direction &&
             steps.TryGetValue(direction, out Cell step) && Cells.of(warp.get("at")) is Cell at
         ? new Cell(at.x - step.x, at.y - step.y)
         : null;
   }

   /// <summary>Why a trigger can't run its script at once, or null.</summary>
   /// <param name="trigger">The trigger.</param>
   /// <param name="waiting">Scripts that may wait.</param>
   public static string? immediate_problem(JsonObject trigger, IReadOnlySet<string> waiting)
   {
      return trigger.text("run") == EventCompiler.TRIGGER_RUNS[1] && trigger.text("script") is string script &&
             waiting.Contains(script)
         ? $"{script} may wait (a message, a delay, a walk...); an immediate trigger runs its script to its end at " +
           "once: run it on step, or move the waiting part to a script it starts"
         : null;
   }

   // -- changing --------------------------------------------------------------------------------------------------

   /// <summary>Adds an event.</summary>
   /// <param name="map">The map.</param>
   /// <param name="kind">Its kind.</param>
   /// <param name="cell">Its cell.</param>
   /// <param name="given">Its other fields, or null.</param>
   /// <returns>Its number.</returns>
   public static int add(JsonObject map, string kind, Cell cell, JsonObject? given = null)
   {
      (JsonObject kept, _) = cleaned(kind, given ?? []);

      if (map.TryGetValue(EVENTS, out object? events) && events is not JsonObject)
      {
         throw new DocumentError("\"events\" must be an object; fix the map file by hand");
      }

      JsonObject added = new() { ["at"] = cell.json() };

      foreach ((string key, object? value) in kept)
      {
         added[key] = value;
      }

      JsonArray items = map.child_or_new(EVENTS).array_or_new(kind);
      items.Add(added);
      return items.Count - 1;
   }

   /// <summary>Changes fields of an event; null removes one.</summary>
   public static void set(JsonObject map, string kind, int index, JsonObject given)
   {
      JsonObject changed = find(map, kind, index);
      (JsonObject kept, List<string> dropped) = cleaned(kind, given);

      foreach ((string key, object? value) in kept)
      {
         changed[key] = value;
      }

      foreach (string key in dropped)
      {
         changed.Remove(key);
      }

      string trigger = changed.text("trigger") ?? STEP;

      if (kind == WARPS && !DIRECTED.Contains(trigger))
      {
         changed.Remove("direction");

         if (trigger == STEP)
         {
            changed.Remove("trigger");
         }
      }

      if (kind == TRIGGERS && !changed.ContainsKey("var"))
      {
         changed.Remove("value");
      }
   }

   /// <summary>Moves an event to another cell.</summary>
   public static void move(JsonObject map, string kind, int index, Cell cell)
   {
      find(map, kind, index)["at"] = cell.json();
   }

   /// <summary>Removes an event. The numbers of later warps, and of the map's own warps to them, go down.</summary>
   public static void remove(World world, string map_name, string kind, int index)
   {
      JsonObject map = world.map(map_name).data;
      find(map, kind, index);

      if (kind == WARPS)
      {
         check_arrivals(world, map_name, index);
      }

      JsonObject events = map.child(EVENTS)!;
      events.array(kind)!.RemoveAt(index);

      if (kind == WARPS)
      {
         foreach (JsonObject warp in of(map,
                                        WARPS).Where(w => w.text("to") == map_name && w.integer("warp", 0) > index))
         {
            warp["warp"] = warp.integer("warp", 0) - 1;
         }
      }

      if (!KINDS.Keys.Any(k => Rules.is_set(events.get(k))))
      {
         map.Remove(EVENTS);
      }
   }

   /// <summary>The warps of the world that arrive at a warp.</summary>
   public static List<(string map, int index)> arrivals(World world, string map_name, int index)
   {
      return warps_to(world, map_name).Where(w => w.lands == index).Select(w => (w.map, w.index)).ToList();
   }

   private static void check_arrivals(World world, string map_name, int index)
   {
      static string listed(IEnumerable<(string map, int index)> warps)
      {
         return string.Join(", ", warps.Select(w => $"{w.map} warp {w.index}"));
      }

      List<(string map, int index)> here = arrivals(world, map_name, index);
      here.Remove((map_name, index));

      if (here.Count > 0)
      {
         throw new DocumentError($"{map_name} warp {index} is where {listed(here)} land(s); point them elsewhere " +
                                 $"first");
      }

      List<(string, int)> later = warps_to(world, map_name).Where(w => w.map != map_name && w.lands > index)
                                                           .Select(w => (w.map, w.index)).ToList();

      if (later.Count > 0)
      {
         throw new DocumentError($"{listed(later)} land(s) on later warps of {map_name}, whose numbers would change; " +
                                 "remove the map's last warps first, or point them elsewhere");
      }
   }

   private static List<(string map, int index, long lands)> warps_to(World world, string map_name)
   {
      return world.map_names.SelectMany(
         map => of(world.map(map).data, WARPS).Select((warp, i) => (warp, map, i))
                                              .Where(w => w.warp.text("to") == map_name)
                                              .Select(w => (w.map, w.i, w.warp.integer("warp", 0)))).ToList();
   }

   private static JsonObject find(JsonObject map, string kind, int index)
   {
      List<JsonObject> items = of(map, kind);
      return index >= 0 && index < items.Count ? items[index] : throw new DocumentError($"no {KINDS[kind]} {index}");
   }

   /// <summary>Checks fields given for an event, and splits them into those kept and those removed.</summary>
   private static (JsonObject kept, List<string> dropped) cleaned(string kind, JsonObject given)
   {
      if (!fields.TryGetValue(kind, out string[]? known))
      {
         throw new DocumentError($"unknown event kind {JsonText.repr(kind)} (warp, trigger or sign)");
      }

      List<string> unknown = given.Keys.Except(known).Order(StringComparer.Ordinal).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"a {KINDS[kind]} has no field(s) {string.Join(", ", unknown)} " +
                                 $"(known: {string.Join(", ", known)})");
      }

      JsonObject kept = [];
      List<string> dropped = given.Where(field => field.Value is null).Select(field => field.Key).ToList();

      foreach ((string key, object? value) in given.Where(field => field.Value is not null))
      {
         kept[key] = JsonValues.copy(value);
      }

      if (kept.ContainsKey(ELEVATION) && kept.get(ELEVATION) is not (long and >= 0 and <= Rules.MAX_ELEVATION))
      {
         throw new DocumentError($"elevation is 0 (any level) to {Rules.MAX_ELEVATION}");
      }

      check_word(kept, "transition", EventCompiler.TRANSITIONS, " (none given: the world's default)");
      check_word(kept, "trigger", EventCompiler.WARP_TRIGGERS);
      check_word(kept, "direction", Rules.DIRECTIONS);
      check_word(kept, "run", EventCompiler.TRIGGER_RUNS);

      if (kept.ContainsKey(DOOR) && kept.text(DOOR)?.StartsWith(Rules.DOOR, StringComparison.Ordinal) != true)
      {
         throw new DocumentError($"a warp's door names a door asset ({Rules.DOOR}NAME)");
      }

      // What is the default anyway is left out.
      foreach ((string key, object value) in new[] { (ELEVATION, (object)0L), ("run", STEP) })
      {
         if (Equals(kept.get(key), value))
         {
            kept.Remove(key);
            dropped.Add(key);
         }
      }

      return (kept, dropped);
   }

   private static void check_word(JsonObject given, string key, IReadOnlyList<string> words, string remark = "")
   {
      if (given.ContainsKey(key) && !words.Contains(given.text(key)))
      {
         throw new DocumentError($"{key} is one of {string.Join(", ", words)}{remark}");
      }
   }

   // -- the map's area and step hooks -------------------------------------------------------------------------------

   /// <summary>Whether a map's events may stand on unpainted cells.</summary>
   public static bool takes_unpainted(JsonObject map) => map.get(UNPAINTED) is true;

   /// <summary>Lets a map's events stand on unpainted cells, or not.</summary>
   public static void set_takes_unpainted(JsonObject map, bool on)
   {
      if (on)
      {
         map[UNPAINTED] = true;
      }
      else
      {
         map.Remove(UNPAINTED);
      }
   }

   /// <summary>The map whose area a map is in: itself when it names none.</summary>
   public static string area(JsonObject map, string map_name) => map.text(AREA) ?? map_name;

   /// <summary>Puts a map into the area of another; null or its own name: its own area.</summary>
   public static void set_area(JsonObject map, string map_name, string? root)
   {
      if (root is null || root == map_name)
      {
         map.Remove(AREA);
      }
      else
      {
         map[AREA] = root;
      }
   }

   /// <summary>The world's step hooks.</summary>
   public static List<JsonObject> hooks(JsonObject world) => world.array(HOOKS)?.objects().ToList() ?? [];

   /// <summary>Adds a step hook.</summary>
   /// <param name="world">The world.</param>
   /// <param name="name">Its name.</param>
   /// <param name="period">Steps between two runs.</param>
   /// <param name="phase">The step it runs on, or null for one of the engine's choice.</param>
   public static void add_hook(JsonObject world, string name, int period, int? phase = null)
   {
      if (!Rules.is_identifier(name))
      {
         throw new DocumentError($"{JsonText.repr(name)} is not an identifier");
      }

      if (hooks(world).Any(h => h.text("name") == name))
      {
         throw new DocumentError($"step hook {JsonText.repr(name)} exists already");
      }

      if (period < 1 || period > MAX_HOOK_PERIOD || !BitOperations.IsPow2(period))
      {
         throw new DocumentError($"period must be a power of two, 1-{MAX_HOOK_PERIOD}");
      }

      if (phase < 0 || phase >= period)
      {
         throw new DocumentError($"phase must be 0-{period - 1}");
      }

      JsonObject hook = new() { ["name"] = name, ["period"] = (long)period };

      if (phase is int step)
      {
         hook["phase"] = (long)step;
      }

      world.array_or_new(HOOKS).Add(hook);
   }

   /// <summary>Removes a step hook.</summary>
   public static void remove_hook(JsonObject world, string name)
   {
      JsonObject hook = hooks(world).Find(h => h.text("name") == name) ??
                        throw new DocumentError($"no step hook {JsonText.repr(name)}");
      JsonArray listed = world.array(HOOKS)!;
      listed.RemoveAt(listed.ToList().FindIndex(entry => ReferenceEquals(entry, hook)));

      if (listed.Count == 0)
      {
         world.Remove(HOOKS);
      }
   }

   // -- checking --------------------------------------------------------------------------------------------------

   /// <summary>What is wrong with a map's events, and what the player could never use.</summary>
   public static List<MapNotice> notices(World world, string map_name)
   {
      List<MapNotice> found = [];

      if (world.check_events(world.game_scripts) is string error)
      {
         found.Add(new MapNotice(true, error, map_name));
      }

      JsonObject map = world.map(map_name).data;
      IReadOnlySet<string> waiting = world.names().value?.waiting ?? new HashSet<string>();

      foreach (PlacedEvent entry in all(map).Where(e => e.kind != SIGNS))
      {
         if (Cells.of(entry.data.get("at")) is not Cell at)
         {
            continue;
         }

         string where = $"map {map_name}: {KINDS[entry.kind]} {entry.index}";
         bool starts_there = entry.kind == TRIGGERS ||
            (entry.data.text("trigger") ?? STEP) is STEP or "press" or "arrow";

         if (starts_there && blocks(map, at) == true)
         {
            found.Add(new MapNotice(false, $"{where} is on a cell with collision; the walker can never arrive there",
                                    map_name, at));
         }

         if (entry.kind == TRIGGERS && immediate_problem(entry.data, waiting) is string problem)
         {
            found.Add(new MapNotice(true, $"{where}: {problem}", map_name, at));
         }

         if (entry.kind == WARPS && door_front(entry.data) is Cell front && blocks(map, front) != false)
         {
            found.Add(new MapNotice(false, $"map {map_name}: door warp {entry.index} is opened from {front.x}, " +
                                           $"{front.y}, which the walker cannot stand on", map_name, at));
         }
      }

      return found;
   }

   /// <summary>Whether a cell has collision; null when it is not painted.</summary>
   private static bool? blocks(JsonObject map, Cell cell)
   {
      return MapCells.get_attribute(map, cell) is long found
         ? AttributeCell.get(found, AttributeField.Collision) != 0
         : null;
   }
}
