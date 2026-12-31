using System.Collections.Frozen;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Compilers.Overworld;

/// <summary>How an object moves.</summary>
/// <param name="movement">An index into <see cref="ObjectCompiler.MOVEMENTS"/>.</param>
/// <param name="range">Cells it may go away from its place: across, and down four bits higher.</param>
/// <param name="route">Its route's number, or <see cref="Rules.NONE"/>.</param>
/// <param name="argument">The movement's argument.</param>
/// <param name="flags">The movement's option bits.</param>
public sealed record ObjectMovement(int movement, int range, int route, int argument, int flags);

/// <summary>An object of a map.</summary>
public sealed record CompiledObject
{
   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>Its cell.</summary>
   public required Cell cell { get; init; }

   /// <summary>Its sprite, "sprite:NAME".</summary>
   public required string sprite { get; init; }

   /// <summary>The sprite's asset key.</summary>
   public required uint sprite_key { get; init; }

   /// <summary>Its level.</summary>
   public required int elevation { get; init; }

   /// <summary>The direction it faces.</summary>
   public required int facing { get; init; }

   /// <summary>How it moves.</summary>
   public required ObjectMovement movement { get; init; }

   /// <summary>Its speed and, four bits higher, its frequency.</summary>
   public required int motion { get; init; }

   /// <summary>Its options' bits.</summary>
   public required int options { get; init; }

   /// <summary>What starts its script.</summary>
   public required int trigger { get; init; }

   /// <summary>Its script's number, or <see cref="Rules.NONE"/>.</summary>
   public required int script { get; init; }

   /// <summary>The flag that hides it.</summary>
   public required int flag { get; init; }

   /// <summary>Its kind: 0 for none, else 1 and up.</summary>
   public required int kind { get; init; }

   /// <summary>Cells a spotter sees.</summary>
   public required int sight { get; init; }

   /// <summary>The flag that ends a spotter's sight.</summary>
   public required int until { get; init; }

   /// <summary>Whether a spotter waits for a second one.</summary>
   public required bool is_pair { get; init; }

   /// <summary>Its first page's number in the map.</summary>
   public required int first_page { get; init; }

   /// <summary>Its number of pages.</summary>
   public required int page_count { get; init; }

   /// <summary>Whether it has self switches of its own.</summary>
   public required bool uses_self { get; init; }
}

/// <summary>What an object becomes under a condition. Only the fields of <see cref="fields"/> are set.</summary>
public sealed record CompiledPage
{
   /// <summary>The fields it sets, as bits.</summary>
   public int fields { get; init; }

   /// <summary>The flag it needs.</summary>
   public int flag { get; init; } = Rules.NONE;

   /// <summary>The variable it needs.</summary>
   public int variable { get; init; } = Rules.NONE;

   /// <summary>The variable's value.</summary>
   public int value { get; init; }

   /// <summary>1 when the variable must equal the value.</summary>
   public int condition { get; init; }

   /// <summary>The self switches it needs, as bits.</summary>
   public int self_mask { get; init; }

   /// <summary>The sprite's asset key.</summary>
   public uint sprite_key { get; init; }

   /// <summary>The script's number.</summary>
   public int script { get; init; } = Rules.NONE;

   /// <summary>How it moves.</summary>
   public ObjectMovement movement { get; init; } = new(0, ObjectCompiler.DEFAULT_RANGE, Rules.NONE, 0, 0);

   /// <summary>The direction it faces.</summary>
   public int facing { get; init; }

   /// <summary>What starts its script.</summary>
   public int trigger { get; init; }

   /// <summary>Its speed and frequency.</summary>
   public int motion { get; init; } = ObjectCompiler.DEFAULT_MOTION;

   /// <summary>Its options' bits.</summary>
   public int options { get; init; } = RouteCompiler.DEFAULT_OPTIONS;
}

/// <summary>A map's objects.</summary>
/// <param name="objects">The objects.</param>
/// <param name="pages">The pages of all of them.</param>
/// <param name="routes">The move routes, each once.</param>
public sealed record MapObjects(IReadOnlyList<CompiledObject> objects, IReadOnlyList<CompiledPage> pages,
                                IReadOnlyList<byte[]> routes)
{
   /// <summary>The objects' names, in the order of their local ids.</summary>
   public IReadOnlyList<string> names => objects.Select(o => o.name).ToList();
}

/// <summary>Compiles the objects of a world's maps.</summary>
public sealed class ObjectCompiler
{
   /// <summary>Movements, in the engine's order.</summary>
   public static readonly IReadOnlyList<string> MOVEMENTS =
      ["static", "look_around", "wander", "pace_vertical", "pace_horizontal", "schedule", "approach", "custom", "turn",
       "roam", "rotate", "patrol", "circuit", "mirror", "in_place", "invisible"];

   /// <summary>The arguments each movement takes; one that isn't listed takes none at all.</summary>
   public static readonly IReadOnlyDictionary<string, IReadOnlyList<string>> MOVEMENT_ARGUMENTS =
      new OrderedDictionary<string, IReadOnlyList<string>>
      {
         ["static"] = ["keep_facing"], ["turn"] = ["choices", "delays", "watch_runner"],
         ["roam"] = ["choices", "delays"], ["rotate"] = ["clockwise", "watch_runner"], ["patrol"] = [],
         ["circuit"] = ["legs"], ["mirror"] = ["facing", "keep_to"], ["in_place"] = ["pace"], ["invisible"] = [],
      };

   /// <summary>Lengths of the pause between two turns.</summary>
   public static readonly IReadOnlyList<string> DELAYS = ["medium", "short"];

   /// <summary>Paces of walking on the spot.</summary>
   public static readonly IReadOnlyList<string> PACES = ["slow", "walk", "jog", "run"];

   /// <summary>What starts an object's script.</summary>
   public static readonly IReadOnlyList<string> TRIGGERS =
      ["action", "player_touch", "event_touch", "autorun", "parallel"];

   /// <summary>The self switches.</summary>
   public static readonly IReadOnlyList<string> SELF_SWITCHES = ["A", "B", "C", "D"];

   /// <summary>Objects of a map.</summary>
   public const int MAX_OBJECTS = 15;

   /// <summary>Objects of a map that spawns them near the player only.</summary>
   public const int MAX_VIEW_OBJECTS = 64;

   /// <summary>Cells a spotter can see.</summary>
   public const int MAX_SIGHT = 8;

   /// <summary>Cells an object can go away from its place.</summary>
   public const int MAX_RANGE = 15;

   /// <summary>Speed of an object that names none.</summary>
   public const int DEFAULT_SPEED = 2;

   /// <summary>Frequency of an object that names none.</summary>
   public const int DEFAULT_FREQUENCY = 3;

   /// <summary>Pages of an object.</summary>
   public const int MAX_OBJECT_PAGES = 254;

   internal const int DEFAULT_RANGE = 1 | 1 << RANGE_Y_SHIFT;
   internal const int DEFAULT_MOTION = DEFAULT_SPEED | DEFAULT_FREQUENCY << FREQUENCY_SHIFT;

   private const int RANGE_Y_SHIFT = 4;
   private const int FREQUENCY_SHIFT = 4;
   private const int LEG_SHIFT = 2;
   private const int LEGS = 4;
   private const int TWO_CHOICES = 2;
   private const int DELAYS_SHIFT = 4;
   private const int HAS_TWO_CHOICES = 1;
   private const int IS_CLOCKWISE = 1;
   private const int WATCHES_RUNNER = 0x40;
   private const int KEEPS_FACING = 0x80;
   private const int MIRROR_CLASS_SHIFT = 2;
   private const int MAX_MIRROR_CLASS = 6;
   private const int MAX_PARALLEL = 4;
   private const int MAX_PAGES = 0xFFFF;
   private const int MAX_ROUTES = 0xFFFE;
   private const int MAX_SELF_BITS = 0xFFFE;
   private const int BRIDGE = Rules.MAX_ELEVATION;

   private const int SETS_SPRITE = 1;
   private const int SETS_SCRIPT = 2;
   private const int SETS_MOVEMENT = 4;
   private const int SETS_FACING = 8;
   private const int SETS_TRIGGER = 16;
   private const int SETS_MOTION = 32;
   private const int SETS_OPTIONS = 64;
   private const int HIDES = 128;

   private static readonly int AUTORUN = TRIGGERS.position("autorun");
   private static readonly int PARALLEL = TRIGGERS.position("parallel");
   private static readonly int CUSTOM = MOVEMENTS.position("custom");

   private static readonly FrozenSet<string> object_keys =
      ["name", "at", "elevation", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options",
       "script", "trigger", "flag", "self_switches", "spotter", "pages", "kind", "movement_args"];
   private static readonly FrozenSet<string> spotter_keys = ["sight", "until", "pair"];
   private static readonly FrozenSet<string> page_keys =
      ["when", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options", "script", "trigger",
       "hidden", "movement_args"];
   private static readonly FrozenSet<string> when_keys = ["flag", "var", "value", "equal", "self"];
   private static readonly FrozenSet<string> route_keys = ["steps", "repeat", "skip"];

   private readonly ScriptNames names;
   private readonly IReadOnlyList<string> kinds;
   private readonly IReadOnlyList<string> classes;
   private int self_users;

   private ObjectCompiler(ScriptNames names, IReadOnlyList<string> kinds, IReadOnlyList<string> classes)
   {
      this.names = names;
      this.kinds = kinds;
      this.classes = classes;
   }

   /// <summary>An object after the checks of its name and place.</summary>
   private sealed record Placed(JsonObject data, string name, Cell cell, string where, bool is_stacked);

   /// <summary>Compiles the objects of every map.</summary>
   /// <param name="maps">The maps' manifests.</param>
   /// <param name="names">The scripts' names.</param>
   /// <param name="grounds">The maps' cells.</param>
   /// <param name="kinds">The world's kinds of object.</param>
   /// <param name="classes">The world's vehicle classes.</param>
   public static OrderedDictionary<string, MapObjects> compile(IReadOnlyDictionary<string, JsonObject> maps,
                                                               ScriptNames names,
                                                               IReadOnlyDictionary<string, MapGround> grounds,
                                                               IReadOnlyList<string> kinds,
                                                               IReadOnlyList<string> classes)
   {
      OrderedDictionary<string, List<Placed>> placed = [];

      foreach ((string name, JsonObject map) in maps)
      {
         placed[name] = place(name, map);
      }

      ObjectCompiler compiler = new(names, kinds, classes);
      OrderedDictionary<string, MapObjects> compiled = [];

      foreach ((string name, List<Placed> objects) in placed)
      {
         compiled[name] = compiler.compile_map(name, objects, grounds[name]);
      }

      return compiled;
   }

   private static List<Placed> place(string name, JsonObject map)
   {
      string where = $"map {JsonText.repr(name)}";
      JsonArray listed = Manifests.list(map, "objects", $"{where}: objects must be a list");
      bool is_viewed = map.get("object_view") is not null;
      bool is_stacked = Rules.flag(map, "stacked_objects", false, $"{where}: stacked_objects must be true or false");
      int most = is_viewed ? MAX_VIEW_OBJECTS : MAX_OBJECTS;

      if (listed.Count > most)
      {
         throw new ManifestError($"{where}: {listed.Count} objects; at most {most}" +
                                 (is_viewed ? "" : " (sprite slots 1-15; an object_view allows 64)"));
      }

      HashSet<string> seen = [];
      return listed.Select((raw, i) =>
      {
         string at = $"{where} object {i}";
         JsonObject data = Rules.keys(raw, object_keys, at);

         if (data.text("name") is not string given || !Rules.is_identifier(given) || !given.All(char.IsAscii))
         {
            throw new ManifestError($"{at}: needs a name that is an identifier");
         }

         if (!seen.Add(given))
         {
            throw new ManifestError($"{at}: another object is named {JsonText.repr(given)}");
         }

         at = $"{where} object {JsonText.repr(given)}";
         (int x, int y) = Rules.cell(data, at);
         return new Placed(data, given, new Cell(x, y), at, is_stacked);
      }).ToList();
   }

   private MapObjects compile_map(string map, List<Placed> placed, MapGround ground)
   {
      List<CompiledObject> objects = [];
      List<CompiledPage> pages = [];
      List<byte[]> routes = [];
      int parallel = 0;

      foreach (Placed item in placed)
      {
         string where = item.where;

         if (!ground.is_painted(item.cell))
         {
            string problem = ground.chunks.Contains(MapCells.chunk_of(item.cell)) ? "is not painted"
                                                                                  : "is outside the map's chunks";
            throw new ManifestError($"{where}: cell {item.cell.x},{item.cell.y} {problem}");
         }

         CompiledObject made = compile_object(item, objects, routes, pages.Count);
         List<CompiledPage> own = compile_pages(item, made, routes);
         pages.AddRange(own);

         if (made.trigger == PARALLEL ||
             own.Any(page => (page.fields & SETS_TRIGGER) != 0 && page.trigger == PARALLEL))
         {
            parallel++;

            if (parallel > MAX_PARALLEL)
            {
               throw new ManifestError($"{where}: map {JsonText.repr(map)} has more than {MAX_PARALLEL} objects that " +
                                       "can be parallel (overworld::kMaxParallel)");
            }
         }

         if (pages.Count > MAX_PAGES)
         {
            throw new ManifestError($"map {JsonText.repr(map)}: {pages.Count} object pages; at most {MAX_PAGES}");
         }

         IEnumerable<JsonObject> scripted = [item.data, .. item.data.array("pages")?.objects() ?? []];
         bool uses_self = made.uses_self || own.Any(page => page.self_mask != 0) ||
                          scripted.Any(one => one.text("script") is string script && names.self_users.Contains(script));
         self_users += uses_self ? 1 : 0;

         if (self_users * SELF_SWITCHES.Count > MAX_SELF_BITS)
         {
            throw new ManifestError("too many objects with self switches in the world");
         }

         objects.Add(made with { page_count = own.Count, uses_self = uses_self });
      }

      return new MapObjects(objects, pages, routes);
   }

   private CompiledObject compile_object(Placed item, List<CompiledObject> before, List<byte[]> routes, int first_page)
   {
      (JsonObject data, string where) = (item.data, item.where);
      int elevation = Manifests.integer(data.get("elevation", 0L), 0, Rules.MAX_ELEVATION, $"{where} elevation");

      if (!item.is_stacked && before.Find(o => o.cell == item.cell && do_meet(o.elevation, elevation)) is { } other)
      {
         throw new ManifestError($"{where}: object {JsonText.repr(other.name)} stands on {item.cell.x},{item.cell.y} " +
                                 "on a level that meets this one");
      }

      uint key = sprite(data.get("sprite"), where);
      int facing = direction(data.get("facing", "down"), $"{where} facing");
      ObjectMovement movement = read_movement(data, routes, where, null);
      int motion = read_motion(data, where);
      int options = read_options(data.get("options", new JsonObject()), where);
      int trigger = read_trigger(data.get("trigger", "action"), $"{where} trigger");
      int script = data.ContainsKey("script") ? names.script(data["script"], $"{where} script") : Rules.NONE;
      need_script(trigger, script, where);
      int flag = data.ContainsKey("flag") ? names.flag(data["flag"], $"{where} flag") : Rules.NONE;
      int kind = 0;

      if (data.TryGetValue("kind", out object? named))
      {
         kind = kinds.position(named) + 1;

         if (kind == 0)
         {
            throw new ManifestError($"{where}: kind must be one of the world's object_kinds ({kinds.listed()}), got " +
                                    JsonText.repr(named));
         }
      }

      (int sight, int until, bool is_pair) = read_spotter(data, script, where);
      return new CompiledObject
      {
         name = item.name, cell = item.cell, sprite = (string)data["sprite"]!, sprite_key = key, elevation = elevation,
         facing = facing, movement = movement, motion = motion, options = options, trigger = trigger, script = script,
         flag = flag, kind = kind, sight = sight, until = until, is_pair = is_pair, first_page = first_page,
         page_count = 0,
         uses_self = Rules.flag(data, "self_switches", false, $"{where}: self_switches must be true or false"),
      };
   }

   private static bool do_meet(int a, int b) => a is 0 or BRIDGE || b is 0 or BRIDGE || a == b;

   private static void need_script(int trigger, int script, string where)
   {
      if ((trigger == AUTORUN || trigger == PARALLEL) && script == Rules.NONE)
      {
         throw new ManifestError($"{where}: {TRIGGERS[trigger]} objects need a script");
      }
   }

   private (int sight, int until, bool is_pair) read_spotter(JsonObject data, int script, string where)
   {
      if (!data.TryGetValue("spotter", out object? raw))
      {
         return (0, Rules.NONE, false);
      }

      JsonObject spotter = Rules.keys(raw, spotter_keys, $"{where} spotter");
      int sight = Manifests.integer(spotter.get("sight"), 1, MAX_SIGHT, $"{where} spotter sight");

      if (!spotter.ContainsKey("until"))
      {
         throw new ManifestError($"{where}: a spotter needs its until flag (its sight stays on until the flag is " +
                                 "set, so without one it would spot the player again and again)");
      }

      int until = names.flag(spotter["until"], $"{where} spotter until");
      bool is_pair = Rules.flag(spotter, "pair", false, $"{where}: spotter pair must be true or false");
      return script != Rules.NONE ? (sight, until, is_pair) : throw new ManifestError(
         $"{where}: a spotter needs a script (it runs when the spotter sees the player)");
   }

   // -- pages -----------------------------------------------------------------------------------------------------

   private List<CompiledPage> compile_pages(Placed item, CompiledObject made, List<byte[]> routes)
   {
      if (item.data.get("pages", new JsonArray()) is not JsonArray { Count: <= MAX_OBJECT_PAGES } listed)
      {
         throw new ManifestError($"{item.where}: pages must be a list of at most {MAX_OBJECT_PAGES}");
      }

      return listed.Select((raw, i) =>
      {
         string where = $"{item.where} page {i + 1}";
         CompiledPage page = compile_page(Rules.keys(raw, page_keys, where), made.movement, routes, where);

         if ((page.fields & HIDES) == 0)
         {
            need_script((page.fields & SETS_TRIGGER) != 0 ? page.trigger : made.trigger,
                        (page.fields & SETS_SCRIPT) != 0 ? page.script : made.script, where);
         }

         return page;
      }).ToList();
   }

   private CompiledPage compile_page(JsonObject data, ObjectMovement base_movement, List<byte[]> routes, string where)
   {
      CompiledPage page = read_condition(data.get("when"), where);

      if (Rules.flag(data, "hidden", false, $"{where}: hidden must be true or false"))
      {
         List<string> extra =
            data.Keys.Where(k => k is not ("when" or "hidden")).Order(StringComparer.Ordinal).ToList();
         return extra.Count == 0 ? page with { fields = HIDES } : throw new ManifestError(
            $"{where}: a hidden page sets nothing else ({string.Join(", ", extra)})");
      }

      int fields = 0;

      bool sets(int field, params string[] keys)
      {
         bool is_given = keys.Any(data.ContainsKey);
         fields |= is_given ? field : 0;
         return is_given;
      }

      if (sets(SETS_SPRITE, "sprite"))
      {
         page = page with { sprite_key = sprite(data["sprite"], where) };
      }

      if (sets(SETS_SCRIPT, "script"))
      {
         page = page with { script = names.script(data["script"], $"{where} script") };
      }

      if (sets(SETS_MOVEMENT, "movement", "range", "route", "movement_args"))
      {
         JsonObject moving = data;

         if (data.ContainsKey("route") && !data.ContainsKey("movement"))
         {
            moving = JsonValues.copy_object(data);
            moving["movement"] = "custom";
         }

         page = page with { movement = read_movement(moving, routes, where, base_movement) };
      }

      if (sets(SETS_FACING, "facing"))
      {
         page = page with { facing = direction(data["facing"], $"{where} facing") };
      }

      if (sets(SETS_TRIGGER, "trigger"))
      {
         page = page with { trigger = read_trigger(data["trigger"], $"{where} trigger") };
      }

      if (sets(SETS_MOTION, "speed", "frequency"))
      {
         page = page with { motion = read_motion(data, where) };
      }

      if (sets(SETS_OPTIONS, "options"))
      {
         page = page with { options = read_options(data["options"], where) };
      }

      return fields != 0 ? page with { fields = fields } : throw new ManifestError(
         $"{where}: changes nothing (give a field to replace, or hidden)");
   }

   private CompiledPage read_condition(object? raw, string where)
   {
      if (raw is null)
      {
         throw new ManifestError($"{where}: needs conditions (\"when\"); the object's own fields are the page " +
                                 "without any");
      }

      where = $"{where} when";
      JsonObject when = Rules.keys(raw, when_keys, where);
      CompiledPage page = new();

      if (when.ContainsKey("flag"))
      {
         page = page with { flag = names.flag(when["flag"], $"{where} flag") };
      }

      if (when.ContainsKey("var"))
      {
         ScriptVariable variable = names.variable(when["var"], $"{where} var");
         int value = Manifests.integer(when.get("value"), int.MinValue, int.MaxValue, $"{where} value");
         bool is_equal = Rules.flag(when, "equal", false, $"{where}: equal must be true or false");

         if (value > variable.highest || (is_equal && value < variable.lowest))
         {
            throw new ManifestError($"{where}: {when["var"]} ({variable.lowest}..{variable.highest}) can never " +
                                    $"{(is_equal ? "equal" : "reach")} {value}");
         }

         page = page with { variable = variable.id, value = value, condition = is_equal ? 1 : 0 };
      }
      else if (when.ContainsKey("value") || when.ContainsKey("equal"))
      {
         throw new ManifestError($"{where}: value and equal need var");
      }

      object? letters = when.get("self", new JsonArray());
      JsonArray? switches = letters is string one ? [one] : letters as JsonArray;

      if (switches is null || switches.Any(s => !SELF_SWITCHES.holds(s)))
      {
         throw new ManifestError($"{where}: self takes A, B, C or D (or a list of them)");
      }

      int mask = switches.Aggregate(0, (bits, s) => bits | 1 << SELF_SWITCHES.position(s));

      if (page.flag == Rules.NONE && page.variable == Rules.NONE && mask == 0)
      {
         throw new ManifestError($"{where}: give a flag, a var or self switches");
      }

      return page with { self_mask = mask };
   }

   // -- fields ----------------------------------------------------------------------------------------------------

   private static uint sprite(object? value, string where)
   {
      return value is string text && text.StartsWith(Rules.SPRITE)
         ? Rules.key_of(text, $"{where} sprite")
         : throw new ManifestError($"{where}: sprite must be a sprite asset reference, 'sprite:NAME'");
   }

   private static int direction(object? value, string where)
   {
      int found = Rules.DIRECTIONS.position(value);
      return found >= 0 ? found : throw new ManifestError(
         $"{where}: facing must be one of {string.Join(", ", Rules.DIRECTIONS)}, got {JsonText.repr(value)}");
   }

   private static int read_trigger(object? value, string where)
   {
      int found = TRIGGERS.position(value);
      return found >= 0 ? found : throw new ManifestError(
         $"{where}: trigger must be one of {string.Join(", ", TRIGGERS)}, got {JsonText.repr(value)}");
   }

   private static int read_motion(JsonObject data, string where)
   {
      int speed = Manifests.integer(data.get("speed", (long)DEFAULT_SPEED), 1, RouteCompiler.MAX_SPEED,
                                    $"{where} speed");
      return speed | Manifests.integer(data.get("frequency", (long)DEFAULT_FREQUENCY), 1, RouteCompiler.MAX_FREQUENCY,
                                       $"{where} frequency") << FREQUENCY_SHIFT;
   }

   private static int read_options(object? raw, string where)
   {
      if (raw is not JsonObject given)
      {
         throw new ManifestError($"{where}: options must be an object");
      }

      int bits = RouteCompiler.DEFAULT_OPTIONS;

      foreach ((string key, object? value) in given)
      {
         if (!RouteCompiler.OPTIONS.TryGetValue(key, out int bit))
         {
            throw new ManifestError($"{where} options: unknown option {JsonText.repr(key)} " +
                                    $"({string.Join(", ", RouteCompiler.OPTIONS.Keys)})");
         }

         bits = value switch
         {
            true => bits | bit,
            false => bits & ~bit,
            _ => throw new ManifestError($"{where} options: {key} must be true or false"),
         };
      }

      return bits;
   }

   private ObjectMovement read_movement(JsonObject data, List<byte[]> routes, string where, ObjectMovement? above)
   {
      int movement = data.ContainsKey("movement") ? movement_of(data["movement"], $"{where} movement")
                                                  : above?.movement ?? 0;
      int range = data.ContainsKey("range") ? read_range(data["range"], where) : above?.range ?? DEFAULT_RANGE;
      int route = Rules.NONE;

      if (data.ContainsKey("route"))
      {
         if (movement != CUSTOM)
         {
            throw new ManifestError($"{where}: a route needs movement 'custom'");
         }

         route = add_route(read_route(data["route"], where), routes);
      }
      else if (movement == CUSTOM)
      {
         route = above?.route ?? Rules.NONE;

         if (route == Rules.NONE)
         {
            throw new ManifestError($"{where}: movement 'custom' needs a route");
         }
      }

      (int argument, int flags) = data.ContainsKey("movement") || data.ContainsKey("movement_args")
         ? read_arguments(MOVEMENTS[movement], data.get("movement_args"), where)
         : (above?.argument ?? 0, above?.flags ?? 0);
      return new ObjectMovement(movement, range, route, argument, flags);
   }

   private static int movement_of(object? value, string where)
   {
      if (value is "schedule")
      {
         throw new ManifestError(
            $"{where}: movement 'schedule' needs the world clock (C-05), which is not built yet");
      }

      int found = MOVEMENTS.position(value);
      return found >= 0 ? found : throw new ManifestError(
         $"{where}: movement must be one of {string.Join(", ", MOVEMENTS.Where(m => m != "schedule"))}, got " +
         JsonText.repr(value));
   }

   private static int read_range(object? value, string where)
   {
      if (value is not JsonArray { Count: 2 } sides)
      {
         throw new ManifestError($"{where}: range must be [x, y]");
      }

      return Manifests.integer(sides[0], 0, MAX_RANGE, $"{where} range") |
             Manifests.integer(sides[1], 0, MAX_RANGE, $"{where} range") << RANGE_Y_SHIFT;
   }

   private byte[] read_route(object? raw, string where)
   {
      where = $"{where} route";
      JsonObject route = Rules.keys(raw, route_keys, where);

      if (route.get("steps") is not JsonArray { Count: > 0 } steps)
      {
         throw new ManifestError($"{where}: steps must be a non-empty list");
      }

      bool repeats = Rules.flag(route, "repeat", true, $"{where}: repeat must be true or false");
      bool skips = Rules.flag(route, "skip", false, $"{where}: skip must be true or false");
      return RouteCompiler.compile(steps, repeats, skips,
                                   new RouteNames(flag => names.flag(flag, where), key => sprite(key, where)), where);
   }

   private static int add_route(byte[] code, List<byte[]> routes)
   {
      int found = routes.FindIndex(other => other.AsSpan().SequenceEqual(code));

      if (found >= 0)
      {
         return found;
      }

      if (routes.Count >= MAX_ROUTES)
      {
         throw new ManifestError($"more than {MAX_ROUTES} move routes in one map");
      }

      routes.Add(code);
      return routes.Count - 1;
   }

   private (int argument, int flags) read_arguments(string movement, object? raw, string where)
   {
      if (raw is not (null or JsonObject))
      {
         throw new ManifestError($"{where}: movement_args must be an object");
      }

      JsonObject given = raw as JsonObject ?? [];
      IReadOnlyList<string>? allowed = MOVEMENT_ARGUMENTS.GetValueOrDefault(movement);

      if (given.Count > 0 && allowed is null)
      {
         throw new ManifestError($"{where}: movement {JsonText.repr(movement)} takes no movement_args");
      }

      where = $"{where} movement_args";
      List<string> unknown = given.Keys.Except(allowed ?? []).Order(Text.PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         string takes = (allowed ?? []).Order(StringComparer.Ordinal).ToList().listed("nothing");
         throw new ManifestError($"{where}: {movement} takes {takes}, not {string.Join(", ", unknown)}");
      }

      bool ticked(string key) => Rules.flag(given, key, false, $"{where}: {key} must be true or false");
      int flags = (ticked("watch_runner") ? WATCHES_RUNNER : 0) | (ticked("clockwise") ? IS_CLOCKWISE : 0) |
                  (ticked("keep_facing") ? KEEPS_FACING : 0);
      int argument = 0;

      switch (movement)
      {
         case "turn" or "roam":
            if (given.get("choices", new JsonArray(Rules.DIRECTIONS)) is not JsonArray
                { Count: TWO_CHOICES or LEGS } choices || choices.Any(c => !Rules.DIRECTIONS.holds(c)))
            {
               throw new ManifestError(
                  $"{where}: choices lists 2 or 4 directions ({string.Join(", ", Rules.DIRECTIONS)})");
            }

            argument = packed(choices);
            int delay = DELAYS.position(given.get("delays", DELAYS[0]));
            flags |= delay >= 0
               ? (choices.Count == TWO_CHOICES ? HAS_TWO_CHOICES : 0) | delay << DELAYS_SHIFT
               : throw new ManifestError($"{where}: delays must be one of {string.Join(", ", DELAYS)}");
            break;

         case "circuit":
            argument = given.get("legs") is JsonArray { Count: LEGS } legs && legs.All(Rules.DIRECTIONS.holds)
               ? packed(legs)
               : throw new ManifestError($"{where}: a circuit needs legs: four directions");
            break;

         case "mirror":
            argument = mirror(given, where);
            break;

         case "in_place":
            argument = PACES.position(given.get("pace", "walk"));

            if (argument < 0)
            {
               throw new ManifestError($"{where}: pace must be one of {string.Join(", ", PACES)}");
            }

            break;
      }

      return (argument, flags);
   }

   private int mirror(JsonObject given, string where)
   {
      int argument = Rules.DIRECTIONS.position(given.get("facing", "up"));

      if (argument < 0)
      {
         throw new ManifestError($"{where}: facing must be one of {string.Join(", ", Rules.DIRECTIONS)}");
      }

      if (given.TryGetValue("keep_to", out object? kept))
      {
         int index = classes.position(kept);
         argument |= index is >= 0 and <= MAX_MIRROR_CLASS ? index + 1 << MIRROR_CLASS_SHIFT : throw new ManifestError(
            $"{where}: keep_to must name one of the world's first {MAX_MIRROR_CLASS + 1} vehicle classes " +
            $"({string.Join(", ", classes)})");
      }

      return argument;
   }

   private static int packed(JsonArray directions)
   {
      return directions.Select((d, i) => Rules.DIRECTIONS.position(d) << LEG_SHIFT * i).Sum();
   }
}
