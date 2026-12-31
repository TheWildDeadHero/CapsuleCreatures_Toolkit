using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>One rule as a level or a map has it.</summary>
/// <param name="group">The group it stands in.</param>
/// <param name="key">The rule.</param>
/// <param name="value">Its value (a map's fade rules as <see cref="FadeRule"/>), or null when nothing gives one.
/// </param>
/// <param name="source">"here", "map" or what the level is called that gives it; empty without a value.</param>
public sealed record RegionRow(string group, string key, object? value, string source);

/// <summary>
/// The rules the levels of the worlds tree give their maps, and the few a map gives itself only as advanced
/// configuration. The engine's checks of a value run with the next check of the whole world. Functions that change
/// data belong inside its document's edit().
/// </summary>
public static class RegionRules
{
   /// <summary>The source of a level's own value.</summary>
   public const string HERE = "here";

   /// <summary>What a value nothing gives shows.</summary>
   public const string UNSET = "-";

   private const string RULES = "rules";
   private const string REPLACE = "replace";
   private const string FADES = "fade_rules";
   private const string LABEL = "label";
   private const string ADVANCED = "advanced";
   private const string DUPLICATES = "duplicate_display_names";

   private static TreeProperty? property_of(string key) => WorldTree.PROPERTIES.FirstOrDefault(p => p.key == key);

   // -- a level's rules -------------------------------------------------------------------------------------------

   /// <summary>A level's own value of a rule, or null.</summary>
   public static object? rule_of(JsonObject level, string key)
   {
      return property_of(key) is TreeProperty property ? level.child(RULES)?.child(property.group)?.get(key) : null;
   }

   /// <summary>Sets a rule of a level.</summary>
   /// <param name="world">The world.</param>
   /// <param name="kind">The level's kind.</param>
   /// <param name="name">Its name.</param>
   /// <param name="key">The rule.</param>
   /// <param name="value">Its value, or null for none.</param>
   public static void set_rule(JsonObject world, string kind, string name, string key, object? value)
   {
      JsonObject level = WorldRegions.level_of(world, kind, name);
      TreeProperty property = property_of(key) ?? throw new DocumentError(
         $"unknown rule {JsonText.repr(key)} (the rules: " +
         $"{string.Join(", ", WorldTree.PROPERTIES.Select(p => p.key))})");
      JsonObject rules = level.child_or_new(RULES);
      JsonObject group = rules.child_or_new(property.group);

      if (value is not null)
      {
         group[key] = value;
         return;
      }

      group.Remove(key);

      if (group.Count == 0)
      {
         rules.Remove(property.group);
      }

      if (rules.Count == 0)
      {
         level.Remove(RULES);
      }
   }

   /// <summary>The value a user's text stands for: JSON, else the text itself as a name.</summary>
   public static object? value_of(string text)
   {
      try
      {
         return JsonText.parse(text);
      }
      catch (JsonException)
      {
         return text.Trim();
      }
   }

   // -- shown names -----------------------------------------------------------------------------------------------

   /// <summary>The name of a level a player sees, or null.</summary>
   public static string? label_of(JsonObject level) => level.text(LABEL);

   /// <summary>Sets the name of a level a player sees; null or blank: none.</summary>
   public static void set_label(JsonObject world, string kind, string name, string? label)
   {
      JsonObject level = WorldRegions.level_of(world, kind, name);

      if (string.IsNullOrWhiteSpace(label))
      {
         level.Remove(LABEL);
      }
      else
      {
         level[LABEL] = label;
      }
   }

   /// <summary>Whether shown names (of locations, and of levels of a kind) may repeat.</summary>
   public static bool duplicates_allowed(JsonObject world) => world.child(ADVANCED)?.get(DUPLICATES) is true;

   /// <summary>Lets shown names repeat, or not.</summary>
   public static void set_duplicates_allowed(JsonObject world, bool on)
   {
      if (on)
      {
         world.child_or_new(ADVANCED)[DUPLICATES] = true;
      }
      else if (world.child(ADVANCED) is JsonObject advanced)
      {
         advanced.Remove(DUPLICATES);

         if (advanced.Count == 0)
         {
            world.Remove(ADVANCED);
         }
      }
   }

   // -- a map's own rules -----------------------------------------------------------------------------------------

   /// <summary>The rules a map gives itself only as advanced configuration.</summary>
   public static IReadOnlyList<string> advanced_map_rules { get; } =
      WorldTree.PROPERTIES.Where(p => p.advanced).Select(p => p.key).ToList();

   /// <summary>Sets an advanced rule of a map; null: the map takes its levels' value.</summary>
   public static void set_map_rule(JsonObject map, string key, object? value)
   {
      if (!advanced_map_rules.Contains(key))
      {
         throw new DocumentError($"a map gives itself {JsonText.repr(key)} on its own tabs; the advanced rules here " +
                                 $"are {string.Join(", ", advanced_map_rules)}");
      }

      if (value is null)
      {
         map.Remove(key);
      }
      else
      {
         map[key] = value;
      }
   }

   // -- names in rules --------------------------------------------------------------------------------------------

   /// <summary>The levels' rules that name something: "region 'north' tags".</summary>
   /// <param name="world">The world.</param>
   /// <param name="keys">The rules that may name it.</param>
   /// <param name="name">A map tag, a map kind or a location.</param>
   public static List<string> users(JsonObject world, IReadOnlyList<string> keys, string name)
   {
      return naming(world, keys, name)
         .Select(found => $"{found.kind} {JsonText.repr(found.level.get("name"))} {found.key}").ToList();
   }

   /// <summary>Renames something in the levels' rules.</summary>
   public static void rename(JsonObject world, IReadOnlyList<string> keys, string old, string name)
   {
      foreach ((_, JsonObject level, string key) in naming(world, keys, old))
      {
         object value = rule_of(level, key)!;

         if (key == FADES)
         {
            rename_in_fades((JsonArray)value, old, name);
         }
         else if (names_of(value) is JsonArray names)
         {
            names[names.IndexOf(old)] = name;
         }
         else
         {
            level.child(RULES)!.child(property_of(key)!.group)![key] = name;
         }
      }
   }

   /// <summary>Whether fade rules name a kind of map.</summary>
   public static bool fades_name(object? fade_rules, string kind)
   {
      return (fade_rules as JsonArray)?.objects().Any(
         rule => MapField.rule_sides.Any(side => kind.Equals(rule.get(side)))) == true;
   }

   /// <summary>Renames a kind of map in fade rules.</summary>
   public static void rename_in_fades(JsonArray fade_rules, string old, string name)
   {
      foreach (JsonObject rule in fade_rules.objects())
      {
         foreach (string side in MapField.rule_sides.Where(side => old.Equals(rule.get(side))))
         {
            rule[side] = name;
         }
      }
   }

   private static List<(string kind, JsonObject level, string key)> naming(JsonObject world, IReadOnlyList<string> keys,
                                                                           string name)
   {
      return (from kind in WorldRegions.kinds
              from found in WorldRegions.levels(world, kind)
              from key in keys
              where does_name(rule_of(found.level, key), key, name)
              select (kind, found.level, key)).ToList();
   }

   private static bool does_name(object? value, string key, string name)
   {
      return key == FADES ? fades_name(value, name)
           : names_of(value) is JsonArray names ? names.Contains(name) : name.Equals(value);
   }

   /// <summary>The list of names of a value: itself, or what it replaces the levels' above with.</summary>
   private static JsonArray? names_of(object? value) => value as JsonArray ?? (value as JsonObject)?.array(REPLACE);

   // -- what counts -----------------------------------------------------------------------------------------------

   /// <summary>A level's rules as it sees them: its own, else those of the levels above it.</summary>
   public static List<RegionRow> level_rows(JsonObject world, string kind, string name)
   {
      List<(JsonObject level, string source)> chain = [(WorldRegions.level_of(world, kind, name), HERE)];

      for (string? above = WorldRegions.kind_above(kind); above is not null; above = WorldRegions.kind_above(above))
      {
         JsonObject parent = WorldRegions.parent_of(world, kind, name)!;
         (kind, name) = (above, parent.text("name") ?? "");
         chain.Add((parent, $"{kind} {JsonText.repr(name)}"));
      }

      return WorldTree.PROPERTIES.Select(property => row_of(property, chain)).ToList();
   }

   private static RegionRow row_of(TreeProperty property, List<(JsonObject level, string source)> chain)
   {
      List<(object value, string source)> found = [];

      foreach ((JsonObject level, string source) in chain)
      {
         if (rule_of(level, property.key) is object value)
         {
            found.Add((value, source));
         }
      }

      if (found.Count == 0)
      {
         return new RegionRow(property.group, property.key, null, "");
      }

      if (property.combine != TreeCombine.Names)
      {
         return new RegionRow(property.group, property.key, found[0].value, found[0].source);
      }

      // The names of every level join, the world's first; a level may start over.
      found.Reverse();
      JsonArray names = [];

      foreach ((object value, _) in found)
      {
         if (value is JsonObject)
         {
            names.Clear();
         }

         names.AddRange((names_of(value) ?? (value is JsonObject ? [] : [value]))
                        .Where(n => !names.Contains(n)).ToList());
      }

      return new RegionRow(property.group, property.key, names, string.Join(", ", found.Select(f => f.source)));
   }

   /// <summary>Every rule a map resolves to, with where it comes from.</summary>
   /// <exception cref="ManifestError">The tree, or a value of the map, breaks a rule.</exception>
   public static List<RegionRow> map_rows(World world, string map_name)
   {
      WorldTree? tree = WorldTree.load((JsonObject)Manifests.strip(world.file.data)!, world.map_names);
      OrderedDictionary<string, TreeValue> values =
         tree?.resolve(map_name, (JsonObject)Manifests.strip(world.map(map_name).data)!) ?? [];
      return WorldTree.PROPERTIES.Select(property => values.GetValueOrDefault(property.key) is TreeValue found
         ? new RegionRow(property.group, property.key, found.value, found.source)
         : new RegionRow(property.group, property.key, null, "")).ToList();
   }

   /// <summary>A rule's value as the editor shows it.</summary>
   /// <param name="world">The world, for the kinds of map fade rules name.</param>
   /// <param name="row">The rule.</param>
   public static string shown(JsonObject world, RegionRow row)
   {
      return row.value is null ? UNSET
           : row.key == FADES && fades_of(world, row.value) is IReadOnlyList<FadeRule> rules
              ? string.Join(", ", rules.Select(in_words))
              : JsonText.format_flat(row.value);
   }

   /// <summary>Fade rules that were read, or null for a level's own ones the engine refuses.</summary>
   private static IReadOnlyList<FadeRule>? fades_of(JsonObject world, object value)
   {
      if (value is IReadOnlyList<FadeRule> read)
      {
         return read;
      }

      try
      {
         return FadeRule.read(new JsonObject
         {
            ["map_kinds"] = world.get("map_kinds", new JsonArray()), [FADES] = value,
         });
      }
      catch (ManifestError)
      {
         return null;
      }
   }

   private static string in_words(FadeRule rule)
   {
      return rule.text + (rule.white_out ? " (white out)" : "") + (rule.white_in ? " (white in)" : "");
   }
}
