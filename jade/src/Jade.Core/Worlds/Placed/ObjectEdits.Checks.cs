using System.Text.Json;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>What an object's fields may be, what is wrong with a map's objects, and copies from another
/// world.</content>
public static partial class ObjectEdits
{
   private const string SPRITE = "sprite:";
   private const int FEW_CHOICES = 2;
   private const int ALL_CHOICES = 4;
   private const int FLAG_STEP_WORDS = 2;

   private static readonly string[] route_fields = ["steps", "repeat", "skip"];
   private static readonly string[] switch_arguments = ["watch_runner", "clockwise", "keep_facing"];

   /// <summary>A field's value when it may be that; a route comes back tidied.</summary>
   private static object cleaned(string field, object value)
   {
      switch (field)
      {
         case "elevation":
            return whole(value, 0, Rules.MAX_ELEVATION, "elevation (0: any level)");

         case "sprite" when value is not string sprite || !sprite.StartsWith(SPRITE, StringComparison.Ordinal) ||
                            sprite.Length == SPRITE.Length:
            throw new DocumentError("sprite is a sprite asset reference, 'sprite:NAME'");

         case "facing":
            return word(value, Rules.DIRECTIONS, field);

         case "movement":
            return word(value, movements, field, value is SCHEDULE ? " (schedule needs the world clock, C-05)" : "");

         case ARGUMENTS:
            return cleaned_arguments(value);

         case "range":
            return value is JsonArray { Count: 2 } range &&
               range.All(n => n is long and >= 0 and <= ObjectCompiler.MAX_RANGE)
               ? value
               : throw new DocumentError($"range is [x, y], each 0-{ObjectCompiler.MAX_RANGE}");

         case "route":
            return cleaned_route(value);

         case "speed":
            return whole(value, LOWEST_PACE, RouteCompiler.MAX_SPEED, field);

         case "frequency":
            return whole(value, LOWEST_PACE, RouteCompiler.MAX_FREQUENCY, field);

         case "options":
            return cleaned_options(value);

         case "trigger":
            return word(value, ObjectCompiler.TRIGGERS, field);

         case "self_switches" or HIDDEN when value is not bool:
            throw new DocumentError($"{field} is true or false");

         case "sight":
            return whole(value, 0, ObjectCompiler.MAX_SIGHT, "sight (0: not a spotter)");

         case "script" or "flag" or "until" when value is not string { Length: > 0 }:
            throw new DocumentError($"{field} is a name from the scripts manifest");

         case "kind" when value is not string { Length: > 0 }:
            throw new DocumentError("kind is one of the world's object kinds (core.map_field)");

         default:
            return value;
      }
   }

   private static object whole(object value, long lowest, long highest, string what)
   {
      return value is long number && number >= lowest && number <= highest
         ? value
         : throw new DocumentError($"{what} is {lowest}-{highest}");
   }

   private static object word(object value, IReadOnlyList<string> words, string what, string remark = "")
   {
      return words.holds(value) ? value
         : throw new DocumentError($"{what} is one of {string.Join(", ", words)}{remark}");
   }

   private static JsonObject cleaned_options(object value)
   {
      if (value is not JsonObject options)
      {
         throw new DocumentError($"options is an object of {string.Join(", ", OPTIONS.Keys)}: true / false");
      }

      foreach ((string key, object? on) in options)
      {
         if (!OPTIONS.ContainsKey(key))
         {
            throw new DocumentError($"no option {JsonText.repr(key)} (options: {string.Join(", ", OPTIONS.Keys)})");
         }

         if (on is not bool)
         {
            throw new DocumentError($"option {key} is true or false");
         }
      }

      return JsonValues.copy_object(options);
   }

   private static JsonObject cleaned_arguments(object value)
   {
      if (value is not JsonObject arguments)
      {
         throw new DocumentError("movement_args is an object of a movement's settings");
      }

      List<string> known = ObjectCompiler.MOVEMENT_ARGUMENTS.Values.SelectMany(keys => keys).Distinct()
                                         .Order(StringComparer.Ordinal).ToList();

      foreach ((string key, object? given) in arguments)
      {
         string? problem = known.Contains(key) ? argument_problem(key, given)
            : $"no movement setting {JsonText.repr(key)} (settings: {string.Join(", ", known)})";

         if (problem is not null)
         {
            throw new DocumentError(problem);
         }
      }

      return JsonValues.copy_object(arguments);
   }

   private static string? argument_problem(string key, object? given)
   {
      static string? one_of(string key, object? given, IReadOnlyList<string> words)
      {
         return words.holds(given) ? null : $"{key} is one of {string.Join(", ", words)}";
      }

      bool are_directions = given is JsonArray list && list.All(Rules.DIRECTIONS.holds);

      if (switch_arguments.Contains(key))
      {
         return given is bool ? null : $"{key} is true or false";
      }

      return key switch
      {
         "choices" => are_directions && given is JsonArray { Count: FEW_CHOICES or ALL_CHOICES }
            ? null : $"choices lists 2 or 4 directions ({string.Join(", ", Rules.DIRECTIONS)})",
         "legs" => are_directions && given is JsonArray { Count: ALL_CHOICES } ? null : "legs lists four directions",
         "facing" => one_of(key, given, Rules.DIRECTIONS),
         "delays" => one_of(key, given, ObjectCompiler.DELAYS),
         "pace" => one_of(key, given, ObjectCompiler.PACES),
         "keep_to" when given is not string { Length: > 0 } => "keep_to names a vehicle class of the world",
         _ => null,
      };
   }

   // -- routes ----------------------------------------------------------------------------------------------------

   /// <summary>The steps of a text, a line each; empty lines and those after '#' are none.</summary>
   public static List<string> route_steps(string text)
   {
      return text.ReplaceLineEndings("\n").Split('\n')
                 .Select(line => string.Join(' ', line.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)))
                 .Where(line => line.Length > 0 && line[0] != '#').ToList();
   }

   /// <summary>Why a route doesn't compile, or null.</summary>
   /// <param name="route">Its steps.</param>
   /// <param name="repeats">Whether it starts over.</param>
   /// <param name="skips">Whether blocked steps are left out.</param>
   /// <param name="flags">The flags it can name, or null for any.</param>
   public static string? route_error(IReadOnlyList<string> route, bool repeats = true, bool skips = false,
                                     IReadOnlyList<string>? flags = null)
   {
      return route.Count == 0 ? "a route needs at least one step" : Edits.problem(
         () => RouteCompiler.compile(route, repeats, skips, new RouteNames(
            name => flags?.Contains(name) != false ? 0
               : throw new RouteError($"unknown flag {JsonText.repr(name)}"), _ => 0)));
   }

   private static JsonObject cleaned_route(object value)
   {
      if (value is not JsonObject route)
      {
         throw new DocumentError("a route is {\"steps\": [...], \"repeat\": true / false, \"skip\": true / false}");
      }

      check_fields(route, route_fields, "a route");
      JsonArray given = route.get("steps") switch
      {
         string text => new JsonArray(route_steps(text)),
         JsonArray list => list,
         _ => [],
      };

      if (given.Find(step => step is not string) is { } wrong)
      {
         throw new DocumentError($"a route step is text, got {JsonText.repr(wrong)}");
      }

      List<string> clean = given.OfType<string>().SelectMany(route_steps).ToList();

      if (route.get("repeat", true) is not bool repeats || route.get("skip", false) is not bool skips)
      {
         throw new DocumentError("a route's repeat and skip are true or false");
      }

      if (route_error(clean, repeats, skips) is string error)
      {
         throw new DocumentError($"route: {error}");
      }

      JsonObject tidied = new() { ["steps"] = new JsonArray(clean) };

      if (!repeats)
      {
         tidied["repeat"] = false;
      }

      if (skips)
      {
         tidied["skip"] = true;
      }

      return tidied;
   }

   // -- the map's objects ------------------------------------------------------------------------------------------

   /// <summary>The cells a spotter sees.</summary>
   public static List<Cell> sight_cells(JsonObject data)
   {
      if (data.child(SPOTTER)?.get("sight") is not long sight || Cells.of(data.get("at")) is not Cell at)
      {
         return [];
      }

      Cell step = steps.GetValueOrDefault(data.text("facing") ?? "", steps["down"]);
      return Enumerable.Range(1, (int)Math.Clamp(sight, 0, ObjectCompiler.MAX_SIGHT))
                       .Select(k => new Cell(at.x + step.x * k, at.y + step.y * k)).ToList();
   }

   /// <summary>The sprites of the game's assets, or null when they aren't known.</summary>
   public static HashSet<string>? sprites(World world)
   {
      if (NearbyFiles.named(world.file.path, "assets") is not string path)
      {
         return null;
      }

      try
      {
         return JsonText.load(path).array("assets")?.objects().Select(a => a.text("key")).OfType<string>()
                        .Where(key => key.StartsWith(SPRITE, StringComparison.OrdinalIgnoreCase)).Select(canonical)
                        .ToHashSet() ?? [];
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
      {
         return null;
      }
   }

   private static string canonical(string reference)
   {
      string[] parts = reference.Split(':', 2);
      return parts.Length < 2 ? $"{reference}:" : $"{parts[0]}:" + string.Join(
         ' ', parts[1].ToUpperInvariant().Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries));
   }

   /// <summary>What is wrong with a map's objects, and what looks like a slip.</summary>
   public static List<MapNotice> notices(World world, string map_name)
   {
      List<MapNotice> found = [];

      if (world.check_events(world.game_scripts) is string error && object_error().IsMatch(error))
      {
         found.Add(new MapNotice(true, error, map_name));
      }

      JsonObject map = world.map(map_name).data;
      HashSet<string>? known = sprites(world);
      HashSet<Cell> warps = EventEdits.of(map, EventEdits.WARPS).Select(w => Cells.of(w.get("at"))).OfType<Cell>()
                                      .ToHashSet();
      Dictionary<Cell, string> seen = [];

      foreach ((int i, object? entry) in (map.array(OBJECTS) ?? []).Index())
      {
         if (entry is not JsonObject data || Cells.of(data.get("at")) is not Cell at)
         {
            continue;
         }

         string name = Rules.text_of(data.get("name"));
         string label = $"map {map_name}: object {i} ({name})";
         void warn(string text, bool is_remark = false)
         {
            found.Add(new MapNotice(false, $"{label}{text}", map_name, at) { is_remark = is_remark });
         }

         if (!seen.TryAdd(at, name) && are_stacked(map))
         {
            warn($" shares its cell with {seen[at]} (stacked objects: the game's flags keep one there at a time)",
                 true);
         }

         if (MapCells.get_attribute(map, at) is long cell && AttributeCell.get(cell, AttributeField.Collision) != 0)
         {
            warn(" stands on a cell with collision");
         }

         bool is_through = data.child("options")?.get("through") is true;

         if (known is not null && data.text("sprite") is string sprite && !known.Contains(canonical(sprite)))
         {
            string solid = is_through ? "the walker passes through it" : "but still solid";
            warn($": the game's assets have no {sprite}; it would be invisible ({solid})");
         }

         if (warps.Contains(at) && !is_through)
         {
            warn(" stands on a warp, which the walker cannot reach while it is there", true);
         }
      }

      return found;
   }

   [GeneratedRegex(@"object ['\d]|objects;|object pages|move routes|self switches|OBJ_")]
   private static partial Regex object_error();

   // -- importing -------------------------------------------------------------------------------------------------

   /// <summary>
   /// Fits the objects of a map from another world: those that name scripts, flags or variables this world has not are
   /// left out.
   /// </summary>
   /// <param name="map">The map's copy.</param>
   /// <param name="known">The scripts' names here, or null.</param>
   /// <returns>How many are left out.</returns>
   public static int import(JsonObject map, ScriptNames? known)
   {
      if (map.get(OBJECTS) is null)
      {
         return 0;
      }

      if (map.array(OBJECTS) is not JsonArray given)
      {
         map.Remove(OBJECTS);
         return 1;
      }

      JsonArray kept = [];

      foreach (JsonObject data in given.objects())
      {
         pages_from_overrides(data);

         if (needs(data).All(name => is_known(known, name.kind, name.name)))
         {
            kept.Add(data);
         }
      }

      if (kept.Count > 0)
      {
         map[OBJECTS] = kept;
      }
      else
      {
         map.Remove(OBJECTS);
      }

      return given.Count - kept.Count;
   }

   /// <summary>Whether the scripts have a name.</summary>
   internal static bool is_known(ScriptNames? names, string kind, object name)
   {
      return names is not null && name is string text && kind switch
      {
         "script" => names.scripts.Contains(text),
         "flag" => names.flags.Contains(text),
         _ => names.variables.ContainsKey(text),
      };
   }

   /// <summary>The names an object takes from the scripts.</summary>
   private static IEnumerable<(string kind, object name)> needs(JsonObject data)
   {
      List<(string kind, object? name)> named =
      [
         ("script", data.get("script")), ("flag", data.get("flag")), ("flag", data.child(SPOTTER)?.get("until")),
         .. route_flags(data),
      ];

      foreach (JsonObject page in pages(data))
      {
         JsonObject when = page.child(WHEN) ?? [];
         named.AddRange([("flag", when.get("flag")), ("var", when.get("var")), ("script", page.get("script")),
                         .. route_flags(page)]);
      }

      return named.Where(n => n.name is not null).Select(n => (n.kind, n.name!));
   }

   private static IEnumerable<(string kind, object? name)> route_flags(JsonObject data)
   {
      return (data.child("route")?.array("steps") ?? []).OfType<string>()
         .Select(step => step.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries))
         .Where(words => words.Length == FLAG_STEP_WORDS && words[0] is "set" or "clear")
         .Select(words => ("flag", (object?)words[1]));
   }
}
