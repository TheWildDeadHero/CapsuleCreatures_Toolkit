using System.Collections.Frozen;
using System.Numerics;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Compilers.Overworld;

/// <summary>An event of a map as the engine finds it.</summary>
/// <param name="local">Its cell inside its chunk: x, and y four bits higher.</param>
/// <param name="kind">0 warp, 1 trigger, 2 sign.</param>
/// <param name="elevation">Its level.</param>
/// <param name="direction">Its direction and its mode bits.</param>
/// <param name="target">The warp's or script's number.</param>
/// <param name="condition">The flag's or variable's number, or <see cref="Rules.NONE"/>.</param>
/// <param name="value">The variable's value.</param>
public sealed record CompiledEvent(int local, int kind, int elevation, int direction, int target, int condition,
                                   int value);

/// <summary>A warp's destination.</summary>
/// <param name="map">The map's number, or 0xFFFF for the one the game chooses.</param>
/// <param name="x">Where the player arrives.</param>
/// <param name="y">The same, down.</param>
/// <param name="transition">The transition's number, or 0xFF for the world's own.</param>
/// <param name="number">The destination warp's number.</param>
/// <param name="origin">The warp's own cell.</param>
public sealed record CompiledWarp(int map, int x, int y, int transition, int number, Cell origin);

/// <summary>A door that a warp names itself.</summary>
/// <param name="cell">The warp's cell.</param>
/// <param name="key">The door's asset key.</param>
/// <param name="door">"door:NAME".</param>
public sealed record WarpDoor(Cell cell, uint key, string door);

/// <summary>A map's events.</summary>
/// <param name="area">The number of the map whose area it is in.</param>
/// <param name="events">Its events, by chunk and cell.</param>
/// <param name="warps">Its warps.</param>
/// <param name="ranges">Per chunk with events: the first of them and their number.</param>
/// <param name="doors">Doors its warps name.</param>
public sealed record MapEvents(int area, IReadOnlyList<CompiledEvent> events, IReadOnlyList<CompiledWarp> warps,
                               IReadOnlyDictionary<int, (int first, int count)> ranges, IReadOnlyList<WarpDoor> doors);

/// <summary>A script run every so many steps.</summary>
/// <param name="name">Its name.</param>
/// <param name="period">Steps between two runs, a power of two.</param>
/// <param name="phase">The step of the period it runs on.</param>
public sealed record StepHook(string name, int period, int phase);

/// <summary>What a map's cells tell its events and objects.</summary>
/// <param name="is_painted">Whether something can stand on a cell.</param>
/// <param name="chunks">The map's chunk positions, by row, then column.</param>
public sealed record MapGround(Func<Cell, bool> is_painted, IReadOnlyList<Cell> chunks)
{
   /// <summary>The ground of a map manifest.</summary>
   public static MapGround of(JsonObject map)
   {
      List<Cell> chunks = map.array("chunks")?.objects().Select(c => c.array("at")).OfType<JsonArray>()
                             .Where(at => at is [long, long]).Select(at =>
                                                                     new Cell((int)(long)at[0]!, (int)(long)at[1]!))
                             .Distinct().OrderBy(c => c.y).ThenBy(c => c.x).ToList() ?? [];
      return new MapGround(cell => takes_events(map, cell), chunks.Count > 0 ? chunks : [new Cell(0, 0)]);
   }

   /// <summary>Whether a cell can hold an event: painted, or any cell when the map allows it.</summary>
   private static bool takes_events(JsonObject map, Cell cell)
   {
      return Rules.flag(map, "unpainted_events", false, "unpainted_events must be true or false") ||
             MapGround.painted(map, cell);
   }

   /// <summary>Whether a map manifest has attributes at a cell.</summary>
   public static bool painted(JsonObject map, Cell cell)
   {
      Cell chunk = MapCells.chunk_of(cell);
      JsonObject? found = map.array("chunks")?.objects().FirstOrDefault(
         c => c.array("at") is [long x, long y] && x == chunk.x && y == chunk.y);
      JsonArray? row = found?.array("cells")?.ElementAtOrDefault(cell.y & MapFormat.CHUNK_MASK) as JsonArray;
      return row?.ElementAtOrDefault(cell.x & MapFormat.CHUNK_MASK) is not null;
   }
}

/// <summary>Compiles the warps, triggers and signs of a world's maps, and its step hooks.</summary>
public static class EventCompiler
{
   /// <summary>Transitions between two maps.</summary>
   public static readonly IReadOnlyList<string> TRANSITIONS =
      ["none", "fade", "white", "mosaic", "wipe_h", "wipe_v", "box"];

   /// <summary>How a warp starts.</summary>
   public static readonly IReadOnlyList<string> WARP_TRIGGERS = ["step", "press", "arrow", "door", "none"];

   /// <summary>When a trigger's script runs.</summary>
   public static readonly IReadOnlyList<string> TRIGGER_RUNS = ["step", "immediate"];

   /// <summary>The destination of a warp the game chooses.</summary>
   public const string DYNAMIC = "dynamic";

   /// <summary>Warps of a map.</summary>
   public const int MAX_WARPS = 255;

   /// <summary>Step hooks of a world.</summary>
   public const int MAX_STEP_HOOKS = 32;

   private const int WARP = 0;
   private const int TRIGGER = 1;
   private const int SIGN = 2;
   private const int ANY_DIRECTION = 4;
   private const int NEEDS_FACING = 0x10;
   private const int FROM_ADJACENT = 0x20;
   private const int IMMEDIATE = 0x40;
   private const int DEFAULT_TRANSITION = 0xFF;
   private const int MAX_EVENTS = 0xFFFF;
   private const int MAX_CHUNK_EVENTS = 255;
   private const int MAX_HOOK_PERIOD = 32768;
   private const int LOCAL_Y_SHIFT = 4;

   private static readonly FrozenSet<string> event_keys = ["warps", "triggers", "signs"];
   private static readonly FrozenSet<string> warp_keys =
      ["at", "elevation", "to", "warp", "trigger", "direction", "transition", "door"];
   private static readonly FrozenSet<string> trigger_keys = ["at", "elevation", "script", "var", "value", "run"];
   private static readonly FrozenSet<string> sign_keys = ["at", "elevation", "script", "facing", "flag"];
   private static readonly FrozenSet<string> hook_keys = ["name", "period", "phase"];

   /// <summary>An event's own checks passed: where it stands and what it says.</summary>
   private sealed record Placed(JsonObject data, Cell cell, int elevation, string where);

   /// <summary>A map's events after the checks of their shape.</summary>
   /// <param name="area">The map whose area it is in.</param>
   /// <param name="lists">Warps, triggers and signs.</param>
   private sealed record MapPlan(string area, List<Placed>[] lists);

   private sealed record Found(Cell cell, CompiledEvent entry, string where);

   /// <summary>Compiles the events of every map.</summary>
   /// <param name="maps">The maps' manifests.</param>
   /// <param name="names">The scripts' names.</param>
   /// <param name="grounds">The maps' cells.</param>
   public static OrderedDictionary<string, MapEvents> compile(IReadOnlyDictionary<string, JsonObject> maps,
                                                              ScriptNames names,
                                                              IReadOnlyDictionary<string, MapGround> grounds)
   {
      List<string> map_names = maps.Keys.ToList();
      Dictionary<string, MapPlan> plans = maps.ToDictionary(m => m.Key, m => plan(m.Key, m.Value, map_names));
      OrderedDictionary<string, MapEvents> compiled = [];

      foreach (string name in map_names)
      {
         compiled[name] = compile_map(name, plans, map_names, names, grounds);
      }

      return compiled;
   }

   private static MapPlan plan(string name, JsonObject map, List<string> map_names)
   {
      string where = $"map {JsonText.repr(name)}";
      object? area = map.get("area", name);

      if (!map_names.holds(area))
      {
         throw new ManifestError($"{where}: area {JsonText.repr(area)} is not a map of the world");
      }

      JsonObject events = Rules.keys(map.get("events", new JsonObject()), event_keys, $"{where} events");
      List<Placed>[] lists =
      [
         placed(events, "warps", "warp", warp_keys, where), placed(events, "triggers", "trigger", trigger_keys, where),
         placed(events, "signs", "sign", sign_keys, where),
      ];
      return lists[WARP].Count <= MAX_WARPS ? new MapPlan((string)area!, lists) : throw new ManifestError(
         $"{where}: {lists[WARP].Count} warps; at most {MAX_WARPS}");
   }

   private static List<Placed> placed(JsonObject events, string key, string kind, FrozenSet<string> allowed,
                                      string where)
   {
      return Manifests.list(events, key, $"{where} events: {key} must be a list").Select((raw, i) =>
      {
         string at = $"{where} {kind} {i}";
         JsonObject data = Rules.keys(raw, allowed, at);
         (int x, int y) = Rules.cell(data, at);
         return new Placed(data, new Cell(x, y), Manifests.integer(data.get("elevation", 0L), 0, Rules.MAX_ELEVATION,
                                                                   $"{at} elevation"), at);
      }).ToList();
   }

   private static MapEvents compile_map(string name, Dictionary<string, MapPlan> plans, List<string> map_names,
                                        ScriptNames names, IReadOnlyDictionary<string, MapGround> grounds)
   {
      MapPlan own = plans[name];
      string root = plans[own.area].area;

      if (root != own.area)
      {
         throw new ManifestError($"map {JsonText.repr(name)}: area {JsonText.repr(own.area)} is itself in area " +
                                 $"{JsonText.repr(root)}; name the outdoor map at the root");
      }

      List<Found> found = [];
      List<WarpDoor> doors = [];
      List<CompiledWarp> warps = [];

      foreach (Placed warp in own.lists[WARP])
      {
         (CompiledWarp target, int? direction) = compile_warp(warp, plans, map_names, grounds, doors);

         if (direction is int mode)
         {
            found.Add(new Found(warp.cell, new CompiledEvent(0, WARP, warp.elevation, mode, warps.Count, Rules.NONE, 0),
                                warp.where));
         }

         warps.Add(target);
      }

      found.AddRange(own.lists[TRIGGER].Select(t => new Found(t.cell, compile_trigger(t, names), t.where)));
      found.AddRange(own.lists[SIGN].Select(s => new Found(s.cell, compile_sign(s, names), s.where)));
      check_cells(found, grounds[name]);
      (List<CompiledEvent> events, Dictionary<int, (int, int)> ranges) = bucket(name, found, grounds[name].chunks);
      return new MapEvents(map_names.IndexOf(own.area), events, warps, ranges, doors);
   }

   /// <summary>A warp's destination and its direction with the mode bits (null: it only receives).</summary>
   private static (CompiledWarp target, int? direction) compile_warp(
      Placed warp, Dictionary<string, MapPlan> plans, List<string> map_names,
      IReadOnlyDictionary<string, MapGround> grounds, List<WarpDoor> doors)
   {
      string where = warp.where;
      object? to = warp.data.get("to");
      int number = Manifests.integer(warp.data.get("warp"), 0, MAX_WARPS - 1, $"{where} warp");
      (int map, Cell cell) = (Rules.NONE, new Cell(number, 0));

      if (to is not DYNAMIC)
      {
         map = map_names.position(to);

         if (map < 0)
         {
            throw new ManifestError($"{where}: to must name a map of the world (or 'dynamic'), got " +
                                    JsonText.repr(to));
         }

         List<Placed> others = plans[map_names[map]].lists[WARP];

         if (number >= others.Count)
         {
            throw new ManifestError($"{where}: map {JsonText.repr(to)} has {others.Count} warp(s); there is no warp " +
                                    $"{number}");
         }

         cell = others[number].cell;

         if (!grounds[map_names[map]].is_painted(cell))
         {
            throw new ManifestError($"{where}: lands on {to} {cell.x},{cell.y}, which is not a painted cell");
         }
      }

      object? trigger = warp.data.get("trigger", "step");

      if (!WARP_TRIGGERS.holds(trigger))
      {
         throw new ManifestError($"{where}: trigger must be one of {string.Join(", ", WARP_TRIGGERS)}");
      }

      int direction = ANY_DIRECTION;

      if (trigger is "press" or "arrow" or "door")
      {
         direction = Rules.DIRECTIONS.position(warp.data.get("direction"));

         if (direction < 0)
         {
            throw new ManifestError(
               $"{where}: a {trigger} warp needs a direction ({string.Join(", ", Rules.DIRECTIONS)})");
         }

         direction |= trigger switch
         {
            "arrow" => NEEDS_FACING,
            "door" => FROM_ADJACENT,
            _ => 0,
         };
      }
      else if (warp.data.ContainsKey("direction"))
      {
         throw new ManifestError($"{where}: direction is for press, arrow and door warps");
      }

      object? transition = warp.data.get("transition");

      if (transition is not null && !TRANSITIONS.holds(transition))
      {
         throw new ManifestError($"{where}: transition must be one of {string.Join(", ", TRANSITIONS)}");
      }

      if (warp.data.TryGetValue("door", out object? raw))
      {
         doors.Add(raw is string door && door.StartsWith(Rules.DOOR)
                      ? new WarpDoor(warp.cell, Rules.key_of(door, where), door)
                      : throw new ManifestError($"{where}: door names a door asset (\"door:NAME\"), got " +
                                                JsonText.repr(raw)));
      }

      int number_of_transition = transition is null ? DEFAULT_TRANSITION : TRANSITIONS.position(transition);
      return (new CompiledWarp(map, cell.x, cell.y, number_of_transition, number, warp.cell),
              trigger is "none" ? null : direction);
   }

   private static CompiledEvent compile_trigger(Placed trigger, ScriptNames names)
   {
      string where = trigger.where;
      JsonObject data = trigger.data;
      int script = names.script(data.get("script"), where);
      (int condition, int value) = (Rules.NONE, 0);

      if (data.ContainsKey("var"))
      {
         ScriptVariable variable = names.variable(data["var"], where);
         value = Manifests.integer(data.get("value"), int.MinValue, int.MaxValue, $"{where} value");

         if (value < variable.lowest || value > variable.highest)
         {
            throw new ManifestError($"{where}: {value} is outside {data["var"]}'s range {variable.lowest}.." +
                                    $"{variable.highest}; it would never fire");
         }

         condition = variable.id;
      }
      else if (data.ContainsKey("value"))
      {
         throw new ManifestError($"{where}: value needs var");
      }

      object? run = data.get("run", TRIGGER_RUNS[0]);

      if (!TRIGGER_RUNS.holds(run))
      {
         throw new ManifestError($"{where}: run must be one of {string.Join(", ", TRIGGER_RUNS)}");
      }

      bool is_immediate = TRIGGER_RUNS.position(run) > 0;

      if (is_immediate && names.waiting.Contains(data.text("script")!))
      {
         throw new ManifestError($"{where}: an immediate trigger runs its script to its end at once; " +
                                 $"{data.text("script")} may wait");
      }

      return new CompiledEvent(0, TRIGGER, trigger.elevation, ANY_DIRECTION | (is_immediate ? IMMEDIATE : 0), script,
                               condition, value);
   }

   private static CompiledEvent compile_sign(Placed sign, ScriptNames names)
   {
      int script = names.script(sign.data.get("script"), sign.where);
      object? facing = sign.data.get("facing", "any");

      if (facing is not "any" && !Rules.DIRECTIONS.holds(facing))
      {
         throw new ManifestError($"{sign.where}: facing must be any or one of {string.Join(", ", Rules.DIRECTIONS)}");
      }

      int flag = sign.data.ContainsKey("flag") ? names.flag(sign.data["flag"], sign.where) : Rules.NONE;
      return new CompiledEvent(0, SIGN, sign.elevation,
                               facing is "any" ? ANY_DIRECTION : Rules.DIRECTIONS.position(facing), script, flag, 0);
   }

   private static void check_cells(List<Found> found, MapGround ground)
   {
      HashSet<(Cell cell, int elevation)> warps = [];

      foreach (Found item in found)
      {
         if (item.entry.kind != SIGN && !ground.is_painted(item.cell))
         {
            throw new ManifestError($"{item.where}: cell {item.cell.x},{item.cell.y} is not painted (the walker can " +
                                    "never stand there)");
         }

         if (item.entry.kind == WARP && !warps.Add((item.cell, item.entry.elevation)))
         {
            throw new ManifestError($"{item.where}: another warp on {item.cell.x},{item.cell.y} at the same " +
                                    "elevation");
         }
      }
   }

   private static (List<CompiledEvent>, Dictionary<int, (int, int)>) bucket(string name, List<Found> found,
                                                                            IReadOnlyList<Cell> chunks)
   {
      List<(int chunk, int order, CompiledEvent entry)> sorted = found.Select(item =>
      {
         int chunk = chunks.ToList().IndexOf(MapCells.chunk_of(item.cell));

         if (chunk < 0)
         {
            throw new ManifestError(
               $"{item.where}: cell {item.cell.x},{item.cell.y} is outside the map's chunks");
         }

         (int x, int y) = (item.cell.x & MapFormat.CHUNK_MASK, item.cell.y & MapFormat.CHUNK_MASK);
         return (chunk, y * MapFormat.CHUNK + x, item.entry with { local = x | y << LOCAL_Y_SHIFT });
      }).OrderBy(e => e.chunk).ThenBy(e => e.Item2).ThenBy(e => e.Item3.kind).ToList();

      if (sorted.Count > MAX_EVENTS)
      {
         throw new ManifestError($"map {JsonText.repr(name)}: {sorted.Count} events; at most {MAX_EVENTS}");
      }

      Dictionary<int, (int first, int count)> ranges = [];

      for (int i = 0; i < sorted.Count; i++)
      {
         (int first, int count) = ranges.GetValueOrDefault(sorted[i].chunk, (i, 0));
         ranges[sorted[i].chunk] = (first, count + 1);
      }

      foreach ((int chunk, (_, int count)) in ranges)
      {
         if (count > MAX_CHUNK_EVENTS)
         {
            throw new ManifestError($"map {JsonText.repr(name)}: chunk {chunks[chunk].x},{chunks[chunk].y} has " +
                                    $"{count} events; at most {MAX_CHUNK_EVENTS}");
         }
      }

      return (sorted.Select(e => e.entry).ToList(), ranges);
   }

   /// <summary>The world's step hooks; those without a phase get a free one.</summary>
   public static List<StepHook> step_hooks(object? raw)
   {
      if (raw is null)
      {
         return [];
      }

      if (raw is not JsonArray { Count: <= MAX_STEP_HOOKS } listed)
      {
         throw new ManifestError($"world step_hooks: a list of up to {MAX_STEP_HOOKS} hooks");
      }

      List<(string name, int period, int? phase)> parsed = [];

      for (int i = 0; i < listed.Count; i++)
      {
         string where = $"world step hook {i}";
         JsonObject hook = Rules.keys(listed[i], hook_keys, where);

         if (hook.text("name") is not string name || !Rules.is_identifier(name) || parsed.Any(p => p.name == name))
         {
            throw new ManifestError($"{where}: needs a unique identifier name");
         }

         int period = Manifests.integer(hook.get("period"), 1, MAX_HOOK_PERIOD, $"{where} period");

         if (!BitOperations.IsPow2(period))
         {
            throw new ManifestError($"{where}: period {period} is not a power of two (a counter of its own is game " +
                                    "code)");
         }

         parsed.Add((name, period, hook.TryGetValue("phase", out object? phase)
                                      ? Manifests.integer(phase, 0, period - 1, $"{where} phase")
                                      : null));
      }

      HashSet<(int period, int phase)> used =
         parsed.Where(p => p.phase is not null).Select(p => (p.period, p.phase!.Value)).ToHashSet();
      return parsed.Select(p =>
      {
         int free = Enumerable.Range(0, p.period).Where(n => !used.Contains((p.period, n))).DefaultIfEmpty(0).First();
         int phase = p.phase ?? free;
         used.Add((p.period, phase));
         return new StepHook(p.name, p.period, phase);
      }).ToList();
   }

   /// <summary>Refuses maps or objects whose names become the same identifier in the generated header.</summary>
   public static void check_ids(IReadOnlyList<string> map_names, IReadOnlyDictionary<string, MapObjects> objects)
   {
      Dictionary<string, string> seen = [];

      foreach (string name in map_names)
      {
         string id = Rules.id_name(name);

         if (!seen.TryAdd(id, name))
         {
            throw new ManifestError($"maps {JsonText.repr(seen[id])} and {JsonText.repr(name)} both become MAP_{id} " +
                                    "in world_ids.h; rename one");
         }
      }

      Dictionary<string, string> taken = [];

      foreach (string name in map_names)
      {
         foreach (string item in objects.GetValueOrDefault(name)?.names ?? [])
         {
            string id = $"OBJ_{Rules.id_name(name)}_{Rules.id_name(item)}";
            string owner = $"map {JsonText.repr(name)} object {JsonText.repr(item)}";

            if (!taken.TryAdd(id, owner))
            {
               throw new ManifestError($"{owner} and {taken[id]} both become {id} in world_ids.h; rename one");
            }
         }
      }
   }
}
