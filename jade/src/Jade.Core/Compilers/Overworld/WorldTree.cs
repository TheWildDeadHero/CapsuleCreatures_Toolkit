using System.Collections.Frozen;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>How the values of several levels make a map's value.</summary>
public enum TreeCombine
{
   /// <summary>The nearest level's value.</summary>
   One,

   /// <summary>The names of every level, each once.</summary>
   Names,

   /// <summary>The rules of every level, the nearest first.</summary>
   Rules,
}

/// <summary>A rule the levels of the worlds tree can set.</summary>
/// <param name="key">Its name; a map sets it under the same key.</param>
/// <param name="group">The group it stands in.</param>
/// <param name="combine">How levels combine.</param>
/// <param name="doc">What it does.</param>
/// <param name="tree_only">Whether a map may set it only in a world with a tree.</param>
/// <param name="advanced">Whether an editor shows it among the advanced ones.</param>
public sealed record TreeProperty(string key, string group, TreeCombine combine, string doc, bool tree_only = false,
                                  bool advanced = false);

/// <summary>A list of names of a level: added to those above, or instead of them.</summary>
/// <param name="replaces">Whether it replaces what the levels above give.</param>
/// <param name="names">The names.</param>
public sealed record TreeNames(bool replaces, IReadOnlyList<object?> names);

/// <summary>A rule's value for a map and where it comes from.</summary>
/// <param name="value">Its value: a bool, number or text, a list of names, or a list of <see cref="FadeRule"/>.</param>
/// <param name="source">"map", or the level's label.</param>
public sealed record TreeValue(object? value, string source);

/// <summary>A world, region or subregion of the tree.</summary>
/// <param name="kind">"world", "region" or "subregion".</param>
/// <param name="name">Its name.</param>
/// <param name="index">Its number among the levels of its kind.</param>
/// <param name="parent">The level above, or null.</param>
public sealed record TreeLevel(string kind, string name, int index, TreeLevel? parent)
{
   /// <summary>Its rules by key.</summary>
   public OrderedDictionary<string, object?> rules { get; init; } = [];

   /// <summary>The maps of a subregion.</summary>
   public IReadOnlyList<string> maps { get; init; } = [];

   /// <summary>The name shown to the player, or null.</summary>
   public string? shown { get; init; }

   /// <summary>What messages call it.</summary>
   public string label => $"{kind} {JsonText.repr(name)}";

   /// <summary>It and the levels above it.</summary>
   public IEnumerable<TreeLevel> chain()
   {
      for (TreeLevel? at = this; at is not null; at = at.parent)
      {
         yield return at;
      }
   }
}

/// <summary>
/// The world's worlds tree: worlds, their regions and their subregions, which hold the maps. Each level can set rules
/// for the maps below it. It refuses what the engine's tools/world_tree.py refuses.
/// </summary>
public sealed class WorldTree
{
   /// <summary>Key of the tree in the world.</summary>
   public const string KEY = "worlds";

   /// <summary>Source of a value the map gives itself.</summary>
   public const string MAP_SOURCE = "map";

   private const int MAX_LEVELS = 255;
   private const int MAX_FADES = 255;
   private const string MODULES = "rule_modules";
   private const string FLIGHT_MENU = "flight_menu";
   private const string FADES = "fade_rules";
   private const string TREE_HEADER = "capsule/map/world_tree.h";
   private const int DEFAULT_MODULE_BITS = 32;

   /// <summary>The kinds of level, the map's own first.</summary>
   public static readonly IReadOnlyList<string> LEVELS = ["subregion", "region", "world"];

   /// <summary>The groups of rules.</summary>
   public static readonly IReadOnlyList<string> GROUPS = ["field", "encounters", "battle", "presentation"];

   /// <summary>Which flight points the flight menu lists.</summary>
   public static readonly IReadOnlyList<string> FLIGHT_MENUS = ["all", "world", "region", "subregion"];

   /// <summary>The rules a level can set.</summary>
   public static readonly IReadOnlyList<TreeProperty> PROPERTIES =
   [
      new("can_run", "field", TreeCombine.One, "running allowed (default true)"),
      new("darkness", "field", TreeCombine.One, "darkness level on entering (default 0)"),
      new("tags", "field", TreeCombine.Names, "the world's map tags the maps carry"),
      new("escape_point", "field", TreeCombine.One, "outdoors: warps from here record the escape point"),
      new(FLIGHT_MENU, "field", TreeCombine.One, "which recorded flight points the flight menu lists", true, true),
      new("encounters", "encounters", TreeCombine.One, "the maps' encounter tables file"),
      new(MODULES, "battle", TreeCombine.Names, "rule modules battles started here load", true),
      new("location", "presentation", TreeCombine.One, "the location (name banner, preview)"),
      new("kind", "presentation", TreeCombine.One, "the map kind (fade colours, battles' map kind)"),
      new("transition", "presentation", TreeCombine.One, "the transition of warps that name none", true, true),
      new(FADES, "presentation", TreeCombine.Rules, "fade rules for warps leaving the maps", true, true),
   ];

   private static readonly FrozenSet<string> world_keys = ["name", "label", "rules", "regions"];
   private static readonly FrozenSet<string> region_keys = ["name", "label", "rules", "subregions"];
   private static readonly FrozenSet<string> subregion_keys = ["name", "label", "rules", "maps"];
   private static readonly FrozenSet<string> replace_keys = ["replace"];

   private readonly List<TreeLevel> world_levels = [];
   private readonly List<TreeLevel> region_levels = [];
   private readonly List<TreeLevel> subregion_levels = [];
   private readonly Dictionary<string, TreeLevel> map_levels = [];
   private readonly List<string> module_names = [];
   private readonly JsonObject world;
   private readonly IReadOnlyList<string> tags;
   private readonly IReadOnlyList<string> kinds;
   private readonly IReadOnlyList<string> locations;
   private readonly int darkest;

   private WorldTree(JsonObject world, IReadOnlyList<string> map_names)
   {
      this.world = world;
      tags = texts(world.get("map_tags"));
      kinds = texts(world.get("map_kinds"));
      locations = world.child("locations")?.Keys.ToList() ?? [];
      darkest = world.array("darkness_levels")?.Count ?? Worlds.MapFormat.DEFAULT_DARKNESS_LEVELS;
      read(world.get(KEY), map_names);
   }

   /// <summary>The worlds.</summary>
   public IReadOnlyList<TreeLevel> worlds => world_levels;

   /// <summary>The regions of every world.</summary>
   public IReadOnlyList<TreeLevel> regions => region_levels;

   /// <summary>The subregions of every region.</summary>
   public IReadOnlyList<TreeLevel> subregions => subregion_levels;

   /// <summary>The subregion of each map.</summary>
   public IReadOnlyDictionary<string, TreeLevel> subregion_of => map_levels;

   /// <summary>The rule modules named so far, in order.</summary>
   public IReadOnlyList<string> modules => module_names;

   /// <summary>Rule modules the engine takes.</summary>
   public static int max_modules => (int)EngineFolder.header_constant(TREE_HEADER, "kRuleModuleBits",
                                                                      DEFAULT_MODULE_BITS);

   /// <summary>Reads a world's tree.</summary>
   /// <param name="world">The world, without editor-only parts.</param>
   /// <param name="map_names">Its maps.</param>
   /// <returns>The tree, or null when the world has none.</returns>
   public static WorldTree? load(JsonObject world, IReadOnlyList<string> map_names)
   {
      return world.get(KEY) is null ? null : new WorldTree(world, map_names);
   }

   /// <summary>Reads a world's tree and checks the world's advanced settings, as a compile of one map does.</summary>
   /// <param name="world">The world manifest.</param>
   /// <param name="map_names">Its maps.</param>
   /// <returns>The tree, or null when the world has none.</returns>
   public static WorldTree? read(JsonObject world, IReadOnlyList<string> map_names)
   {
      JsonObject stripped = (JsonObject)Manifests.strip(world)!;
      DisplayNames.check_settings(stripped);
      return load(stripped, map_names);
   }

   /// <summary>Refuses a map with keys only a tree gives a meaning to.</summary>
   /// <param name="map">The map the map compiler is given.</param>
   /// <param name="where">How messages name it.</param>
   /// <exception cref="ManifestError">It has such a key.</exception>
   public static void refuse_tree_keys(JsonObject map, string where)
   {
      if (PROPERTIES.FirstOrDefault(p => p.tree_only && map.ContainsKey(p.key)) is TreeProperty property)
      {
         throw new ManifestError($"{where}: {property.key} needs the world's worlds tree");
      }
   }

   /// <summary>The value of every rule for a map, with where it comes from.</summary>
   /// <param name="map_name">The map.</param>
   /// <param name="map">Its manifest.</param>
   public OrderedDictionary<string, TreeValue> resolve(string map_name, JsonObject map)
   {
      List<TreeLevel> chain = map_levels[map_name].chain().ToList();
      OrderedDictionary<string, TreeValue> values = [];

      foreach (TreeProperty property in PROPERTIES)
      {
         object? own = map.get(property.key);

         if (own is not null && property.tree_only)
         {
            own = own_value(property.key, own, $"map {JsonText.repr(map_name)}");
         }

         TreeValue? value = property.combine switch
         {
            TreeCombine.One => nearest(property.key, own, chain),
            TreeCombine.Names => joined(property.key, own, chain),
            _ => ruled(property.key, own, chain),
         };

         if (value is not null)
         {
            values[property.key] = value;
         }
      }

      return values;
   }

   /// <summary>A map with what its levels give it written into it, as the map compiler reads it.</summary>
   /// <param name="map_name">The map.</param>
   /// <param name="map">Its manifest.</param>
   /// <param name="map_path">Its file.</param>
   /// <param name="world_path">The world's file.</param>
   public JsonObject resolved_map(string map_name, JsonObject map, string map_path, string world_path)
   {
      OrderedDictionary<string, TreeValue> values = resolve(map_name, map);
      JsonObject resolved = JsonValues.copy_object(map);

      foreach (TreeProperty property in PROPERTIES.Where(p => !p.tree_only && values.ContainsKey(p.key)))
      {
         TreeValue found = values[property.key];

         if (property.combine == TreeCombine.Names)
         {
            IReadOnlyList<object?> names = (IReadOnlyList<object?>)found.value!;

            if (names.Count > 0 || resolved.ContainsKey(property.key))
            {
               resolved[property.key] = new JsonArray(names);
            }
         }
         else if (found.source != MAP_SOURCE)
         {
            resolved[property.key] = property.key == "encounters"
               ? PathText.relative(Path.Combine(Path.GetDirectoryName(world_path)!, (string)found.value!),
                                   Path.GetDirectoryName(map_path)!)
               : found.value;
         }
      }

      foreach (TreeProperty property in PROPERTIES.Where(p => p.tree_only))
      {
         resolved.Remove(property.key);
      }

      if (values.TryGetValue("transition", out TreeValue? transition))
      {
         foreach (JsonObject warp in resolved.child("events")?.array("warps")?.objects() ?? [])
         {
            if (warp.get("transition") is null)
            {
               warp["transition"] = transition.value;
            }
         }
      }

      return resolved;
   }

   /// <summary>Each map's rule modules as bits, in the order of the maps.</summary>
   public List<uint> module_masks(IEnumerable<KeyValuePair<string, JsonObject>> maps)
   {
      List<uint> masks = [];

      foreach ((string name, JsonObject map) in maps)
      {
         List<string> names = (resolve(name, map).GetValueOrDefault(MODULES)?.value as IEnumerable<object?> ?? [])
                              .OfType<string>().ToList();
         module_names.AddRange(names.Except(module_names).ToList());

         if (module_names.Count > max_modules)
         {
            throw new ManifestError($"world {KEY}: {module_names.Count} rule modules; at most {max_modules}");
         }

         masks.Add(names.Aggregate(0u, (mask, n) => mask | 1u << module_names.IndexOf(n)));
      }

      return masks;
   }

   /// <summary>Each map's flight menu, or null when no map sets its own.</summary>
   public OrderedDictionary<string, int>? flight_menus(IReadOnlyDictionary<string, JsonObject> maps)
   {
      if (maps.Values.All(map => map.get(FLIGHT_MENU) is null))
      {
         return null;
      }

      OrderedDictionary<string, int> menus = [];

      foreach ((string name, JsonObject map) in maps)
      {
         menus[name] = FLIGHT_MENUS.position(resolve(name, map).GetValueOrDefault(FLIGHT_MENU)?.value ??
                                             FLIGHT_MENUS[0]);
      }

      return menus;
   }

   /// <summary>The fade rules maps set themselves.</summary>
   public OrderedDictionary<string, IReadOnlyList<FadeRule>> map_fades(IReadOnlyDictionary<string, JsonObject> maps)
   {
      OrderedDictionary<string, IReadOnlyList<FadeRule>> fades = [];

      foreach ((string name, JsonObject map) in maps)
      {
         if (map.get(FADES) is object raw &&
             own_value(FADES, raw, $"map {JsonText.repr(name)}") is IReadOnlyList<FadeRule> { Count: > 0 } rules)
         {
            fades[name] = rules;
         }
      }

      int count = fades.Values.Sum(rules => rules.Count);
      return count <= MAX_FADES ? fades : throw new ManifestError(
         $"world {KEY}: the maps give {count} fade rules of their own; at most {MAX_FADES}");
   }

   /// <summary>A level by its kind and name, or null.</summary>
   public TreeLevel? level(string kind, string name)
   {
      return world_levels.Concat(region_levels).Concat(subregion_levels)
                         .FirstOrDefault(level => level.kind == kind && level.name == name);
   }

   /// <summary>The nearest level that holds all of some maps, or null when none of them is in the tree.</summary>
   /// <exception cref="ManifestError">They are in several worlds.</exception>
   public TreeLevel? place(IEnumerable<string> maps, string where)
   {
      List<List<TreeLevel>> chains = maps.Where(map_levels.ContainsKey).Select(m => map_levels[m].chain().ToList())
                                         .ToList();

      if (chains.Count == 0)
      {
         return null;
      }

      for (int depth = 0; depth < LEVELS.Count; depth++)
      {
         if (chains.All(chain => ReferenceEquals(chain[depth], chains[0][depth])))
         {
            return chains[0][depth];
         }
      }

      IEnumerable<string> spanned = chains.Select(chain => chain[^1].name).Distinct().Order(Text.PythonText.order);
      throw new ManifestError(
         $"{where}: its maps span the worlds {string.Join(", ", spanned)} (an area stays in one world)");
   }

   // -- reading ---------------------------------------------------------------------------------------------------

   private void read(object? raw, IReadOnlyList<string> map_names)
   {
      if (raw is not JsonArray { Count: > 0 } listed)
      {
         throw new ManifestError($"world {KEY}: a list of one or more worlds");
      }

      Dictionary<string, Dictionary<string, string>> seen = LEVELS.ToDictionary(kind => kind, _ =>
                                                               new Dictionary<string, string>());

      for (int i = 0; i < listed.Count; i++)
      {
         (TreeLevel level, JsonObject given) = read_level(listed[i], "world", $"world {KEY} {i}", null, seen);
         JsonArray regions_given = given.array("regions") is { Count: > 0 } found ? found : throw new ManifestError(
            $"{level.label}: regions lists one or more regions");

         for (int j = 0; j < regions_given.Count; j++)
         {
            read_region(regions_given[j], $"{level.label} region {j}", level, map_names, seen);
         }
      }

      foreach (List<TreeLevel> levels in new[] { world_levels, region_levels, subregion_levels })
      {
         if (levels.Count > MAX_LEVELS)
         {
            throw new ManifestError($"world {KEY}: {levels.Count} {levels[0].kind}s; at most {MAX_LEVELS}");
         }

         if (DisplayNames.repeated(levels.Where(l => l.shown is not null).Select(l => (l.label, l.shown!)), world)
             is string problem)
         {
            throw new ManifestError($"world {KEY}: {problem}");
         }
      }

      List<string> missing = map_names.Where(m => !map_levels.ContainsKey(m)).Select(m => JsonText.repr(m)).ToList();

      if (missing.Count > 0)
      {
         throw new ManifestError($"world {KEY}: map(s) {string.Join(", ", missing)} are in no subregion (with a " +
                                 "tree, every map is in exactly one)");
      }

      foreach (TreeLevel level in world_levels.Concat(region_levels).Concat(subregion_levels))
      {
         module_names.AddRange(((level.rules.GetValueOrDefault(MODULES) as TreeNames)?.names ?? [])
                               .OfType<string>().Except(module_names).ToList());
      }
   }

   private void read_region(object? raw, string where, TreeLevel parent, IReadOnlyList<string> map_names,
                            Dictionary<string, Dictionary<string, string>> seen)
   {
      (TreeLevel level, JsonObject given) = read_level(raw, "region", where, parent, seen);
      JsonArray listed = given.array("subregions") is { Count: > 0 } found ? found : throw new ManifestError(
         $"{level.label}: subregions lists one or more subregions");

      for (int k = 0; k < listed.Count; k++)
      {
         (TreeLevel subregion, JsonObject inside) =
            read_level(listed[k], "subregion", $"{level.label} subregion {k}", level, seen);

         if (inside.get("maps", new JsonArray()) is not JsonArray maps || maps.Any(m => m is not string))
         {
            throw new ManifestError($"{subregion.label}: maps lists map names");
         }

         subregion = subregion with { maps = maps.OfType<string>().ToList() };
         subregion_levels[^1] = subregion;

         foreach (string map in subregion.maps)
         {
            if (!map_names.Contains(map))
            {
               throw new ManifestError($"{subregion.label}: unknown map {JsonText.repr(map)}");
            }

            if (!map_levels.TryAdd(map, subregion))
            {
               throw new ManifestError($"{subregion.label}: map {JsonText.repr(map)} is already in " +
                                       $"{map_levels[map].label} (a map is in exactly one subregion)");
            }
         }
      }
   }

   private (TreeLevel level, JsonObject given) read_level(object? raw, string kind, string where, TreeLevel? parent,
                                                          Dictionary<string, Dictionary<string, string>> seen)
   {
      (FrozenSet<string> allowed, List<TreeLevel> levels) = kind switch
      {
         "world" => (world_keys, world_levels),
         "region" => (region_keys, region_levels),
         _ => (subregion_keys, subregion_levels),
      };
      JsonObject given = Rules.keys(raw, allowed, where);

      if (given.text("name") is not string name || !Rules.is_plain_name(name))
      {
         throw new ManifestError($"{where}: needs a name (letters, digits and underscores, a letter first)");
      }

      if (!seen[kind].TryAdd(name, where))
      {
         throw new ManifestError($"{where}: another {kind} is named {JsonText.repr(name)} ({seen[kind][name]})");
      }

      TreeLevel level = new(kind, name, levels.Count, parent);

      if (given.get("label") is object label && (label is not string text || text.Trim().Length == 0))
      {
         throw new ManifestError($"{level.label} label: a name to show (text, not empty)");
      }

      level = level with { shown = given.text("label"), rules = read_rules(given.get("rules"), level.label) };
      levels.Add(level);
      return (level, given);
   }

   private OrderedDictionary<string, object?> read_rules(object? raw, string where)
   {
      OrderedDictionary<string, object?> found = [];

      if (raw is null)
      {
         return found;
      }

      if (raw is not JsonObject groups)
      {
         throw new ManifestError($"{where} rules: expected an object of groups ({string.Join(", ", GROUPS)})");
      }

      foreach ((string group, object? body) in groups)
      {
         string at = $"{where} rules {group}";

         if (!GROUPS.Contains(group))
         {
            throw new ManifestError($"{where} rules: unknown group {JsonText.repr(group)} (the groups: " +
                                    $"{string.Join(", ", GROUPS)})");
         }

         if (body is not JsonObject given)
         {
            throw new ManifestError($"{at}: expected an object");
         }

         foreach ((string key, object? value) in given)
         {
            if (PROPERTIES.All(p => p.key != key || p.group != group))
            {
               IEnumerable<string> known = PROPERTIES.Where(p => p.group == group).Select(p => p.key);
               throw new ManifestError($"{at}: unknown rule {JsonText.repr(key)} (the {group} rules: " +
                                       $"{string.Join(", ", known)})");
            }

            found[key] = check_rule(key, value, $"{at} {key}");
         }
      }

      return found;
   }

   /// <summary>Checks a rule's value.</summary>
   /// <returns>The value; names as <see cref="TreeNames"/>, fade rules as a list of <see cref="FadeRule"/>.</returns>
   public object? check_rule(string key, object? raw, string where)
   {
      string? problem = null;

      switch (key)
      {
         case "can_run" or "escape_point":
            problem = raw is bool ? null : "true or false";
            break;

         case "darkness":
            problem = raw is long level && level >= 0 && level <= darkest
               ? null
               : $"a level from 0 to the world's darkest, {darkest}";
            break;

         case "tags":
            return read_names(raw, tags, "map_tags", where);

         case MODULES:
            return read_names(raw, null, "rule module names", where);

         case FLIGHT_MENU:
            problem = FLIGHT_MENUS.holds(raw) ? null : $"one of {string.Join(", ", FLIGHT_MENUS)}";
            break;

         case "encounters":
            problem = raw is string { Length: > 0 } file && !Manifests.is_absolute(file)
               ? null
               : "a capsule.encounters/1 file, relative to the world file";
            break;

         case "location":
            problem = locations.holds(raw)
               ? null
               : $"{JsonText.repr(raw)} is not one of the world's locations ({locations.listed()})";
            break;

         case "kind":
            problem = kinds.holds(raw)
               ? null
               : $"{JsonText.repr(raw)} is not one of the world's map_kinds ({kinds.listed()})";
            break;

         case "transition":
            problem = EventCompiler.TRANSITIONS.holds(raw)
               ? null
               : $"one of {string.Join(", ", EventCompiler.TRANSITIONS)}";
            break;

         default:
            return read_fades(raw, where);
      }

      return problem is null ? raw : throw new ManifestError($"{where}: {problem}");
   }

   private List<FadeRule> read_fades(object? raw, string where)
   {
      try
      {
         return FadeRule.read(new JsonObject { ["map_kinds"] = world.get("map_kinds", new JsonArray()),
                                               [FADES] = raw });
      }
      catch (ManifestError e)
      {
         throw new ManifestError($"{where}: {e.Message.Replace("world fade rule", "rule")}");
      }
   }

   private static TreeNames read_names(object? raw, IReadOnlyList<string>? allowed, string what, string where)
   {
      bool replaces = raw is JsonObject;

      if (raw is JsonObject given)
      {
         raw = Rules.keys(given, replace_keys, where).get("replace");
      }

      if (raw is not JsonArray listed || !Rules.are_distinct_names(listed))
      {
         throw new ManifestError($"{where}: a list of {what}, each once, or {{\"replace\": [...]}}");
      }

      foreach (string name in listed.OfType<string>())
      {
         if (allowed is not null && !allowed.Contains(name))
         {
            throw new ManifestError(
               $"{where}: {JsonText.repr(name)} is not one of the world's {what} ({allowed.listed()})");
         }

         if (allowed is null && !Rules.is_plain_name(name))
         {
            throw new ManifestError($"{where}: {JsonText.repr(name)} is not a name (letters, digits and " +
                                    "underscores, a letter first)");
         }
      }

      return new TreeNames(replaces, listed);
   }

   private static List<string> texts(object? raw) => (raw as JsonArray)?.OfType<string>().ToList() ?? [];

   // -- values of a map -------------------------------------------------------------------------------------------

   private object? own_value(string key, object raw, string where) => check_rule(key, raw, $"{where} {key}");

   private static TreeValue? nearest(string key, object? own, List<TreeLevel> chain)
   {
      if (own is not null)
      {
         return new TreeValue(own, MAP_SOURCE);
      }

      return chain.Find(level => level.rules.ContainsKey(key)) is TreeLevel found
         ? new TreeValue(found.rules[key], found.label)
         : null;
   }

   private static TreeValue? joined(string key, object? own, List<TreeLevel> chain)
   {
      List<(TreeNames names, string source)> steps = Enumerable.Reverse(chain)
         .Where(level => level.rules.ContainsKey(key))
         .Select(level => ((TreeNames)level.rules[key]!, level.label)).ToList();

      if (own is not null)
      {
         if (own_names(own) is not TreeNames mine)
         {
            return null;
         }

         steps.Add((mine, MAP_SOURCE));
      }

      JsonArray names = [];
      List<string> sources = [];

      foreach ((TreeNames given, string source) in steps)
      {
         if (given.replaces)
         {
            names.Clear();
            sources.Clear();
         }

         // The filter sees the names added so far, so a name a map repeats counts once.
         foreach (object? name in given.names.Where(n => !names.Contains(n)))
         {
            names.Add(name);

            if (!sources.Contains(source))
            {
               sources.Add(source);
            }
         }
      }

      return steps.Count == 0
         ? null
         : new TreeValue(names, sources.Count > 0 ? string.Join(", ", sources) : steps[^1].source);
   }

   private static TreeNames? own_names(object own)
   {
      return own switch
      {
         TreeNames names => names,
         JsonArray list => new TreeNames(false, list),
         JsonObject { Count: 1 } given when given.array("replace") is JsonArray list => new TreeNames(true, list),
         _ => null,
      };
   }

   private static TreeValue? ruled(string key, object? own, List<TreeLevel> chain)
   {
      List<(FadeRule rule, string source)> rules =
         (own as IEnumerable<FadeRule> ?? []).Select(rule => (rule, MAP_SOURCE)).ToList();
      rules.AddRange(chain.SelectMany(level => (level.rules.GetValueOrDefault(key) as IEnumerable<FadeRule> ?? [])
                                               .Select(rule => (rule, level.label))));
      return rules.Count == 0
         ? null
         : new TreeValue(rules.Select(r => r.rule).ToList(), string.Join(", ", rules.Select(r => r.source).Distinct()));
   }
}
