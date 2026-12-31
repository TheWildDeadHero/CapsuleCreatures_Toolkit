using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Core.Compilers;

/// <summary>
/// The world manifest's "worlds" tree (worlds, regions, subregions) and the rules its levels give their maps. The
/// map compiler reads a map of such a world with those rules filled in: <see cref="resolved_map"/>. It refuses what
/// the engine's world_tree.py refuses in one map or in the tree. The engine's totals over all maps (rule modules,
/// fade rules) are left to the game's build.
/// </summary>
public sealed class WorldTree
{
   /// <summary>The world manifest key of the tree.</summary>
   public const string TREE_KEY = "worlds";

   private const string WORLD = "world";
   private const string REGION = "region";
   private const string SUBREGION = "subregion";

   /// <summary>Most levels of one kind (the game stores their numbers in bytes).</summary>
   private const int MAX_LEVELS = 255;

   private const int MAX_FADE_RULES = 255;
   private const string REPLACE_KEY = "replace";
   private const string EVENTS_KEY = "events";
   private const string WARPS_KEY = "warps";

   // The rules. A level's rule and a map's own value have the same key.
   private const string CAN_RUN = "can_run";
   private const string DARKNESS = "darkness";
   private const string TAGS = "tags";
   private const string ESCAPE_POINT = "escape_point";
   private const string FLIGHT_MENU = "flight_menu";
   private const string ENCOUNTERS = "encounters";
   private const string RULE_MODULES = "rule_modules";
   private const string LOCATION = "location";
   private const string KIND = "kind";
   private const string TRANSITION = "transition";
   private const string FADE_RULES = "fade_rules";

   private const string TAG_NAMES = "map_tags";
   private const string MODULE_NAMES = "rule module names";

   /// <summary>The rules of each group, in the order messages list them.</summary>
   private static readonly OrderedDictionary<string, string[]> groups = new()
   {
      ["field"] = [CAN_RUN, DARKNESS, TAGS, ESCAPE_POINT, FLIGHT_MENU],
      ["encounters"] = [ENCOUNTERS],
      ["battle"] = [RULE_MODULES],
      ["presentation"] = [LOCATION, KIND, TRANSITION, FADE_RULES],
   };

   /// <summary>The rules whose nearest value becomes the map's own when it gives none.</summary>
   private static readonly string[] inherited = [CAN_RUN, DARKNESS, ESCAPE_POINT, ENCOUNTERS, LOCATION, KIND];

   /// <summary>The keys a map may only have in a world with a tree, which takes them off before the compile.</summary>
   private static readonly string[] tree_only = [FLIGHT_MENU, RULE_MODULES, TRANSITION, FADE_RULES];

   /// <summary>The tree-only keys in the order a map's values are checked.</summary>
   private static readonly string[] tree_only_checks = [RULE_MODULES, FLIGHT_MENU, TRANSITION, FADE_RULES];

   private static readonly HashSet<string> world_keys = ["name", "label", "rules", "regions"];
   private static readonly HashSet<string> region_keys = ["name", "label", "rules", "subregions"];
   private static readonly HashSet<string> subregion_keys = ["name", "label", "rules", "maps"];
   private static readonly HashSet<string> replace_keys = [REPLACE_KEY];
   private static readonly HashSet<string> fade_rule_keys = ["from", "to", "out", "in"];
   private static readonly string[] flight_menus = ["all", WORLD, REGION, SUBREGION];
   private static readonly string[] transitions = ["none", "fade", "white", "mosaic", "wipe_h", "wipe_v", "box"];
   private static readonly string[] fade_colors = ["black", "white"];

   /// <summary>One world, region or subregion.</summary>
   private sealed record Level(string kind, string name, string? shown, JsonObject rules, Level? parent)
   {
      /// <summary>How messages name it.</summary>
      public string title => $"{kind} {JsonText.repr(name)}";

      /// <summary>It and the levels above it, nearest first.</summary>
      public IEnumerable<Level> chain()
      {
         for (Level? level = this; level is not null; level = level.parent)
         {
            yield return level;
         }
      }
   }

   private readonly Dictionary<string, Level> subregion_of = [];

   // The world's names that rules refer to.
   private readonly List<string> tags;
   private readonly List<string> kinds;
   private readonly List<string> locations;
   private readonly int darkest;

   private WorldTree(JsonObject world, IReadOnlyList<string> map_names, bool duplicates_allowed)
   {
      tags = texts(world, TAG_NAMES);
      kinds = texts(world, "map_kinds");
      locations = world.child("locations")?.Keys.ToList() ?? [];
      darkest = world.array("darkness_levels")?.Count ?? MapFormat.DEFAULT_DARKNESS_LEVELS;
      read_levels(world, map_names, duplicates_allowed);
   }

   /// <summary>Reads and checks a world's tree.</summary>
   /// <param name="world">The world manifest.</param>
   /// <param name="map_names">The world's maps.</param>
   /// <returns>The tree, or null when the world has none.</returns>
   /// <exception cref="ManifestError">The tree or the world's advanced configuration breaks a rule.</exception>
   public static WorldTree? read(JsonObject world, IReadOnlyList<string> map_names)
   {
      JsonObject stripped = (JsonObject)Manifests.strip(world)!;
      bool duplicates_allowed = DisplayNames.duplicates_allowed(stripped);
      return stripped.get(TREE_KEY) is null ? null : new WorldTree(stripped, map_names, duplicates_allowed);
   }

   /// <summary>Refuses a map with keys only a tree gives a meaning to.</summary>
   /// <param name="map">The map the map compiler is given.</param>
   /// <param name="where">How messages name it.</param>
   /// <exception cref="ManifestError">It has such a key.</exception>
   public static void refuse_tree_keys(JsonObject map, string where)
   {
      if (Array.Find(tree_only, map.ContainsKey) is string key)
      {
         throw new ManifestError($"{where}: {key} needs the world's worlds tree");
      }
   }

   private static List<string> texts(JsonObject world, string key)
   {
      return world.array(key)?.OfType<string>().ToList() ?? [];
   }

   // -- reading ---------------------------------------------------------------------------------------------------

   private void read_levels(JsonObject world, IReadOnlyList<string> map_names, bool duplicates_allowed)
   {
      if (world.get(TREE_KEY) is not JsonArray { Count: > 0 } listed)
      {
         throw new ManifestError($"world {TREE_KEY}: a list of one or more worlds");
      }

      LevelReader worlds = new(this, WORLD, world_keys);
      LevelReader regions = new(this, REGION, region_keys);
      LevelReader subregions = new(this, SUBREGION, subregion_keys);
      HashSet<string> known_maps = [.. map_names];

      for (int i = 0; i < listed.Count; i++)
      {
         Level top = worlds.read(listed[i], $"world {TREE_KEY} {i}", null);
         JsonArray inside = children(listed[i], "regions", top);

         for (int j = 0; j < inside.Count; j++)
         {
            Level region = regions.read(inside[j], $"{top.title} region {j}", top);
            JsonArray below = children(inside[j], "subregions", region);

            for (int k = 0; k < below.Count; k++)
            {
               Level subregion = subregions.read(below[k], $"{region.title} subregion {k}", region);
               place_maps((JsonObject)below[k]!, subregion, known_maps);
            }
         }
      }

      foreach (LevelReader level in (LevelReader[])[worlds, regions, subregions])
      {
         level.check_all(duplicates_allowed);
      }

      List<string> missing = map_names.Where(map => !subregion_of.ContainsKey(map)).Select(m => JsonText.repr(m))
                                      .ToList();

      if (missing.Count > 0)
      {
         throw new ManifestError($"world {TREE_KEY}: map(s) {string.Join(", ", missing)} are in no subregion " +
                                 "(with a tree, every map is in exactly one)");
      }
   }

   private static JsonArray children(object? level, string key, Level owner)
   {
      return ((JsonObject)level!).get(key) is JsonArray { Count: > 0 } listed
         ? listed
         : throw new ManifestError($"{owner.title}: {key} lists one or more {key}");
   }

   private void place_maps(JsonObject given, Level subregion, HashSet<string> known_maps)
   {
      if (given.get("maps", new JsonArray()) is not JsonArray listed || listed.Any(map => map is not string))
      {
         throw new ManifestError($"{subregion.title}: maps lists map names");
      }

      foreach (string map in listed.OfType<string>())
      {
         if (!known_maps.Contains(map))
         {
            throw new ManifestError($"{subregion.title}: unknown map {JsonText.repr(map)}");
         }

         if (!subregion_of.TryAdd(map, subregion))
         {
            throw new ManifestError($"{subregion.title}: map {JsonText.repr(map)} is already in " +
                                    $"{subregion_of[map].title} (a map is in exactly one subregion)");
         }
      }
   }

   /// <summary>Reads the levels of one kind; their names are unique among themselves.</summary>
   private sealed class LevelReader(WorldTree tree, string kind, HashSet<string> keys)
   {
      private readonly List<Level> levels = [];
      private readonly Dictionary<string, string> places = [];

      /// <summary>Reads a level, without the levels below it.</summary>
      public Level read(object? raw, string where, Level? parent)
      {
         JsonObject given = Manifests.check_keys(raw, keys, where);

         if (given.text("name") is not string name || !is_name(name))
         {
            throw new ManifestError($"{where}: needs a name (letters, digits and underscores, a letter first)");
         }

         if (!places.TryAdd(name, where))
         {
            throw new ManifestError($"{where}: another {kind} is named {JsonText.repr(name)} ({places[name]})");
         }

         string title = $"{kind} {JsonText.repr(name)}";
         object? label = given.get("label");

         if (label is not null && (label is not string text || string.IsNullOrWhiteSpace(text)))
         {
            throw new ManifestError($"{title} label: a name to show (text, not empty)");
         }

         Level level = new(kind, name, label as string, tree.read_rules(given.get("rules"), title), parent);
         levels.Add(level);
         return level;
      }

      /// <summary>Checks what the levels must meet together.</summary>
      public void check_all(bool duplicates_allowed)
      {
         if (levels.Count > MAX_LEVELS)
         {
            throw new ManifestError($"world {TREE_KEY}: {levels.Count} {kind}s; at most {MAX_LEVELS}");
         }

         string? repeat = duplicates_allowed
            ? null
            : DisplayNames.repeated(levels.Where(level => level.shown is not null)
                                          .Select(level => (level.title, level.shown!)));

         if (repeat is not null)
         {
            throw new ManifestError($"world {TREE_KEY}: {repeat}");
         }
      }
   }

   private static bool is_name(string text)
   {
      return text.Length > 0 && char.IsAsciiLetter(text[0]) &&
             text.All(c => char.IsAsciiLetterOrDigit(c) || c == '_');
   }

   // -- rules -----------------------------------------------------------------------------------------------------

   /// <summary>A level's rules out of their groups, checked.</summary>
   private JsonObject read_rules(object? raw, string where)
   {
      JsonObject rules = [];

      if (raw is null)
      {
         return rules;
      }

      string group_names = string.Join(", ", groups.Keys);

      if (raw is not JsonObject given)
      {
         throw new ManifestError($"{where} rules: expected an object of groups ({group_names})");
      }

      foreach ((string group, object? body) in given)
      {
         string at = $"{where} rules {group}";

         if (!groups.TryGetValue(group, out string[]? known))
         {
            throw new ManifestError(
               $"{where} rules: unknown group {JsonText.repr(group)} (the groups: {group_names})");
         }

         if (body is not JsonObject values)
         {
            throw new ManifestError($"{at}: expected an object");
         }

         foreach ((string rule, object? value) in values)
         {
            if (!known.Contains(rule))
            {
               throw new ManifestError($"{at}: unknown rule {JsonText.repr(rule)} (the {group} rules: " +
                                       $"{string.Join(", ", known)})");
            }

            check_rule(rule, value, $"{at} {rule}");
            rules[rule] = value;
         }
      }

      return rules;
   }

   private void check_rule(string rule, object? value, string where)
   {
      switch (rule)
      {
         case CAN_RUN or ESCAPE_POINT:
            require(value is bool, $"{where}: true or false");
            break;

         case DARKNESS:
            require(value is long level && level >= 0 && level <= darkest,
                    $"{where}: a level from 0 to the world's darkest, {darkest}");
            break;

         case TAGS:
            check_names(value, tags, TAG_NAMES, where);
            break;

         case RULE_MODULES:
            check_names(value, null, MODULE_NAMES, where);
            break;

         case FLIGHT_MENU:
            check_choice(value, flight_menus, where);
            break;

         case TRANSITION:
            check_choice(value, transitions, where);
            break;

         case ENCOUNTERS:
            require(value is string { Length: > 0 } path && !Manifests.is_absolute(path),
                    $"{where}: a capsule.encounters/1 file, relative to the world file");
            break;

         case LOCATION:
            check_known(value, locations, "locations", where);
            break;

         case KIND:
            check_known(value, kinds, "map_kinds", where);
            break;

         case FADE_RULES:
            check_fade_rules(value, where);
            break;

         default:
            throw new InvalidOperationException($"no check for the rule {rule}");
      }
   }

   private static void require(bool holds, string message)
   {
      if (!holds)
      {
         throw new ManifestError(message);
      }
   }

   private static void check_choice(object? value, string[] choices, string where)
   {
      require(value is string text && choices.Contains(text), $"{where}: one of {string.Join(", ", choices)}");
   }

   private static void check_known(object? value, List<string> known, string what, string where)
   {
      require(value is string text && known.Contains(text),
              $"{where}: {JsonText.repr(value)} is not one of the world's {what} ({offered(known)})");
   }

   private static string offered(List<string> known) => known.Count > 0 ? string.Join(", ", known) : "none declared";

   /// <summary>Checks a list of names that joins the levels above, or {"replace": names}, which starts over.</summary>
   /// <param name="value">The value.</param>
   /// <param name="known">The names it may use, or null for any.</param>
   /// <param name="what">What messages call the names.</param>
   /// <param name="where">How messages name the value's place.</param>
   private static void check_names(object? value, List<string>? known, string what, string where)
   {
      object? names = value is JsonObject ? Manifests.check_keys(value, replace_keys, where).get(REPLACE_KEY) : value;

      if (names is not JsonArray listed || listed.Any(n => n is not string { Length: > 0 }) ||
          listed.Distinct().Count() != listed.Count)
      {
         throw new ManifestError($"{where}: a list of {what}, each once, or {{\"{REPLACE_KEY}\": [...]}}");
      }

      foreach (string name in listed.OfType<string>())
      {
         if (known is not null)
         {
            check_known(name, known, what, where);
         }
         else
         {
            require(is_name(name), $"{where}: {JsonText.repr(name)} is not a name (letters, digits and " +
                                   "underscores, a letter first)");
         }
      }
   }

   private void check_fade_rules(object? value, string where)
   {
      if (value is not JsonArray { Count: <= MAX_FADE_RULES } listed)
      {
         throw new ManifestError($"{where}: world: fade_rules must be a list of at most {MAX_FADE_RULES} rules");
      }

      for (int i = 0; i < listed.Count; i++)
      {
         string at = $"{where}: rule {i}";

         if (listed[i] is not JsonObject rule || !fade_rule_keys.IsSupersetOf(rule.Keys))
         {
            throw new ManifestError(
               $"{at}: an object with {string.Join(", ", fade_rule_keys.Order(StringComparer.Ordinal))}");
         }

         foreach (string side in (string[])["from", "to"])
         {
            object? kind = rule.get(side);
            require(kind is null || (kind is string text && kinds.Contains(text)),
                    $"{at}: {side} {JsonText.repr(kind)} is not one of the world's map_kinds");
         }

         foreach (string side in (string[])["out", "in"])
         {
            require(rule.get(side, fade_colors[0]) is string color && fade_colors.Contains(color),
                    $"{at}: {side} must be one of {string.Join(", ", fade_colors)}");
         }
      }
   }

   // -- resolving -------------------------------------------------------------------------------------------------

   /// <summary>A map as the compilers read it, with the values its levels give filled in.</summary>
   /// <param name="name">The map.</param>
   /// <param name="source">Its manifest, which is not changed.</param>
   /// <param name="map_path">Its file.</param>
   /// <param name="world_path">The world file, which the levels' files are relative to.</param>
   /// <returns>A new manifest that shares the parts no rule touches with <paramref name="source"/>.</returns>
   /// <exception cref="ManifestError">A value only the tree reads breaks a rule.</exception>
   public JsonObject resolved_map(string name, JsonObject source, string map_path, string world_path)
   {
      string where = $"map {JsonText.repr(name)}";
      Level[] chain = subregion_of[name].chain().ToArray();
      JsonObject map = [];

      foreach ((string key, object? value) in source)
      {
         map[key] = value;
      }

      // The map compiler never sees these keys, so they are checked here.
      foreach (string key in tree_only_checks)
      {
         if (Manifests.strip(map.get(key)) is { } own)
         {
            check_rule(key, own, $"{where} {key}");
         }
      }

      foreach (string key in inherited)
      {
         if (map.get(key) is null && nearest(chain, key) is { } value)
         {
            map[key] = key == ENCOUNTERS ? relative_to_map((string)value, map_path, world_path) : value;
         }
      }

      join_tags(map, chain);

      if ((map.get(TRANSITION) ?? nearest(chain, TRANSITION)) is { } transition)
      {
         give_warps(map, transition);
      }

      foreach (string key in tree_only)
      {
         map.Remove(key);
      }

      return map;
   }

   private static object? nearest(Level[] chain, string rule)
   {
      return chain.Select(level => level.rules.get(rule)).FirstOrDefault(value => value is not null);
   }

   /// <summary>A path the world file gives, as the map's file would give it.</summary>
   private static string relative_to_map(string path, string map_path, string world_path)
   {
      string file = Path.GetFullPath(Path.Combine(Path.GetDirectoryName(world_path)!, path));
      return Path.GetRelativePath(Path.GetDirectoryName(map_path)!, Path.TrimEndingDirectorySeparator(file))
                 .Replace(Path.DirectorySeparatorChar, '/');
   }

   /// <summary>Joins the tags of every level, the world's first, then the map's own.</summary>
   private static void join_tags(JsonObject map, Level[] chain)
   {
      List<object?> steps = chain.Reverse().Select(level => level.rules.get(TAGS)).Append(
         Manifests.strip(map.get(TAGS))).Where(step => step is not null).ToList();
      JsonArray joined = [];

      foreach (object? step in steps)
      {
         JsonArray? names = step as JsonArray;

         if (step is JsonObject { Count: 1 } start_over && start_over.array(REPLACE_KEY) is JsonArray replacing)
         {
            joined.Clear();
            names = replacing;
         }

         if (names is null)
         {
            // Not a form a map's tags may have: the map compiler says so.
            return;
         }

         joined.AddRange(names.Distinct().Where(tag => !joined.Contains(tag)).ToList());
      }

      if (steps.Count > 0 && (joined.Count > 0 || map.ContainsKey(TAGS)))
      {
         map[TAGS] = joined;
      }
   }

   /// <summary>Gives the warps that name no transition the map's.</summary>
   private static void give_warps(JsonObject map, object transition)
   {
      if (map.child(EVENTS_KEY)?.array(WARPS_KEY) is null)
      {
         return;
      }

      JsonObject events = JsonValues.copy_object(map.child(EVENTS_KEY)!);

      foreach (JsonObject warp in events.array(WARPS_KEY)!.objects().Where(w => w.get(TRANSITION) is null))
      {
         warp[TRANSITION] = transition;
      }

      map[EVENTS_KEY] = events;
   }
}
