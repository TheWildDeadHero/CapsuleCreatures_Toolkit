using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>The objects of maps: people, items, boulders.</summary>
public static partial class ObjectEdits
{
   /// <summary>The movements that keep to a range.</summary>
   public static readonly IReadOnlyList<string> RANGED =
      ["wander", "pace_vertical", "pace_horizontal", "roam", "patrol", "circuit", "mirror"];

   /// <summary>An object's options and what each is when it isn't named.</summary>
   public static readonly IReadOnlyDictionary<string, bool> OPTIONS = new OrderedDictionary<string, bool>
   {
      ["walk_anim"] = true, ["step_anim"] = false, ["direction_fix"] = false, ["through"] = false, ["on_top"] = false,
   };

   /// <summary>The movement of an object that stands.</summary>
   public const string STATIC = "static";

   /// <summary>The movement of an object with a route.</summary>
   public const string CUSTOM = "custom";

   /// <summary>The trigger of an object that names none.</summary>
   public const string ACTION = "action";

   /// <summary>The slowest speed and frequency.</summary>
   public const int LOWEST_PACE = 1;

   private const string OBJECTS = "objects";
   private const string VIEW = "object_view";
   private const string STACKED = "stacked_objects";
   private const string SPOTTER = "spotter";
   private const string SCHEDULE = "schedule";
   private const string ARGUMENTS = "movement_args";
   private const string DEFAULT_SPRITE = "sprite:NPC";
   private const string NEW_NAME = "npc";
   private const int VIEW_SIDES = 4;

   private static readonly string[] fields =
   [
      "elevation", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options", "script",
      "trigger", "flag", "self_switches", "sight", "until", "kind", ARGUMENTS,
   ];

   private static readonly string[] spotter_fields = ["sight", "until"];

   private static readonly (string key, object value)[] defaults =
   [
      ("movement", STATIC), ("facing", "down"), ("elevation", 0L), ("speed", (long)ObjectCompiler.DEFAULT_SPEED),
      ("frequency", (long)ObjectCompiler.DEFAULT_FREQUENCY), ("trigger", ACTION), ("self_switches", false),
   ];

   private static readonly Dictionary<string, Cell> steps = new()
   {
      ["down"] = new Cell(0, 1), ["up"] = new Cell(0, -1), ["left"] = new Cell(-1, 0), ["right"] = new Cell(1, 0),
   };

   /// <summary>The movements an object can have here; schedules need the world's clock.</summary>
   public static IReadOnlyList<string> movements { get; } = ObjectCompiler.MOVEMENTS.Where(m => m != SCHEDULE).ToList();

   /// <summary>What a movement can be told.</summary>
   public static IReadOnlyList<string> arguments_of(string? movement)
   {
      return ObjectCompiler.MOVEMENT_ARGUMENTS.GetValueOrDefault(movement ?? STATIC, []);
   }

   // -- the map ---------------------------------------------------------------------------------------------------

   /// <summary>A map's objects.</summary>
   public static List<JsonObject> of(JsonObject map) => map.array(OBJECTS)?.objects().ToList() ?? [];

   /// <summary>The objects on a cell, with their numbers.</summary>
   public static List<(int index, JsonObject data)> at(JsonObject map, Cell cell)
   {
      return of(map).Index().Where(o => Cells.of(o.Item.get("at")) == cell).ToList();
   }

   /// <summary>How many objects a map may have.</summary>
   public static int most(JsonObject map)
   {
      return map.get(VIEW) is null ? ObjectCompiler.MAX_OBJECTS : ObjectCompiler.MAX_VIEW_OBJECTS;
   }

   /// <summary>How far from the player objects are there: cells left, right, up and down; null: everywhere.</summary>
   public static IReadOnlyList<int>? view(JsonObject map)
   {
      return map.array(VIEW)?.Select(side => side is long cells ? (int)cells : 0).ToList();
   }

   /// <summary>Sets how far from the player objects are there; null: everywhere.</summary>
   public static void set_view(JsonObject map, IReadOnlyList<int>? view)
   {
      if (view is null)
      {
         if (of(map).Count > ObjectCompiler.MAX_OBJECTS)
         {
            throw new DocumentError($"the map lists {of(map).Count} objects; without an object view at most " +
                                    $"{ObjectCompiler.MAX_OBJECTS} (remove some first)");
         }

         map.Remove(VIEW);
         return;
      }

      if (view.Count != VIEW_SIDES || view.Any(side => side is < 0 or > MapCompiler.MAX_VIEW_CELLS) ||
          view.All(side => side == 0))
      {
         throw new DocumentError($"an object view is [left, right, up, down], each 0-{MapCompiler.MAX_VIEW_CELLS}, " +
                                 "one at least above 0");
      }

      map[VIEW] = new JsonArray(view.Select(side => (object?)(long)side));
   }

   /// <summary>Whether objects may share a cell.</summary>
   public static bool are_stacked(JsonObject map) => map.get(STACKED) is true;

   /// <summary>Lets objects share a cell, or not.</summary>
   public static void set_stacked(JsonObject map, bool on)
   {
      if (on)
      {
         map[STACKED] = true;
      }
      else
      {
         map.Remove(STACKED);
      }
   }

   // -- the objects -----------------------------------------------------------------------------------------------

   /// <summary>Adds an object.</summary>
   /// <param name="map">The map.</param>
   /// <param name="cell">Its cell.</param>
   /// <param name="name">Its name, or null for a free one.</param>
   /// <param name="given">Its other fields, or null.</param>
   /// <returns>Its number.</returns>
   public static int add(JsonObject map, Cell cell, string? name = null, JsonObject? given = null)
   {
      if (map.get(OBJECTS) is not (null or JsonArray))
      {
         throw new DocumentError("\"objects\" must be a list; fix the map file by hand");
      }

      if (of(map).Count >= most(map))
      {
         string view = map.get(VIEW) is null ? "; an object view allows more" : "";
         throw new DocumentError($"this map has at most {most(map)} objects (sprite slots 1-15; the walker has slot " +
                                 $"0)" +
                                 view);
      }

      name ??= free_name(map);
      check_name(map, name);
      JsonArray objects = map.array_or_new(OBJECTS);
      objects.Add(new JsonObject { ["name"] = name, ["at"] = cell.json(), ["sprite"] = DEFAULT_SPRITE });

      if (given is { Count: > 0 })
      {
         set(map, objects.Count - 1, given);
      }

      return objects.Count - 1;
   }

   /// <summary>Changes fields of an object; null removes one.</summary>
   public static void set(JsonObject map, int index, JsonObject given)
   {
      JsonObject changed = find(map, index);
      check_fields(given, fields, "an object");

      foreach ((string key, object? value) in given)
      {
         if (key == "sprite" && value is null)
         {
            throw new DocumentError("an object needs a sprite");
         }

         object? wanted = value is null ? null : cleaned(key, value);

         if (spotter_fields.Contains(key))
         {
            set_spotter(changed, key, wanted);
         }
         else if (wanted is null)
         {
            changed.Remove(key);
         }
         else
         {
            changed[key] = wanted;
         }
      }

      follow_route(changed, given);

      if (changed.text("movement") == CUSTOM && !changed.ContainsKey("route"))
      {
         changed["route"] = new_route();
      }

      tidy(changed);
   }

   /// <summary>Renames an object.</summary>
   public static void rename(JsonObject map, int index, string name)
   {
      JsonObject changed = find(map, index);
      check_name(map, name, changed);
      changed["name"] = name;
   }

   /// <summary>Moves an object to another cell.</summary>
   public static void move(JsonObject map, int index, Cell cell) => find(map, index)["at"] = cell.json();

   /// <summary>Removes an object.</summary>
   /// <returns>The objects whose numbers went down.</returns>
   public static List<string> remove(JsonObject map, int index)
   {
      find(map, index);
      JsonArray objects = map.array(OBJECTS)!;
      List<string> later = objects.Skip(index + 1).OfType<JsonObject>().Select(o => o.text("name") ?? "?").ToList();
      objects.RemoveAt(index);

      if (objects.Count == 0)
      {
         map.Remove(OBJECTS);
      }

      return later;
   }

   /// <summary>Sets the route of an object or of one of its pages; null removes it.</summary>
   /// <param name="map">The map.</param>
   /// <param name="index">The object.</param>
   /// <param name="route">Its steps, a line each, or null.</param>
   /// <param name="repeats">Whether it starts over; null keeps that.</param>
   /// <param name="skips">Whether blocked steps are left out; null keeps that.</param>
   /// <param name="page">The page, or null for the object itself.</param>
   public static void set_route(JsonObject map, int index, string? route, bool? repeats = null, bool? skips = null,
                                int? page = null)
   {
      JsonObject changed = target(map, index, page);

      if (route is null)
      {
         changed.Remove("route");

         if (changed.text("movement") == CUSTOM)
         {
            changed.Remove("movement");
         }

         if (page is null)
         {
            tidy(changed);
         }

         return;
      }

      JsonObject old = changed.child("route") ?? [];
      changed["route"] = cleaned("route", new JsonObject
      {
         ["steps"] = new JsonArray(route_steps(route)),
         ["repeat"] = repeats ?? old.get("repeat", true),
         ["skip"] = skips ?? old.get("skip", false),
      });
      changed["movement"] = CUSTOM;

      if (page is null)
      {
         tidy(changed);
      }
      else
      {
         tidy_page(changed);
      }
   }

   /// <summary>Sets an option of an object or of one of its pages; null leaves it to the default.</summary>
   public static void set_option(JsonObject map, int index, string option, bool? value, int? page = null)
   {
      if (!OPTIONS.ContainsKey(option))
      {
         throw new DocumentError($"no option {JsonText.repr(option)} (options: {string.Join(", ", OPTIONS.Keys)})");
      }

      JsonObject changed = target(map, index, page);
      JsonObject options = changed.child("options") ?? [];

      if (value is bool on)
      {
         options[option] = on;
      }
      else
      {
         options.Remove(option);
      }

      changed["options"] = options;

      if (page is null)
      {
         tidy(changed);
      }
   }

   private static JsonObject find(JsonObject map, int index)
   {
      return map.array(OBJECTS) is JsonArray all && index >= 0 && index < all.Count && all[index] is JsonObject found
         ? found
         : throw new DocumentError($"no object {index}");
   }

   /// <summary>An object, or one of its pages.</summary>
   private static JsonObject target(JsonObject map, int index, int? page)
   {
      if (page is not int which)
      {
         return find(map, index);
      }

      JsonArray all = find(map, index).array(PAGES) ?? [];
      return which >= 0 && which < all.Count && all[which] is JsonObject found
         ? found
         : throw new DocumentError($"object {index} has no page {which}");
   }

   private static string free_name(JsonObject map)
   {
      HashSet<string?> taken = of(map).Select(o => o.text("name")).ToHashSet();
      return Enumerable.Range(1, taken.Count + 1).Select(n => $"{NEW_NAME}_{n}").First(name => !taken.Contains(name));
   }

   private static void check_name(JsonObject map, string name, JsonObject? itself = null)
   {
      if (!Rules.is_identifier(name) || !name.All(char.IsAscii))
      {
         throw new DocumentError($"{JsonText.repr(name)} is not an identifier (letters, digits and _, not starting " +
                                 "with a digit)");
      }

      if (of(map).Any(o => !ReferenceEquals(o, itself) && o.text("name") == name))
      {
         throw new DocumentError($"another object is named {JsonText.repr(name)}");
      }
   }

   private static void check_fields(JsonObject given, string[] known, string what)
   {
      List<string> unknown = given.Keys.Except(known).Order(StringComparer.Ordinal).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"{what} has no field(s) {string.Join(", ", unknown)} (known: " +
                                 $"{string.Join(", ", known)})");
      }
   }

   private static void set_spotter(JsonObject changed, string key, object? value)
   {
      JsonObject spotter = changed.child(SPOTTER) ?? [];

      if (value is null)
      {
         spotter.Remove(key);
      }
      else
      {
         spotter[key] = value;
      }

      if (Rules.is_set(spotter.get("sight")))
      {
         changed[SPOTTER] = spotter;
      }
      else
      {
         changed.Remove(SPOTTER);
      }
   }

   private static JsonObject new_route() => new() { ["steps"] = new JsonArray(["turn random", "wait 60"]) };

   /// <summary>A route alone makes the movement follow it, or stop following one.</summary>
   private static void follow_route(JsonObject changed, JsonObject given)
   {
      if (!given.ContainsKey("route") || given.ContainsKey("movement"))
      {
         return;
      }

      if (given.get("route") is not null)
      {
         changed["movement"] = CUSTOM;
      }
      else if (changed.text("movement") == CUSTOM)
      {
         changed.Remove("movement");
      }
   }

   /// <summary>Removes what the object's movement doesn't take, and what is the default anyway.</summary>
   private static void tidy(JsonObject changed)
   {
      string movement = changed.text("movement") ?? STATIC;

      if (!RANGED.Contains(movement))
      {
         changed.Remove("range");
      }

      if (movement != CUSTOM)
      {
         changed.Remove("route");
      }

      tidy_arguments(changed, movement);

      foreach ((string key, object value) in defaults)
      {
         if (changed.ContainsKey(key) && Equals(changed.get(key), value))
         {
            changed.Remove(key);
         }
      }

      if (changed.child("options") is JsonObject options)
      {
         foreach (string option in options.Keys.Where(k => OPTIONS.TryGetValue(k, out bool usual) &&
                                                           options.get(k) is bool on && on == usual).ToList())
         {
            options.Remove(option);
         }

         if (options.Count == 0)
         {
            changed.Remove("options");
         }
      }

      if (changed.child(SPOTTER) is JsonObject spotter && !Rules.is_set(spotter.get("sight")))
      {
         changed.Remove(SPOTTER);
      }
   }

   private static void tidy_arguments(JsonObject changed, string? movement)
   {
      if (changed.child(ARGUMENTS) is not JsonObject arguments)
      {
         return;
      }

      if (movement is not null)
      {
         foreach (string key in arguments.Keys.Except(arguments_of(movement)).ToList())
         {
            arguments.Remove(key);
         }
      }

      if (arguments.Count == 0)
      {
         changed.Remove(ARGUMENTS);
      }
   }
}
